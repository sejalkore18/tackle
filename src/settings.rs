use super::design::{self, Icon, icon_button, mix};
use eframe::egui::{self, Align, FontId, Frame, Id, Layout, Margin, RichText, Stroke, Vec2};
use tackle::model::Workspace;

pub enum Action {
    LogOut,
    Theme(super::theme::Theme),
    Collaborators(super::collaborators::Action),
    Shortcuts,
    Cycles,
    Delete(u64),
    DeleteProject(u64),
    Create,
    Storage(super::Storage),
}
pub struct StorageControl {
    pub mode: super::Storage,
    pub shareable: bool,
    pub busy: bool,
}
#[derive(Default)]
pub struct Confirmation {
    pub close: bool,
    pub delete: bool,
}

pub fn button(ui: &mut egui::Ui, selected: bool) -> bool {
    let colors = crate::theme::palette(ui.ctx());
    let (_, rect) = ui.allocate_space(Vec2::splat(25.0));
    let response = ui.interact(rect, Id::new("open_settings"), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Settings"));
    if selected || response.hovered() {
        ui.painter().rect_filled(rect, 5, colors.card);
    }
    design::draw(
        ui.painter(),
        rect.shrink(3.5),
        Icon::Settings,
        if selected {
            colors.accent
        } else {
            colors.muted
        },
    );
    super::keyboard::focus(ui, &response);
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Settings · ⌘,")
        .clicked()
}

pub fn header(ui: &mut egui::Ui) -> Option<Action> {
    let colors = crate::theme::palette(ui.ctx());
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
        colors.muted,
    );
    ui.painter().text(
        header.left_center() + Vec2::new(46.0, 0.0),
        egui::Align2::LEFT_CENTER,
        "Settings",
        FontId::proportional(12.0),
        colors.muted,
    );
    {
        // The header already occupies space in the parent layout.
        let mut actions = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(header.shrink2(Vec2::new(24.0, 8.0)))
                .layout(Layout::right_to_left(Align::Center)),
        );
        if actions.button("Keyboard shortcuts · ⌘/").clicked() {
            action = Some(Action::Shortcuts);
        }
    }
    design::hairline(ui.painter(), header.left_bottom(), header.right_bottom());
    action
}

