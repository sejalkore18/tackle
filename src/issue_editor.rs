use super::{
    Issue, Priority, Status, Workspace,
    design::{self, Icon, icon, icon_button},
    issue_date, keyboard, mix, motion, status_dot,
};
use eframe::egui::{
    self, Align, Color32, FontId, Frame, Id, Layout, Margin, RichText, Stroke, Vec2,
};
use std::time::{Duration, Instant};
use tackle::model::{AI_ASSIGNEE, Project, Subtask, assignee_label};

const HEADER_HEIGHT: f32 = 56.0;
const FOOTER_HEIGHT: f32 = 64.0;

#[derive(Default)]
pub struct State {
    focus_mode: bool,
    focus_motion: Option<FocusMotion>,
    title_scrolled_away: bool,
    copied: Option<(CopyTarget, Instant)>,
    delete_reference: String,
    focus_delete_reference: bool,
    clipboard_error: String,
    estimate_input: Option<String>,
}

/// An interruptible resize toward the current `focus_mode`, from `from`
/// (0 = normal size, 1 = focused) starting at UI time `started`.
#[derive(Clone, Copy)]
struct FocusMotion {
    from: f32,
    started: f64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CopyTarget {
    Reference,
}

impl State {
    pub fn reset_fields(ctx: &egui::Context, issue: &Issue) {
        let fields = [
            "issue_title",
            "issue_description",
            "issue_label_picker",
            "issue_estimate",
            "issue_delete_reference",
        ];
        for id in fields.into_iter().map(Id::new).chain(
            (0..issue.subtasks.len()).map(|index| Id::new(("subtask_edit", issue.id, index))),
        ) {
            egui::widgets::text_edit::TextEditState::default().store(ctx, id);
        }
    }

    pub fn has_valid_estimate(&self) -> bool {
        self.estimate_input
            .as_deref()
            .is_none_or(|input| parse_estimate(input).is_some())
    }

    /// The modal's inner size at UI time `now`, easing between the normal and
    /// focused sizes while Focus mode changes.
    pub fn size(&self, viewport: Vec2, now: f64) -> Vec2 {
        let normal = Vec2::new(
            1060.0_f32.min(viewport.x - 48.0),
            860.0_f32.min(viewport.y * 0.90).min(viewport.y - 48.0),
        );
        egui::lerp(normal..=viewport * 0.96, self.focus_amount(now)) - Vec2::splat(2.0)
    }

    pub fn resizing(&self, now: f64) -> bool {
        self.focus_motion
            .is_some_and(|motion| now - motion.started < motion::CARD_DURATION)
    }

    fn focus_amount(&self, now: f64) -> f32 {
        let target = if self.focus_mode { 1.0 } else { 0.0 };
        self.focus_motion.map_or(target, |motion| {
            let progress =
                motion::card_ease(((now - motion.started) / motion::CARD_DURATION) as f32);
            motion.from + (target - motion.from) * progress
        })
    }

    /// Reversing mid-resize continues from the current size rather than jumping.
    fn toggle_focus(&mut self, now: f64, animate: bool) {
        let from = self.focus_amount(now);
        self.focus_mode = !self.focus_mode;
        self.focus_motion = animate.then_some(FocusMotion { from, started: now });
    }

    fn copied(&self, target: CopyTarget) -> bool {
        self.copied
            .is_some_and(|(kind, at)| kind == target && at.elapsed() < Duration::from_secs(2))
    }

    fn copy(&mut self, ui: &egui::Ui, target: CopyTarget, value: String) {
        self.copied = None;
        match arboard::Clipboard::new().and_then(|mut clipboard| clipboard.set_text(value)) {
            Ok(()) => {
                self.clipboard_error.clear();
                self.copied = Some((target, Instant::now()));
                ui.ctx().request_repaint_after(Duration::from_secs(2));
            }
            Err(error) => {
                self.clipboard_error = format!("Could not copy to the clipboard: {error}")
            }
        }
        ui.ctx().request_repaint();
    }
}

#[derive(Default)]
pub struct Actions {
    pub close: bool,
    pub save: bool,
    pub delete: bool,
}

pub struct IssueEditor<'a> {
    pub workspace: &'a Workspace,
    pub teamspace: u64,
    pub username: &'a str,
    pub collaborators: &'a super::collaborators::Form,
    pub draft: &'a mut Issue,
    pub is_new: bool,
    pub confirm_delete: &'a mut bool,
    pub error: &'a str,
    pub images: &'a mut super::description_images::Editor,
    pub state: &'a mut State,
    pub height: f32,
    pub read_only: bool,
}

