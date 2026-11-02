use super::{
    ACCENT, BORDER, COLORS, MUTED, SUBTLE, TEXT, design, design::Icon, icon, project_mark,
};
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Id, Layout, Margin, RichText, Stroke, Vec2,
};
use tackle::model::Workspace;

pub fn show(ui: &mut egui::Ui, workspace: &Workspace, teamspace: u64) -> Option<u64> {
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
        ACCENT,
    );
    ui.painter().text(
        heading.min + Vec2::new(0.0, 21.0),
        Align2::LEFT_TOP,
        "Projects",
        design::semibold(24.0),
        TEXT,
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
            SUBTLE,
        );
        ui.painter().text(
            position + Vec2::new(0.0, 19.0),
            Align2::LEFT_TOP,
            value,
            design::semibold(14.0),
            if index == 2 { COLORS[1] } else { TEXT },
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
        ui.label(RichText::new("Create a project to start organizing your issues.").color(MUTED));
    }
    egui::ScrollArea::vertical().show(ui, |ui| {
        for p in projects {
            let count = counts.get(&p.id).copied().unwrap_or_default();
            let (all, done, active) = (count.total, count.done, count.active);
            let color = COLORS[p.color % 6];
            let frame = Frame::new()
                .fill(Color32::from_rgb(13, 15, 23))
                .stroke(Stroke::new(1.0_f32, BORDER))
                .corner_radius(10)
                .inner_margin(Margin::symmetric(18, 16))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 2],
                    blur: 6,
                    spread: 0,
                    color: Color32::from_black_alpha(32),
                })
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().interact_size.y = 16.0;
                    ui.horizontal(|ui| {
                        project_mark(ui, color, 32.0);
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&p.name).font(design::semibold(15.0)));
                                design::mono_pill(
                                    ui,
                                    &format!("{}%", (done * 100).checked_div(all).unwrap_or(0)),
                                    MUTED,
                                );
                            });
                            ui.add_space(2.0);
                            ui.label(RichText::new(&p.description).size(12.0).color(MUTED));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            icon(ui, Icon::Arrow, MUTED, 16.0);
                            ui.label(RichText::new(&p.key).monospace().size(12.0).color(MUTED));
                        });
                    });
                    ui.add_space(12.0);
                    let (bar, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 4.0),
                        egui::Sense::hover(),
                    );
                    ui.painter().rect_filled(bar, 3, Color32::from_rgb(5, 6, 8));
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
                                .color(MUTED),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{done} done"))
                                    .size(12.0)
                                    .color(MUTED),
                            );
                            design::color_dot(ui, COLORS[1], 6.0);
                            ui.add_space(7.0);
                            ui.label(
                                RichText::new(format!("{active} active"))
                                    .size(12.0)
                                    .color(MUTED),
                            );
                            design::color_dot(ui, COLORS[2], 6.0);
                        });
                    });
                });
            let response = ui.interact(
                frame.response.rect,
                Id::new(("project", p.id)),
                egui::Sense::click(),
            );
            super::keyboard::focus(ui, &response);
            response
                .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &p.name));
            if response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                selected = Some(p.id);
            }
            ui.add_space(10.0);
        }
    });
    selected
}
