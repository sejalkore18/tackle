use super::{
    ACCENT, BG, BORDER, CARD, MUTED,
    design::{self, Icon, icon_button, mix},
};
use eframe::egui::{self, Align, FontId, Frame, Id, Layout, Margin, RichText, Stroke, Vec2};
use tackle::model::Workspace;

const RED: egui::Color32 = egui::Color32::from_rgb(225, 115, 130);

pub enum Action {
    LogOut,
    AddCollaborator,
    Shortcuts,
    Delete(u64),
    DeleteProject(u64),
    Create,
}
#[derive(Default)]
pub struct Confirmation {
    pub close: bool,
    pub delete: bool,
}

pub fn button(ui: &mut egui::Ui, selected: bool) -> bool {
    let (_, rect) = ui.allocate_space(Vec2::splat(25.0));
    let response = ui.interact(rect, Id::new("open_settings"), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Settings"));
    if selected || response.hovered() {
        ui.painter().rect_filled(rect, 5, CARD);
    }
    design::draw(
        ui.painter(),
        rect.shrink(3.5),
        Icon::Settings,
        if selected { ACCENT } else { MUTED },
    );
    super::keyboard::focus(ui, &response);
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Settings · ⌘,")
        .clicked()
}

pub fn show(
    ui: &mut egui::Ui,
    state: &Workspace,
    current: u64,
    writable: bool,
    message: &str,
    collaborators: &mut super::collaborators::Form,
    shareable: bool,
) -> Option<Action> {
    let mut action = None;
    let (header, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), super::HEADER_HEIGHT),
        egui::Sense::hover(),
    );
    design::draw(
        ui.painter(),
        egui::Rect::from_center_size(
            header.left_center() + Vec2::new(31.0, 0.0),
            Vec2::splat(14.0),
        ),
        Icon::Settings,
        MUTED,
    );
    ui.painter().text(
        header.left_center() + Vec2::new(46.0, 0.0),
        egui::Align2::LEFT_CENTER,
        "Settings",
        FontId::proportional(12.0),
        MUTED,
    );
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(header.shrink2(Vec2::new(24.0, 8.0)))
            .layout(Layout::right_to_left(Align::Center)),
        |ui| {
            if ui.button("Keyboard shortcuts · ⌘/").clicked() {
                action = Some(Action::Shortcuts);
            }
        },
    );
    design::hairline(ui.painter(), header.left_bottom(), header.right_bottom());
    egui::ScrollArea::vertical()
        .id_salt("settings_page")
        .auto_shrink([false, true])
        .show(ui, |ui| {
            Frame::new()
                .inner_margin(Margin::symmetric(24, 24))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("Workspace").font(design::semibold(24.0)));
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("Manage your workspace, projects, and local data.")
                            .size(12.0)
                            .color(MUTED),
                    );
                    ui.add_space(22.0);
                    card().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        setting_row(
                            ui,
                            "Session",
                            None,
                            "Return to the welcome screen. Your workspace stays on this Mac.",
                            |ui| {
                                let response = ui.add(
                                    egui::Button::new("Log out").min_size(Vec2::new(80.0, 28.0)),
                                );
                                ui.interact(
                                    response.rect,
                                    Id::new("settings_logout"),
                                    egui::Sense::hover(),
                                );
                                if response.clicked() {
                                    action = Some(Action::LogOut);
                                }
                            },
                        );
                    });
                    ui.add_space(22.0);
                    if !message.is_empty() {
                        Frame::new()
                            .fill(mix(BG, super::COLORS[1], 0.1))
                            .corner_radius(7)
                            .inner_margin(12)
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(RichText::new(message).size(11.0).color(super::COLORS[1]));
                            });
                        ui.add_space(14.0);
                    }
                    let Some(team) = state.teamspaces.iter().find(|t| t.id == current) else {
                        card().show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new("No workspace yet").size(16.0).strong());
                            ui.add_space(7.0);
                            ui.label(
                                RichText::new(
                                    "Create a workspace to organize your projects and issues.",
                                )
                                .size(11.0)
                                .color(MUTED),
                            );
                            ui.add_space(16.0);
                            let response = super::primary(ui, "Create workspace");
                            ui.interact(
                                response.rect,
                                Id::new("settings_create"),
                                egui::Sense::hover(),
                            );
                            if response.clicked() {
                                action = Some(Action::Create);
                            }
                        });
                        return;
                    };
                    let (projects, issues) = counts(state, current);
                    card().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            super::project_mark(ui, ACCENT, 36.0);
                            ui.add_space(8.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 4.0;
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&team.name).font(design::semibold(16.0)),
                                    )
                                    .wrap(),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "{projects} {} · {issues} {}",
                                        if projects == 1 { "project" } else { "projects" },
                                        if issues == 1 { "issue" } else { "issues" }
                                    ))
                                    .size(10.0)
                                    .color(MUTED),
                                );
                            });
                        });
                    });
                    ui.add_space(22.0);
                    ui.label(RichText::new("Collaborators").font(design::semibold(14.0)));
                    ui.add_space(5.0);
                    ui.label(
                        RichText::new("Add Tackle users who can view and edit this workspace.")
                            .size(11.0)
                            .color(MUTED),
                    );
                    ui.add_space(12.0);
                    card().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        if collaborators.show(ui, current, writable && shareable) {
                            action = Some(Action::AddCollaborator);
                        }
                    });
                    ui.add_space(22.0);
                    ui.label(RichText::new("Projects").font(design::semibold(14.0)));
                    ui.add_space(5.0);
                    ui.label(
                        RichText::new("Manage the projects in this workspace.")
                            .size(11.0)
                            .color(MUTED),
                    );
                    ui.add_space(12.0);
                    card().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let mut any = false;
                        for project in state.projects.iter().filter(|p| p.teamspace_id == current) {
                            if any {
                                ui.add_space(8.0);
                                ui.separator();
                                ui.add_space(8.0);
                            }
                            any = true;
                            let count = state
                                .issues
                                .iter()
                                .filter(|issue| issue.project_id == project.id)
                                .count();
                            setting_row(
                                ui,
                                &project.name,
                                Some(super::COLORS[project.color % super::COLORS.len()]),
                                &format!(
                                    "{} · {count} {}",
                                    project.key,
                                    if count == 1 { "issue" } else { "issues" }
                                ),
                                |ui| {
                                    let response = ui
                                        .add_enabled(
                                            writable,
                                            egui::Button::new(
                                                RichText::new("Delete…").size(10.5).color(RED),
                                            )
                                            .fill(mix(CARD, RED, 0.06))
                                            .stroke(Stroke::new(1.0_f32, mix(BORDER, RED, 0.25)))
                                            .min_size(Vec2::new(80.0, 28.0)),
                                        )
                                        .on_hover_text(format!("Delete project {}", project.name));
                                    ui.interact(
                                        response.rect,
                                        Id::new(("settings_delete_project", project.id)),
                                        egui::Sense::hover(),
                                    );
                                    if response.clicked() {
                                        action = Some(Action::DeleteProject(project.id));
                                    }
                                },
                            );
                        }
                        if !any {
                            ui.label(
                                RichText::new("No projects in this workspace.")
                                    .size(10.5)
                                    .color(MUTED),
                            );
                        }
                    });
                    ui.add_space(22.0);
                    ui.label(RichText::new("Workspace data").font(design::semibold(14.0)));
                    ui.add_space(12.0);
                    card()
                        .stroke(Stroke::new(1.0_f32, mix(BORDER, RED, 0.2)))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            setting_row(
                                ui,
                                "Delete workspace",
                                None,
                                "Includes projects, issues, and pictures. A backup is saved first.",
                                |ui| {
                                    let response = ui.add_enabled(
                                        writable,
                                        egui::Button::new(
                                            RichText::new("Delete workspace…")
                                                .size(10.5)
                                                .color(RED),
                                        )
                                        .fill(mix(CARD, RED, 0.06))
                                        .stroke(Stroke::new(1.0_f32, mix(BORDER, RED, 0.25)))
                                        .min_size(Vec2::new(124.0, 28.0)),
                                    );
                                    ui.interact(
                                        response.rect,
                                        Id::new("settings_delete"),
                                        egui::Sense::hover(),
                                    );
                                    if response.clicked() {
                                        action = Some(Action::Delete(current));
                                    }
                                },
                            );
                        });
                });
        });
    action
}