impl IssueEditor<'_> {
    pub fn show(mut self, ui: &mut egui::Ui) -> Actions {
        let mut actions = Actions::default();
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let width = ui.available_width();
        let project = self
            .workspace
            .projects
            .iter()
            .find(|project| project.id == self.draft.project_id);
        let reference = (!self.is_new).then(|| {
            format!(
                "{}-{}",
                project.map_or("", |p| p.key.as_str()),
                self.draft.number
            )
        });
        self.header(ui, project, reference.as_deref(), &mut actions);
        rule(ui);

        let show_error = self.notice().is_some();
        let error_height = if show_error { 82.0 } else { 0.0 };
        let height = self.height - HEADER_HEIGHT - FOOTER_HEIGHT - error_height - 2.0;
        let inspector_width = (width * 0.36).min(320.0);
        let (body, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
        let split = body.right() - inspector_width;
        let mut document = body;
        document.max.x = split - 1.0;
        pane(ui, document, |ui| {
            self.document(ui, height, reference.as_deref(), &mut actions);
        });
        let mut inspector = body;
        inspector.min.x = split;
        pane(ui, inspector, |ui| self.inspector(ui, height, project));
        design::hairline(ui.painter(), document.right_top(), document.right_bottom());

        if show_error {
            let (rect, _) =
                ui.allocate_exact_size(Vec2::new(width, error_height), egui::Sense::hover());
            if let Some((title, message)) = self.notice() {
                pane(ui, rect.shrink2(Vec2::new(24.0, 5.0)), |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("issue_notice")
                        .max_height(error_height - 10.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            super::feedback::error(ui, "issue_error", title, message)
                        });
                });
            }
        }
        rule(ui);
        self.footer(ui, &mut actions);
        actions
    }

    fn notice(&self) -> Option<(&str, &str)> {
        if self.read_only {
            Some((
                "Workspace is read-only",
                "Repair and reload the workspace before saving.",
            ))
        } else if !self.state.has_valid_estimate() {
            Some((
                "Check the estimate",
                "Enter a whole number from 0 to 4,294,967,295.",
            ))
        } else if !self.error.is_empty() {
            Some(("Couldn’t save changes", self.error))
        } else if !self.state.clipboard_error.is_empty() {
            Some(("Couldn’t copy issue", &self.state.clipboard_error))
        } else {
            None
        }
    }

    fn header(
        &mut self,
        ui: &mut egui::Ui,
        project: Option<&Project>,
        reference: Option<&str>,
        actions: &mut Actions,
    ) {
        let colors = crate::theme::palette(ui.ctx());
        row(ui, HEADER_HEIGHT, 20.0, 12.0, |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let width = ui.available_width();
            if let Some(project) = project {
                project_dot(ui, colors.categories[project.color % 6]);
                let mut job = egui::text::LayoutJob::simple_singleline(
                    project.name.replace('\n', " "),
                    FontId::proportional(12.0),
                    colors.muted,
                );
                job.wrap = egui::text::TextWrapping::truncate_at_width(240.0_f32.min(width * 0.42));
                let name = ui.painter().layout_job(job);
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(name.size().x, 24.0), egui::Sense::hover());
                let response =
                    ui.interact(rect, Id::new("issue_header_project"), egui::Sense::hover());
                ui.painter().galley(
                    rect.left_center() - Vec2::new(0.0, name.size().y / 2.0),
                    name,
                    colors.muted,
                );
                response.on_hover_text(&project.name);
                ui.label(RichText::new("/").size(12.0).color(colors.muted));
            }
            let key = reference.unwrap_or("New issue");
            let badge_width = 26.0
                + key.chars().count() as f32 * 7.0
                + if reference.is_some() { 22.0 } else { 0.0 };
            let (badge, _) =
                ui.allocate_exact_size(Vec2::new(badge_width, 24.0), egui::Sense::hover());
            let inset = design::tag_outline(
                ui.painter(),
                badge,
                project.map_or(colors.subtle, |project| {
                    colors.categories[project.color % colors.categories.len()]
                }),
            );
            let mut content = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(badge.with_min_x(badge.left() + inset + 3.0))
                    .layout(Layout::left_to_right(Align::Center)),
            );
            content.spacing_mut().item_spacing.x = 1.0;
            content.label(RichText::new(key).monospace().size(11.0).color(colors.text));
            if let Some(reference) = reference {
                let copied = self.state.copied(CopyTarget::Reference);
                let (button, _) =
                    content.allocate_exact_size(Vec2::new(22.0, 24.0), egui::Sense::hover());
                if editor_icon(
                    ui,
                    button,
                    Id::new("issue_copy_reference"),
                    if copied { Icon::Check } else { Icon::Copy },
                    colors.accent,
                    if copied {
                        "Issue reference copied"
                    } else {
                        "Copy issue reference"
                    },
                )
                .clicked()
                {
                    self.state
                        .copy(ui, CopyTarget::Reference, reference.to_owned());
                }
            }
            if self.state.title_scrolled_away && !self.draft.title.trim().is_empty() {
                ui.label(RichText::new("·").color(colors.muted));
                ui.allocate_ui_with_layout(
                    Vec2::new(
                        (width - (ui.cursor().min.x - ui.min_rect().left()) - 92.0)
                            .clamp(0.0, 400.0),
                        24.0,
                    ),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(&self.draft.title).font(design::medium(12.0)),
                            )
                            .truncate(),
                        );
                    },
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_button(ui, Icon::Close, "Close · Escape").clicked() {
                    actions.close = true;
                }
                let (hint, _) = ui.allocate_exact_size(Vec2::new(86.0, 21.0), egui::Sense::hover());
                design::keycap(ui.painter(), hint, colors);
                ui.painter().text(
                    hint.center() - Vec2::new(0.0, 0.5),
                    egui::Align2::CENTER_CENTER,
                    "Esc to close",
                    FontId::proportional(10.5),
                    colors.muted,
                );
            });
        });
    }

    fn document(
        &mut self,
        ui: &mut egui::Ui,
        height: f32,
        reference: Option<&str>,
        actions: &mut Actions,
    ) {
        let colors = crate::theme::palette(ui.ctx());
        let width = ui.available_width();
        let document = egui::ScrollArea::vertical()
            .id_salt(("issue_main_scroll", self.draft.id))
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let title_bottom = Frame::new()
                    .inner_margin(32)
                    .show(ui, |ui| {
                        ui.set_width(width - 64.0);
                        let title = growing_text(
                            ui,
                            &mut self.draft.title,
                            Id::new("issue_title"),
                            "Issue title",
                            design::semibold(24.0),
                            false,
                        );
                        ui.add_space(24.0);
                        row(ui, 32.0, 0.0, 0.0, |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            icon(ui, Icon::List, colors.accent, 14.0);
                            eyebrow(ui, "Description");
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let (segment, _) = ui.allocate_exact_size(
                                    Vec2::new(122.0, 32.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter().rect(
                                    segment,
                                    7,
                                    colors.recessed,
                                    Stroke::new(1.0_f32, colors.border),
                                    egui::StrokeKind::Inside,
                                );
                                let mut buttons = ui.new_child(
                                    egui::UiBuilder::new()
                                        .max_rect(segment.shrink2(Vec2::new(4.0, 0.0)))
                                        .layout(Layout::left_to_right(Align::Center)),
                                );
                                buttons.spacing_mut().item_spacing.x = 2.0;
                                self.images.mode_switch(&mut buttons);
                                let (rect, _) = ui.allocate_exact_size(
                                    Vec2::new(66.0, 26.0),
                                    egui::Sense::hover(),
                                );
                                let response = ui.interact(
                                    rect,
                                    Id::new("issue_focus_mode"),
                                    egui::Sense::click(),
                                );
                                if response.hovered() {
                                    ui.painter().rect_filled(rect, 5, colors.card);
                                }
                                let color = if self.state.focus_mode {
                                    colors.accent
                                } else {
                                    colors.muted
                                };
                                design::draw(
                                    ui.painter(),
                                    egui::Rect::from_center_size(
                                        rect.left_center() + Vec2::new(13.0, 0.0),
                                        Vec2::splat(14.0),
                                    ),
                                    Icon::Expand,
                                    color,
                                );
                                ui.painter().text(
                                    rect.left_center() + Vec2::new(24.0, 0.0),
                                    egui::Align2::LEFT_CENTER,
                                    "Focus",
                                    FontId::proportional(12.0),
                                    color,
                                );
                                response.widget_info(|| {
                                    egui::WidgetInfo::selected(
                                        egui::WidgetType::Button,
                                        true,
                                        self.state.focus_mode,
                                        "Focus",
                                    )
                                });
                                keyboard::focus(ui, &response);
                                if response
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    let now = ui.input(|input| input.time);
                                    self.state.toggle_focus(now, !motion::reduced());
                                    ui.ctx().request_repaint();
                                }
                            });
                        });
                        ui.add_space(2.0);
                        rule(ui);
                        ui.add_space(12.0);
                        markdown_editor(ui, self.images, &mut self.draft.description);
                        self.images.attachments(ui, self.draft);
                        ui.add_space(28.0);
                        subtask_section(ui, self.draft);
                        title.rect.bottom()
                    })
                    .inner;
                if *self.confirm_delete
                    && let Some(reference) = reference
                {
                    self.delete_confirmation(ui, reference, actions);
                }
                title_bottom
            });
        let scrolled = document.inner <= document.inner_rect.top();
        if self.state.title_scrolled_away != scrolled {
            self.state.title_scrolled_away = scrolled;
            ui.ctx().request_repaint();
        }
    }

    fn inspector(&mut self, ui: &mut egui::Ui, height: f32, project: Option<&Project>) {
        let colors = crate::theme::palette(ui.ctx());
        let width = ui.available_width();
        Frame::new().fill(colors.well).show(ui, |ui| {
            ui.set_width(width);
            egui::ScrollArea::vertical()
                .id_salt("issue_properties_scroll")
                .max_height(height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    Frame::new().inner_margin(20).show(ui, |ui| {
                        ui.set_width(width - 40.0);
                        ui.set_min_height(height - 40.0);
                        eyebrow(ui, "Properties");
                        ui.add_space(16.0);
                        property(ui, "Project", |ui| {
                            let name = project.map_or("Project", |p| p.name.as_str());
                            property_picker(
                                ui,
                                "issue_project",
                                "Project",
                                name,
                                None,
                                |ui| {
                                    project_dot(
                                        ui,
                                        project.map_or(colors.accent, |p| {
                                            colors.categories[p.color % 6]
                                        }),
                                    );
                                },
                                self.is_new.then_some(|ui: &mut egui::Ui| {
                                    for project in self
                                        .workspace
                                        .projects
                                        .iter()
                                        .filter(|p| p.teamspace_id == self.teamspace)
                                    {
                                        if keyboard::menu_value(
                                            ui,
                                            &mut self.draft.project_id,
                                            project.id,
                                            &project.name,
                                        )
                                        .clicked()
                                        {
                                            ui.close();
                                        }
                                    }
                                }),
                            );
                        });
                        let status = self.draft.status;
                        property(ui, "Status", |ui| {
                            property_picker(
                                ui,
                                "status",
                                "Status",
                                status.label(),
                                (status == Status::InReview).then_some(colors.accent),
                                |ui| status_dot(ui, status),
                                Some(|ui: &mut egui::Ui| {
                                    for status in Status::ALL {
                                        if keyboard::menu_value(
                                            ui,
                                            &mut self.draft.status,
                                            status,
                                            status.label(),
                                        )
                                        .clicked()
                                        {
                                            ui.close();
                                        }
                                    }
                                }),
                            );
                        });
                        let priority = self.draft.priority;
                        property(ui, "Priority", |ui| {
                            property_picker(
                                ui,
                                "priority",
                                "Priority",
                                priority.label(),
                                None,
                                |ui| {
                                    design::priority(ui, priority);
                                },
                                Some(|ui: &mut egui::Ui| {
                                    for priority in Priority::ALL {
                                        if keyboard::menu_value(
                                            ui,
                                            &mut self.draft.priority,
                                            priority,
                                            priority.label(),
                                        )
                                        .clicked()
                                        {
                                            ui.close();
                                        }
                                    }
                                }),
                            );
                        });
                        property(ui, "Assignee", |ui| {
                            let assignee = self.draft.assignee.clone();
                            property_picker(
                                ui,
                                "issue_assignee_picker",
                                "Assignee",
                                assignee_label(&assignee),
                                None,
                                |ui| {
                                    if assignee.is_empty() {
                                        icon(ui, Icon::Person, colors.muted, 16.0);
                                    } else {
                                        assignee_mark(ui, &assignee);
                                    }
                                },
                                Some(|ui: &mut egui::Ui| {
                                    assignee_menu(
                                        ui,
                                        &mut self.draft.assignee,
                                        self.username,
                                        self.collaborators,
                                    )
                                }),
                            );
                        });
                        property(ui, "Label", |ui| label_field(ui, &mut self.draft.label));
                        property(ui, "Estimate", |ui| {
                            estimate_field(
                                ui,
                                &mut self.draft.estimate,
                                &mut self.state.estimate_input,
                            )
                        });
                        let cycles = self
                            .workspace
                            .projects
                            .iter()
                            .find(|project| project.id == self.draft.project_id)
                            .and_then(|project| {
                                self.workspace
                                    .teamspaces
                                    .iter()
                                    .find(|team| team.id == project.teamspace_id)
                            })
                            .map_or(&[][..], |team| team.cycles.as_slice());
                        property(ui, "Cycle", |ui| {
                            cycle_picker(ui, &mut self.draft.cycle, cycles);
                        });
                        ui.add_space(8.0);
                        star_switch(ui, &mut self.draft.starred);
                        if !self.is_new {
                            let remaining = ui.min_rect().top() + height - 40.0 - ui.cursor().min.y;
                            ui.add_space((remaining - 27.0).max(18.0));
                            rule(ui);
                            ui.add_space(12.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Created").size(11.5).color(colors.muted));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let date = if self.draft.created_at.is_some() {
                                        issue_date(self.draft)
                                    } else {
                                        "Unknown".into()
                                    };
                                    let response = ui.label(
                                        RichText::new(date)
                                            .monospace()
                                            .size(10.0)
                                            .color(colors.muted),
                                    );
                                    ui.interact(
                                        response.rect,
                                        Id::new("issue_created_at"),
                                        egui::Sense::hover(),
                                    );
                                });
                            });
                        }
                    });
                });
        });
    }

    fn delete_confirmation(&mut self, ui: &mut egui::Ui, reference: &str, actions: &mut Actions) {
        let colors = crate::theme::palette(ui.ctx());
        let focus = std::mem::take(&mut self.state.focus_delete_reference);
        let panel = Frame::new()
            .outer_margin(Margin {
                left: 18,
                right: 18,
                top: 0,
                bottom: 12,
            })
            .inner_margin(16)
            .fill(mix(colors.card, colors.danger, 0.035))
            .stroke(Stroke::new(
                1.0_f32,
                mix(colors.border, colors.danger, 0.15),
            ))
            .corner_radius(8)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                // Matches the project and workspace deletion dialogs in settings.rs.
                ui.horizontal(|ui| {
                    let (badge, _) =
                        ui.allocate_exact_size(Vec2::splat(32.0), egui::Sense::hover());
                    ui.painter()
                        .rect_filled(badge, 8, mix(colors.card, colors.danger, 0.12));
                    design::draw(ui.painter(), badge.shrink(8.0), Icon::Trash, colors.danger);
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        ui.label(RichText::new("Delete this issue?").font(design::semibold(14.0)));
                        ui.label(
                            RichText::new(format!(
                                "{reference} and its pictures are removed permanently."
                            ))
                            .size(11.0)
                            .color(colors.muted),
                        );
                    });
                });
                ui.add_space(14.0);
                ui.label(RichText::new(format!("Type {reference} to confirm")).size(11.0));
                ui.add_space(8.0);
                let input = ui.add_sized(
                    [ui.available_width(), 38.0],
                    crate::design::text_field(
                        egui::TextEdit::singleline(&mut self.state.delete_reference)
                            .id(Id::new("issue_delete_reference"))
                            .font(FontId::proportional(12.0))
                            .hint_text(RichText::new(reference).color(colors.muted))
                            .margin(Vec2::new(11.0, 10.0)),
                    ),
                );
                if focus {
                    input.request_focus();
                }
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let confirmed = !self.read_only && self.state.delete_reference == reference;
                        let response = ui.add_enabled(
                            confirmed,
                            egui::Button::new(RichText::new("Delete issue").color(Color32::WHITE))
                                .fill(Color32::from_rgb(166, 62, 78))
                                .min_size(Vec2::new(120.0, 32.0)),
                        );
                        ui.interact(
                            response.rect,
                            Id::new("issue_confirm_delete"),
                            egui::Sense::hover(),
                        );
                        if response.clicked() {
                            actions.delete = true;
                        }
                        if ui
                            .add(
                                egui::Button::new("Cancel deletion")
                                    .min_size(Vec2::new(64.0, 32.0)),
                            )
                            .clicked()
                        {
                            self.cancel_deletion(ui);
                        }
                    });
                });
            });
        if focus {
            panel
                .response
                .scroll_to_me_animation(None, egui::style::ScrollAnimation::none());
        }
    }

    fn cancel_deletion(&mut self, ui: &egui::Ui) {
        *self.confirm_delete = false;
        self.state.delete_reference.clear();
        ui.memory_mut(|memory| memory.request_focus(Id::new("issue_delete")));
    }

    fn footer(&mut self, ui: &mut egui::Ui, actions: &mut Actions) {
        row(ui, FOOTER_HEIGHT, 24.0, 24.0, |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if !self.is_new
                && ui
                    .add_enabled_ui(!self.read_only, |ui| delete_button(ui).clicked())
                    .inner
            {
                if *self.confirm_delete {
                    self.cancel_deletion(ui);
                } else {
                    *self.confirm_delete = true;
                    self.state.focus_delete_reference = true;
                    ui.ctx().request_repaint();
                }
            }
            super::issue_prompt::show(ui, self.draft, self.workspace, self.is_new);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if save_button(
                    ui,
                    self.is_new,
                    !self.read_only && self.state.has_valid_estimate(),
                )
                .clicked()
                {
                    actions.save = true;
                }
                if ui
                    .add_sized([73.0, 38.0], egui::Button::new("Cancel").corner_radius(8))
                    .clicked()
                {
                    actions.close = true;
                }
            });
        });
    }
}

