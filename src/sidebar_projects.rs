use super::{
    keyboard,
    motion::{Pose, Transition},
    paint_nav,
};
use eframe::egui::{self, Id, Rect, Response, Stroke, Vec2};
use std::collections::HashMap;
use tackle::model::{Project, Workspace};

struct Drag {
    project: u64,
    workspace: u64,
    grab_y: f32,
}

struct Row<'a> {
    project: &'a Project,
    response: Response,
    count: usize,
}

#[derive(Clone, Default)]
struct Motion {
    workspace: u64,
    frame: u64,
    rows: HashMap<u64, (Transition, u64)>,
    lifted: Option<u64>,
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
    let ctx = ui.ctx().clone();
    let key = ui.make_persistent_id("project_order_motion");
    let frame = ctx.cumulative_frame_nr();
    let mut motion = ctx
        .data_mut(|data| data.remove_temp::<Motion>(key))
        .filter(|motion| motion.workspace == workspace && frame <= motion.frame.saturating_add(1))
        .unwrap_or_default();
    motion.workspace = workspace;
    motion.frame = frame;

    let focused = ui.is_enabled() && ctx.input(|input| input.focused);
    if let Some(drag) = egui::DragAndDrop::payload::<Drag>(&ctx)
        && (!focused || drag.workspace != workspace)
    {
        egui::DragAndDrop::clear_payload(&ctx);
    }

    let counts = state.issue_counts_by_project();
    let mut action = None;
    egui::ScrollArea::vertical()
        .id_salt("sidebar_projects")
        .max_height((ui.available_height() - 136.0).max(40.0))
        .show(ui, |ui| {
            let mut rows = Vec::new();
            for project in state
                .projects
                .iter()
                .filter(|p| p.teamspace_id == workspace)
            {
                let (_, rect) = ui.allocate_space(Vec2::new(ui.available_width(), 32.0));
                let response = ui
                    .interact(
                        rect,
                        Id::new(("sidebar_project", project.id)),
                        egui::Sense::click_and_drag(),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::SelectableLabel,
                        response.enabled(),
                        selected == Some(project.id),
                        &project.name,
                    )
                });
                if response.clicked() {
                    action = Some(Action::Open(project.id));
                }
                if focused
                    && response.drag_started_by(egui::PointerButton::Primary)
                    && let Some(press) = ctx.input(|input| input.pointer.press_origin())
                {
                    response.dnd_set_drag_payload(Drag {
                        project: project.id,
                        workspace,
                        grab_y: press.y - rect.top(),
                    });
                }
                let count = counts
                    .get(&project.id)
                    .map_or(0, |count| count.total - count.done);
                rows.push(Row {
                    project,
                    response,
                    count,
                });
            }

            let drag = egui::DragAndDrop::payload::<Drag>(&ctx);
            let pointer = ctx.pointer_interact_pos();
            let active = drag.as_deref().zip(pointer).and_then(|(drag, pointer)| {
                let from = rows.iter().position(|row| row.project.id == drag.project)?;
                Some((from, pointer.y - drag.grab_y))
            });
            let target = active.zip(pointer).and_then(|((from, _), pointer)| {
                rows.iter()
                    .enumerate()
                    .find(|(index, row)| {
                        *index != from && row.response.enabled() && row.response.contains_pointer()
                    })
                    .map(|(index, row)| (index, pointer.y >= row.response.rect.center().y))
            });
            let preview = active.zip(target).map(|((from, _), (index, after))| {
                let boundary = index + usize::from(after);
                (from, boundary - usize::from(from < boundary))
            });
            motion.paint(ui, &rows, selected, active, preview);

            if let Some(drag) = drag {
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                if ctx.input(|input| input.pointer.primary_released()) {
                    if let Some((index, after)) = target {
                        action = Some(Action::Move {
                            id: drag.project,
                            target: rows[index].project.id,
                            after,
                        });
                    }
                    egui::DragAndDrop::clear_payload(&ctx);
                    ctx.request_repaint();
                }
            }
        });
    ctx.data_mut(|data| data.insert_temp(key, motion));
    action
}