pub fn confirmation(
    ui: &mut egui::Ui,
    state: &Workspace,
    id: u64,
    typed: &mut String,
    focus: &mut bool,
    error: &str,
) -> Confirmation {
    let name = state
        .teamspaces
        .iter()
        .find(|team| team.id == id)
        .map(|team| team.name.as_str());
    let (projects, issues) = counts(state, id);
    confirm_delete(
        ui,
        Deletion {
            kind: "workspace",
            name,
            impact: format!(
                "This removes {projects} {} and {issues} {}, including their pictures.",
                if projects == 1 { "project" } else { "projects" },
                if issues == 1 { "issue" } else { "issues" }
            ),
        },
        typed,
        focus,
        error,
    )
}

pub fn project_confirmation(
    ui: &mut egui::Ui,
    state: &Workspace,
    id: u64,
    typed: &mut String,
    focus: &mut bool,
    error: &str,
) -> Confirmation {
    let project = state.projects.iter().find(|project| project.id == id);
    let count = state
        .issues
        .iter()
        .filter(|issue| issue.project_id == id)
        .count();
    confirm_delete(
        ui,
        Deletion {
            kind: "project",
            name: project.map(|p| p.name.as_str()),
            impact: format!(
                "{} · This removes {count} {}, including their pictures.",
                project.map_or("Project", |p| p.key.as_str()),
                if count == 1 { "issue" } else { "issues" }
            ),
        },
        typed,
        focus,
        error,
    )
}