pub fn show(
    ui: &mut egui::Ui,
    state: &Workspace,
    current: u64,
    writable: bool,
    collaborators: &mut super::collaborators::Form,
    storage: StorageControl,
) -> Option<Action> {
    let colors = crate::theme::palette(ui.ctx());
    let mut action = None;
    let content_top = ui.cursor().min.y;
    egui::ScrollArea::vertical()
        .id_salt("settings_page")
        .auto_shrink([false, true])
        .show(ui, |ui| {
            // ScrollArea's clip margin can otherwise extend into the header.
            let mut clip = ui.clip_rect();
            clip.min.y = clip.min.y.max(content_top);
            ui.set_clip_rect(clip);
            Frame::new()
                .inner_margin(Margin::symmetric(24, 24))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("Workspace").font(design::semibold(24.0)));
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("Manage your workspace, projects, and local data.")
                            .size(12.0)
                            .color(colors.muted),
                    );
                    ui.add_space(22.0);
                    card(colors).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        setting_row(
                            ui,
                            "Session",
                            None,
                            "Log out without removing your workspace.",
                            156.0,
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
                    card(colors).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        setting_row(
                            ui,
                            "Appearance",
                            None,
                            "Choose a color theme for this Mac.",
                            super::theme::PICKER_WIDTH + 8.0,
                            |ui| {
                                if let Some(selected) = super::theme::picker(ui) {
                                    action = Some(Action::Theme(selected));
                                }
                            },
                        );
                    });
                    ui.add_space(22.0);
                    if !state.teamspaces.iter().any(|team| team.id == current) {
                        card(colors).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new("No workspace yet").size(16.0).strong());
                            ui.add_space(7.0);
                            ui.label(
                                RichText::new(
                                    "Create a workspace to organize your projects and issues.",
                                )
                                .size(11.0)
                                .color(colors.muted),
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
                    }
                    card(colors).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let description = if storage.mode == super::Storage::Mongo {
                            ""
                        } else {
                            super::workspace_storage::description(storage.mode)
                        };
                        setting_row(ui, "Workspace storage", None, description, 166.0, |ui| {
                            ui.add_enabled_ui(writable && !storage.busy, |ui| {
                                if let Some(mode) = super::workspace_storage::picker(
                                    ui,
                                    "workspace_storage",
                                    storage.mode,
                                    storage.mode != super::Storage::Mongo
                                        || collaborators.is_owner() == Some(true),
                                ) {
                                    action = Some(Action::Storage(mode));
                                }
                            });
                        });
                        if storage.mode == super::Storage::MovingToLocal {
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new(super::workspace_storage::description(storage.mode))
                                    .size(10.5)
                                    .color(colors.muted),
                            );
                        }
                    });
                    ui.add_space(22.0);
                    if storage.mode == super::Storage::Mongo {
                        section_heading(ui, "Add Collaborators");
                        ui.add_space(12.0);
                        card(colors).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            if let Some(change) =
                                collaborators.show(ui, current, writable && storage.shareable)
                            {
                                action = Some(Action::Collaborators(change));
                            }
                        });
                        ui.add_space(22.0);
                    }
                    section_heading(ui, "Manage Projects");
                    ui.add_space(12.0);
                    card(colors).show(ui, |ui| {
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
                                Some(colors.categories[project.color % colors.categories.len()]),
                                &format!(
                                    "{} · {count} {}",
                                    project.key,
                                    if count == 1 { "issue" } else { "issues" }
                                ),
                                156.0,
                                |ui| {
                                    let response = ui
                                        .add_enabled(
                                            writable,
                                            egui::Button::new(
                                                RichText::new("Delete…")
                                                    .size(10.5)
                                                    .color(colors.danger),
                                            )
                                            .fill(mix(colors.card, colors.danger, 0.06))
                                            .stroke(Stroke::new(
                                                1.0_f32,
                                                mix(colors.border, colors.danger, 0.25),
                                            ))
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
                                    .color(colors.muted),
                            );
                        }
                    });
                    ui.add_space(22.0);
                    section_heading(ui, "Cycles");
                    ui.add_space(12.0);
                    card(colors).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let cycles = state
                            .teamspaces
                            .iter()
                            .find(|team| team.id == current)
                            .map_or(0, |team| team.cycles.len());
                        let description = match cycles {
                            0 => "Plan work in dated cycles. Issues choose from this list.".into(),
                            1 => "1 cycle".to_string(),
                            n => format!("{n} cycles"),
                        };
                        setting_row(ui, "Workspace cycles", None, &description, 156.0, |ui| {
                            let response = ui.add_enabled(
                                writable,
                                egui::Button::new(RichText::new("Manage cycles…").size(10.5))
                                    .min_size(Vec2::new(116.0, 28.0)),
                            );
                            ui.interact(
                                response.rect,
                                Id::new("settings_cycles"),
                                egui::Sense::hover(),
                            );
                            if response.clicked() {
                                action = Some(Action::Cycles);
                            }
                        });
                    });
                    ui.add_space(22.0);
                    section_heading(ui, "Workspace data");
                    ui.add_space(12.0);
                    card(colors).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        setting_row(
                            ui,
                            "Delete workspace",
                            None,
                            if collaborators.is_owner() == Some(false) {
                                "Only the workspace owner can permanently delete this workspace."
                            } else if storage.mode == super::Storage::Local {
                                "Permanently removes this workspace from this computer."
                            } else {
                                "Permanently removes all workspace data from MongoDB and this Mac."
                            },
                            156.0,
                            |ui| {
                                let response = ui.add_enabled(
                                    writable
                                        && storage.mode != super::Storage::MovingToLocal
                                        && collaborators.is_owner() != Some(false),
                                    egui::Button::new(
                                        RichText::new("Delete workspace…")
                                            .size(10.5)
                                            .color(colors.danger),
                                    )
                                    .fill(mix(colors.card, colors.danger, 0.06))
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        mix(colors.border, colors.danger, 0.25),
                                    ))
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

pub fn local_storage_confirmation(
    ui: &mut egui::Ui,
    state: &Workspace,
    id: u64,
    typed: &mut String,
    focus: &mut bool,
    error: &str,
    busy: bool,
) -> Confirmation {
    confirm_delete(ui, Deletion {
        kind: "cloud workspace",
        name: state.teamspaces.iter().find(|team| team.id == id).map(|team| team.name.as_str()),
        busy,
        impact: "Keep this computer's current workspace in Local storage. Permanently delete its MongoDB database and revoke access for everyone.".into(),
    }, typed, focus, error)
}

pub fn confirmation(
    ui: &mut egui::Ui,
    state: &Workspace,
    id: u64,
    typed: &mut String,
    focus: &mut bool,
    error: &str,
    busy: bool,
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
            busy,
            name,
            impact: format!(
                "Permanently removes {projects} {} and {issues} {}, including pictures, for everyone.",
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
            busy: false,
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
    busy: bool,
}
fn confirm_delete(
    ui: &mut egui::Ui,
    target: Deletion<'_>,
    typed: &mut String,
    focus: &mut bool,
    error: &str,
) -> Confirmation {
    let colors = crate::theme::palette(ui.ctx());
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
                ui.painter()
                    .rect_filled(badge, 9, mix(colors.card, colors.danger, 0.12));
                design::draw(ui.painter(), badge.shrink(9.0), Icon::Trash, colors.danger);
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    ui.label(RichText::new(format!("Delete {kind}?")).font(design::semibold(18.0)));
                    ui.label(
                        RichText::new("Review what will be removed.")
                            .size(10.5)
                            .color(colors.muted),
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
            .fill(mix(colors.card, colors.danger, 0.035))
            .stroke(Stroke::new(
                1.0_f32,
                mix(colors.border, colors.danger, 0.15),
            ))
            .corner_radius(8)
            .inner_margin(14)
            .show(ui, |ui| {
                ui.set_width(404.0);
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.add(egui::Label::new(RichText::new(name).font(design::semibold(15.0))).wrap());
                ui.add(
                    egui::Label::new(RichText::new(&target.impact).size(11.0).color(colors.muted))
                        .wrap(),
                );
            });
        ui.add_space(12.0);
        ui.label(RichText::new(format!("Type the {kind} name to confirm")).size(11.0));
        let response = ui.add_sized(
            [432.0, 38.0],
            crate::design::text_field(
                egui::TextEdit::singleline(typed)
                    .id(Id::new(format!("delete_{kind}_name")))
                    .font(FontId::proportional(12.0))
                    .hint_text(RichText::new(name).color(colors.muted))
                    .margin(Vec2::new(11.0, 10.0)),
            ),
        );
        if *focus {
            response.request_focus();
            *focus = false;
        }
        super::feedback::error(
            ui,
            "confirmation_error",
            "Couldn’t complete this action",
            error,
        );
    });
    rule(ui);
    Frame::new()
        .inner_margin(Margin::symmetric(24, 14))
        .show(ui, |ui| {
            ui.set_width(432.0);
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let enabled = !target.busy && typed.trim() == name && target.name.is_some();
                    let response = ui.add_enabled(
                        enabled,
                        egui::Button::new(
                            RichText::new(if target.busy {
                                "Deleting…".into()
                            } else {
                                format!("Delete {kind}")
                            })
                            .color(egui::Color32::WHITE),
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
fn section_heading(ui: &mut egui::Ui, title: &str) {
    ui.add_space(8.0);
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover());
    design::hairline(ui.painter(), rect.left_center(), rect.right_center());
    ui.add_space(24.0);
    ui.label(RichText::new(title).font(design::semibold(14.0)));
}

fn setting_row(
    ui: &mut egui::Ui,
    title: &str,
    marker: Option<egui::Color32>,
    description: &str,
    control_width: f32,
    control: impl FnOnce(&mut egui::Ui),
) {
    let colors = crate::theme::palette(ui.ctx());
    ui.horizontal(|ui| {
        if let Some(color) = marker {
            super::project_mark(ui, color, 26.0);
            ui.add_space(8.0);
        }
        let text_width = (ui.available_width() - control_width).max(200.0);
        ui.allocate_ui_with_layout(
            Vec2::new(text_width, if description.is_empty() { 30.0 } else { 36.0 }),
            if description.is_empty() {
                Layout::left_to_right(Align::Center)
            } else {
                Layout::top_down(Align::Min)
            },
            |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.add(egui::Label::new(RichText::new(title).font(design::semibold(12.5))).wrap());
                if !description.is_empty() {
                    ui.add(
                        egui::Label::new(RichText::new(description).size(11.0).color(colors.muted))
                            .wrap(),
                    );
                }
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
fn card(colors: crate::theme::Palette) -> Frame {
    Frame::new()
        .fill(colors.card)
        .stroke(Stroke::new(1.0_f32, colors.border))
        .corner_radius(10)
        .inner_margin(Margin::symmetric(18, 16))
}
fn rule(ui: &mut egui::Ui) {
    let colors = crate::theme::palette(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(Vec2::new(480.0, 1.0), egui::Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0_f32, colors.border),
    );
}