fn delete_button(ui: &mut egui::Ui) -> egui::Response {
    let colors = crate::theme::palette(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(Vec2::new(105.0, 32.0), egui::Sense::hover());
    let response = ui.interact(rect, Id::new("issue_delete"), egui::Sense::click());
    let color = if response.hovered() {
        colors.text
    } else {
        colors.muted
    };
    let icon =
        egui::Rect::from_center_size(rect.left_center() + Vec2::new(10.0, 0.0), Vec2::splat(13.0));
    design::draw(ui.painter(), icon, Icon::Trash, color);
    ui.painter().text(
        rect.left_center() + Vec2::new(24.0, 0.0),
        egui::Align2::LEFT_CENTER,
        "Delete issue",
        FontId::proportional(11.5),
        color,
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), "Delete issue")
    });
    keyboard::focus(ui, &response);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn project_dot(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), 5.0, color);
}

fn assignee_mark(ui: &mut egui::Ui, assignee: &str) {
    let colors = crate::theme::palette(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
    let initial = if assignee == AI_ASSIGNEE {
        AI_ASSIGNEE.to_owned()
    } else {
        assignee
            .chars()
            .take(1)
            .flat_map(char::to_uppercase)
            .collect()
    };
    ui.painter()
        .circle_filled(rect.center(), 8.0, colors.primary_pressed);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        initial,
        design::semibold(9.0),
        Color32::WHITE,
    );
}

