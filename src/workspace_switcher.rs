use super::{ACCENT, BORDER, CARD, COLORS, MUTED, SIDEBAR, TEXT, design, mix};
use eframe::egui::{self, Align2, FontId, Frame, Id, Rect, RichText, Sense, Stroke, Vec2};
use tackle::model::Workspace;

pub enum Action {
    Select(u64),
    Create,
}

pub fn show(ui: &mut egui::Ui, workspace: &Workspace, current: u64) -> Option<Action> {
    let active = workspace.teamspaces.iter().find(|t| t.id == current);
    let name = active.map_or("Choose workspace", |t| t.name.as_str());
    let index = workspace
        .teamspaces
        .iter()
        .position(|t| t.id == current)
        .unwrap_or(0);
    let color = COLORS[index % COLORS.len()];
    let (_, rect) = ui.allocate_space(Vec2::new(ui.available_width(), 52.0));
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
        8,
        mix(SIDEBAR, CARD, if highlighted { 1.0 } else { 0.5 }),
    );
    ui.painter().rect_stroke(
        rect,
        8,
        Stroke::new(
            1.0_f32,
            if highlighted {
                mix(BORDER, ACCENT, 0.35)
            } else {
                mix(SIDEBAR, BORDER, 0.6)
            },
        ),
        egui::StrokeKind::Inside,
    );
    monogram(
        ui,
        Rect::from_center_size(rect.left_center() + Vec2::new(25.0, 0.0), Vec2::splat(30.0)),
        name,
        color,
    );
    let text_left = rect.left() + 49.0;
    name_at(
        ui,
        name,
        egui::pos2(text_left, rect.top() + 11.0),
        rect.right() - 26.0,
        11.5,
        TEXT,
    );
    ui.painter().text(
        egui::pos2(text_left, rect.top() + 29.0),
        Align2::LEFT_TOP,
        "Workspace",
        FontId::proportional(9.0),
        MUTED,
    );
    let c = rect.right_center() - Vec2::new(14.0, 0.0);
    let stroke = Stroke::new(1.3_f32, if highlighted { TEXT } else { MUTED });
    ui.painter()
        .line_segment([c + Vec2::new(-3.0, -1.5), c + Vec2::new(0.0, 1.5)], stroke);
    ui.painter()
        .line_segment([c + Vec2::new(0.0, 1.5), c + Vec2::new(3.0, -1.5)], stroke);
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Switch workspace");

    let mut action = None;
    popup
        .width(244.0)
        .gap(6.0)
        .frame(
            Frame::new()
                .fill(SIDEBAR)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .corner_radius(10)
                .inner_margin(7)
                .shadow(egui::epaint::Shadow {
                    offset: [0, 8],
                    blur: 24,
                    spread: 0,
                    color: egui::Color32::from_black_alpha(90),
                }),
        )
        .show(|ui| {
            ui.set_width(230.0);
            ui.add_space(5.0);
            ui.horizontal(|ui| {
                ui.add_space(7.0);
                ui.label(RichText::new("Your workspaces").size(10.0).color(MUTED));
            });
            ui.add_space(7.0);
            egui::ScrollArea::vertical()
                .id_salt("workspace_choices")
                .max_height(264.0)
                .show(ui, |ui| {
                    for (index, team) in workspace.teamspaces.iter().enumerate() {
                        let (_, rect) = ui.allocate_space(Vec2::new(230.0, 48.0));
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
                                    mix(SIDEBAR, ACCENT, 0.1)
                                } else {
                                    CARD
                                },
                            );
                        }
                        monogram(
                            ui,
                            Rect::from_center_size(
                                rect.left_center() + Vec2::new(22.0, 0.0),
                                Vec2::splat(28.0),
                            ),
                            &team.name,
                            COLORS[index % COLORS.len()],
                        );
                        name_at(
                            ui,
                            &team.name,
                            rect.min + Vec2::new(44.0, 8.0),
                            rect.right() - 30.0,
                            11.0,
                            TEXT,
                        );
                        let count = workspace
                            .projects
                            .iter()
                            .filter(|p| p.teamspace_id == team.id)
                            .count();
                        ui.painter().text(
                            rect.min + Vec2::new(44.0, 26.0),
                            Align2::LEFT_TOP,
                            format!(
                                "{count} {}",
                                if count == 1 { "project" } else { "projects" }
                            ),
                            FontId::proportional(9.0),
                            MUTED,
                        );
                        if selected {
                            let c = rect.right_center() - Vec2::new(16.0, 0.0);
                            ui.painter().line_segment(
                                [c + Vec2::new(-4.0, 0.0), c + Vec2::new(-1.0, 3.0)],
                                Stroke::new(1.5_f32, ACCENT),
                            );
                            ui.painter().line_segment(
                                [c + Vec2::new(-1.0, 3.0), c + Vec2::new(5.0, -3.0)],
                                Stroke::new(1.5_f32, ACCENT),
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
                egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Create teamspace")
            });
            if response.hovered() || response.has_focus() {
                ui.painter().rect_filled(rect, 6, CARD);
            }
            design::draw(
                ui.painter(),
                Rect::from_center_size(
                    rect.left_center() + Vec2::new(22.0, 0.0),
                    Vec2::splat(14.0),
                ),
                design::Icon::Plus,
                MUTED,
            );
            ui.painter().text(
                rect.left_center() + Vec2::new(44.0, 0.0),
                Align2::LEFT_CENTER,
                "Create teamspace",
                FontId::proportional(10.5),
                TEXT,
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
    ui.painter().rect_filled(rect, 7, mix(SIDEBAR, color, 0.18));
    ui.painter().rect_stroke(
        rect,
        7,
        Stroke::new(1.0_f32, mix(SIDEBAR, color, 0.35)),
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
