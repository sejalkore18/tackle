use super::{
    ACCENT, BG, BORDER, CARD, COLORS, Issue, MUTED, Priority, Status, TEXT, Workspace, avatar,
    design::{self, Icon, icon, icon_button, mix, pill},
    primary, project_mark, status_dot,
};
use eframe::egui::{self, Align, Color32, FontId, Frame, Layout, Margin, RichText, Stroke, Vec2};

#[derive(Default)]
pub struct Actions {
    pub close: bool,
    pub save: bool,
    pub delete: bool,
}

pub struct IssueEditor<'a> {
    pub workspace: &'a Workspace,
    pub teamspace: u64,
    pub draft: &'a mut Issue,
    pub is_new: bool,
    pub confirm_delete: &'a mut bool,
    pub error: &'a str,
    pub images: &'a mut super::description_images::Editor,
}

impl IssueEditor<'_> {
    pub fn show(self, ui: &mut egui::Ui) -> Actions {
        let mut actions = Actions::default();
        ui.set_width(760.0);
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let project = self
            .workspace
            .projects
            .iter()
            .find(|p| p.id == self.draft.project_id);
        Frame::new()
            .inner_margin(Margin::symmetric(22, 15))
            .show(ui, |ui| {
                ui.set_width(716.0);
                ui.horizontal(|ui| {
                    project_mark(ui, project.map_or(ACCENT, |p| COLORS[p.color % 6]), 20.0);
                    ui.add_space(7.0);
                    ui.label(
                        RichText::new(project.map_or("Project", |p| p.name.as_str()))
                            .size(11.0)
                            .color(MUTED),
                    );
                    ui.add_space(9.0);
                    ui.label(RichText::new("/").size(12.0).color(mix(BORDER, MUTED, 0.4)));
                    ui.add_space(9.0);
                    pill(
                        ui,
                        &if self.is_new {
                            "New issue".into()
                        } else {
                            format!(
                                "{}-{}",
                                project.map_or("", |p| p.key.as_str()),
                                self.draft.number
                            )
                        },
                        TEXT,
                        mix(CARD, TEXT, 0.045),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, Icon::Close, "Close · Escape").clicked() {
                            actions.close = true;
                        }
                    });
                });
            });
        rule(ui);
        let body_height = if self.is_new { 352.0 } else { 310.0 };
        ui.horizontal_top(|ui| {
            Frame::new().inner_margin(24).show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width(452.0);
                    ui.set_min_height(body_height - 48.0);
                    ui.spacing_mut().item_spacing = Vec2::new(7.0, 6.0);
                    egui::ScrollArea::vertical()
                        .id_salt("issue_title_scroll")
                        .max_height(78.0)
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::multiline(&mut self.draft.title)
                                    .id(egui::Id::new("issue_title"))
                                    .font(FontId::proportional(21.0))
                                    .desired_width(452.0)
                                    .desired_rows(2)
                                    .hint_text("Give your issue a clear title…")
                                    .frame(false)
                                    .margin(Vec2::ZERO)
                                    .return_key(None),
                            );
                        });
                    ui.add_space(19.0);
                    ui.horizontal(|ui| {
                        icon(ui, Icon::Document, MUTED, 13.0);
                        ui.label(RichText::new("Description").size(10.0).color(MUTED));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            self.images.paste_button(ui)
                        });
                    });
                    ui.add_space(4.0);
                    self.images.description(ui, self.draft);
                });
            });
            Frame::new()
                .fill(mix(BG, CARD, 0.45))
                .inner_margin(20)
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(220.0);
                        ui.set_min_height(body_height - 40.0);
                        ui.spacing_mut().item_spacing = Vec2::new(7.0, 6.0);
                        ui.spacing_mut().interact_size.y = 14.0;
                        ui.spacing_mut().button_padding = Vec2::new(10.0, 8.0);
                        ui.label(RichText::new("PROPERTIES").size(8.5).color(MUTED));
                        ui.add_space(12.0);
                        if self.is_new {
                            property_heading(ui, Icon::Projects, "Project");
                            property_select(
                                ui,
                                "issue_project",
                                self.workspace
                                    .projects
                                    .iter()
                                    .find(|p| p.id == self.draft.project_id)
                                    .map_or("Project", |p| p.name.as_str()),
                                |ui| {
                                    for p in self
                                        .workspace
                                        .projects
                                        .iter()
                                        .filter(|p| p.teamspace_id == self.teamspace)
                                    {
                                        ui.selectable_value(
                                            &mut self.draft.project_id,
                                            p.id,
                                            &p.name,
                                        );
                                    }
                                },
                            );
                            ui.add_space(10.0);
                        }
                        ui.horizontal(|ui| {
                            status_dot(ui, self.draft.status);
                            ui.label(RichText::new("Status").size(10.0).color(MUTED));
                        });
                        property_select(
                            ui,
                            "status",
                            RichText::new(self.draft.status.label()).size(11.0),
                            |ui| {
                                for status in Status::ALL {
                                    ui.selectable_value(
                                        &mut self.draft.status,
                                        status,
                                        status.label(),
                                    );
                                }
                            },
                        );
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            design::priority(ui, self.draft.priority);
                            ui.label(RichText::new("Priority").size(10.0).color(MUTED));
                        });
                        property_select(
                            ui,
                            "priority",
                            RichText::new(self.draft.priority.label()).size(11.0),
                            |ui| {
                                for priority in Priority::ALL {
                                    ui.selectable_value(
                                        &mut self.draft.priority,
                                        priority,
                                        priority.label(),
                                    );
                                }
                            },
                        );
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            avatar(ui, &self.draft.assignee, 15.0);
                            ui.label(RichText::new("Assignee").size(10.0).color(MUTED));
                        });
                        property_input(
                            ui,
                            &mut self.draft.assignee,
                            "issue_assignee",
                            "Unassigned",
                        );
                        ui.add_space(10.0);
                        property_heading(ui, Icon::Tag, "Label");
                        property_input(ui, &mut self.draft.label, "issue_label", "Add a label…");
                        if !self.is_new {
                            ui.add_space(10.0);
                            ui.separator();
                            ui.add_space(3.0);
                            ui.horizontal(|ui| {
                                icon(ui, Icon::Calendar, MUTED, 13.0);
                                ui.label(RichText::new("Created at").size(10.0).color(MUTED));
                                let date=self.draft.created_at.and_then(|seconds|chrono::DateTime::from_timestamp(seconds,0)).map(|utc|utc.with_timezone(&chrono::Local));
                                let label=date.map_or_else(||"Not recorded".into(),|date|date.format("%d %b %Y").to_string());
                                let tooltip=date.map_or_else(||"This issue was created before Tackle recorded creation dates.".into(),|date|date.format("%d %b %Y at %H:%M:%S %:z").to_string());
                                ui.with_layout(Layout::right_to_left(Align::Center),|ui| {
                                    let response=ui.label(RichText::new(label).size(10.0).color(TEXT));
                                    ui.interact(response.rect,egui::Id::new("issue_created_at"),egui::Sense::hover()).on_hover_text(tooltip);
                                });
                            });
                        }

                    });
                });
        });
        if !self.error.is_empty() {
            Frame::new()
                .fill(mix(CARD, Color32::LIGHT_RED, 0.08))
                .inner_margin(Margin::symmetric(22, 10))
                .show(ui, |ui| {
                    ui.set_width(716.0);
                    ui.colored_label(Color32::LIGHT_RED, self.error);
                });
        }
        rule(ui);
        Frame::new()
            .inner_margin(Margin::symmetric(22, 14))
            .show(ui, |ui| {
                ui.set_width(716.0);
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 5.0);
                ui.horizontal(|ui| {
                    if *self.confirm_delete {
                        ui.label(
                            RichText::new("Permanently delete this issue?")
                                .size(11.0)
                                .color(Color32::LIGHT_RED),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Delete issue").color(Color32::WHITE),
                                    )
                                    .fill(Color32::from_rgb(170, 65, 77))
                                    .min_size(Vec2::new(0.0, 30.0)),
                                )
                                .clicked()
                            {
                                actions.delete = true;
                            }
                            if ui
                                .add(egui::Button::new("Keep issue").min_size(Vec2::new(0.0, 30.0)))
                                .clicked()
                            {
                                *self.confirm_delete = false;
                            }
                        });
                    } else {
                        if !self.is_new {
                            let (rect, response) =
                                ui.allocate_exact_size(Vec2::new(96.0, 30.0), egui::Sense::click());
                            let color = if response.hovered() {
                                Color32::LIGHT_RED
                            } else {
                                MUTED
                            };
                            if response.hovered() {
                                ui.painter().rect_filled(
                                    rect,
                                    5,
                                    mix(CARD, Color32::LIGHT_RED, 0.07),
                                );
                            }
                            design::draw(
                                ui.painter(),
                                egui::Rect::from_center_size(
                                    rect.left_center() + Vec2::new(9.0, 0.0),
                                    Vec2::splat(13.0),
                                ),
                                Icon::Trash,
                                color,
                            );
                            ui.painter().text(
                                rect.left_center() + Vec2::new(21.0, 0.0),
                                egui::Align2::LEFT_CENTER,
                                "Delete issue",
                                FontId::proportional(10.0),
                                color,
                            );
                            if response
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                *self.confirm_delete = true;
                            }
                        } else {
                            ui.label(
                                RichText::new("Your issue will be saved on this Mac.")
                                    .size(10.0)
                                    .color(MUTED),
                            );
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if primary(
                                ui,
                                if self.is_new {
                                    "Create issue"
                                } else {
                                    "Save changes"
                                },
                            )
                            .clicked()
                            {
                                actions.save = true;
                            }
                            if ui
                                .add(egui::Button::new("Cancel").min_size(Vec2::new(64.0, 30.0)))
                                .clicked()
                            {
                                actions.close = true;
                            }
                            ui.add_space(7.0);
                            pill(ui, "Cmd + Enter", MUTED, mix(CARD, TEXT, 0.035));
                        });
                    }
                });
            });
        actions
    }
}

fn property_heading(ui: &mut egui::Ui, glyph: Icon, text: &str) {
    ui.horizontal(|ui| {
        icon(ui, glyph, MUTED, 14.0);
        ui.label(RichText::new(text).size(10.0).color(MUTED));
    });
}

fn property_input(ui: &mut egui::Ui, value: &mut String, id: &str, hint: &str) {
    ui.add_sized(
        [220.0, 32.0],
        egui::TextEdit::singleline(value)
            .id(egui::Id::new(id))
            .font(FontId::proportional(11.0))
            .desired_width(220.0)
            .hint_text(hint)
            .margin(Vec2::new(10.0, 8.0)),
    );
}

fn rule(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(760.0, 1.0), egui::Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0_f32, BORDER),
    );
}

fn property_select(
    ui: &mut egui::Ui,
    id: &str,
    selected: impl Into<egui::WidgetText>,
    contents: impl FnOnce(&mut egui::Ui),
) {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = 32.0;
        egui::ComboBox::from_id_salt(id)
            .width(220.0)
            .selected_text(selected)
            .show_ui(ui, contents);
    });
}
