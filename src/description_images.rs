use super::design::{Icon, icon_button, mix};
use eframe::egui::{self, FontId, Frame, Id, RichText, Stroke, Vec2};
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use tackle::{model::Issue, pictures::Picture};

#[derive(Default)]
pub struct Editor {
    pub markdown_preview: bool,
    clipboard: Option<arboard::Clipboard>,
    pending: Option<Result<Picture, String>>,
    textures: HashMap<String, Result<egui::TextureHandle, String>>,
    error: String,
    preview: Option<(egui::TextureHandle, Arc<Picture>, usize)>,
    copied: Option<(String, std::time::Instant)>,
    copy_error: String,
    #[cfg(test)]
    copy_writer: Option<fn(arboard::ImageData<'static>) -> Result<(), String>>,
    paste_requested: Arc<AtomicBool>,
    #[cfg(target_os = "macos")]
    monitor: Option<objc2::rc::Retained<objc2::runtime::AnyObject>>,
}

impl Editor {
    #[cfg(feature = "snapshots")]
    pub fn preview_error(&mut self) {
        self.copy_error =
            "The clipboard is temporarily unavailable. Try copying the image again.".into();
    }

    pub fn new(ctx: &egui::Context) -> Self {
        let mut editor = Self::default();
        #[cfg(target_os = "macos")]
        {
            use objc2_app_kit::{NSEvent, NSEventMask, NSEventModifierFlags};
            let requested = editor.paste_requested.clone();
            let ctx = ctx.clone();
            let handler = block2::RcBlock::new(move |event: std::ptr::NonNull<NSEvent>| {
                // AppKit provides a live event for this local, foreground-app callback.
                let e = unsafe { event.as_ref() };
                if e.modifierFlags().contains(NSEventModifierFlags::Command)
                    && !e.modifierFlags().intersects(
                        NSEventModifierFlags::Shift
                            | NSEventModifierFlags::Control
                            | NSEventModifierFlags::Option,
                    )
                    && e.charactersIgnoringModifiers()
                        .is_some_and(|s| s.to_string().eq_ignore_ascii_case("v"))
                    && !e.isARepeat()
                {
                    requested.store(true, Ordering::Relaxed);
                    ctx.request_repaint();
                }
                event.as_ptr()
            });
            // Return the original event unchanged; normal text paste stays with egui.
            // AppKit copies the handler and the retained monitor is removed in Drop.
            editor.monitor = unsafe {
                NSEvent::addLocalMonitorForEventsMatchingMask_handler(
                    NSEventMask::KeyDown,
                    &handler,
                )
            };
        }
        #[cfg(not(target_os = "macos"))]
        let _ = ctx;
        editor
    }
    pub fn reset(&mut self) {
        self.markdown_preview = false;
        self.pending = None;
        self.textures.clear();
        self.error.clear();
        self.preview = None;
        self.copied = None;
        self.copy_error.clear();
        self.paste_requested.store(false, Ordering::Relaxed);
    }
    pub fn capture_input(
        &mut self,
        ctx: &egui::Context,
        input: &mut egui::RawInput,
        issue_open: bool,
    ) {
        if input.focused
            && input
                .events
                .iter()
                .any(|event| matches!(event, egui::Event::Copy))
            && let Some((_, picture, _)) = self.preview.clone()
        {
            self.copy_picture(&picture);
            input
                .events
                .retain(|event| !matches!(event, egui::Event::Copy));
            ctx.request_repaint();
        }
        self.capture_with(ctx, input, issue_open, Self::read_clipboard);
    }
    fn capture_with(
        &mut self,
        ctx: &egui::Context,
        input: &mut egui::RawInput,
        issue_open: bool,
        read: impl FnOnce(&mut Self) -> Option<Result<Picture, String>>,
    ) {
        let requested = self.paste_requested.swap(false, Ordering::Relaxed);
        let paste_event = input
            .events
            .iter()
            .any(|e| matches!(e, egui::Event::Paste(_)));
        if issue_open
            && self.preview.is_none()
            && input.focused
            && ctx.memory(|m| m.has_focus(Id::new("issue_description")))
            && (requested || paste_event)
            && let Some(picture) = read(self)
        {
            self.pending = Some(picture);
            // Rich clipboard content can also offer a text URL; paste just the picture.
            input.events.retain(|e| !matches!(e, egui::Event::Paste(_)));
        }
    }
    fn read_clipboard(&mut self) -> Option<Result<Picture, String>> {
        if self.clipboard.is_none() {
            match arboard::Clipboard::new() {
                Ok(clipboard) => self.clipboard = Some(clipboard),
                Err(e) => return Some(Err(format!("Could not open the clipboard: {e}"))),
            }
        }
        match self.clipboard.as_mut().unwrap().get_image() {
            Ok(image) => Some(Picture::from_rgba(image.width, image.height, &image.bytes)),
            Err(arboard::Error::ContentNotAvailable) => None,
            Err(e) => Some(Err(format!("Could not paste picture: {e}"))),
        }
    }
    fn write_clipboard(&mut self, image: arboard::ImageData<'static>) -> Result<(), String> {
        #[cfg(test)]
        if let Some(write) = self.copy_writer {
            return write(image);
        }
        if self.clipboard.is_none() {
            self.clipboard = Some(
                arboard::Clipboard::new().map_err(|e| format!("Could not open clipboard: {e}"))?,
            );
        }
        self.clipboard
            .as_mut()
            .unwrap()
            .set_image(image)
            .map_err(|e| format!("Could not copy image: {e}"))
    }
    fn copy_picture(&mut self, picture: &Picture) {
        self.copy_with(picture, Self::write_clipboard);
    }
    fn copy_with(
        &mut self,
        picture: &Picture,
        write: impl FnOnce(&mut Self, arboard::ImageData<'static>) -> Result<(), String>,
    ) {
        // Decode the stored PNG, not the scaled or premultiplied display texture.
        let result = picture.rgba().and_then(|rgba| {
            write(
                self,
                arboard::ImageData {
                    width: picture.width as usize,
                    height: picture.height as usize,
                    bytes: std::borrow::Cow::Owned(rgba),
                },
            )
        });
        match result {
            Ok(()) => {
                self.copied = Some((picture.id.clone(), std::time::Instant::now()));
                self.copy_error.clear();
            }
            Err(error) => {
                self.copied = None;
                self.copy_error = error;
            }
        }
    }
    fn recently_copied(&self, id: &str) -> bool {
        self.copied.as_ref().is_some_and(|(copied, time)| {
            copied == id && time.elapsed() < std::time::Duration::from_secs(2)
        })
    }
    pub fn mode_switch(&mut self, ui: &mut egui::Ui) {
        let colors = crate::theme::palette(ui.ctx());
        for (label, preview, id) in [
            ("Write", false, "issue_description_write"),
            ("Preview", true, "issue_description_preview"),
        ] {
            let (_, rect) = ui.allocate_space(Vec2::new(if preview { 50.0 } else { 40.0 }, 23.0));
            let response = ui.interact(rect, Id::new(id), egui::Sense::click());
            super::keyboard::focus(ui, &response);
            let active = self.markdown_preview == preview;
            if active || response.hovered() {
                ui.painter().rect_filled(
                    rect,
                    5,
                    mix(colors.bg, colors.text, if active { 0.08 } else { 0.04 }),
                );
            }
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                label,
                FontId::proportional(10.5),
                if active { colors.text } else { colors.muted },
            );
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, active, label)
            });
            if response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                self.markdown_preview = preview;
                ui.memory_mut(|memory| memory.surrender_focus(Id::new("issue_description")));
            }
        }
    }
    pub fn paste_button(&mut self, ui: &mut egui::Ui) {
        let colors = crate::theme::palette(ui.ctx());
        let (_, rect) = ui.allocate_space(Vec2::new(104.0, 28.0));
        let response = ui.interact(
            rect,
            Id::new("description_paste_image"),
            egui::Sense::click(),
        );
        if response.hovered() || response.has_focus() {
            ui.painter().rect_filled(rect, 5, colors.card);
        }
        super::design::draw(
            ui.painter(),
            egui::Rect::from_center_size(
                rect.left_center() + Vec2::new(14.0, 0.0),
                Vec2::splat(14.0),
            ),
            Icon::Image,
            colors.accent,
        );
        ui.painter().text(
            rect.left_center() + Vec2::new(28.0, 0.0),
            egui::Align2::LEFT_CENTER,
            "Paste image",
            FontId::proportional(11.0),
            if response.hovered() {
                colors.text
            } else {
                colors.muted
            },
        );
        super::keyboard::focus(ui, &response);
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Paste image")
        });
        if response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Paste an image from the clipboard · ⌘V in the description")
            .clicked()
        {
            self.markdown_preview = false;
            self.pending = Some(
                self.read_clipboard()
                    .unwrap_or_else(|| Err("Copy a picture to your clipboard first.".into())),
            );
        }
    }
    fn apply_pending(&mut self, draft: &mut Issue) {
        if let Some(result) = self.pending.take() {
            match result {
                Ok(picture) => {
                    draft.pictures.push(picture);
                    match tackle::pictures::validate(&draft.pictures) {
                        Ok(()) => self.error.clear(),
                        Err(e) => {
                            draft.pictures.pop();
                            self.error = e;
                        }
                    }
                }
                Err(e) => self.error = e,
            }
        }
    }
    pub fn preview_is_open(&self) -> bool {
        self.preview.is_some()
    }
    pub fn show_preview(&mut self, ctx: &egui::Context) -> bool {
        let colors = crate::theme::palette(ctx);
        let Some((texture, picture, number)) = self.preview.clone() else {
            return false;
        };
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.preview = None;
            return true;
        }
        let error_space = if self.copy_error.is_empty() {
            0.0
        } else {
            110.0
        };
        let available = ctx.content_rect().size() - Vec2::new(100.0, 150.0 + error_space);
        let original = texture.size_vec2();
        let scale = (available.x.max(200.0) / original.x)
            .min(available.y.max(100.0) / original.y)
            .min(1.0);
        let size = original * scale;
        let mut close = false;
        let modal = egui::Modal::new(Id::new("picture_preview"))
            .backdrop_color(egui::Color32::from_black_alpha(190))
            .frame(
                Frame::new()
                    .fill(colors.card)
                    .stroke(Stroke::new(1.0_f32, colors.border))
                    .corner_radius(10)
                    .inner_margin(18),
            )
            .show(ctx, |ui| {
                ui.set_width(size.x.max(200.0));
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("Picture {number}"))
                            .size(11.0)
                            .color(colors.muted),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(ui, Icon::Close, "Close picture · Escape").clicked() {
                            close = true;
                        }
                        let label = if self.recently_copied(&picture.id) {
                            "Copied"
                        } else {
                            "Copy image"
                        };
                        let response =
                            ui.add(egui::Button::new(label).min_size(Vec2::new(86.0, 25.0)));
                        ui.interact(
                            response.rect,
                            Id::new("copy_preview_image"),
                            egui::Sense::hover(),
                        );
                        if response.on_hover_text("Copy original image · ⌘C").clicked() {
                            self.copy_picture(&picture);
                        }
                    });
                });
                if !self.copy_error.is_empty() {
                    super::feedback::error(
                        ui,
                        "preview_copy_error",
                        "Couldn’t copy image",
                        &self.copy_error,
                    );
                }
                if self.recently_copied(&picture.id) {
                    ctx.request_repaint_after(std::time::Duration::from_secs(2));
                }
                ui.add_space(10.0);
                ui.add(
                    egui::Image::new(&texture)
                        .fit_to_exact_size(size)
                        .corner_radius(5),
                );
            });
        if close || modal.should_close() {
            self.preview = None;
        }
        true
    }
    pub fn description(&mut self, ui: &mut egui::Ui, draft: &mut Issue) {
        let colors = crate::theme::palette(ui.ctx());
        let count = draft.pictures.len();
        self.apply_pending(draft);
        let pasted = draft.pictures.len() > count;
        Frame::new()
            .fill(mix(colors.card, colors.bg, 0.6))
            .stroke(Stroke::new(1.0_f32, colors.border))
            .corner_radius(egui::CornerRadius {
                nw: 0,
                ne: 0,
                sw: 0,
                se: 0,
            })
            .inner_margin(12)
            .show(ui, |ui| {
                let width = ui.available_width();
                ui.set_width(width);
                let error_space = if self.copy_error.is_empty() && self.error.is_empty() {
                    0.0
                } else {
                    80.0
                };
                egui::ScrollArea::vertical()
                    .id_salt("issue_description_scroll")
                    .max_height(
                        ((if self.markdown_preview {
                            236.0_f32
                        } else if draft.pictures.is_empty() {
                            118.0
                        } else {
                            190.0
                        }) - error_space)
                            .max(64.0),
                    )
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if self.markdown_preview {
                            super::markdown_preview::show(ui, &draft.description);
                        } else {
                            // egui 0.33 leaves the last glyph of intermediate selected
                            // rows in the normal text color. Keep both colors identical so
                            // the selection background is the consistent visual cue.
                            ui.visuals_mut().selection.stroke.color = colors.text;
                            ui.add(
                                egui::TextEdit::multiline(&mut draft.description)
                                    .lock_focus(false)
                                    .id(Id::new("issue_description"))
                                    .font(FontId::proportional(13.5))
                                    .desired_width(width)
                                    .desired_rows(if draft.pictures.is_empty() { 5 } else { 2 })
                                    .hint_text(
                                        RichText::new(
                                            "Add context, technical notes, or paste a picture...",
                                        )
                                        .color(colors.subtle),
                                    )
                                    .frame(false)
                                    .margin(Vec2::ZERO),
                            );
                        }
                        let mut remove = None;
                        let mut copy = None;
                        if !draft.pictures.is_empty() {
                            ui.add_space(10.0);
                        }
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                            for (index, picture) in draft.pictures.iter().enumerate() {
                                let (_, tile) = ui.allocate_space(Vec2::new(132.0, 96.0));
                                ui.painter().rect_filled(tile, 7, colors.card);
                                ui.painter().rect_stroke(
                                    tile,
                                    7,
                                    Stroke::new(1.0_f32, colors.border),
                                    egui::StrokeKind::Inside,
                                );
                                let texture =
                                    self.textures.entry(picture.id.clone()).or_insert_with(|| {
                                        let rgba = picture.rgba()?;
                                        Ok(ui.ctx().load_texture(
                                            &picture.id,
                                            egui::ColorImage::from_rgba_unmultiplied(
                                                [picture.width as usize, picture.height as usize],
                                                &rgba,
                                            ),
                                            egui::TextureOptions::LINEAR,
                                        ))
                                    });
                                match texture {
                                    Ok(texture) => {
                                        let original = texture.size_vec2();
                                        let scale = ((tile.width() - 8.0) / original.x)
                                            .min((tile.height() - 8.0) / original.y)
                                            .min(1.0);
                                        let image_rect = egui::Rect::from_center_size(
                                            tile.center(),
                                            original * scale,
                                        );
                                        egui::Image::new(&*texture)
                                            .corner_radius(4)
                                            .paint_at(ui, image_rect);
                                    }
                                    Err(error) => {
                                        super::design::draw(
                                            ui.painter(),
                                            egui::Rect::from_center_size(
                                                tile.center() - Vec2::new(0.0, 10.0),
                                                Vec2::splat(16.0),
                                            ),
                                            Icon::Alert,
                                            colors.danger,
                                        );
                                        ui.painter().text(
                                            tile.center() + Vec2::new(0.0, 10.0),
                                            egui::Align2::CENTER_CENTER,
                                            "Can’t preview",
                                            FontId::proportional(10.5),
                                            colors.muted,
                                        );
                                        ui.interact(
                                            tile,
                                            Id::new(("picture_error", &picture.id)),
                                            egui::Sense::hover(),
                                        )
                                        .on_hover_text(error.as_str());
                                    }
                                }
                                let close_rect = egui::Rect::from_center_size(
                                    tile.right_top() + Vec2::new(-14.0, 14.0),
                                    Vec2::splat(22.0),
                                );
                                let over_close =
                                    !self.markdown_preview && ui.rect_contains_pointer(close_rect);
                                let copy_rect = egui::Rect::from_center_size(
                                    tile.left_top() + Vec2::new(14.0, 14.0),
                                    Vec2::splat(22.0),
                                );
                                let over_copy = ui.rect_contains_pointer(copy_rect);

                                let view = ui
                                    .interact(
                                        tile,
                                        Id::new(("issue_picture", &picture.id)),
                                        egui::Sense::click(),
                                    )
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text(if over_close {
                                        "Remove picture".into()
                                    } else if over_copy {
                                        "Copy image".into()
                                    } else {
                                        format!("Picture {} · Click to view", index + 1)
                                    });
                                let copy_button = ui
                                    .interact(
                                        copy_rect,
                                        Id::new(("copy_issue_picture", &picture.id)),
                                        egui::Sense::click(),
                                    )
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text(
                                        if self.copied.as_ref().is_some_and(|(id, time)| {
                                            id == &picture.id
                                                && time.elapsed()
                                                    < std::time::Duration::from_secs(2)
                                        }) {
                                            "Copied"
                                        } else {
                                            "Copy image"
                                        },
                                    );
                                super::keyboard::focus(ui, &view);
                                super::keyboard::focus(ui, &copy_button);
                                copy_button.widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::WidgetType::Button,
                                        true,
                                        format!("Copy picture {}", index + 1),
                                    )
                                });
                                ui.painter().circle_filled(
                                    copy_rect.center(),
                                    10.0,
                                    egui::Color32::from_black_alpha(
                                        if copy_button.hovered() || over_copy {
                                            230
                                        } else {
                                            185
                                        },
                                    ),
                                );
                                super::design::draw(
                                    ui.painter(),
                                    copy_rect.shrink(4.0),
                                    Icon::Copy,
                                    if copy_button.hovered() || over_copy {
                                        colors.text
                                    } else {
                                        egui::Color32::from_gray(210)
                                    },
                                );
                                let remove_clicked = if self.markdown_preview {
                                    false
                                } else {
                                    let close = ui
                                        .interact(
                                            close_rect,
                                            Id::new(("remove_issue_picture", &picture.id)),
                                            egui::Sense::click(),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .on_hover_text("Remove picture");
                                    super::keyboard::focus(ui, &close);
                                    close.widget_info(|| {
                                        egui::WidgetInfo::labeled(
                                            egui::WidgetType::Button,
                                            true,
                                            format!("Remove picture {}", index + 1),
                                        )
                                    });
                                    ui.painter().circle_filled(
                                        close_rect.center(),
                                        10.0,
                                        egui::Color32::from_black_alpha(
                                            if close.hovered() || over_close {
                                                230
                                            } else {
                                                185
                                            },
                                        ),
                                    );
                                    super::design::draw(
                                        ui.painter(),
                                        close_rect.shrink(4.0),
                                        Icon::Close,
                                        if close.hovered() || over_close {
                                            colors.text
                                        } else {
                                            egui::Color32::from_gray(210)
                                        },
                                    );
                                    close.clicked()
                                };
                                if remove_clicked {
                                    remove = Some(index);
                                } else if copy_button.clicked() {
                                    copy = Some(index);
                                } else if view.clicked()
                                    && let Ok(texture) = texture
                                {
                                    self.preview = Some((
                                        texture.clone(),
                                        Arc::new(picture.clone()),
                                        index + 1,
                                    ));
                                }
                                if pasted && index + 1 == draft.pictures.len() {
                                    view.scroll_to_me(Some(egui::Align::BOTTOM));
                                }
                            }
                        });
                        if let Some(index) = copy {
                            self.copy_picture(&draft.pictures[index]);
                        }
                        if let Some(index) = remove {
                            self.textures.remove(&draft.pictures.remove(index).id);
                            self.error.clear();
                        }
                    });
                if !self.copy_error.is_empty() {
                    super::feedback::error(
                        ui,
                        "attachment_copy_error",
                        "Couldn’t copy image",
                        &self.copy_error,
                    );
                }
                if !self.error.is_empty() {
                    ui.add_space(7.0);
                    super::feedback::error(
                        ui,
                        "attachment_error",
                        "Couldn’t add image",
                        &self.error,
                    );
                }
                if !draft.pictures.is_empty() {
                    ui.add_space(4.0);
                    let copied = self.copied.as_ref().is_some_and(|(_, time)| {
                        time.elapsed() < std::time::Duration::from_secs(2)
                    });
                    ui.label(
                        RichText::new(if copied {
                            "Image copied to clipboard"
                        } else {
                            "Pictures are saved with this issue."
                        })
                        .size(9.0)
                        .color(if copied {
                            colors.categories[1]
                        } else {
                            colors.muted
                        }),
                    );
                    if copied {
                        ui.ctx()
                            .request_repaint_after(std::time::Duration::from_secs(2));
                    }
                }
            });
    }
}

