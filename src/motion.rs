//! The prototype's CSS motion, expressed in logical points and monotonic UI time.
use eframe::egui::{self, Context, Id, LayerId, Pos2, Rect, Vec2, layers::ShapeIdx};

pub const CARD_DURATION: f64 = 0.18;
pub const WELL_DURATION: f64 = 0.20;
pub const DRAG_SCALE: f32 = 0.96;
pub const DRAG_ANGLE: f32 = -std::f32::consts::PI / 180.0;
pub const SOURCE_OPACITY: f32 = 0.35;

/// Honors the system's reduced-motion preference; only macOS exposes one here.
pub fn reduced() -> bool {
    #[cfg(target_os = "macos")]
    {
        super::window_chrome::reduce_motion()
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

/// CSS cubic-bezier(0.16, 1, 0.3, 1). Solve x first: time is not the curve parameter.
pub fn card_ease(progress: f32) -> f32 {
    cubic_bezier(progress, 0.16, 1.0, 0.3, 1.0)
}

fn cubic_bezier(progress: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    let progress = progress.clamp(0.0, 1.0);
    if progress == 0.0 || progress == 1.0 {
        return progress;
    }
    let curve = |t: f32, a: f32, b: f32| {
        let inverse = 1.0 - t;
        3.0 * inverse * inverse * t * a + 3.0 * inverse * t * t * b + t * t * t
    };
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..16 {
        let middle = (low + high) * 0.5;
        if curve(middle, x1, x2) < progress {
            low = middle;
        } else {
            high = middle;
        }
    }
    curve((low + high) * 0.5, y1, y2)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub offset: Vec2,
    pub scale: f32,
    pub angle: f32,
    pub opacity: f32,
}
impl Default for Pose {
    fn default() -> Self {
        Self {
            offset: Vec2::ZERO,
            scale: 1.0,
            angle: 0.0,
            opacity: 1.0,
        }
    }
}
impl Pose {
    pub fn drag(opacity: f32) -> Self {
        Self {
            scale: DRAG_SCALE,
            angle: DRAG_ANGLE,
            opacity,
            ..Self::default()
        }
    }
    pub fn interpolate(self, end: Self, progress: f32) -> Self {
        let lerp = |a, b| egui::lerp(a..=b, progress);
        Self {
            offset: self.offset * (1.0 - progress) + end.offset * progress,
            scale: lerp(self.scale, end.scale),
            angle: lerp(self.angle, end.angle),
            opacity: lerp(self.opacity, end.opacity),
        }
    }
}

#[derive(Clone, Copy)]
pub struct Transition {
    from: Pose,
    to: Pose,
    started: f64,
}
impl Default for Transition {
    fn default() -> Self {
        Self::new(Pose::default(), Pose::default(), 0.0)
    }
}
impl Transition {
    pub fn new(from: Pose, to: Pose, now: f64) -> Self {
        Self {
            from,
            to,
            started: now,
        }
    }
    pub fn sample(&self, now: f64) -> Pose {
        self.from.interpolate(
            self.to,
            card_ease(((now - self.started) / CARD_DURATION) as f32),
        )
    }
    pub fn target(&mut self, target: Pose, now: f64) -> Pose {
        if self.to != target {
            *self = Self::new(self.sample(now), target, now);
        }
        self.sample(now)
    }
    pub fn active(&self, now: f64) -> bool {
        self.from != self.to && now - self.started < CARD_DURATION
    }
}

/// Paint colors/shadows use the same interrupted-transition semantics as the CSS transform.
pub fn hover(ctx: &Context, id: Id, target: bool) -> f32 {
    let now = ctx.input(|input| input.time);
    let key = id.with("hover_motion");
    let mut animation = ctx
        .data_mut(|data| data.get_temp::<Transition>(key))
        .unwrap_or_default();
    let value = animation
        .target(
            Pose {
                scale: if target { 2.0 } else { 1.0 },
                ..Pose::default()
            },
            now,
        )
        .scale
        - 1.0;
    if animation.active(now) {
        ctx.request_repaint();
    }
    ctx.data_mut(|data| data.insert_temp(key, animation));
    value
}

#[derive(Clone, Copy, Default)]
pub struct WellTransition {
    from: f32,
    to: f32,
    started: f64,
}
impl WellTransition {
    fn sample(&self, now: f64) -> f32 {
        // CSS `ease`, used by the prototype's 200 ms well transition.
        let progress = cubic_bezier(
            ((now - self.started) / WELL_DURATION) as f32,
            0.25,
            0.1,
            0.25,
            1.0,
        );
        egui::lerp(self.from..=self.to, progress)
    }
    pub fn update(&mut self, hovered: bool, now: f64) -> (f32, bool) {
        let target = if hovered { 1.0 } else { 0.0 };
        if target != self.to {
            *self = Self {
                from: self.sample(now),
                to: target,
                started: now,
            };
        }
        (
            self.sample(now),
            self.from != self.to && now - self.started < WELL_DURATION,
        )
    }
}

/// Capture only this card's paint range. Layout/hit targets stay fixed while its pixels move.
/// Rotation is applied to tessellated vertices, so text, rounded edges, badges, and shadows tilt together.
pub struct PaintCapture {
    layer: LayerId,
    start: ShapeIdx,
}
impl PaintCapture {
    pub fn begin(ui: &egui::Ui) -> Self {
        let layer = ui.layer_id();
        let start = ui
            .ctx()
            .graphics_mut(|graphics| graphics.entry(layer).next_idx());
        Self { layer, start }
    }
    pub fn apply(self, ctx: &Context, rect: Rect, pose: Pose) {
        if pose == Pose::default() {
            return;
        }
        let end = ctx.graphics_mut(|graphics| graphics.entry(self.layer).next_idx());
        if pose.opacity <= 0.0 {
            ctx.graphics_mut(|graphics| {
                for index in self.start.0..end.0 {
                    graphics.entry(self.layer).reset_shape(ShapeIdx(index));
                }
            });
            return;
        }
        let transform = egui::emath::TSTransform {
            scaling: pose.scale,
            translation: rect.center().to_vec2() * (1.0 - pose.scale) + pose.offset,
        };
        if pose.angle.abs() < 0.00001 && pose.opacity == 1.0 {
            ctx.graphics_mut(|graphics| {
                let list = graphics.entry(self.layer);
                for index in self.start.0..end.0 {
                    list.mutate_shape(ShapeIdx(index), |clipped| {
                        clipped.shape.transform(transform)
                    });
                }
            });
            return;
        }
        let shapes = ctx.graphics(|graphics| {
            graphics
                .get(self.layer)
                .unwrap()
                .all_entries()
                .skip(self.start.0)
                .take(end.0 - self.start.0)
                .cloned()
                .collect()
        });
        ctx.graphics_mut(|graphics| {
            for index in self.start.0..end.0 {
                graphics.entry(self.layer).reset_shape(ShapeIdx(index));
            }
        });
        let rotation = egui::emath::Rot2::from_angle(pose.angle);
        for primitive in ctx.tessellate(shapes, ctx.pixels_per_point()) {
            if let egui::epaint::Primitive::Mesh(mut mesh) = primitive.primitive {
                for vertex in &mut mesh.vertices {
                    vertex.pos = transform_point(vertex.pos, rect.center(), pose, rotation);
                    vertex.color = vertex.color.gamma_multiply(pose.opacity);
                }
                egui::Painter::new(ctx.clone(), self.layer, primitive.clip_rect)
                    .add(egui::Shape::mesh(mesh));
            }
        }
    }
}
fn transform_point(point: Pos2, center: Pos2, pose: Pose, rotation: egui::emath::Rot2) -> Pos2 {
    center + rotation * ((point - center) * pose.scale) + pose.offset
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn css_curve_has_exact_endpoints_and_fast_non_overshooting_finish() {
        assert_eq!(card_ease(0.0), 0.0);
        assert_eq!(card_ease(1.0), 1.0);
        assert!((card_ease(0.5) - 0.97178).abs() < 0.0001);
        let values: Vec<_> = (0..=100)
            .map(|step| card_ease(step as f32 / 100.0))
            .collect();
        assert!(values.windows(2).all(|pair| pair[0] <= pair[1]));
    }
    #[test]
    fn interrupting_a_transition_continues_from_its_visible_pose() {
        let mut animation = Transition::default();
        let hover = Pose {
            offset: Vec2::new(0.0, -2.0),
            ..Pose::default()
        };
        animation.target(hover, 1.0);
        let before = animation.sample(1.04);
        assert_eq!(animation.target(Pose::drag(SOURCE_OPACITY), 1.04), before);
        assert_eq!(animation.sample(1.22), Pose::drag(SOURCE_OPACITY));
    }
}
