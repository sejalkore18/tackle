use super::{
    BG, BORDER, CARD, COLORS, MUTED, TEXT,
    design::{self, Icon, icon_button, mix, pill},
    primary, project_mark,
};
use eframe::egui::{
    self, Align, Color32, FontId, Frame, Id, Layout, Margin, RichText, Stroke, Vec2,
};

#[derive(Default)]
pub struct Actions {
    pub close: bool,
    pub save: bool,
}

pub struct ProjectEditor<'a> {
    pub workspace_name: &'a str,
    pub name: &'a mut String,
    pub key: &'a mut String,
    pub description: &'a mut String,
    pub color: &'a mut usize,
    pub error: &'a str,
}

impl ProjectEditor<'_> {
    pub fn show(self, ui: &mut egui::Ui) -> Actions {
        let mut actions = Actions::default();
        ui.set_width(660.0);
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        Frame::new()
            .inner_margin(Margin::symmetric(24, 18))
            .show(ui, |ui| {
                ui.set_width(612.0);
                ui.horizontal(|ui| {
                    project_mark(ui, COLORS[*self.color % COLORS.len()], 36.0);
                    ui.add_space(12.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(450.0, 40.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 5.0;
                            ui.label(
                                RichText::new("Create a project").font(design::semibold(18.0)),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!(
                                        "Add a project to {}",
                                        self.workspace_name
                                    ))
                                    .size(10.5)
                                    .color(MUTED),
                                )
                                .truncate(),
                            )
                            .on_hover_text(self.workspace_name);
                        },
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, Icon::Close, "Close · Escape").clicked() {
                            actions.close = true;
                        }
                    });
                });
            });
        rule(ui);
        ui.horizontal_top(|ui| {
            Frame::new().inner_margin(24).show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width(372.0);
                    ui.set_min_height(290.0);
                    ui.spacing_mut().item_spacing = Vec2::new(7.0, 6.0);
                    ui.spacing_mut().interact_size.y = 14.0;
                    heading(ui, "Project name");
                    let previous_key = generated_key(self.name);
                    let auto_key = self.key.is_empty() || *self.key == previous_key;
                    if ui
                        .add_sized(
                            [372.0, 38.0],
                            egui::TextEdit::singleline(self.name)
                                .id(Id::new("project_name"))
                                .font(FontId::proportional(12.0))
                                .hint_text(RichText::new("e.g. Platform").color(MUTED))
                                .margin(Vec2::new(11.0, 10.0)),
                        )
                        .changed()
                        && auto_key
                    {
                        *self.key = generated_key(self.name);
                    }
                    ui.add_space(16.0);
                    heading(ui, "Issue prefix");
                    ui.horizontal(|ui| {
                        if ui
                            .add_sized(
                                [108.0, 38.0],
                                egui::TextEdit::singleline(self.key)
                                    .id(Id::new("project_key"))
                                    .font(FontId::monospace(12.0))
                                    .char_limit(8)
                                    .hint_text(RichText::new("PRJ").color(MUTED))
                                    .margin(Vec2::new(11.0, 10.0)),
                            )
                            .changed()
                        {
                            self.key.make_ascii_uppercase();
                        }
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 3.0;
                            ui.label(
                                RichText::new("Used in every issue ID")
                                    .size(10.0)
                                    .color(MUTED),
                            );
                            ui.label(
                                RichText::new("1–8 letters or numbers")
                                    .size(9.0)
                                    .color(MUTED),
                            );
                        });
                    });
                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        heading(ui, "Description");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new("Optional").size(9.0).color(MUTED));
                        });
                    });
                    Frame::new()
                        .fill(mix(CARD, BG, 0.65))
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .corner_radius(8)
                        .inner_margin(11)
                        .show(ui, |ui| {
                            ui.set_width(348.0);
                            egui::ScrollArea::vertical()
                                .id_salt("project_description_scroll")
                                .max_height(84.0)
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::TextEdit::multiline(self.description)
                                            .lock_focus(false)
                                            .id(Id::new("project_description"))
                                            .font(FontId::proportional(11.5))
                                            .desired_width(348.0)
                                            .desired_rows(4)
                                            .frame(false)
                                            .margin(Vec2::ZERO)
                                            .hint_text(
                                                RichText::new(
                                                    "What is this project working toward?",
                                                )
                                                .color(MUTED),
                                            ),
                                    );
                                });
                        });
                });
            });
            Frame::new()
                .fill(mix(BG, CARD, 0.45))
                .inner_margin(Margin::symmetric(20, 24))
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(200.0);
                        ui.set_min_height(290.0);
                        ui.spacing_mut().item_spacing = Vec2::new(7.0, 6.0);
                        ui.spacing_mut().interact_size.y = 14.0;
                        heading(ui, "Project color");
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            for (index, color) in COLORS.iter().enumerate() {
                                let (rect, _) =
                                    ui.allocate_exact_size(Vec2::splat(25.0), egui::Sense::hover());
                                let response = ui.interact(
                                    rect,
                                    Id::new(("project_color", index)),
                                    egui::Sense::click(),
                                );
                                let selected = *self.color == index;
                                ui.painter().circle_filled(rect.center(), 8.5, *color);
                                if selected || response.hovered() || response.has_focus() {
                                    ui.painter().circle_stroke(
                                        rect.center(),
                                        11.5,
                                        Stroke::new(
                                            if selected { 1.5_f32 } else { 1.0_f32 },
                                            if selected { TEXT } else { MUTED },
                                        ),
                                    );
                                }
                                if selected {
                                    let c = rect.center();
                                    ui.painter().line_segment(
                                        [c + Vec2::new(-3.5, 0.0), c + Vec2::new(-1.0, 2.5)],
                                        Stroke::new(1.5_f32, BG),
                                    );
                                    ui.painter().line_segment(
                                        [c + Vec2::new(-1.0, 2.5), c + Vec2::new(4.0, -2.5)],
                                        Stroke::new(1.5_f32, BG),
                                    );
                                }
                                let label =
                                    ["Violet", "Mint", "Amber", "Blue", "Rose", "Slate"][index];
                                response.widget_info(|| {
                                    egui::WidgetInfo::selected(
                                        egui::WidgetType::RadioButton,
                                        true,
                                        selected,
                                        label,
                                    )
                                });
                                if response
                                    .on_hover_text(label)
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    *self.color = index;
                                }
                            }
                        });
                        ui.add_space(18.0);
                        ui.label(
                            RichText::new("PROJECT PREVIEW")
                                .monospace()
                                .size(9.0)
                                .color(MUTED),
                        );
                        ui.add_space(4.0);
                        let color = COLORS[*self.color % COLORS.len()];
                        let key = if self.key.trim().is_empty() {
                            "PRJ".into()
                        } else {
                            self.key.trim().to_ascii_uppercase()
                        };
                        Frame::new()
                            .fill(CARD)
                            .stroke(Stroke::new(1.0_f32, mix(BORDER, color, 0.28)))
                            .corner_radius(10)
                            .inner_margin(16)
                            .show(ui, |ui| {
                                ui.set_width(166.0);
                                ui.horizontal(|ui| {
                                    project_mark(ui, color, 32.0);
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        pill(ui, &key, color, mix(CARD, color, 0.12));
                                    });
                                });
                                ui.add_space(8.0);
                                preview_label(
                                    ui,
                                    if self.name.trim().is_empty() {
                                        "Project name"
                                    } else {
                                        self.name.trim()
                                    },
                                    design::semibold(15.0),
                                    if self.name.trim().is_empty() {
                                        MUTED
                                    } else {
                                        TEXT
                                    },
                                    2,
                                );
                                preview_label(
                                    ui,
                                    if self.description.trim().is_empty() {
                                        "Your project description"
                                    } else {
                                        self.description.trim()
                                    },
                                    FontId::proportional(10.5),
                                    MUTED,
                                    3,
                                );
                                ui.add_space(8.0);
                                ui.separator();
                                ui.add_space(5.0);
                                ui.label(
                                    RichText::new("ISSUE IDS")
                                        .monospace()
                                        .size(8.0)
                                        .color(MUTED),
                                );
                                ui.horizontal(|ui| {
                                    pill(ui, &format!("{key}-1"), MUTED, mix(BG, TEXT, 0.025));
                                    pill(ui, &format!("{key}-2"), MUTED, mix(BG, TEXT, 0.025));
                                });
                            });
                    });
                });
        });
        if !self.error.is_empty() {
            Frame::new()
                .fill(mix(CARD, Color32::LIGHT_RED, 0.08))
                .inner_margin(Margin::symmetric(24, 10))
                .show(ui, |ui| {
                    ui.set_width(612.0);
                    ui.label(
                        RichText::new(self.error)
                            .size(11.0)
                            .color(Color32::LIGHT_RED),
                    );
                });
        }
        rule(ui);
        Frame::new()
            .inner_margin(Margin::symmetric(24, 14))
            .show(ui, |ui| {
                ui.set_width(612.0);
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Saved on this Mac").size(10.0).color(MUTED));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if primary(ui, "Create project").clicked() {
                            actions.save = true;
                        }
                        if ui
                            .add(egui::Button::new("Cancel").min_size(Vec2::new(64.0, 30.0)))
                            .clicked()
                        {
                            actions.close = true;
                        }
                        ui.add_space(4.0);
                        design::mono_pill(ui, "⌘↵", MUTED);
                    });
                });
            });
        actions
    }
}