#[cfg(target_os = "macos")]
impl Drop for Editor {
    fn drop(&mut self) {
        if let Some(monitor) = self.monitor.take() {
            // This token comes directly from AppKit's local monitor registration.
            unsafe { objc2_app_kit::NSEvent::removeMonitor(&monitor) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn image() -> Picture {
        Picture::from_rgba(2, 1, &[255, 0, 0, 255, 0, 255, 0, 128]).unwrap()
    }
    #[test]
    fn copying_preserves_full_resolution_and_transparent_pixels() {
        let rgba = [255, 0, 0, 255, 0, 255, 0, 128].repeat(200 * 120);
        let picture = Picture::from_rgba(400, 120, &rgba).unwrap();
        let before = serde_json::to_value(&picture).unwrap();
        let mut editor = Editor::default();
        editor.copy_with(&picture, |_, image| {
            assert_eq!((image.width, image.height), (400, 120));
            assert_eq!(image.bytes.as_ref(), rgba.as_slice());
            Ok(())
        });
        assert!(editor.recently_copied(&picture.id));
        assert!(editor.copy_error.is_empty());
        assert_eq!(serde_json::to_value(&picture).unwrap(), before);
    }
    #[test]
    fn failed_copy_shows_error_and_does_not_report_success() {
        let picture = image();
        let mut editor = Editor::default();
        editor.copy_with(&picture, |_, _| Ok(()));
        editor.copy_with(&picture, |_, _| Err("Clipboard is unavailable".into()));
        assert!(editor.copied.is_none());
        assert!(editor.copy_error.contains("Clipboard"));
        let ctx = egui::Context::default();
        super::super::configure(&ctx);
        let mut draft = tackle::model::Workspace::demo().issues[0].clone();
        draft.pictures = (0..5)
            .map(|index| Picture::from_rgba(1, 1, &[index, 0, 0, 255]).unwrap())
            .collect();
        let before = serde_json::to_value(&draft).unwrap();
        for _ in 0..3 {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(1000.0, 600.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ui.set_width(400.0);
                        editor.description(ui, &mut draft);
                    });
                },
            );
        }
        let notice = ctx.read_response(Id::new("attachment_copy_error")).unwrap();
        assert!(
            notice.interact_rect.height() >= notice.rect.height() - 0.5,
            "Copy failure is clipped by the attachment scroll area: {notice:?}"
        );
        assert_eq!(serde_json::to_value(&draft).unwrap(), before);
        let mut broken = picture.clone();
        broken.png_base64 = "invalid".into();
        editor.copy_with(&broken, |_, _| {
            panic!("Invalid images must not replace the clipboard")
        });
        assert!(editor.copied.is_none());
        assert!(!editor.copy_error.is_empty());
    }
    #[test]
    fn thumbnail_preview_and_command_copy_work_without_changing_the_draft() {
        let ctx = egui::Context::default();
        super::super::configure(&ctx);
        let mut editor = Editor::default();
        let _ = editor.copy_writer.replace(|image| {
            assert_eq!((image.width, image.height), (2, 1));
            assert_eq!(image.bytes.as_ref(), &[255, 0, 0, 255, 0, 255, 0, 128]);
            Ok(())
        });
        let mut draft = tackle::model::Workspace::demo().issues[0].clone();
        draft.pictures.push(image());
        draft.description.clear();
        let before = serde_json::to_value(&draft).unwrap();
        let id = draft.pictures[0].id.clone();
        fn frame(
            editor: &mut Editor,
            draft: &mut Issue,
            ctx: &egui::Context,
            events: Vec<egui::Event>,
        ) {
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(800.0, 600.0),
                )),
                events,
                ..Default::default()
            };
            editor.capture_input(ctx, &mut input, true);
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| editor.description(ui, draft));
                editor.show_preview(ctx);
            });
        }
        fn click(editor: &mut Editor, draft: &mut Issue, ctx: &egui::Context, id: Id) {
            let pos = ctx.read_response(id).unwrap().rect.center();
            for pressed in [true, false] {
                frame(
                    editor,
                    draft,
                    ctx,
                    vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                );
            }
        }
        for _ in 0..6 {
            frame(&mut editor, &mut draft, &ctx, vec![]);
        }
        // Text copy stays with the text editor while no picture preview is open.
        let mut text = egui::RawInput {
            events: vec![egui::Event::Copy],
            ..Default::default()
        };
        editor.capture_input(&ctx, &mut text, true);
        assert_eq!(text.events.len(), 1);
        assert!(editor.copied.is_none());
        click(
            &mut editor,
            &mut draft,
            &ctx,
            Id::new(("copy_issue_picture", &id)),
        );
        assert!(editor.recently_copied(&id));
        assert!(!editor.preview_is_open());
        assert_eq!(serde_json::to_value(&draft).unwrap(), before);
        click(
            &mut editor,
            &mut draft,
            &ctx,
            Id::new(("issue_picture", &id)),
        );
        for _ in 0..6 {
            frame(&mut editor, &mut draft, &ctx, vec![]);
        }
        assert!(editor.preview_is_open());
        editor.copied = None;
        click(&mut editor, &mut draft, &ctx, Id::new("copy_preview_image"));
        assert!(editor.recently_copied(&id));
        assert!(editor.preview_is_open());
        editor.copied = None;
        let mut key = egui::RawInput {
            events: vec![egui::Event::Copy],
            ..Default::default()
        };
        editor.capture_input(&ctx, &mut key, true);
        assert!(key.events.is_empty());
        assert!(editor.recently_copied(&id));
        assert_eq!(serde_json::to_value(&draft).unwrap(), before);
        assert!(
            editor.clipboard.is_none(),
            "Tests must not overwrite the system clipboard"
        );
    }
    #[test]
    fn native_image_paste_is_scoped_to_description_and_replaces_rich_text_fallback() {
        let ctx = egui::Context::default();
        let mut editor = Editor::default();
        let mut input = egui::RawInput {
            events: vec![egui::Event::Paste("image URL".into())],
            ..Default::default()
        };
        editor.paste_requested.store(true, Ordering::Relaxed);
        editor.capture_with(&ctx, &mut input, true, |_| {
            panic!("Must not read clipboard outside description")
        });
        assert_eq!(input.events.len(), 1);
        ctx.memory_mut(|m| m.request_focus(Id::new("issue_description")));
        editor.paste_requested.store(true, Ordering::Relaxed);
        editor.capture_with(&ctx, &mut input, true, |_| Some(Ok(image())));
        assert!(input.events.is_empty());
        assert!(editor.pending.as_ref().unwrap().is_ok());
        let mut draft = tackle::model::Workspace::demo().issues[0].clone();
        let original = draft.description.clone();
        editor.apply_pending(&mut draft);
        assert_eq!(draft.pictures.len(), 1);
        assert_eq!(draft.description, original);
        // A second frame cannot insert the same picture again.
        editor.apply_pending(&mut draft);
        assert_eq!(draft.pictures.len(), 1);
    }
    #[test]
    fn ordinary_text_paste_survives_and_invalid_picture_does_not_change_draft() {
        let ctx = egui::Context::default();
        ctx.memory_mut(|m| m.request_focus(Id::new("issue_description")));
        let mut editor = Editor::default();
        let mut input = egui::RawInput {
            events: vec![egui::Event::Paste("context".into())],
            ..Default::default()
        };
        editor.capture_with(&ctx, &mut input, true, |_| None);
        assert_eq!(input.events.len(), 1);
        let mut draft = tackle::model::Workspace::demo().issues[0].clone();
        editor.pending = Some(Err("Could not decode image".into()));
        editor.apply_pending(&mut draft);
        assert!(draft.pictures.is_empty());
        assert!(!editor.error.is_empty());
        draft.pictures = (0..8).map(|_| image()).collect();
        editor.pending = Some(Ok(image()));
        editor.apply_pending(&mut draft);
        assert_eq!(draft.pictures.len(), 8);
        editor.reset();
        assert!(editor.pending.is_none());
        assert!(editor.error.is_empty());
    }
}