struct Deletion<'a> {
    kind: &'static str,
    name: Option<&'a str>,
    impact: String,
}
fn confirm_delete(
    ui: &mut egui::Ui,
    target: Deletion<'_>,
    typed: &mut String,
    focus: &mut bool,
    error: &str,
) -> Confirmation {
    let mut actions = Confirmation::default();
    let name = target.name.unwrap_or("Deleted item");
    let kind = target.kind;
    ui.set_width(480.0);
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    Frame::new()
        .inner_margin(Margin::symmetric(24, 18))
        .show(ui, |ui| {
            ui.set_width(432.0);
            ui.horizontal(|ui| {
                let (badge, _) = ui.allocate_exact_size(Vec2::splat(36.0), egui::Sense::hover());
                ui.painter().rect_filled(badge, 9, mix(CARD, RED, 0.12));
                design::draw(ui.painter(), badge.shrink(9.0), Icon::Trash, RED);
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    ui.label(RichText::new(format!("Delete {kind}?")).font(design::semibold(18.0)));
                    ui.label(
                        RichText::new("Review what will be removed.")
                            .size(10.5)
                            .color(MUTED),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, Icon::Close, "Close · Escape").clicked() {
                        actions.close = true;
                    }
                });
            });
        });
    rule(ui);
    Frame::new().inner_margin(24).show(ui, |ui| {
        ui.set_width(432.0);
        ui.spacing_mut().item_spacing.y = 8.0;
        Frame::new()
            .fill(mix(CARD, RED, 0.035))
            .stroke(Stroke::new(1.0_f32, mix(BORDER, RED, 0.15)))
            .corner_radius(8)
            .inner_margin(14)
            .show(ui, |ui| {
                ui.set_width(404.0);
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.add(egui::Label::new(RichText::new(name).font(design::semibold(15.0))).wrap());
                ui.add(
                    egui::Label::new(RichText::new(&target.impact).size(11.0).color(MUTED)).wrap(),
                );
            });
        ui.add_space(6.0);
        ui.add(
            egui::Label::new(
                RichText::new("A complete backup is saved on this Mac before deletion.")
                    .size(10.5)
                    .color(MUTED),
            )
            .wrap(),
        );
        ui.add_space(12.0);
        ui.label(RichText::new(format!("Type the {kind} name to confirm")).size(11.0));
        let response = ui.add_sized(
            [432.0, 38.0],
            egui::TextEdit::singleline(typed)
                .id(Id::new(format!("delete_{kind}_name")))
                .font(FontId::proportional(12.0))
                .hint_text(RichText::new(name).color(MUTED))
                .margin(Vec2::new(11.0, 10.0)),
        );
        if *focus {
            response.request_focus();
            *focus = false;
        }
        if !error.is_empty() {
            ui.add(egui::Label::new(RichText::new(error).size(11.0).color(RED)).wrap());
        }
    });
    rule(ui);
    Frame::new()
        .inner_margin(Margin::symmetric(24, 14))
        .show(ui, |ui| {
            ui.set_width(432.0);
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let enabled = typed.trim() == name && target.name.is_some();
                    let response = ui.add_enabled(
                        enabled,
                        egui::Button::new(
                            RichText::new(format!("Delete {kind}")).color(egui::Color32::WHITE),
                        )
                        .fill(egui::Color32::from_rgb(166, 62, 78))
                        .min_size(Vec2::new(138.0, 32.0)),
                    );
                    ui.interact(
                        response.rect,
                        Id::new(format!("confirm_delete_{kind}")),
                        egui::Sense::hover(),
                    );
                    if response.clicked() {
                        actions.delete = true;
                    }
                    let cancel =
                        ui.add(egui::Button::new("Cancel").min_size(Vec2::new(64.0, 32.0)));
                    ui.interact(
                        cancel.rect,
                        Id::new(format!("cancel_delete_{kind}")),
                        egui::Sense::hover(),
                    );
                    if cancel.clicked() {
                        actions.close = true;
                    }
                });
            });
        });
    actions
}
fn setting_row(
    ui: &mut egui::Ui,
    title: &str,
    marker: Option<egui::Color32>,
    description: &str,
    control: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        if let Some(color) = marker {
            super::project_mark(ui, color, 26.0);
            ui.add_space(8.0);
        }
        let text_width = (ui.available_width() - 156.0).max(200.0);
        ui.allocate_ui_with_layout(
            Vec2::new(text_width, 36.0),
            Layout::top_down(Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.add(egui::Label::new(RichText::new(title).font(design::semibold(12.5))).wrap());
                ui.add(egui::Label::new(RichText::new(description).size(11.0).color(MUTED)).wrap());
            },
        );
        ui.with_layout(Layout::right_to_left(Align::Center), control);
    });
}

fn counts(state: &Workspace, id: u64) -> (usize, usize) {
    let projects: std::collections::HashSet<_> = state
        .projects
        .iter()
        .filter(|p| p.teamspace_id == id)
        .map(|p| p.id)
        .collect();
    (
        projects.len(),
        state
            .issues
            .iter()
            .filter(|i| projects.contains(&i.project_id))
            .count(),
    )
}
fn card() -> Frame {
    Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(10)
        .inner_margin(Margin::symmetric(18, 16))
}
fn rule(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(480.0, 1.0), egui::Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0_f32, BORDER),
    );
}
