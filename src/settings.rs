use super::{
    ACCENT, BG, BORDER, CARD, MUTED,
    design::{self, Icon, icon, icon_button, mix},
};
use eframe::egui::{self, Align, FontId, Frame, Id, Layout, Margin, RichText, Stroke, Vec2};
use tackle::model::Workspace;

const RED: egui::Color32 = egui::Color32::from_rgb(225, 115, 130);

pub enum Action {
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
) -> Option<Action> {
    let mut action = None;
    ui.horizontal(|ui| {
        icon(ui, Icon::Settings, MUTED, 14.0);
        ui.label(RichText::new("Settings").size(11.0).color(MUTED));
    });
    ui.add_space(10.0);
    ui.separator();
    ui.add_space(12.0);
    egui::ScrollArea::vertical()
        .id_salt("settings_page")
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.label(RichText::new("Workspace").size(14.0).strong());
            ui.add_space(10.0);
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
                        RichText::new("Create a workspace to organize your projects and issues.")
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
            Frame::new()
                .inner_margin(Margin::symmetric(14, 12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        super::project_mark(ui, ACCENT, 26.0);
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 4.0;
                            ui.add(
                                egui::Label::new(RichText::new(&team.name).size(12.0).strong())
                                    .truncate(),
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
            ui.add_space(14.0);
            ui.label(RichText::new("Projects").size(11.5).strong());
            ui.add_space(8.0);
            card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                let mut any = false;
                for project in state.projects.iter().filter(|p| p.teamspace_id == current) {
                    if any {
                        ui.add_space(3.0);
                        ui.separator();
                        ui.add_space(3.0);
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
            ui.add_space(12.0);
            card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                setting_row(
                    ui,
                    "Delete workspace",
                    "Includes projects, issues, and pictures. A backup is saved first.",
                    |ui| {
                        let response = ui.add_enabled(
                            writable,
                            egui::Button::new(
                                RichText::new("Delete workspace…").size(10.5).color(RED),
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
        .inner_margin(Margin::symmetric(22, 18))
        .show(ui, |ui| {
            ui.set_width(436.0);
            ui.horizontal(|ui| {
                icon(ui, Icon::Trash, RED, 20.0);
                ui.add_space(8.0);
                ui.label(RichText::new(format!("Delete {kind}?")).size(18.0).strong());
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
        ui.label(RichText::new(name).size(15.0).strong());
        ui.label(RichText::new(&target.impact).size(11.0).color(MUTED));
        ui.label(
            RichText::new("A backup will be saved on this Mac before deletion.")
                .size(10.5)
                .color(MUTED),
        );
        ui.add_space(12.0);
        ui.label(RichText::new(format!("Type the {kind} name to confirm")).size(11.0));
        let response = ui.add_sized(
            [432.0, 38.0],
            egui::TextEdit::singleline(typed)
                .id(Id::new(format!("delete_{kind}_name")))
                .font(FontId::proportional(12.0))
                .hint_text(name)
                .margin(Vec2::new(11.0, 10.0)),
        );
        if *focus {
            response.request_focus();
            *focus = false;
        }
        if !error.is_empty() {
            ui.colored_label(RED, error);
        }
    });
    rule(ui);
    Frame::new()
        .inner_margin(Margin::symmetric(22, 14))
        .show(ui, |ui| {
            ui.set_width(436.0);
            ui.spacing_mut().item_spacing.x = 8.0;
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
                let cancel = ui.add(egui::Button::new("Cancel").min_size(Vec2::new(64.0, 32.0)));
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
    actions
}
fn setting_row(
    ui: &mut egui::Ui,
    title: &str,
    description: &str,
    control: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        let text_width = (ui.available_width() - 156.0).max(200.0);
        ui.allocate_ui_with_layout(
            Vec2::new(text_width, 32.0),
            Layout::top_down(Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.add(egui::Label::new(RichText::new(title).size(11.5).strong()).truncate());
                ui.label(RichText::new(description).size(10.0).color(MUTED));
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
        .inner_margin(Margin::symmetric(14, 12))
}
fn rule(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(480.0, 1.0), egui::Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0_f32, BORDER),
    );
}
