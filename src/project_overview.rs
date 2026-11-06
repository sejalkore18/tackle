use super::{design, design::Icon, icon, project_mark};
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Id, Layout, Margin, RichText, Stroke, Vec2,
};
use tackle::model::Workspace;

pub enum Action {
    Open(u64),
    Edit(u64),
    Copy(u64),
}

pub fn show(ui: &mut egui::Ui, workspace: &Workspace, teamspace: u64) -> Option<Action> {
    let colors = crate::theme::palette(ui.ctx());
    let mut selected = None;
    let projects: Vec<_> = workspace
        .projects
        .iter()
        .filter(|p| p.teamspace_id == teamspace)
        .collect();
    let counts = workspace.issue_counts_by_project();
    let total: usize = projects
        .iter()
        .filter_map(|project| counts.get(&project.id))
        .map(|count| count.total)
        .sum();
    let done: usize = projects
        .iter()
        .filter_map(|project| counts.get(&project.id))
        .map(|count| count.done)
        .sum();
    let (heading, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 50.0), egui::Sense::hover());
    ui.painter().text(
        heading.min,
        Align2::LEFT_TOP,
        "WORKSPACE ROADMAP",
        FontId::monospace(10.5),
        colors.accent,
    );
    ui.painter().text(
        heading.min + Vec2::new(0.0, 21.0),
        Align2::LEFT_TOP,
        "Projects",
        design::semibold(24.0),
        colors.text,
    );
    for (index, (label, value)) in [
        ("Active Projects", projects.len().to_string()),
        ("Total Issues", total.to_string()),
        (
            "Completion Velocity",
            format!("{}%", (done * 100).checked_div(total).unwrap_or(0)),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let position = egui::pos2(
            heading.right() - 356.0 + index as f32 * 122.0,
            heading.top() + 14.0,
        );
        ui.painter().text(
            position,
            Align2::LEFT_TOP,
            label,
            FontId::proportional(11.5),
            colors.subtle,
        );
        ui.painter().text(
            position + Vec2::new(0.0, 19.0),
            Align2::LEFT_TOP,
            value,
            design::semibold(14.0),
            if index == 2 {
                colors.categories[1]
            } else {
                colors.text
            },
        );
        if index > 0 {
            let x = position.x - 24.0;
            design::hairline(
                ui.painter(),
                egui::pos2(x, position.y + 5.0),
                egui::pos2(x, position.y + 29.0),
            );
        }
    }
    ui.add_space(10.0);
    ui.separator();
    ui.add_space(24.0);
    if projects.is_empty() {
        ui.label(
            RichText::new("Create a project to start organizing your issues.").color(colors.muted),
        );
    }
    egui::ScrollArea::vertical().show(ui, |ui| {
        for p in projects {
            let count = counts.get(&p.id).copied().unwrap_or_default();
            let (all, done, active) = (count.total, count.done, count.active);
            let color = colors.categories[p.color % 6];
            let frame = ui.scope_builder(
                egui::UiBuilder::new()
                    .id(("project", p.id))
                    .sense(egui::Sense::click()),
                |ui| {
                    Frame::new()
                        .fill(colors.well)
                        .stroke(Stroke::new(1.0_f32, colors.border))
                        .corner_radius(10)
                        .inner_margin(Margin::symmetric(18, 16))
                        .shadow(egui::epaint::Shadow {
                            offset: [0, 2],
                            blur: 6,
                            spread: 0,
                            color: Color32::from_black_alpha(colors.project_shadow),
                        })
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.spacing_mut().interact_size.y = 16.0;
                            ui.horizontal(|ui| {
                                project_mark(ui, color, 32.0);
                                ui.add_space(8.0);
                                let key_width = ui
                                    .painter()
                                    .layout_no_wrap(
                                        p.key.clone(),
                                        FontId::monospace(12.0),
                                        colors.muted,
                                    )
                                    .size()
                                    .x
                                    + 39.0;
                                let text_width =
                                    (ui.available_width() - key_width - 12.0).max(120.0);
                                ui.allocate_ui_with_layout(
                                    Vec2::new(text_width, 36.0),
                                    Layout::top_down(Align::Min),
                                    |ui| {
                                        ui.horizontal(|ui| {
                                            ui.allocate_ui_with_layout(
                                                Vec2::new((text_width - 60.0).max(1.0), 20.0),
                                                Layout::left_to_right(Align::Center),
                                                |ui| {
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(&p.name)
                                                                .font(design::semibold(15.0)),
                                                        )
                                                        .truncate(),
                                                    )
                                                    .on_hover_text(&p.name);
                                                },
                                            );
                                            design::mono_pill(
                                                ui,
                                                &format!(
                                                    "{}%",
                                                    (done * 100).checked_div(all).unwrap_or(0)
                                                ),
                                                colors.muted,
                                            );
                                        });
                                        ui.add_space(2.0);
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&p.description)
                                                    .size(12.0)
                                                    .color(colors.muted),
                                            )
                                            .truncate(),
                                        )
                                        .on_hover_text(&p.description);
                                    },
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    icon(ui, Icon::Arrow, colors.muted, 16.0);
                                    ui.label(
                                        RichText::new(&p.key)
                                            .monospace()
                                            .size(12.0)
                                            .color(colors.muted),
                                    );
                                });
                            });
                            ui.add_space(12.0);
                            let (bar, _) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 4.0),
                                egui::Sense::hover(),
                            );
                            ui.painter().rect_filled(bar, 3, colors.track);
                            let progress = if all == 0 {
                                0.0
                            } else {
                                done as f32 / all as f32
                            };
                            if progress > 0.0 {
                                let mut fill = bar;
                                fill.max.x = fill.min.x + bar.width() * progress;
                                ui.painter().rect_filled(fill, 3, color);
                            }
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("{done} of {all} issues completed"))
                                        .size(12.0)
                                        .color(colors.muted),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let edit = ui.add(
                                        egui::Button::new("Edit").min_size(Vec2::new(48.0, 25.0)),
                                    );
                                    ui.interact(
                                        edit.rect,
                                        Id::new(("edit_project", p.id)),
                                        egui::Sense::hover(),
                                    );
                                    if edit
                                        .on_hover_text("Edit project name and description")
                                        .clicked()
                                    {
                                        selected = Some(Action::Edit(p.id));
                                    }
                                    let copy = ui.add_enabled(
                                        workspace.teamspaces.len() > 1,
                                        egui::Button::new("Copy").min_size(Vec2::new(48.0, 25.0)),
                                    );
                                    ui.interact(
                                        copy.rect,
                                        Id::new(("copy_project", p.id)),
                                        egui::Sense::hover(),
                                    );
                                    if copy
                                        .on_hover_text("Copy project to another workspace")
                                        .on_disabled_hover_text(
                                            "Create another workspace to copy this project.",
                                        )
                                        .clicked()
                                    {
                                        selected = Some(Action::Copy(p.id));
                                    }
                                    ui.add_space(12.0);
                                    ui.label(
                                        RichText::new(format!("{done} done"))
                                            .size(12.0)
                                            .color(colors.muted),
                                    );
                                    design::color_dot(ui, colors.categories[1], 6.0);
                                    ui.add_space(7.0);
                                    ui.label(
                                        RichText::new(format!("{active} active"))
                                            .size(12.0)
                                            .color(colors.muted),
                                    );
                                    design::color_dot(ui, colors.categories[2], 6.0);
                                });
                            });
                        });
                },
            );
            let response = frame.response;
            super::keyboard::focus(ui, &response);
            response
                .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &p.name));
            if response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                selected = Some(Action::Open(p.id));
            }
            ui.add_space(10.0);
        }
    });
    selected
}
