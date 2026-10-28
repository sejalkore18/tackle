use super::{
    ACCENT, BG, CARD, Issue, MUTED, Status, TEXT, design::Icon, icon_button, issue_card,
    issue_card_with_id, mix, pill, status_dot,
};
use eframe::egui::{
    self, Align, Align2, Color32, Frame, Id, Layout, Pos2, Rect, RichText, Stroke, Vec2,
};
use tackle::model::Project;

pub enum Action {
    Open(Issue),
    New(Status),
    Move {
        id: u64,
        status: Status,
        before: Option<u64>,
    },
}

#[derive(Default)]
pub struct State {
    drag: Option<Drag>,
    columns: Vec<Column>,
    viewport: Option<Rect>,
    scroll_x: f32,
    max_x: f32,
    scroll_y: [f32; 4],
    pub landed: Option<(u64, std::time::Instant)>,
}

struct Drag {
    id: u64,
    offset: Vec2,
    size: Vec2,
}
struct Column {
    status: Status,
    rect: Rect,
    viewport: Rect,
    cards: Vec<(u64, Rect)>,
    max_scroll: f32,
}
struct Target {
    status: Status,
    before: Option<u64>,
    line_y: f32,
    column: usize,
}

impl State {
    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }
    pub fn cancel(&mut self) {
        self.drag = None;
    }
    fn auto_scroll(&mut self, pointer: Pos2, dt: f32) {
        if let Some(viewport) = self.viewport
            && viewport.expand(8.0).contains(pointer)
        {
            self.scroll_x = (self.scroll_x
                + edge_speed(pointer.x, viewport.left(), viewport.right()) * dt)
                .clamp(0.0, self.max_x);
            for (index, col) in self.columns.iter().enumerate() {
                if pointer.x >= col.rect.left() && pointer.x <= col.rect.right() {
                    self.scroll_y[index] = (self.scroll_y[index]
                        + edge_speed(pointer.y, col.viewport.top(), col.viewport.bottom()) * dt)
                        .clamp(0.0, col.max_scroll);
                }
            }
        }
    }
    fn target(&self, pointer: Pos2, dragged: u64) -> Option<Target> {
        if !self.viewport?.contains(pointer) {
            return None;
        }
        for (index, col) in self.columns.iter().enumerate() {
            if !col.rect.expand2(Vec2::new(7.0, 0.0)).contains(pointer) {
                continue;
            }
            let cards: Vec<_> = col.cards.iter().filter(|(id, _)| *id != dragged).collect();
            let before = cards.iter().find(|(_, r)| pointer.y < r.center().y);
            let line_y = before.map_or_else(
                || {
                    cards
                        .last()
                        .map_or(col.viewport.top() + 10.0, |(_, r)| r.bottom() + 7.0)
                },
                |(_, r)| r.top() - 6.0,
            );
            return Some(Target {
                status: col.status,
                before: before.map(|(id, _)| *id),
                line_y,
                column: index,
            });
        }
        None
    }
}