fn editor_icon(
    ui: &egui::Ui,
    rect: egui::Rect,
    id: Id,
    glyph: Icon,
    color: Color32,
    label: &str,
) -> egui::Response {
    let response = ui.interact(rect, id, egui::Sense::click());
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, 5, crate::theme::palette(ui.ctx()).card);
    }
    let glyph_rect = egui::Rect::from_center_size(rect.center(), Vec2::splat(14.0));
    design::draw(ui.painter(), glyph_rect, glyph, color);
    keyboard::focus(ui, &response);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    response
        .on_hover_text(label)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn save_button(ui: &mut egui::Ui, is_new: bool, enabled: bool) -> egui::Response {
    let colors = crate::theme::palette(ui.ctx());
    let label = if is_new { "Create issue" } else { "Save" };
    let font = FontId::proportional(12.5);
    // A plain label with the web button's 15-point side padding; ⌘↵ is listed
    // in the keyboard shortcuts reference rather than on the button.
    let text = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, Color32::WHITE);
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(text.size().x + 30.0, 38.0), egui::Sense::hover());
    let response = ui
        .add_enabled_ui(enabled, |ui| {
            ui.interact(rect, Id::new("issue_save"), egui::Sense::click())
        })
        .inner;
    let fill = if !enabled {
        colors.hover
    } else if response.is_pointer_button_down_on() {
        colors.primary_pressed
    } else if response.hovered() || response.has_focus() {
        colors.primary_hover
    } else {
        colors.primary
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 8, fill);
    painter.galley(rect.center() - text.size() / 2.0, text, Color32::WHITE);
    keyboard::focus(ui, &response);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    response
}

