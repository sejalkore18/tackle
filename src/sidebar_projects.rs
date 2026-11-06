use super::nav;
use eframe::egui::{self, Id, Stroke};
use tackle::model::Workspace;

struct Drag {
    project: u64,
    workspace: u64,
}

pub(super) enum Action {
    Open(u64),
    Move { id: u64, target: u64, after: bool },
}

pub(super) fn is_dragging(ctx: &egui::Context) -> bool {
    egui::DragAndDrop::has_payload_of_type::<Drag>(ctx)
}

pub(super) fn show(
    ui: &mut egui::Ui,
    state: &Workspace,
    workspace: u64,
    selected: Option<u64>,
) -> Option<Action> {
    let colors = crate::theme::palette(ui.ctx());
    let counts = state.issue_counts_by_project();
    if (!ui.is_enabled() || !ui.input(|input| input.focused)) && is_dragging(ui.ctx()) {
        egui::DragAndDrop::clear_payload(ui.ctx());
    }
    let mut action = None;
    egui::ScrollArea::vertical()
        .id_salt("sidebar_projects")
        .max_height((ui.available_height() - 136.0).max(40.0))
        .show(ui, |ui| {
            for p in state
                .projects
                .iter()
                .filter(|p| p.teamspace_id == workspace)
            {
                let count = counts
                    .get(&p.id)
                    .map_or(0, |count| count.total - count.done);
                let row = nav(
                    ui,
                    "project",
                    &p.name,
                    selected == Some(p.id),
                    Some((colors.categories[p.color % 6], count)),
                    Some(Id::new(("sidebar_project", p.id))),
                );
                row.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::SelectableLabel,
                        row.enabled(),
                        selected == Some(p.id),
                        &p.name,
                    )
                });
                if row.clicked() {
                    action = Some(Action::Open(p.id));
                }
                if row.drag_started_by(egui::PointerButton::Primary)
                    && ui.input(|input| input.focused)
                {
                    row.dnd_set_drag_payload(Drag {
                        project: p.id,
                        workspace,
                    });
                    ui.ctx().request_repaint();
                }
                if row.dragged() && is_dragging(ui.ctx()) {
                    ui.painter().rect_stroke(
                        row.rect.shrink(1.0),
                        5,
                        Stroke::new(1.0_f32, colors.accent),
                        egui::StrokeKind::Inside,
                    );
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                }
                if row.enabled()
                    && let Some(drag) = row.dnd_hover_payload::<Drag>()
                    && drag.workspace == workspace
                    && drag.project != p.id
                    && let Some(pointer) = ui.ctx().pointer_interact_pos()
                {
                    let after = pointer.y >= row.rect.center().y;
                    let y = if after {
                        row.rect.bottom() - 1.0
                    } else {
                        row.rect.top() + 1.0
                    };
                    ui.painter().hline(
                        row.rect.x_range().shrink(5.0),
                        y,
                        Stroke::new(2.0_f32, colors.accent),
                    );
                    if ui.input(|input| input.pointer.primary_released())
                        && let Some(drag) = row.dnd_release_payload::<Drag>()
                    {
                        action = Some(Action::Move {
                            id: drag.project,
                            target: p.id,
                            after,
                        });
                    }
                }
            }
        });
    action
}