pub fn edit_details(
    ui: &mut egui::Ui,
    name: &mut String,
    description: &mut String,
    error: &str,
) -> Actions {
    let mut actions = Actions::default();
    ui.set_width(560.0);
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    Frame::new()
        .inner_margin(Margin::symmetric(24, 18))
        .show(ui, |ui| {
            ui.set_width(512.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 5.0;
                    ui.label(RichText::new("Edit project").font(design::semibold(18.0)));
                    ui.label(
                        RichText::new("Update the project name and description.")
                            .size(10.5)
                            .color(MUTED),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    actions.close = icon_button(ui, Icon::Close, "Close · Escape").clicked();
                });
            });
        });
    rule(ui);
    Frame::new().inner_margin(24).show(ui, |ui| {
        ui.set_width(512.0);
        ui.spacing_mut().item_spacing.y = 7.0;
        heading(ui, "Project name");
        ui.add_sized(
            [512.0, 38.0],
            egui::TextEdit::singleline(name)
                .id(Id::new("project_name"))
                .font(FontId::proportional(12.0))
                .hint_text(RichText::new("Project name").color(MUTED))
                .margin(Vec2::new(11.0, 10.0)),
        );
        ui.add_space(9.0);
        ui.horizontal(|ui| {
            heading(ui, "Description");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new("Optional").size(9.0).color(MUTED));
            });
        });
        Frame::new()
            .fill(mix(CARD, BG, 0.65))
            .stroke(Stroke::new(1.0_f32, BORDER))
            .corner_radius(8)
            .inner_margin(11)
            .show(ui, |ui| {
                ui.set_width(490.0);
                egui::ScrollArea::vertical()
                    .id_salt("project_details_description_scroll")
                    .max_height(132.0)
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(description)
                                .lock_focus(false)
                                .id(Id::new("project_description"))
                                .font(FontId::proportional(11.5))
                                .desired_width(490.0)
                                .desired_rows(6)
                                .frame(false)
                                .margin(Vec2::ZERO)
                                .hint_text(
                                    RichText::new("What is this project working toward?")
                                        .color(MUTED),
                                ),
                        );
                    });
            });
        if !error.is_empty() {
            ui.add(
                egui::Label::new(RichText::new(error).size(11.0).color(Color32::LIGHT_RED)).wrap(),
            );
        }
    });
    rule(ui);
    Frame::new()
        .inner_margin(Margin::symmetric(24, 14))
        .show(ui, |ui| {
            ui.set_width(512.0);
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.horizontal(|ui| {
                design::mono_pill(ui, "⌘↵", MUTED);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let save = primary(ui, "Save changes");
                    ui.interact(
                        save.rect,
                        Id::new("save_project_details"),
                        egui::Sense::hover(),
                    );
                    actions.save = save.clicked();
                    let cancel =
                        ui.add(egui::Button::new("Cancel").min_size(Vec2::new(64.0, 30.0)));
                    ui.interact(
                        cancel.rect,
                        Id::new("cancel_project_details"),
                        egui::Sense::hover(),
                    );
                    actions.close |= cancel.clicked();
                });
            });
        });
    actions
}

fn preview_label(ui: &mut egui::Ui, text: &str, font: FontId, color: Color32, rows: usize) {
    let mut job = egui::text::LayoutJob::simple(text.into(), font, color, ui.available_width());
    job.wrap.max_rows = rows;
    job.wrap.break_anywhere = true;
    ui.add(egui::Label::new(job)).on_hover_text(text);
}

fn generated_key(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .take(3)
        .collect::<String>()
        .to_ascii_uppercase()
}

fn heading(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).font(design::medium(11.0)).color(TEXT));
}

fn rule(ui: &mut egui::Ui) {
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0_f32, BORDER),
    );
}