fn row(
    ui: &mut egui::Ui,
    height: f32,
    left: f32,
    right: f32,
    contents: impl FnOnce(&mut egui::Ui),
) {
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), height),
        egui::Sense::hover(),
    );
    let mut inner = rect;
    inner.min.x += left;
    inner.max.x -= right;
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::left_to_right(Align::Center)),
    );
    child.set_clip_rect(inner.intersect(ui.clip_rect()));
    contents(&mut child);
}

fn pane(ui: &mut egui::Ui, rect: egui::Rect, contents: impl FnOnce(&mut egui::Ui)) {
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min)),
    );
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    contents(&mut child);
}

fn rule(ui: &mut egui::Ui) {
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover());
    design::hairline(ui.painter(), rect.left_center(), rect.right_center());
}

fn eyebrow(ui: &mut egui::Ui, title: &str) {
    design::section_label(ui, title);
}

fn growing_text(
    ui: &mut egui::Ui,
    text: &mut String,
    id: Id,
    hint: &str,
    font: FontId,
    done: bool,
) -> egui::Response {
    let colors = crate::theme::palette(ui.ctx());
    let editing = ui.memory(|memory| memory.has_focus(id));
    let complete = done && !editing;
    let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, width: f32| {
        let format = egui::TextFormat {
            font_id: font.clone(),
            color: if complete { colors.muted } else { colors.text },
            strikethrough: if complete {
                Stroke::new(1.0_f32, colors.muted)
            } else {
                Stroke::NONE
            },
            line_height: Some(if font.size > 20.0 { 30.0 } else { 21.0 }),
            extra_letter_spacing: if font.size > 20.0 { -0.3 } else { 0.0 },
            ..Default::default()
        };
        let mut job = egui::text::LayoutJob::single_section(text.as_str().to_owned(), format);
        job.wrap.max_width = width;
        ui.fonts_mut(|fonts| fonts.layout_job(job))
    };
    let response = ui.add(crate::design::text_field(
        egui::TextEdit::multiline(text)
            .id(id)
            .font(font.clone())
            .layouter(&mut layouter)
            .desired_width(ui.available_width())
            .desired_rows(1)
            .frame(false)
            .margin(Vec2::new(0.0, 2.0))
            .hint_text(RichText::new(hint).color(colors.subtle)),
    ));
    if response.has_focus() {
        ui.painter().hline(
            response.rect.x_range(),
            response.rect.bottom(),
            Stroke::new(1.0_f32, colors.accent),
        );
        if response.gained_focus() {
            response.scroll_to_me(None);
        }
    }
    response
}

fn markdown_editor(
    ui: &mut egui::Ui,
    images: &mut super::description_images::Editor,
    source: &mut String,
) {
    let colors = crate::theme::palette(ui.ctx());
    let focused = ui.memory(|memory| memory.has_focus(Id::new("issue_description")));
    let width = ui.available_width();
    Frame::new()
        .fill(colors.card)
        .stroke(Stroke::new(
            1.0_f32,
            if focused {
                colors.accent
            } else {
                colors.border
            },
        ))
        .corner_radius(12)
        .show(ui, |ui| {
            ui.set_width(width - 2.0);
            let formatted = if images.markdown_preview {
                false
            } else {
                let formatted = super::description_toolbar::show(ui, source, images);
                rule(ui);
                formatted
            };
            images.description(ui, source);
            if formatted {
                ui.memory_mut(|memory| memory.request_focus(Id::new("issue_description")));
            }
            rule(ui);
            Frame::new()
                .fill(colors.well)
                .corner_radius(egui::CornerRadius {
                    nw: 0,
                    ne: 0,
                    sw: 11,
                    se: 11,
                })
                .show(ui, |ui| {
                    row(ui, 35.0, 16.0, 16.0, |ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        icon(ui, Icon::Document, colors.accent, 14.0);
                        ui.label(
                            RichText::new("Markdown supported")
                                .size(11.5)
                                .color(colors.muted),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let (words, chars) = images.description_counts(source);
                            ui.label(
                                RichText::new(format!("{words} words, {chars} characters"))
                                    .size(11.5)
                                    .color(colors.subtle),
                            );
                        });
                    });
                });
        });
}

fn property(ui: &mut egui::Ui, label: &str, contents: impl FnOnce(&mut egui::Ui)) {
    let colors = crate::theme::palette(ui.ctx());
    row(ui, 44.0, 0.0, 0.0, |ui| {
        let (caption, _) = ui.allocate_exact_size(Vec2::new(76.0, 32.0), egui::Sense::hover());
        ui.painter().text(
            caption.left_center(),
            egui::Align2::LEFT_CENTER,
            label,
            FontId::proportional(13.0),
            colors.muted,
        );
        ui.interact(
            caption,
            Id::new(("issue_property_caption", label)),
            egui::Sense::hover(),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), contents);
    });
}

fn property_picker(
    ui: &mut egui::Ui,
    id: &str,
    label: &str,
    value: &str,
    tint: Option<Color32>,
    glyph: impl FnOnce(&mut egui::Ui),
    menu: Option<impl FnOnce(&mut egui::Ui)>,
) {
    let colors = crate::theme::palette(ui.ctx());
    let text = tint.map_or(colors.text, |tint| mix(tint, colors.text, 0.23));
    let font = FontId::proportional(12.0);
    let text_width = ui
        .painter()
        .layout_no_wrap(value.into(), font.clone(), text)
        .size()
        .x;
    let padding = if menu.is_some() { 26.0 } else { 9.0 };
    let width = (31.0 + text_width + padding).min(ui.available_width());
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 32.0), egui::Sense::hover());
    let response = ui.interact(
        rect,
        Id::new(id),
        if menu.is_some() {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    if id == "issue_assignee_picker" {
        ui.interact(
            rect,
            Id::new("issue_assignee_control"),
            egui::Sense::hover(),
        );
    }
    let fill = tint.map_or(colors.card, |tint| mix(colors.card, tint, 0.11));
    let border = tint.map_or(colors.border, |tint| mix(colors.border, tint, 0.27));
    ui.painter().rect(
        rect,
        8,
        fill,
        Stroke::new(
            1.0_f32,
            if response.hovered() && menu.is_some() {
                colors.subtle
            } else {
                border
            },
        ),
        egui::StrokeKind::Inside,
    );
    let mut inner = rect;
    inner.min.x += 9.0;
    inner.max.x -= padding;
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::left_to_right(Align::Center)),
    );
    child.set_clip_rect(inner.intersect(ui.clip_rect()));
    child.spacing_mut().item_spacing.x = 6.0;
    glyph(&mut child);
    child.add(
        egui::Label::new(RichText::new(value).font(font).color(text))
            .truncate()
            .selectable(false),
    );
    if let Some(menu) = menu {
        design::draw(
            ui.painter(),
            egui::Rect::from_center_size(
                rect.right_center() - Vec2::new(12.0, 0.0),
                Vec2::splat(10.0),
            ),
            Icon::ChevronDown,
            colors.muted,
        );
        keyboard::property_menu(ui, &response, 220.0, |ui| {
            design::dropdown_heading(ui, label);
            menu(ui);
        });
        keyboard::focus(ui, &response);
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{label}: {value}"))
        });
        response
            .on_hover_text(value)
            .on_hover_cursor(egui::CursorIcon::PointingHand);
    } else {
        response.on_hover_text(value);
    }
}

