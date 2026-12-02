use super::{
    Issue, IssueAction as Action, Status, design,
    design::Icon,
    icon_button, issue_card, issue_card_with_id, mix,
    motion::{self, PaintCapture, Pose, Transition, WellTransition},
    status_color, status_dot,
};
use eframe::egui::{self, Align, Align2, Frame, Id, Layout, Pos2, Rect, RichText, Stroke, Vec2};
use std::collections::HashMap;
use tackle::model::Project;

#[derive(Default)]
pub struct State {
    drag: Option<Drag>,
    settling: Option<Settle>,
    columns: Vec<Column>,
    viewport: Option<Rect>,
    scroll_x: f32,
    max_x: f32,
    scroll_y: [f32; 4],
    poses: HashMap<u64, Transition>,
    rects: HashMap<u64, Rect>,
    reflow: HashMap<u64, (Vec2, f64)>,
    animate_layout: bool,
    wells: [WellTransition; 4],
    now: f64,
}
struct Drag {
    id: u64,
    offset: Vec2,
    size: Vec2,
    started: f64,
    preview: Rect,
    pose: Pose,
}
struct Settle {
    id: u64,
    from: Rect,
    pose: Pose,
    to: Option<Rect>,
    started: f64,
    pending_save: bool,
}
struct Column {
    status: Status,
    rect: Rect,
    viewport: Rect,
    cards: Vec<(u64, Rect)>,
    max_scroll: f32,
    highlight: (egui::LayerId, egui::layers::ShapeIdx),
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
        self.settling = None;
        self.reflow.clear();
        self.poses.clear();
        self.animate_layout = false;
        self.wells = [WellTransition::default(); 4];
    }
    /// Called only after the repository accepted or rejected the move. Paint never commits data.
    pub fn finish_drop(&mut self, saved: bool) {
        if let Some(settle) = &mut self.settling {
            settle.pending_save = false;
            settle.to = None; // Resolve the actual saved slot on the following layout pass.
            self.animate_layout = saved;
        }
    }
    #[cfg(test)]
    pub fn is_settling(&self) -> bool {
        self.settling.is_some()
    }
    fn release(&mut self, pending_save: bool) {
        if let Some(drag) = self.drag.take() {
            self.settling = Some(Settle {
                id: drag.id,
                from: drag.preview,
                pose: drag.pose,
                to: if pending_save {
                    None
                } else {
                    self.rects.get(&drag.id).copied()
                },
                started: self.now,
                pending_save,
            });
        }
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
            let before = cards.iter().find(|(_, rect)| pointer.y < rect.center().y);
            let line_y = before.map_or_else(
                || {
                    cards
                        .last()
                        .map_or(col.viewport.top() + 10.0, |(_, rect)| rect.bottom() + 5.0)
                },
                |(_, rect)| rect.top() - 5.0,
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
    fn card_pose(&mut self, response: &egui::Response, id: u64) -> Pose {
        let dragged = self.drag.as_ref().is_some_and(|drag| drag.id == id);
        let settling = self.settling.as_ref().is_some_and(|settle| settle.id == id);
        if let Some(settle) = &mut self.settling
            && settle.id == id
            && !settle.pending_save
        {
            settle.to = Some(response.rect);
        }
        if self.animate_layout
            && !settling
            && let Some(previous) = self.rects.get(&id)
        {
            let offset = previous.min - response.rect.min;
            if offset.length_sq() > 0.25 {
                self.reflow.insert(id, (offset, self.now));
            }
        }
        let target = if dragged {
            Pose::drag(motion::SOURCE_OPACITY)
        } else if self.drag.is_none() && response.is_pointer_button_down_on() {
            Pose {
                scale: 0.995,
                ..Pose::default()
            }
        } else if self.drag.is_none() && response.hovered() {
            Pose {
                offset: Vec2::new(0.0, -2.0),
                ..Pose::default()
            }
        } else {
            Pose::default()
        };
        let transition = self.poses.entry(id).or_default();
        let mut pose = transition.target(target, self.now);
        if transition.active(self.now) {
            response.ctx.request_repaint();
        }
        // Opacity is immediate in the prototype; only transform, border, fill and shadow transition.
        pose.opacity = if settling {
            0.0
        } else if dragged {
            motion::SOURCE_OPACITY
        } else {
            1.0
        };
        if let Some((offset, started)) = self.reflow.get(&id) {
            let progress = motion::card_ease(((self.now - started) / motion::CARD_DURATION) as f32);
            pose.offset += *offset * (1.0 - progress);
            if progress < 1.0 {
                response.ctx.request_repaint();
            }
        }
        pose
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
    issues: &[&Issue],
    projects: &[Project],
    statuses: &[Status],
    filters: Option<&crate::issue_filters::Columns<'_>>,
) -> Vec<Action> {
    let colors = crate::theme::palette(ui.ctx());
    let ctx = ui.ctx().clone();
    state.now = ctx.input(|input| input.time);
    if !ctx.input(|input| input.focused) {
        state.cancel();
        egui::DragAndDrop::clear_payload(&ctx);
    } else if state.drag.is_some() && !egui::DragAndDrop::has_payload_of_type::<u64>(&ctx) {
        // Escape clears egui's payload before this pass. Return the card without writing a move.
        state.release(false);
    }
    let pointer = ctx.pointer_interact_pos();
    if state.drag.is_some()
        && let Some(pointer) = pointer
    {
        state.auto_scroll(
            pointer,
            ctx.input(|input| input.unstable_dt)
                .clamp(1.0 / 120.0, 1.0 / 15.0),
        );
        ctx.request_repaint();
    }
    let count = statuses.len() as f32;
    let width = ((ui.available_width() - 14.0 * (count - 1.0) - 2.0) / count).max(180.0);
    let height = (ui.available_height() - 24.0).max(200.0);
    let mut actions = Vec::new();
    let scroll_source = egui::scroll_area::ScrollSource {
        drag: false,
        ..Default::default()
    };
    let outer = egui::ScrollArea::horizontal()
        .id_salt("board_scroll")
        .horizontal_scroll_offset(state.scroll_x)
        .scroll_source(scroll_source)
        .show(ui, |ui| {
            let mut columns = Vec::new();
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                for (index, status) in statuses.iter().copied().enumerate() {
                    let column = ui
                        .push_id(status.label(), |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(width);
                                column(
                                    ui,
                                    state,
                                    issues,
                                    projects,
                                    status,
                                    index,
                                    width,
                                    height,
                                    scroll_source,
                                    statuses == Status::TODAY.as_slice(),
                                    filters,
                                    &mut actions,
                                )
                            })
                            .inner
                        })
                        .inner;
                    columns.push(column);
                }
            });
            columns
        });
    state.scroll_x = outer.state.offset.x;
    state.max_x = (outer.content_size.x - outer.inner_rect.width()).max(0.0);
    state.viewport = Some(outer.inner_rect.intersect(ui.clip_rect()));
    state.columns = outer.inner;
    state.rects = state
        .columns
        .iter()
        .flat_map(|col| col.cards.iter().copied())
        .collect();
    state.animate_layout = false;
    state.reflow.retain(|id, (_, started)| {
        state.rects.contains_key(id) && state.now - *started < motion::CARD_DURATION
    });
    state.poses.retain(|id, _| state.rects.contains_key(id));
    let target = state
        .drag
        .as_ref()
        .and_then(|drag| pointer.and_then(|pointer| state.target(pointer, drag.id)));
    for (index, col) in state.columns.iter().enumerate() {
        let (amount, active) = state.wells[index].update(
            target.as_ref().is_some_and(|target| target.column == index),
            state.now,
        );
        if active {
            ctx.request_repaint();
        }
        if amount > 0.0 {
            let mut fill = egui::epaint::RectShape::filled(
                col.rect,
                12,
                colors.primary.gamma_multiply(14.0 * amount / 255.0),
            );
            fill.stroke = Stroke::new(1.0_f32, colors.accent.gamma_multiply(89.0 * amount / 255.0));
            fill.stroke_kind = egui::StrokeKind::Inside;
            ctx.graphics_mut(|graphics| {
                graphics.entry(col.highlight.0).set(
                    col.highlight.1,
                    state.viewport.unwrap(),
                    egui::Shape::Rect(fill),
                )
            });
        }
    }
    if let Some(target) = &target {
        let clip = state.columns[target.column]
            .viewport
            .intersect(state.viewport.unwrap());
        if clip.height() >= 6.0 {
            let y = target.line_y.clamp(clip.top() + 3.0, clip.bottom() - 3.0);
            let painter = ui.painter().with_clip_rect(clip.expand(3.0));
            painter.line_segment(
                [
                    egui::pos2(clip.left() + 3.0, y),
                    egui::pos2(clip.right() - 3.0, y),
                ],
                Stroke::new(2.0_f32, colors.accent),
            );
            painter.circle_filled(egui::pos2(clip.left() + 3.0, y), 2.5, colors.accent);
        }
    }
    if let Some(drag) = &mut state.drag {
        if let Some(pointer) = pointer {
            let screen = ctx.content_rect().shrink(8.0);
            let position = egui::pos2(
                (pointer.x - drag.offset.x).clamp(
                    screen.left(),
                    (screen.right() - drag.size.x).max(screen.left()),
                ),
                (pointer.y - drag.offset.y).clamp(
                    screen.top(),
                    (screen.bottom() - drag.size.y).max(screen.top()),
                ),
            );
            drag.preview = Rect::from_min_size(position, drag.size);
            drag.pose = Pose::default().interpolate(
                Pose::drag(0.85),
                motion::card_ease(((state.now - drag.started) / motion::CARD_DURATION) as f32),
            );
            floating(
                &ctx,
                issues,
                projects,
                drag.id,
                drag.preview,
                drag.pose,
                1.0,
            );
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        let released = ctx.input(|input| input.pointer.primary_released());
        if released || ctx.input(|input| !input.pointer.primary_down()) {
            if released && let Some(target) = target {
                actions.push(Action::Move {
                    id: drag.id,
                    status: target.status,
                    before: target.before,
                });
                state.release(true);
            } else {
                state.release(false);
            }
            egui::DragAndDrop::clear_payload(&ctx);
            ctx.request_repaint();
        }
    } else if let Some(settle) = &state.settling {
        if let Some(to) = settle.to {
            let progress =
                motion::card_ease(((state.now - settle.started) / motion::CARD_DURATION) as f32);
            let rect = Rect::from_min_max(
                settle.from.min.lerp(to.min, progress),
                settle.from.max.lerp(to.max, progress),
            );
            floating(
                &ctx,
                issues,
                projects,
                settle.id,
                rect,
                settle.pose.interpolate(Pose::default(), progress),
                1.0 - progress,
            );
            ctx.request_repaint();
            if progress >= 1.0 {
                state.settling = None;
            }
        } else if state.now - settle.started > 0.5 {
            // A filtered/removed card cannot leave an invisible animation running forever.
            state.settling = None;
            ctx.request_repaint();
        } else {
            ctx.request_repaint();
        }
    }
    actions
}