fn edge_speed(position: f32, min: f32, max: f32) -> f32 {
    const ZONE: f32 = 42.0;
    if position < min + ZONE {
        -720.0 * ((min + ZONE - position) / ZONE).clamp(0.0, 1.0)
    } else if position > max - ZONE {
        720.0 * ((position - max + ZONE) / ZONE).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

pub fn show(
    ui: &mut egui::Ui,
    state: &mut State,
    issues: &[Issue],
    projects: &[Project],
    statuses: &[Status],
) -> Vec<Action> {
    let ctx = ui.ctx().clone();
    // egui clears the payload on Escape and at the end of the release frame.
    if state.drag.is_some() && !egui::DragAndDrop::has_payload_of_type::<u64>(&ctx) {
        state.cancel();
    }
    if !ctx.input(|i| i.focused) {
        state.cancel();
        egui::DragAndDrop::clear_payload(&ctx);
    }
    let pointer = ctx.pointer_interact_pos();
    if state.drag.is_some()
        && let Some(pointer) = pointer
    {
        state.auto_scroll(
            pointer,
            ctx.input(|i| i.unstable_dt).clamp(1.0 / 120.0, 1.0 / 15.0),
        );
        ctx.request_repaint();
    }
    let count = statuses.len() as f32;
    let width = ((ui.available_width() - 14.0 * (count - 1.0) - 8.0) / count).max(180.0);
    let height = (ui.available_height() - 12.0).max(200.0);
    let card_width = width - 14.0;
    let mut actions = Vec::new();
    let mut columns = Vec::new();
    let scroll_source = egui::scroll_area::ScrollSource {
        drag: false,
        ..Default::default()
    };
    let outer = egui::ScrollArea::horizontal()
        .id_salt("board_scroll")
        .horizontal_scroll_offset(state.scroll_x)
        .scroll_source(scroll_source)
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                for (index, status) in statuses.iter().copied().enumerate() {
                    ui.push_id(status.label(), |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(width);
                            let mut card_rects = Vec::new();
                            let mut viewport = Rect::NOTHING;
                            let mut max_scroll = 0.0;
                            let frame = Frame::new()
                                .fill(mix(BG, CARD, 0.12))
                                .corner_radius(8)
                                .inner_margin(7)
                                .show(ui, |ui| {
                                    ui.set_width(card_width);
                                    ui.set_min_height(height);
                                    ui.horizontal(|ui| {
                                        status_dot(ui, status);
                                        let heading = ui.label(
                                            RichText::new(status.label()).size(11.0).strong(),
                                        );
                                        if statuses == Status::TODAY.as_slice()
                                            && status == Status::Done
                                        {
                                            heading.on_hover_text("Issues completed today in your Mac's local timezone. Older Done issues without a recorded completion time remain on their project boards.");
                                        }

                                        pill(
                                            ui,
                                            &issues
                                                .iter()
                                                .filter(|i| i.status == status)
                                                .count()
                                                .to_string(),
                                            MUTED,
                                            mix(BG, TEXT, 0.045),
                                        );
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                if icon_button(
                                                    ui,
                                                    Icon::Plus,
                                                    "Add issue to this column",
                                                )
                                                .clicked()
                                                {
                                                    actions.push(Action::New(status));
                                                }
                                            },
                                        );
                                    });
                                    ui.add_space(9.0);
                                    let scrolling = egui::ScrollArea::vertical()
                                        .id_salt(("column", status.label()))
                                        .scroll_bar_visibility(
                                            egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                                        )
                                        .max_height(height - 43.0)
                                        .auto_shrink([false, false])
                                        .vertical_scroll_offset(state.scroll_y[index])
                                        .scroll_source(scroll_source)
                                        .show(ui, |ui| {
                                            ui.set_width(card_width);
                                            for issue in
                                                issues.iter().filter(|i| i.status == status)
                                            {
                                                let key = projects
                                                    .iter()
                                                    .find(|p| p.id == issue.project_id)
                                                    .map_or("", |p| p.key.as_str());
                                                let response = ui
                                                    .scope(|ui| {
                                                        if state
                                                            .drag
                                                            .as_ref()
                                                            .is_some_and(|d| d.id == issue.id)
                                                        {
                                                            ui.set_opacity(0.3);
                                                        }
                                                        issue_card(ui, issue, key, card_width)
                                                    })
                                                    .inner;
                                                if let Some(project) = projects
                                                    .iter()
                                                    .find(|p| p.id == issue.project_id)
                                                {
                                                    response.clone().on_hover_text(&project.name);
                                                }
                                                if response
                                                    .drag_started_by(egui::PointerButton::Primary)
                                                    && ctx.input(|i| i.focused)
                                                {
                                                    let origin = ctx
                                                        .input(|i| i.pointer.press_origin())
                                                        .unwrap_or(response.rect.center());
                                                    state.drag = Some(Drag {
                                                        id: issue.id,
                                                        offset: origin - response.rect.min,
                                                        size: response.rect.size(),
                                                    });
                                                    egui::DragAndDrop::set_payload(&ctx, issue.id);
                                                }
                                                if response.clicked() && state.drag.is_none() {
                                                    actions.push(Action::Open(issue.clone()));
                                                }
                                                if state.landed.as_ref().is_some_and(
                                                    |(id, time)| {
                                                        *id == issue.id
                                                            && time.elapsed().as_millis() < 850
                                                    },
                                                ) {
                                                    ui.painter().rect_stroke(
                                                        response.rect,
                                                        8,
                                                        Stroke::new(1.5_f32, ACCENT),
                                                        egui::StrokeKind::Inside,
                                                    );
                                                    ctx.request_repaint_after(
                                                        std::time::Duration::from_millis(850)
                                                            .saturating_sub(
                                                                state.landed.unwrap().1.elapsed(),
                                                            ),
                                                    );
                                                }
                                                card_rects.push((issue.id, response.rect));
                                                ui.add_space(5.0);
                                            }
                                        });
                                    state.scroll_y[index] = scrolling.state.offset.y;
                                    viewport = scrolling.inner_rect;
                                    max_scroll =
                                        (scrolling.content_size.y - viewport.height()).max(0.0);
                                });
                            // A hover-only parent does not compete with the card's click/drag gesture.
                            ui.interact(
                                frame.response.rect,
                                Id::new(("column_drop", status.label())),
                                egui::Sense::hover(),
                            );
                            columns.push(Column {
                                status,
                                rect: frame.response.rect,
                                viewport,
                                cards: card_rects,
                                max_scroll,
                            });
                        });
                    });
                }
            });
        });
    state.scroll_x = outer.state.offset.x;
    state.max_x = (outer.content_size.x - outer.inner_rect.width()).max(0.0);
    state.viewport = Some(outer.inner_rect.intersect(ui.clip_rect()));
    state.columns = columns;
    let target = state
        .drag
        .as_ref()
        .and_then(|d| pointer.and_then(|p| state.target(p, d.id)));
    if let Some(drag) = &state.drag {
        if let Some(target) = &target {
            let col = &state.columns[target.column];
            let painter = ui.painter().with_clip_rect(state.viewport.unwrap());
            painter.rect_filled(
                col.rect,
                8,
                Color32::from_rgba_unmultiplied(153, 143, 255, 8),
            );
            painter.rect_stroke(
                col.rect,
                8,
                Stroke::new(1.0_f32, mix(BG, ACCENT, 0.55)),
                egui::StrokeKind::Inside,
            );
            let clip = col.viewport.intersect(state.viewport.unwrap());
            let painter = painter.with_clip_rect(clip.expand(3.0));
            if col.cards.iter().all(|(id, _)| *id == drag.id) {
                let rect = Rect::from_min_size(
                    col.viewport.min + Vec2::new(1.0, 5.0),
                    Vec2::new(
                        card_width - 2.0,
                        drag.size.y.min(clip.height() - 10.0).max(30.0),
                    ),
                );
                painter.rect_stroke(
                    rect,
                    8,
                    Stroke::new(1.5_f32, ACCENT),
                    egui::StrokeKind::Inside,
                );
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    "Drop issue here",
                    egui::FontId::proportional(11.0),
                    ACCENT,
                );
            } else {
                let y = target
                    .line_y
                    .clamp(clip.top() + 3.0, clip.bottom().max(clip.top() + 6.0) - 3.0);
                painter.line_segment(
                    [
                        egui::pos2(clip.left() + 3.0, y),
                        egui::pos2(clip.right() - 3.0, y),
                    ],
                    Stroke::new(2.5_f32, ACCENT),
                );
                painter.circle_filled(egui::pos2(clip.left() + 3.0, y), 3.0, ACCENT);
            }
        }
        if ctx.input(|i| i.pointer.primary_released()) {
            if let Some(target) = &target {
                actions.push(Action::Move {
                    id: drag.id,
                    status: target.status,
                    before: target.before,
                });
            }
            state.cancel();
            egui::DragAndDrop::clear_payload(&ctx);
        } else if ctx.input(|i| !i.pointer.primary_down()) {
            state.cancel();
            egui::DragAndDrop::clear_payload(&ctx);
        } else if let Some(pointer) = pointer {
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            if let Some(issue) = issues.iter().find(|i| i.id == drag.id) {
                let key = projects
                    .iter()
                    .find(|p| p.id == issue.project_id)
                    .map_or("", |p| p.key.as_str());
                let screen = ctx.content_rect().shrink(8.0);
                let position = egui::pos2(
                    (pointer.x - drag.offset.x).clamp(
                        screen.left(),
                        (screen.right() - drag.size.x).max(screen.left()),
                    ),
                    (pointer.y - drag.offset.y).clamp(
                        screen.top(),
                        (screen.bottom() - drag.size.y - 35.0).max(screen.top()),
                    ),
                );
                egui::Area::new(Id::new("drag_preview"))
                    .order(egui::Order::Tooltip)
                    .interactable(false)
                    .fade_in(false)
                    .fixed_pos(position)
                    .show(&ctx, |ui| {
                        ui.spacing_mut().item_spacing.y = 7.0;
                        issue_card_with_id(
                            ui,
                            issue,
                            key,
                            card_width,
                            Id::new(("lifted_issue", issue.id)),
                            true,
                        );
                        Frame::new()
                            .fill(BG)
                            .corner_radius(5)
                            .inner_margin(7)
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(target.as_ref().map_or_else(
                                        || "Release outside to cancel · Esc".into(),
                                        |t| {
                                            format!(
                                                "{} · Release to drop · Esc to cancel",
                                                t.status.label()
                                            )
                                        },
                                    ))
                                    .size(9.0)
                                    .color(MUTED),
                                );
                            });
                    });
            }
        }
    }
    actions
}