#[derive(Clone, Copy)]
enum TextProperty {
    Label,
    Estimate,
}

/// Choose one of the teamspace's cycles. A saved value that matches no cycle
/// record stays selected and unchanged until the user picks another choice.
fn cycle_picker(ui: &mut egui::Ui, current: &mut String, cycles: &[tackle::model::Cycle]) {
    let colors = crate::theme::palette(ui.ctx());
    let today = chrono::Local::now().date_naive();
    let ordered = super::cycle_editor::ordered(cycles);
    let defined = ordered.iter().find(|cycle| cycle.name == *current);
    let value = if current.is_empty() {
        "No cycle".to_owned()
    } else {
        current.clone()
    };
    let state = defined.map(|cycle| cycle.state(today));
    property_picker(
        ui,
        "issue_cycle",
        "Cycle",
        &value,
        None,
        |ui| {
            icon(
                ui,
                Icon::Calendar,
                state.map_or(colors.muted, |state| {
                    super::cycle_editor::state_color(state, colors)
                }),
                14.0,
            )
        },
        Some(|ui: &mut egui::Ui| {
            let unmatched = (!current.is_empty() && defined.is_none()).then(|| current.clone());
            let choices = std::iter::once((String::new(), None))
                .chain(
                    ordered
                        .iter()
                        .map(|cycle| (cycle.name.clone(), Some(cycle.state(today)))),
                )
                .chain(unmatched.map(|name| (name, None)));
            ui.scope(|ui| {
                ui.set_max_height(260.0);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (name, state) in choices {
                        let mut label = egui::text::LayoutJob::default();
                        let font = FontId::proportional(12.0);
                        let text = if name.is_empty() {
                            "No cycle"
                        } else {
                            name.as_str()
                        };
                        label.append(
                            text,
                            0.0,
                            egui::TextFormat::simple(font.clone(), colors.text),
                        );
                        if let Some(state) = state {
                            label.append(
                                state.label(),
                                8.0,
                                egui::TextFormat::simple(
                                    FontId::proportional(10.5),
                                    super::cycle_editor::state_color(state, colors),
                                ),
                            );
                        }
                        ui.push_id(&name, |ui| {
                            let response = ui
                                .add(egui::Button::selectable(*current == name, label).truncate());
                            if keyboard::menu_choice(ui, response)
                                .on_hover_text(text)
                                .clicked()
                            {
                                *current = name.clone();
                                ui.close();
                            }
                        });
                    }
                });
            });
        }),
    );
}

fn text_property(ui: &mut egui::Ui, field: TextProperty, value: &mut String) -> egui::Response {
    let colors = crate::theme::palette(ui.ctx());
    let (id, hint, width, right) = match field {
        TextProperty::Label => ("issue_label_picker", "Add label…", 150.0_f32, 25),
        TextProperty::Estimate => ("issue_estimate", "0", 95.0, 28),
    };
    let tint = (matches!(field, TextProperty::Label) && !value.is_empty())
        .then(|| super::label_color(value, colors));
    let left = if tint.is_some() { 31 } else { 9 };
    let width = width.min(ui.available_width());
    let paint = ui.painter().add(egui::Shape::Noop);
    let response = ui.add(crate::design::text_field(
        egui::TextEdit::singleline(value)
            .id(Id::new(id))
            .font(if matches!(field, TextProperty::Estimate) {
                FontId::monospace(12.0)
            } else {
                FontId::proportional(12.0)
            })
            .desired_width(width - f32::from(left + right))
            .min_size(Vec2::new(width, 32.0))
            .vertical_align(Align::Center)
            .frame(false)
            .margin(Margin {
                left,
                right,
                top: 0,
                bottom: 0,
            })
            .text_color(tint.map_or(colors.text, |tint| mix(tint, colors.text, 0.23)))
            .hint_text(RichText::new(hint).color(colors.muted)),
    ));
    let rect = response.rect;
    let border = if response.has_focus() {
        colors.accent
    } else if ui.rect_contains_pointer(rect) {
        colors.subtle
    } else {
        tint.map_or(colors.border, |tint| mix(colors.border, tint, 0.27))
    };
    ui.painter().set(
        paint,
        egui::Shape::rect_filled(
            rect,
            8,
            tint.map_or(colors.card, |tint| mix(colors.card, tint, 0.11)),
        ),
    );
    ui.painter().rect_stroke(
        rect,
        8,
        Stroke::new(1.0_f32, border),
        egui::StrokeKind::Inside,
    );
    if let Some(color) = tint {
        ui.painter()
            .circle_filled(rect.left_center() + Vec2::new(13.0, 0.0), 3.5, color);
    }
    if matches!(field, TextProperty::Estimate) {
        ui.painter().text(
            rect.right_center() - Vec2::new(8.0, 0.0),
            egui::Align2::RIGHT_CENTER,
            "pts",
            FontId::proportional(11.0),
            colors.muted,
        );
    }
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    response
}

fn label_field(ui: &mut egui::Ui, label: &mut String) {
    let colors = crate::theme::palette(ui.ctx());
    let field = text_property(ui, TextProperty::Label, label);
    ui.interact(
        field.rect,
        Id::new("issue_label_control"),
        egui::Sense::hover(),
    );
    let bounds = egui::Rect::from_center_size(
        field.rect.right_center() - Vec2::new(12.0, 0.0),
        Vec2::splat(24.0),
    );
    let suggestions = editor_icon(
        ui,
        bounds,
        Id::new("issue_label_suggestions"),
        Icon::ChevronDown,
        colors.muted,
        "Label suggestions",
    );
    keyboard::property_menu(ui, &suggestions, 200.0, |ui| {
        design::dropdown_heading(ui, "Label");
        for value in ["Design", "Feature", "Improvement", "Bug", "Docs", ""] {
            if keyboard::menu_value(
                ui,
                label,
                value.into(),
                if value.is_empty() { "No label" } else { value },
            )
            .clicked()
            {
                ui.close();
            }
        }
    });
}

