use super::{design, design::Icon, icon, mix, project_mark};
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
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 56.0), egui::Sense::hover());
    ui.painter().text(
        heading.min,
        Align2::LEFT_TOP,
        "Projects",
        design::semibold(26.0),
        colors.text,
    );
    let percent = (done * 100).checked_div(total).unwrap_or(0);
    let summary = format!(
        "{} {} with {} {} in this workspace, {percent}% complete.",
        projects.len(),
        if projects.len() == 1 {
            "project"
        } else {
            "projects"
        },
        total,
        if total == 1 { "issue" } else { "issues" },
    );
    ui.painter().text(
        heading.min + Vec2::new(0.0, 36.0),
        Align2::LEFT_TOP,
        summary,
        FontId::proportional(13.0),
        colors.muted,
    );
    ui.add_space(22.0);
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
                        .stroke(Stroke::new(1.0_f32, mix(colors.border, colors.text, 0.02)))
                        .corner_radius(14)
                        .inner_margin(Margin::symmetric(20, 18))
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
                                    + 56.0;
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
                                            ui.label(
                                                RichText::new(format!(
                                                    "{}%",
                                                    (done * 100).checked_div(all).unwrap_or(0)
                                                ))
                                                .monospace()
                                                .size(11.5)
                                                .color(color),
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
                                    ui.add_space(4.0);
                                    let (slot, _) = ui.allocate_exact_size(
                                        Vec2::new(key_width - 28.0, 20.0),
                                        egui::Sense::hover(),
                                    );
                                    design::id_tag_at(
                                        ui.painter(),
                                        slot.left_center(),
                                        &p.key,
                                        color,
                                        11.0,
                                    );
                                });
                            });
                            ui.add_space(12.0);
                            let (bar, _) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 5.0),
                                egui::Sense::hover(),
                            );
                            ui.painter().rect_filled(bar, 3, colors.track);
                            ui.painter().rect_stroke(
                                bar,
                                3,
                                Stroke::new(0.6_f32, mix(colors.border, colors.track, 0.3)),
                                egui::StrokeKind::Inside,
                            );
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
                                    if edit.on_hover_text("Edit project details").clicked() {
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