#[allow(clippy::too_many_arguments)]
fn column(
    ui: &mut egui::Ui,
    state: &mut State,
    issues: &[&Issue],
    projects: &[Project],
    status: Status,
    index: usize,
    width: f32,
    height: f32,
    scroll_source: egui::scroll_area::ScrollSource,
    today: bool,
    filters: Option<&crate::issue_filters::Columns<'_>>,
    actions: &mut Vec<Action>,
) -> Column {
    let colors = crate::theme::palette(ui.ctx());
    let ctx = ui.ctx().clone();
    let content_width = width - 26.0;
    let mut cards = Vec::new();
    let mut viewport = Rect::NOTHING;
    let mut max_scroll = 0.0;
    let mut highlight = None;
    let color = status_color(status, colors);
    let frame = Frame::new()
        .fill(colors.well)
        .stroke(Stroke::new(1.0_f32, mix(colors.border, colors.well, 0.35)))
        .corner_radius(14)
        .inner_margin(12)
        .show(ui, |ui| {
            ui.set_width(content_width);
            ui.set_min_height(height);
            highlight = Some((ui.layer_id(), ui.painter().add(egui::Shape::Noop)));
            // A lane is lit only by its status: a short stroke at the top edge.
            let lane = ui.max_rect().expand(12.0);
            ui.painter().line_segment(
                [
                    lane.left_top() + Vec2::new(18.0, 0.5),
                    lane.left_top() + Vec2::new(46.0, 0.5),
                ],
                Stroke::new(2.0_f32, mix(colors.well, color, 0.85)),
            );
            ui.add_space(2.0);
            ui.allocate_ui_with_layout(
                Vec2::new(content_width, 36.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.add_space(4.0);
                    status_dot(ui, status);
                    ui.add_space(1.0);
                    let heading =
                        ui.label(RichText::new(status.label()).font(design::semibold(13.5)));
                    if today && status == Status::Done {
                        heading
                            .on_hover_text("Issues completed today in your Mac's local timezone.");
                    }
                    ui.label(
                        RichText::new(
                            issues
                                .iter()
                                .filter(|issue| issue.status == status)
                                .count()
                                .to_string(),
                        )
                        .monospace()
                        .size(11.5)
                        .color(colors.subtle),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, Icon::Plus, "Add issue to this column").clicked() {
                            actions.push(Action::New(status));
                        }
                    });
                },
            );
            if let Some(filters) = filters {
                let visible = issues.iter().filter(|issue| issue.status == status).count();
                if let Some(filter) = filters.control(ui, status, visible) {
                    actions.push(Action::ColumnFilter {
                        status,
                        filter: Box::new(filter),
                    });
                }
                ui.add_space(4.0);
            }
            ui.add_space(8.0);
            let scrolling = egui::ScrollArea::vertical()
                .id_salt(("column", status.label()))
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                .max_height(height - if filters.is_some() { 96.0 } else { 64.0 })
                .auto_shrink([false, false])
                .vertical_scroll_offset(state.scroll_y[index])
                .scroll_source(scroll_source)
                .show(ui, |ui| {
                    for issue in issues.iter().filter(|issue| issue.status == status) {
                        let project = projects
                            .iter()
                            .find(|project| project.id == issue.project_id);
                        let capture = PaintCapture::begin(ui);
                        let response = issue_card(ui, issue, project, ui.available_width());
                        if response.drag_started_by(egui::PointerButton::Primary)
                            && ctx.input(|input| input.focused)
                        {
                            let origin = ctx
                                .input(|input| input.pointer.press_origin())
                                .unwrap_or(response.rect.center());
                            state.settling = None;
                            state.reflow.clear();
                            state.drag = Some(Drag {
                                id: issue.id,
                                offset: origin - response.rect.min,
                                size: response.rect.size(),
                                started: state.now,
                                preview: response.rect,
                                pose: Pose::default(),
                            });
                            egui::DragAndDrop::set_payload(&ctx, issue.id);
                        }
                        if response.clicked() && state.drag.is_none() {
                            actions.push(Action::Open(Box::new((**issue).clone())));
                        }
                        let pose = state.card_pose(&response, issue.id);
                        capture.apply(&ctx, response.rect, pose);
                        // Suppress project tooltips during a drag: the prototype shows only the moving card.
                        if state.drag.is_none()
                            && state.settling.is_none()
                            && let Some(project) = projects
                                .iter()
                                .find(|project| project.id == issue.project_id)
                        {
                            response.clone().on_hover_text(&project.name);
                        }
                        cards.push((issue.id, response.rect));
                        ui.add_space(10.0);
                    }
                    // Like the web lane, a quiet add row follows the last card. It stays
                    // out of the way while a card is being dragged.
                    if state.drag.is_none() && add_row(ui, status) {
                        actions.push(Action::New(status));
                    }
                });
            state.scroll_y[index] = scrolling.state.offset.y;
            viewport = scrolling.inner_rect;
            max_scroll = (scrolling.content_size.y - viewport.height()).max(0.0);
        });
    ui.interact(
        frame.response.rect,
        Id::new(("column_drop", status.label())),
        egui::Sense::hover(),
    );
    Column {
        status,
        rect: frame.response.rect,
        viewport,
        cards,
        max_scroll,
        highlight: highlight.unwrap(),
    }
}
fn floating(
    ctx: &egui::Context,
    issues: &[&Issue],
    projects: &[Project],
    id: u64,
    rect: Rect,
    pose: Pose,
    lift: f32,
) {
    let Some(issue) = issues.iter().find(|issue| issue.id == id) else {
        return;
    };
    let project = projects
        .iter()
        .find(|project| project.id == issue.project_id);
    egui::Area::new(Id::new("drag_preview"))
        // A cancelled card can return to a slot outside the scrolled viewport.
        // Do not let Area clamp that flight back onto the screen.
        .constrain(false)
        .order(egui::Order::Tooltip)
        .interactable(false)
        .fade_in(false)
        .fixed_pos(rect.min)
        .show(ctx, |ui| {
            let capture = PaintCapture::begin(ui);
            let response = issue_card_with_id(
                ui,
                issue,
                project,
                rect.width(),
                Id::new(("lifted_issue", id)),
                Some(lift),
            );
            capture.apply(ctx, response.rect, pose);
        });
}

/// A quiet "New issue" row at the end of a lane: 32 points high, subtle 12-point
/// text with a plus glyph, brightening on hover or focus.
fn add_row(ui: &mut egui::Ui, status: Status) -> bool {
    let colors = crate::theme::palette(ui.ctx());
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), egui::Sense::hover());
    let response = ui.interact(
        rect,
        Id::new(("lane_add", status.label())),
        egui::Sense::click(),
    );
    let lit = response.hovered() || response.has_focus();
    if lit {
        ui.painter()
            .rect_filled(rect, 7, mix(colors.well, colors.text, 0.035));
    }
    let color = if lit { colors.text } else { colors.subtle };
    design::draw(
        ui.painter(),
        Rect::from_center_size(rect.left_center() + Vec2::new(10.0, 0.0), Vec2::splat(12.0)),
        Icon::Plus,
        color,
    );
    ui.painter().text(
        rect.left_center() + Vec2::new(22.0, 0.0),
        Align2::LEFT_CENTER,
        "New issue",
        egui::FontId::proportional(12.0),
        color,
    );
    crate::keyboard::focus(ui, &response);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            true,
            format!("New issue in {}", status.label()),
        )
    });
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}