fn estimate_field(ui: &mut egui::Ui, estimate: &mut u32, input: &mut Option<String>) {
    let mut text = input.take().unwrap_or_else(|| estimate.to_string());
    let response = text_property(ui, TextProperty::Estimate, &mut text);
    let parsed = parse_estimate(&text);
    if response.changed() {
        if let Some(value) = parsed {
            *estimate = value;
        }
        ui.ctx().request_repaint();
    }
    if parsed.is_none() || response.has_focus() {
        *input = Some(text);
    }
}

fn parse_estimate(input: &str) -> Option<u32> {
    if input.is_empty() {
        Some(0)
    } else if input.bytes().all(|byte| byte.is_ascii_digit()) {
        input.parse().ok()
    } else {
        None
    }
}

fn star_switch(ui: &mut egui::Ui, starred: &mut bool) {
    let colors = crate::theme::palette(ui.ctx());
    row(ui, 36.0, 0.0, 0.0, |ui| {
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 36.0), egui::Sense::hover());
        let response = ui.interact(rect, Id::new("issue_star"), egui::Sense::click());
        if response.clicked() {
            *starred = !*starred;
        }
        let star = egui::Rect::from_center_size(
            rect.left_center() + Vec2::new(7.0, 0.0),
            Vec2::splat(14.0),
        );
        design::star(
            ui.painter(),
            star,
            if *starred {
                colors.categories[2]
            } else {
                colors.muted
            },
            *starred,
        );
        ui.painter().text(
            rect.left_center() + Vec2::new(22.0, 0.0),
            egui::Align2::LEFT_CENTER,
            "Starred",
            FontId::proportional(13.0),
            colors.muted,
        );
        let toggle = egui::Rect::from_center_size(
            rect.right_center() - Vec2::new(17.0, 0.0),
            Vec2::new(34.0, 20.0),
        );
        ui.painter().rect_filled(
            toggle,
            10,
            if *starred {
                colors.primary_pressed
            } else {
                colors.active
            },
        );
        ui.painter().circle_filled(
            toggle.center() + Vec2::new(if *starred { 7.0 } else { -7.0 }, 0.0),
            7.0,
            if *starred { colors.text } else { colors.muted },
        );
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, *starred, "Starred")
        });
        keyboard::focus(ui, &response);
        response.on_hover_cursor(egui::CursorIcon::PointingHand);
    });
}

fn assignee_menu(
    ui: &mut egui::Ui,
    current: &mut String,
    username: &str,
    collaborators: &super::collaborators::Form,
) {
    let members = || super::collaborators::member_assignees(username, collaborators.members());
    let historical = (!current.is_empty()
        && current != AI_ASSIGNEE
        && !members().any(|member| member == current))
    .then(|| current.clone());
    let choices = [""]
        .into_iter()
        .chain(members())
        .chain([AI_ASSIGNEE])
        .chain(historical.as_deref());
    // The popup starts layout with its previous size. Give the list room to
    // grow when workspace members arrive while the menu is open.
    ui.scope(|ui| {
        ui.set_max_height(260.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            for value in choices {
                let label = assignee_label(value);
                ui.push_id(value, |ui| {
                    let response =
                        ui.add(egui::Button::selectable(current == value, label).truncate());
                    if keyboard::menu_choice(ui, response)
                        .on_hover_text(label)
                        .clicked()
                    {
                        *current = value.into();
                        ui.close();
                    }
                });
            }
        });
    });
    if let Some(status) = collaborators.loading_status() {
        ui.label(
            RichText::new(status)
                .size(11.0)
                .color(crate::theme::palette(ui.ctx()).muted),
        );
    }
}

fn subtask_section(ui: &mut egui::Ui, draft: &mut Issue) {
    let colors = crate::theme::palette(ui.ctx());
    let total = draft.subtasks.len();
    let done = draft.subtasks.iter().filter(|task| task.done).count();
    let width = ui.available_width();
    row(ui, 20.0, 0.0, 0.0, |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        eyebrow(ui, "Sub-issues");
        Frame::new()
            .fill(mix(colors.card, colors.accent, 0.10))
            .stroke(Stroke::new(
                1.0_f32,
                mix(colors.border, colors.accent, 0.22),
            ))
            .corner_radius(10)
            .inner_margin(Margin::symmetric(8, 1))
            .show(ui, |ui| {
                ui.label(
                    RichText::new(format!("{done}/{total}"))
                        .monospace()
                        .size(11.0)
                        .color(colors.accent),
                )
            });
        if total > 0 {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (track, _) = ui.allocate_exact_size(
                    Vec2::new(144.0_f32.min(ui.available_width()), 6.0),
                    egui::Sense::hover(),
                );
                ui.painter().rect_filled(track, 4, colors.active);
                if done > 0 {
                    let mut fill = track;
                    fill.max.x = fill.left() + fill.width() * done as f32 / total as f32;
                    ui.painter().rect_filled(fill, 4, colors.accent);
                }
            });
        }
    });
    ui.add_space(10.0);
    Frame::new()
        .fill(colors.card)
        .stroke(Stroke::new(1.0_f32, colors.border))
        .corner_radius(12)
        .show(ui, |ui| {
            ui.set_width(width - 2.0);
            let mut remove = None;
            for (index, task) in draft.subtasks.iter_mut().enumerate() {
                if index > 0 {
                    rule(ui);
                }
                if subtask_row(ui, draft.id, index, task) {
                    remove = Some(index);
                }
            }
            if let Some(index) = remove {
                draft.subtasks.remove(index);
                // Indices are reused after removing a row. Clear the displaced fields' editing state.
                for index in index..total {
                    egui::widgets::text_edit::TextEditState::default()
                        .store(ui.ctx(), Id::new(("subtask_edit", draft.id, index)));
                }
            }
            if total > 0 {
                rule(ui);
            }
            let (rect, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), egui::Sense::hover());
            let response = ui.interact(
                rect,
                Id::new(("subtask_add", draft.id)),
                egui::Sense::click(),
            );
            if response.hovered() {
                ui.painter().rect_filled(rect.shrink(1.0), 7, colors.hover);
            }
            let glyph = egui::Rect::from_center_size(
                rect.left_center() + Vec2::new(20.0, 0.0),
                Vec2::splat(16.0),
            );
            design::draw(ui.painter(), glyph, Icon::Plus, colors.muted);
            ui.painter().text(
                rect.left_center() + Vec2::new(35.0, 0.0),
                egui::Align2::LEFT_CENTER,
                "Add a sub-issue…",
                FontId::proportional(13.0),
                colors.muted,
            );
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Add sub-issue")
            });
            keyboard::focus(ui, &response);
            if response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                let id = Id::new(("subtask_edit", draft.id, draft.subtasks.len()));
                egui::widgets::text_edit::TextEditState::default().store(ui.ctx(), id);
                draft.subtasks.push(Subtask {
                    text: String::new(),
                    done: false,
                });
                ui.data_mut(|data| data.insert_temp(id.with("scroll_to_new"), true));
                ui.memory_mut(|memory| memory.request_focus(id));
                ui.ctx().request_repaint();
            }
        });
}

