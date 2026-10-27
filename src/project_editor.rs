use super::{
    BG, BORDER, CARD, COLORS, MUTED, TEXT,
    design::{Icon, icon_button, mix, pill},
    primary, project_mark,
};
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Id, Layout, Margin, RichText, Stroke, Vec2,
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
            .inner_margin(Margin::symmetric(22, 16))
            .show(ui, |ui| {
                ui.set_width(616.0);
                ui.horizontal(|ui| {
                    project_mark(ui, COLORS[*self.color % COLORS.len()], 34.0);
                    ui.add_space(10.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(450.0, 40.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 5.0;
                            ui.label(RichText::new("Create a project").size(18.0).strong());
                            ui.label(
                                RichText::new(format!("Add a project to {}", self.workspace_name))
                                    .size(10.5)
                                    .color(MUTED),
                            );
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
                    ui.set_min_height(292.0);
                    ui.spacing_mut().item_spacing = Vec2::new(7.0, 6.0);
                    ui.spacing_mut().interact_size.y = 14.0;
                    heading(ui, "Project name");
                    let previous_key = generated_key(self.name);
                    let auto_key = self.key.is_empty() || *self.key == previous_key;
                    if ui
                        .add_sized(
                            [372.0, 36.0],
                            egui::TextEdit::singleline(self.name)
                                .id(Id::new("project_name"))
                                .font(FontId::proportional(12.0))
                                .hint_text("e.g. Platform")
                                .margin(Vec2::new(11.0, 10.0)),
                        )
                        .changed()
                        && auto_key
                    {
                        *self.key = generated_key(self.name);
                    }
                    ui.add_space(12.0);
                    heading(ui, "Issue prefix");
                    ui.horizontal(|ui| {
                        if ui
                            .add_sized(
                                [108.0, 36.0],
                                egui::TextEdit::singleline(self.key)
                                    .id(Id::new("project_key"))
                                    .font(FontId::proportional(12.0))
                                    .char_limit(8)
                                    .hint_text("PRJ")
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
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        heading(ui, "Description");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new("Optional").size(9.0).color(MUTED));
                        });
                    });
                    Frame::new()
                        .fill(mix(CARD, BG, 0.65))
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .corner_radius(6)
                        .inner_margin(11)
                        .show(ui, |ui| {
                            ui.set_width(348.0);
                            egui::ScrollArea::vertical()
                                .id_salt("project_description_scroll")
                                .max_height(76.0)
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::TextEdit::multiline(self.description)
                                            .id(Id::new("project_description"))
                                            .font(FontId::proportional(11.5))
                                            .desired_width(348.0)
                                            .desired_rows(4)
                                            .frame(false)
                                            .margin(Vec2::ZERO)
                                            .hint_text("What is this project working toward?"),
                                    );
                                });
                        });
                });
            });
            Frame::new()
                .fill(mix(BG, CARD, 0.45))
                .inner_margin(20)
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(200.0);
                        ui.set_min_height(300.0);
                        ui.spacing_mut().item_spacing = Vec2::new(7.0, 6.0);
                        ui.spacing_mut().interact_size.y = 14.0;
                        ui.label(RichText::new("LIVE PREVIEW").size(8.5).color(MUTED));
                        ui.add_space(10.0);
                        let color = COLORS[*self.color % COLORS.len()];
                        let key = if self.key.trim().is_empty() {
                            "PRJ".into()
                        } else {
                            self.key.trim().to_ascii_uppercase()
                        };
                        Frame::new()
                            .fill(CARD)
                            .stroke(Stroke::new(1.0_f32, mix(BORDER, color, 0.18)))
                            .corner_radius(9)
                            .inner_margin(15)
                            .show(ui, |ui| {
                                ui.set_width(168.0);
                                project_mark(ui, color, 34.0);
                                ui.add_space(8.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(if self.name.trim().is_empty() {
                                            "Project name"
                                        } else {
                                            self.name.trim()
                                        })
                                        .size(15.0)
                                        .strong(),
                                    )
                                    .truncate(),
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(if self.description.trim().is_empty() {
                                            "Your project description"
                                        } else {
                                            self.description.trim()
                                        })
                                        .size(10.0)
                                        .color(MUTED),
                                    )
                                    .truncate(),
                                );
                                ui.add_space(10.0);
                                pill(ui, &key, color, mix(CARD, color, 0.12));
                            });
                        ui.add_space(16.0);
                        ui.label(RichText::new("Project color").size(10.5));
                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 9.0;
                            for (index, color) in COLORS.iter().enumerate() {
                                let (rect, _) =
                                    ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::hover());
                                let response = ui.interact(
                                    rect,
                                    Id::new(("project_color", index)),
                                    egui::Sense::click(),
                                );
                                ui.painter().circle_filled(rect.center(), 9.0, *color);
                                if *self.color == index {
                                    ui.painter().circle_stroke(
                                        rect.center(),
                                        11.5,
                                        Stroke::new(1.5_f32, TEXT),
                                    );
                                    ui.painter().text(
                                        rect.center(),
                                        Align2::CENTER_CENTER,
                                        "✓",
                                        FontId::proportional(11.0),
                                        BG,
                                    );
                                } else if response.hovered() {
                                    ui.painter().circle_stroke(
                                        rect.center(),
                                        11.5,
                                        Stroke::new(1.0_f32, MUTED),
                                    );
                                }
                                let label =
                                    ["Violet", "Mint", "Amber", "Blue", "Rose", "Slate"][index];
                                if response
                                    .on_hover_text(label)
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    *self.color = index;
                                }
                            }
                        });
                        ui.add_space(15.0);
                        ui.label(
                            RichText::new("Your issues will look like")
                                .size(9.0)
                                .color(MUTED),
                        );
                        ui.horizontal(|ui| {
                            pill(ui, &format!("{key}-1"), MUTED, CARD);
                            pill(ui, &format!("{key}-2"), MUTED, CARD);
                        });
                    });
                });
        });
        if !self.error.is_empty() {
            Frame::new()
                .fill(mix(CARD, Color32::LIGHT_RED, 0.08))
                .inner_margin(Margin::symmetric(22, 10))
                .show(ui, |ui| {
                    ui.set_width(616.0);
                    ui.label(
                        RichText::new(self.error)
                            .size(11.0)
                            .color(Color32::LIGHT_RED),
                    );
                });
        }
        rule(ui);
        Frame::new()
            .inner_margin(Margin::symmetric(22, 14))
            .show(ui, |ui| {
                ui.set_width(616.0);
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Projects are saved on this Mac.")
                            .size(9.0)
                            .color(MUTED),
                    );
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
                        pill(ui, "Cmd + Enter", MUTED, mix(CARD, TEXT, 0.035));
                    });
                });
            });
        actions
    }
}

fn generated_key(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .take(3)
        .collect::<String>()
        .to_ascii_uppercase()
}

fn heading(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(10.5).color(TEXT));
}

fn rule(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(660.0, 1.0), egui::Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0_f32, BORDER),
    );
}
