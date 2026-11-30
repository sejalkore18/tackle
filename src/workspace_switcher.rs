use super::{design, mix};
use eframe::egui::{self, Align2, FontId, Id, Rect, RichText, Sense, Stroke, Vec2};
use tackle::model::Workspace;

pub enum Action {
    Select(u64),
    Create,
}

pub fn show(ui: &mut egui::Ui, workspace: &Workspace, current: u64) -> Option<Action> {
    let colors = crate::theme::palette(ui.ctx());
    let active = workspace.teamspaces.iter().find(|t| t.id == current);
    let name = active.map_or("Choose workspace", |t| t.name.as_str());
    let index = workspace
        .teamspaces
        .iter()
        .position(|t| t.id == current)
        .unwrap_or(0);
    let color = colors.categories[index % colors.categories.len()];
    let (_, rect) = ui.allocate_space(Vec2::new(ui.available_width(), 48.0));
    let response = ui.interact(rect, Id::new("workspace_switch"), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            true,
            format!("Switch workspace: {name}"),
        )
    });
    let popup = egui::Popup::menu(&response).id(Id::new("workspace_menu"));
    let highlighted = response.hovered() || response.has_focus() || popup.is_open();
    ui.painter().rect_filled(
        rect,
        10,
        mix(
            colors.sidebar,
            colors.card,
            if highlighted { 1.0 } else { 0.5 },
        ),
    );
    ui.painter().rect_stroke(
        rect,
        10,
        Stroke::new(
            1.0_f32,
            if highlighted {
                mix(colors.border, colors.accent, 0.35)
            } else {
                mix(colors.sidebar, colors.border, 0.6)
            },
        ),
        egui::StrokeKind::Inside,
    );
    monogram(
        ui,
        Rect::from_center_size(rect.left_center() + Vec2::new(24.0, 0.0), Vec2::splat(30.0)),
        name,
        color,
    );
    let text_left = rect.left() + 49.0;
    name_at(
        ui,
        name,
        egui::pos2(text_left, rect.top() + 9.0),
        rect.right() - 26.0,
        12.5,
        colors.text,
    );
    ui.painter().text(
        egui::pos2(text_left, rect.top() + 26.0),
        Align2::LEFT_TOP,
        match workspace
            .projects
            .iter()
            .filter(|p| p.teamspace_id == current)
            .count()
        {
            1 => "1 project".to_owned(),
            count => format!("{count} projects"),
        },
        FontId::proportional(10.5),
        colors.muted,
    );
    let c = rect.right_center() - Vec2::new(14.0, 0.0);
    let stroke = Stroke::new(
        1.3_f32,
        if highlighted {
            colors.text
        } else {
            colors.muted
        },
    );
    // Up/down chevrons mark the control as a list selector.
    for direction in [-1.0_f32, 1.0] {
        let tip = c + Vec2::new(0.0, 5.0 * direction);
        let base = c + Vec2::new(0.0, 2.0 * direction);
        ui.painter()
            .line_segment([base + Vec2::new(-3.0, 0.0), tip], stroke);
        ui.painter()
            .line_segment([tip, base + Vec2::new(3.0, 0.0)], stroke);
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Switch workspace");

    let mut action = None;
    popup
        .width(244.0)
        .gap(6.0)
        .frame(design::dropdown_frame(colors))
        .style(move |style: &mut egui::Style| design::dropdown_style(style, colors))
        .show(|ui| {
            ui.set_width(230.0);
            ui.add_space(5.0);
            ui.horizontal(|ui| {
                ui.add_space(7.0);
                ui.label(
                    RichText::new("Your workspaces")
                        .size(10.0)
                        .color(colors.muted),
                );
            });
            ui.add_space(7.0);
            egui::ScrollArea::vertical()
                .id_salt("workspace_choices")
                .max_height(264.0)
                .show(ui, |ui| {
                    for (index, team) in workspace.teamspaces.iter().enumerate() {
                        let (_, rect) = ui.allocate_space(Vec2::new(230.0, 44.0));
                        let response = ui.interact(
                            rect,
                            Id::new(("workspace_choice", team.id)),
                            Sense::click(),
                        );
                        let selected = team.id == current;
                        response.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::WidgetType::SelectableLabel,
                                true,
                                selected,
                                &team.name,
                            )
                        });
                        if selected || response.hovered() || response.has_focus() {
                            ui.painter().rect_filled(
                                rect,
                                6,
                                if selected {
                                    mix(colors.card, colors.accent, 0.18)
                                } else {
                                    colors.card
                                },
                            );
                        }
                        monogram(
                            ui,
                            Rect::from_center_size(
                                rect.left_center() + Vec2::new(21.0, 0.0),
                                Vec2::splat(26.0),
                            ),
                            &team.name,
                            colors.categories[index % colors.categories.len()],
                        );
                        name_at(
                            ui,
                            &team.name,
                            rect.min + Vec2::new(44.0, 6.0),
                            rect.right() - 30.0,
                            11.0,
                            colors.text,
                        );
                        let count = workspace
                            .projects
                            .iter()
                            .filter(|p| p.teamspace_id == team.id)
                            .count();
                        ui.painter().text(
                            rect.min + Vec2::new(44.0, 24.0),
                            Align2::LEFT_TOP,
                            format!(
                                "{count} {}",
                                if count == 1 { "project" } else { "projects" }
                            ),
                            FontId::proportional(9.0),
                            colors.muted,
                        );
                        if selected {
                            let c = rect.right_center() - Vec2::new(16.0, 0.0);
                            ui.painter().line_segment(
                                [c + Vec2::new(-4.0, 0.0), c + Vec2::new(-1.0, 3.0)],
                                Stroke::new(1.5_f32, colors.accent),
                            );
                            ui.painter().line_segment(
                                [c + Vec2::new(-1.0, 3.0), c + Vec2::new(5.0, -3.0)],
                                Stroke::new(1.5_f32, colors.accent),
                            );
                        }
                        if response
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(&team.name)
                            .clicked()
                        {
                            action = Some(Action::Select(team.id));
                            ui.close();
                        }
                    }
                });
            ui.add_space(5.0);
            ui.separator();
            ui.add_space(3.0);
            let (_, rect) = ui.allocate_space(Vec2::new(230.0, 34.0));
            let response = ui.interact(rect, Id::new("workspace_create"), Sense::click());
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Create workspace")
            });
            if response.hovered() || response.has_focus() {
                ui.painter().rect_filled(rect, 6, colors.card);
            }
            design::draw(
                ui.painter(),
                Rect::from_center_size(
                    rect.left_center() + Vec2::new(22.0, 0.0),
                    Vec2::splat(14.0),
                ),
                design::Icon::Plus,
                colors.muted,
            );
            ui.painter().text(
                rect.left_center() + Vec2::new(44.0, 0.0),
                Align2::LEFT_CENTER,
                "Create workspace",
                FontId::proportional(10.5),
                colors.text,
            );
            if response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                action = Some(Action::Create);
                ui.close();
            }
        });
    action
}

fn monogram(ui: &egui::Ui, rect: Rect, name: &str, color: egui::Color32) {
    let colors = crate::theme::palette(ui.ctx());
    ui.painter()
        .rect_filled(rect, 7, mix(colors.sidebar, color, 0.20));
    ui.painter().rect_stroke(
        rect,
        7,
        Stroke::new(1.0_f32, mix(colors.sidebar, color, 0.35)),
        egui::StrokeKind::Inside,
    );
    let letter = name
        .trim()
        .chars()
        .next()
        .unwrap_or('W')
        .to_uppercase()
        .to_string();
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        letter,
        FontId::proportional(13.0),
        color,
    );
}
fn name_at(
    ui: &egui::Ui,
    name: &str,
    position: egui::Pos2,
    right: f32,
    size: f32,
    color: egui::Color32,
) {
    let mut job = egui::text::LayoutJob::simple(
        name.replace('\n', " "),
        FontId::proportional(size),
        color,
        (right - position.x).max(1.0),
    );
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.painter().layout_job(job);
    // Keep unusually tall glyphs inside the name row.
    ui.painter()
        .with_clip_rect(Rect::from_min_max(
            position,
            egui::pos2(right, position.y + 16.0),
        ))
        .galley(position, galley, color);
}