fn subtask_row(ui: &mut egui::Ui, issue_id: u64, index: usize, task: &mut Subtask) -> bool {
    let colors = crate::theme::palette(ui.ctx());
    let id = Id::new(("subtask_edit", issue_id, index));
    let edit = Id::new(("subtask_edit_button", issue_id, index));
    let width = ui.available_width();
    Frame::new()
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(width - 24.0);
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.horizontal_top(|ui| {
                ui.scope(|ui| {
                    ui.spacing_mut().interact_size = Vec2::new(17.0, 30.0);
                    ui.spacing_mut().icon_width = 17.0;
                    ui.spacing_mut().icon_width_inner = 12.0;
                    let widgets = &mut ui.visuals_mut().widgets;
                    for visual in [
                        &mut widgets.inactive,
                        &mut widgets.hovered,
                        &mut widgets.active,
                    ] {
                        let fill = if task.done {
                            colors.accent
                        } else {
                            colors.active
                        };
                        let border = if task.done {
                            colors.accent
                        } else {
                            colors.subtle
                        };
                        visual.corner_radius = egui::CornerRadius::same(3);
                        visual.bg_fill = fill;
                        visual.bg_stroke = Stroke::new(1.0_f32, border);
                        visual.fg_stroke = Stroke::new(1.4_f32, colors.on_accent);
                        visual.expansion = 0.0;
                    }
                    let checkbox = ui.checkbox(&mut task.done, "");
                    keyboard::focus(ui, &checkbox);
                    checkbox.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::Checkbox,
                            true,
                            task.done,
                            "Complete sub-issue",
                        )
                    });
                });
                let title_width = (ui.available_width() - 76.0).max(1.0);
                let title = ui
                    .allocate_ui_with_layout(
                        Vec2::new(title_width, 30.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            if ui.memory(|memory| memory.has_focus(id)) && finish_subtask_edit(ui) {
                                ui.memory_mut(|memory| memory.request_focus(edit));
                            }
                            growing_text(
                                ui,
                                &mut task.text,
                                id,
                                "Sub-issue title",
                                FontId::proportional(14.0),
                                task.done,
                            )
                        },
                    )
                    .inner;
                if ui
                    .data_mut(|data| data.remove_temp::<bool>(id.with("scroll_to_new")))
                    .unwrap_or(false)
                {
                    title.scroll_to_me(None);
                }
                let (bounds, _) =
                    ui.allocate_exact_size(Vec2::new(28.0, 30.0), egui::Sense::hover());
                if editor_icon(
                    ui,
                    bounds,
                    edit,
                    Icon::Compose,
                    colors.muted,
                    "Edit sub-issue",
                )
                .clicked()
                {
                    use egui::text::{CCursor, CCursorRange};
                    let mut state = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
                    state.cursor.set_char_range(Some(CCursorRange::two(
                        CCursor::new(0),
                        CCursor::new(task.text.chars().count()),
                    )));
                    state.store(ui.ctx(), id);
                    ui.memory_mut(|memory| memory.request_focus(id));
                }
                let (bounds, _) =
                    ui.allocate_exact_size(Vec2::new(28.0, 30.0), egui::Sense::hover());
                editor_icon(
                    ui,
                    bounds,
                    Id::new(("subtask_remove", issue_id, index)),
                    Icon::Trash,
                    colors.muted,
                    "Remove sub-issue",
                )
                .clicked()
            })
            .inner
        })
        .inner
}

fn finish_subtask_edit(ui: &egui::Ui) -> bool {
    ui.input_mut(|input| {
        let Some(index) = input.events.iter().position(|event| {
            matches!(event,
                egui::Event::Key { key: egui::Key::Enter, pressed: true, modifiers, .. }
                if modifiers.matches_exact(egui::Modifiers::NONE)
            )
        }) else {
            return false;
        };
        input.events.remove(index);
        true
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEWPORT: Vec2 = Vec2::new(1440.0, 900.0);

    #[test]
    fn focus_resize_eases_between_sizes() {
        let mut state = State::default();
        let normal = state.size(VIEWPORT, 0.0);
        state.toggle_focus(0.0, true);
        assert_eq!(state.size(VIEWPORT, 0.0), normal);
        let middle = state.size(VIEWPORT, motion::CARD_DURATION / 2.0);
        let focused = VIEWPORT * 0.96 - Vec2::splat(2.0);
        assert!(normal.x < middle.x && middle.x < focused.x);
        assert!(normal.y < middle.y && middle.y < focused.y);
        assert!(state.resizing(motion::CARD_DURATION / 2.0));
        assert_eq!(state.size(VIEWPORT, motion::CARD_DURATION), focused);
        assert!(!state.resizing(motion::CARD_DURATION));
    }

    #[test]
    fn reversing_mid_resize_continues_from_the_current_size() {
        let mut state = State::default();
        state.toggle_focus(0.0, true);
        let reversed_at = motion::CARD_DURATION / 3.0;
        let current = state.size(VIEWPORT, reversed_at);
        state.toggle_focus(reversed_at, true);
        assert_eq!(state.size(VIEWPORT, reversed_at), current);
        let normal = State::default().size(VIEWPORT, 0.0);
        assert_eq!(
            state.size(VIEWPORT, reversed_at + motion::CARD_DURATION),
            normal
        );
    }

    #[test]
    fn reduced_motion_resizes_immediately() {
        let mut state = State::default();
        state.toggle_focus(0.0, false);
        assert_eq!(
            state.size(VIEWPORT, 0.0),
            VIEWPORT * 0.96 - Vec2::splat(2.0)
        );
        assert!(!state.resizing(0.0));
    }

    #[test]
    fn focused_editor_fits_the_minimum_window() {
        let mut state = State::default();
        state.toggle_focus(0.0, false);
        let minimum = Vec2::new(1060.0, 660.0);
        let size = state.size(minimum, 0.0);
        assert!(size.x < minimum.x && size.y < minimum.y);
    }
}