impl Motion {
    fn paint(
        &mut self,
        ui: &egui::Ui,
        rows: &[Row<'_>],
        selected: Option<u64>,
        active: Option<(usize, f32)>,
        preview: Option<(usize, usize)>,
    ) {
        let Some(first) = rows.first() else {
            self.rows.clear();
            self.lifted = None;
            return;
        };
        let origin = first.response.rect.top();
        let now = ui.input(|input| input.time);
        let colors = crate::theme::palette(ui.ctx());
        // Track positions relative to the list so scrolling does not restart transitions.
        if let Some((from, _)) = active {
            self.lifted = Some(rows[from].project.id);
        }
        let mut lifted_row = None;
        for (index, row) in rows.iter().enumerate() {
            let id = row.project.id;
            let rect = row.response.rect;
            let at = |top| Pose {
                offset: Vec2::new(0.0, top - origin),
                ..Pose::default()
            };
            let saved = at(rect.top());
            let (transition, seen) = self
                .rows
                .entry(id)
                .or_insert_with(|| (Transition::new(saved, saved, now), self.frame));
            *seen = self.frame;
            let pose = if let Some((from, top)) = active
                && index == from
            {
                let clip = ui.clip_rect();
                let floating =
                    at(top.clamp(clip.top(), (clip.bottom() - rect.height()).max(clip.top())));
                *transition = Transition::new(floating, floating, now);
                floating
            } else {
                let slot = preview.map_or(index, |(from, to)| {
                    if from < index && index <= to {
                        index - 1
                    } else if to <= index && index < from {
                        index + 1
                    } else {
                        index
                    }
                });
                transition.target(at(rows[slot].response.rect.top()), now)
            };
            let animating = transition.active(now);
            if animating {
                ui.ctx().request_repaint();
            }
            let painted = rect.translate(Vec2::new(0.0, origin + pose.offset.y - rect.top()));
            if self.lifted == Some(id) && (active.is_some() || animating) {
                lifted_row = Some((row, painted));
            } else {
                row.paint(ui, painted, selected, false);
            }
        }
        self.rows.retain(|_, (_, seen)| *seen == self.frame);
        if let Some((_, to)) = preview {
            let gap = rows[to].response.rect;
            ui.painter().hline(
                gap.x_range().shrink(5.0),
                gap.top() + 1.0,
                Stroke::new(2.0_f32, colors.accent),
            );
        }
        if let Some((row, rect)) = lifted_row {
            row.paint(ui, rect, selected, true);
            ui.painter().rect_stroke(
                rect.shrink(1.0),
                5,
                Stroke::new(1.0_f32, colors.accent),
                egui::StrokeKind::Inside,
            );
        } else {
            self.lifted = None;
        }
    }
}

impl Row<'_> {
    fn paint(&self, ui: &egui::Ui, rect: Rect, selected: Option<u64>, lifted: bool) {
        if ui.is_rect_visible(rect) {
            let colors = crate::theme::palette(ui.ctx());
            paint_nav(
                ui,
                "project",
                &self.project.name,
                selected == Some(self.project.id),
                Some((colors.categories[self.project.color % 6], self.count)),
                rect,
                lifted || self.response.hovered(),
            );
        }
        keyboard::focus_at(ui, &self.response, rect);
    }
}

#[cfg(feature = "snapshots")]
pub(super) fn snapshot_input(
    ctx: &egui::Context,
    input: &mut egui::RawInput,
    state: &Workspace,
    workspace: u64,
    frame: usize,
    cancel: bool,
) {
    input.focused = true;
    input.time = Some(frame as f64 / 60.0);
    let mut projects = state
        .projects
        .iter()
        .filter(|p| p.teamspace_id == workspace);
    let (Some(first), Some(last)) = (projects.next(), projects.next_back()) else {
        return;
    };
    let row = |project: &Project| {
        ctx.read_response(Id::new(("sidebar_project", project.id)))
            .map(|row| row.rect.center())
    };
    let (Some(start), Some(end)) = (row(first), row(last)) else {
        return;
    };
    let destination = end + Vec2::new(0.0, 8.0);
    match frame {
        4 => {
            input.events.push(egui::Event::PointerMoved(start));
            input.events.push(egui::Event::PointerButton {
                pos: start,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            });
        }
        5..=16 => input.events.push(egui::Event::PointerMoved(
            start.lerp(destination, (frame - 4) as f32 / 12.0),
        )),
        28 if std::env::var_os("TACKLE_SNAPSHOT_SEQUENCE").is_some() => {
            let pos = if cancel {
                destination + Vec2::new(250.0, 0.0)
            } else {
                destination
            };
            input.events.push(egui::Event::PointerMoved(pos));
            input.events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            });
        }
        _ => {}
    }
}
