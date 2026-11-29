use eframe::egui::{self, Align2, Color32, FontId, Rect, Stroke, Vec2};

#[derive(Clone, Copy)]
pub enum Icon {
    Search,
    Compose,
    Image,
    Sidebar,
    Star,
    #[cfg(feature = "snapshots")]
    ChevronUp,
    ChevronDown,
    Board,
    List,
    Projects,
    Plus,
    Arrow,
    Person,
    Close,
    Trash,
    Calendar,
    Settings,
    Copy,
    Check,
    Document,
    Expand,
    Link,
    Filter,
    Reload,
    Alert,
    Lock,
    Eye,
    EyeOff,
}

pub fn mix(a: Color32, b: Color32, weight: f32) -> Color32 {
    let channel = |a: u8, b: u8| (a as f32 * (1.0 - weight) + b as f32 * weight) as u8;
    Color32::from_rgb(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
    )
}

pub fn draw(p: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) / 16.0;
    let point = |x: f32, y: f32| c + Vec2::new(x * s, y * s);
    let stroke = Stroke::new(1.3_f32 * s, color);
    let line = |a: [f32; 2], b: [f32; 2]| {
        let a = point(a[0], a[1]);
        let b = point(b[0], b[1]);
        p.line_segment([a, b], stroke);
        p.circle_filled(a, stroke.width / 2.0, color);
        p.circle_filled(b, stroke.width / 2.0, color);
    };
    let box_at = |x: f32, y: f32, w: f32, h: f32| {
        p.rect_stroke(
            Rect::from_min_size(point(x, y), Vec2::new(w * s, h * s)),
            egui::CornerRadius::same((1.8_f32.min(w.min(h) * 0.2) * s).round() as u8),
            stroke,
            egui::StrokeKind::Middle,
        );
    };
    let eye = || {
        for flip in [-1.0, 1.0] {
            let points = (0..=16)
                .map(|n| {
                    let x = -6.5 + 13.0 * n as f32 / 16.0;
                    let y = flip * 4.2 * (1.0 - (x / 6.5).powi(2)).sqrt();
                    point(x, y)
                })
                .collect();
            p.add(egui::Shape::line(points, stroke));
        }
        p.circle_stroke(c, 1.9 * s, stroke);
    };
    match icon {
        Icon::Lock => {
            box_at(-5.0, -1.0, 10.0, 7.0);
            let points = (0..=12)
                .map(|n| {
                    let a = std::f32::consts::PI + n as f32 / 12.0 * std::f32::consts::PI;
                    point(a.cos() * 3.2, -1.0 + a.sin() * 3.6 - 0.4)
                })
                .collect();
            p.add(egui::Shape::line(points, stroke));
            line([-3.2, -1.4], [-3.2, -1.0]);
            line([3.2, -1.4], [3.2, -1.0]);
            p.circle_filled(point(0.0, 2.5), 0.9 * s, color);
        }
        Icon::Eye => eye(),
        Icon::EyeOff => {
            eye();
            line([-5.5, 5.5], [5.5, -5.5]);
        }
        Icon::Alert => {
            p.circle_stroke(c, 6.0 * s, stroke);
            line([0.0, -3.0], [0.0, 0.5]);
            p.circle_filled(point(0.0, 3.2), 0.8 * s, color);
        }
        Icon::Reload => {
            let points = (0..=24)
                .map(|step| {
                    let angle = std::f32::consts::FRAC_PI_4
                        + step as f32 / 24.0 * std::f32::consts::PI * 1.5;
                    point(angle.cos() * 5.5, angle.sin() * 5.5)
                })
                .collect();
            p.add(egui::Shape::line(points, stroke));
            line([3.9, -3.9], [-0.5, -3.9]);
            line([3.9, -3.9], [3.9, -7.0]);
        }
        Icon::Filter => {
            line([-6.0, -4.5], [6.0, -4.5]);
            line([-4.0, 0.0], [4.0, 0.0]);
            line([-1.5, 4.5], [1.5, 4.5]);
        }
        Icon::Sidebar => {
            box_at(-6.0, -5.0, 12.0, 10.0);
            line([-2.0, -5.0], [-2.0, 5.0]);
        }
        #[cfg(feature = "snapshots")]
        Icon::ChevronUp => {
            p.add(egui::Shape::line(
                vec![point(-4.5, 2.25), point(0.0, -2.25), point(4.5, 2.25)],
                stroke,
            ));
        }
        Icon::ChevronDown => {
            p.add(egui::Shape::line(
                vec![point(-4.5, -2.25), point(0.0, 2.25), point(4.5, -2.25)],
                stroke,
            ));
        }
        Icon::Star => {
            let points = (0..10)
                .map(|n| {
                    let a = n as f32 * std::f32::consts::TAU / 10.0 - std::f32::consts::FRAC_PI_2;
                    let r = if n % 2 == 0 { 6.5 } else { 3.0 };
                    point(a.cos() * r, a.sin() * r)
                })
                .collect();
            p.add(egui::Shape::closed_line(points, stroke));
        }
        Icon::Compose => {
            // Separate the open document outline from the pencil silhouette.
            p.add(egui::Shape::line(
                vec![
                    point(-1.5, -5.0),
                    point(-5.5, -5.0),
                    point(-5.5, 5.5),
                    point(5.0, 5.5),
                    point(5.0, 1.5),
                ],
                stroke,
            ));
            p.add(egui::Shape::closed_line(
                vec![
                    point(-1.5, 1.5),
                    point(-1.0, -1.0),
                    point(4.5, -6.5),
                    point(6.5, -4.5),
                    point(1.0, 1.0),
                ],
                stroke,
            ));
            line([3.0, -5.0], [5.0, -3.0]);
        }
        Icon::Image => {
            box_at(-6.0, -6.0, 12.0, 12.0);
            p.circle_stroke(point(-2.5, -2.5), 1.0 * s, stroke);
            line([-5.0, 4.0], [1.0, -2.0]);
            line([1.0, -2.0], [6.0, 3.0]);
        }
        Icon::Search => {
            p.circle_stroke(point(-1.5, -1.5), 4.2 * s, stroke);
            line([2.0, 2.0], [6.0, 6.0]);
        }
        Icon::Board => {
            box_at(-5.0, -5.0, 4.0, 10.0);
            box_at(1.0, -5.0, 4.0, 10.0);
        }
        Icon::List => {
            line([-6.0, -4.0], [6.0, -4.0]);
            line([-6.0, 0.0], [6.0, 0.0]);
            line([-6.0, 4.0], [2.0, 4.0]);
        }
        Icon::Projects => {
            for x in [-5.5, 1.0] {
                for y in [-5.5, 1.0] {
                    box_at(x, y, 4.5, 4.5);
                }
            }
        }
        Icon::Plus => {
            line([-4.5, 0.0], [4.5, 0.0]);
            line([0.0, -4.5], [0.0, 4.5]);
        }
        Icon::Arrow => {
            line([-5.0, 0.0], [5.0, 0.0]);
            line([1.0, -4.0], [5.0, 0.0]);
            line([5.0, 0.0], [1.0, 4.0]);
        }
        Icon::Person => {
            p.circle_stroke(point(0.0, -3.0), 2.3 * s, stroke);
            let points = (0..=20)
                .map(|n| {
                    let angle = std::f32::consts::PI + n as f32 * std::f32::consts::PI / 20.0;
                    point(angle.cos() * 4.5, 5.0 + angle.sin() * 4.0)
                })
                .collect();
            p.add(egui::Shape::line(points, stroke));
        }
        Icon::Close => {
            line([-4.0, -4.0], [4.0, 4.0]);
            line([-4.0, 4.0], [4.0, -4.0]);
        }
        Icon::Trash => {
            line([-5.0, -3.5], [5.0, -3.5]);
            p.add(egui::Shape::line(
                vec![
                    point(-2.0, -3.5),
                    point(-2.0, -5.5),
                    point(2.0, -5.5),
                    point(2.0, -3.5),
                ],
                stroke,
            ));
            line([-4.0, -3.5], [-3.5, 6.0]);
            line([-3.5, 6.0], [3.5, 6.0]);
            line([3.5, 6.0], [4.0, -3.5]);
            line([-1.5, -1.0], [-1.5, 3.5]);
            line([1.5, -1.0], [1.5, 3.5]);
        }
        Icon::Copy => {
            box_at(-2.0, -2.0, 8.0, 8.0);
            line([-5.0, 3.0], [-5.0, -5.0]);
            line([-5.0, -5.0], [3.0, -5.0]);
            line([3.0, -5.0], [3.0, -3.5]);
        }
        Icon::Check => {
            line([-5.0, 0.0], [-1.5, 3.5]);
            line([-1.5, 3.5], [5.0, -3.5]);
        }
        Icon::Document => {
            p.add(egui::Shape::closed_line(
                vec![
                    point(-4.5, -6.0),
                    point(1.5, -6.0),
                    point(4.5, -3.0),
                    point(4.5, 6.0),
                    point(-4.5, 6.0),
                ],
                stroke,
            ));
            line([1.5, -6.0], [1.5, -3.0]);
            line([1.5, -3.0], [4.5, -3.0]);
            line([-2.0, 0.0], [2.0, 0.0]);
            line([-2.0, 3.0], [2.0, 3.0]);
        }
        Icon::Expand => {
            for x in [-1.0, 1.0] {
                for y in [-1.0, 1.0] {
                    line([x * 2.5, y * 5.5], [x * 5.5, y * 5.5]);
                    line([x * 5.5, y * 5.5], [x * 5.5, y * 2.5]);
                }
            }
        }
        Icon::Link => {
            box_at(-6.0, -2.5, 7.0, 5.0);
            box_at(-1.0, -2.5, 7.0, 5.0);
            line([-2.5, 0.0], [2.5, 0.0]);
        }
        Icon::Settings => {
            // A single closed gear contour avoids overlapping radial strokes at small sizes.
            let mut teeth = Vec::with_capacity(32);
            for tooth in 0..8 {
                let angle = tooth as f32 * std::f32::consts::TAU / 8.0;
                for (offset, radius) in [(-0.36, 4.8), (-0.20, 6.4), (0.20, 6.4), (0.36, 4.8)] {
                    let a = angle + offset;
                    teeth.push(point(a.cos() * radius, a.sin() * radius));
                }
            }
            p.add(egui::Shape::closed_line(teeth, stroke));
            p.circle_stroke(c, 2.0 * s, stroke);
        }
        Icon::Calendar => {
            box_at(-6.0, -4.0, 12.0, 10.0);
            line([-6.0, -1.0], [6.0, -1.0]);
            line([-3.0, -6.0], [-3.0, -2.0]);
            line([3.0, -6.0], [3.0, -2.0]);
            p.circle_filled(point(-2.0, 2.5), s, color);
        }
    }
}

pub fn icon(ui: &mut egui::Ui, glyph: Icon, color: Color32, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    draw(ui.painter(), rect, glyph, color);
}

pub fn icon_button(ui: &mut egui::Ui, glyph: Icon, label: &str) -> egui::Response {
    let (_, response) = ui.allocate_exact_size(Vec2::splat(25.0), egui::Sense::click());
    paint_icon_button(ui, response, glyph, label)
}

pub fn icon_button_with_id(
    ui: &mut egui::Ui,
    id: egui::Id,
    glyph: Icon,
    label: &str,
) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(25.0), egui::Sense::hover());
    let response = ui.interact(rect, id, egui::Sense::click());
    paint_icon_button(ui, response, glyph, label)
}

fn paint_icon_button(
    ui: &mut egui::Ui,
    response: egui::Response,
    glyph: Icon,
    label: &str,
) -> egui::Response {
    let colors = crate::theme::palette(ui.ctx());
    let rect = response.rect;
    if response.hovered() {
        ui.painter().rect_filled(rect, 6, colors.hover);
    }
    draw(
        ui.painter(),
        rect.shrink(5.0),
        glyph,
        if response.hovered() {
            colors.text
        } else {
            colors.muted
        },
    );
    super::keyboard::focus(ui, &response);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    response
        .on_hover_text(label)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("semibold".into()))
}
pub fn medium(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("medium".into()))
}

/// A quiet sentence-case heading for a group of controls or content.
pub fn section_label(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let colors = crate::theme::palette(ui.ctx());
    ui.label(
        egui::RichText::new(text)
            .font(semibold(11.5))
            .color(colors.muted),
    )
}

pub fn hairline(p: &egui::Painter, a: egui::Pos2, b: egui::Pos2) {
    let colors = crate::theme::palette(p.ctx());
    p.line_segment([a, b], Stroke::new(1.0_f32, colors.border));
}

pub fn dropdown_frame(colors: crate::theme::Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(colors.card)
        .stroke(Stroke::new(1.0_f32, mix(colors.border, colors.text, 0.05)))
        .corner_radius(10)
        .inner_margin(6)
        .shadow(egui::epaint::Shadow {
            offset: [0, 10],
            blur: 28,
            spread: 0,
            color: Color32::from_black_alpha(colors.popup_shadow),
        })
}

pub fn dropdown_style(style: &mut egui::Style, colors: crate::theme::Palette) {
    egui::containers::menu::menu_style(style);
    style.visuals.override_text_color = Some(colors.text);
    style.visuals.selection.bg_fill = mix(colors.card, colors.accent, 0.18);
    style.visuals.selection.stroke = Stroke::new(1.0_f32, colors.text);
    for state in [
        &mut style.visuals.widgets.inactive,
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
    ] {
        state.corner_radius = egui::CornerRadius::same(6);
    }
    for state in [
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
    ] {
        state.bg_fill = mix(colors.card, colors.text, 0.07);
        state.weak_bg_fill = state.bg_fill;
        state.bg_stroke = Stroke::NONE;
        state.fg_stroke.color = colors.text;
    }
    style.spacing.button_padding = Vec2::new(9.0, 6.0);
    style.spacing.item_spacing = Vec2::new(7.0, 5.0);
    style.spacing.interact_size.y = 26.0;
    style
        .text_styles
        .insert(egui::TextStyle::Body, FontId::proportional(12.0));
    style
        .text_styles
        .insert(egui::TextStyle::Button, FontId::proportional(12.0));
}

pub fn dropdown_heading(ui: &mut egui::Ui, text: &str) {
    let colors = crate::theme::palette(ui.ctx());
    ui.label(
        egui::RichText::new(text)
            .font(semibold(10.5))
            .color(colors.subtle),
    );
}

pub fn gradient(p: &egui::Painter, rect: Rect, radius: f32, top: Color32, bottom: Color32) {
    gradient_by(p, rect, radius, |pos| {
        mix(
            top,
            bottom,
            ((pos.y - rect.top()) / rect.height()).clamp(0.0, 1.0),
        )
    });
}

/// Fills a rounded rectangle with a horizontal gradient from `left` to `right`.
pub fn horizontal_gradient(
    p: &egui::Painter,
    rect: Rect,
    radius: f32,
    left: Color32,
    right: Color32,
) {
    gradient_by(p, rect, radius, |pos| {
        mix(
            left,
            right,
            ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0),
        )
    });
}

fn gradient_by(
    p: &egui::Painter,
    rect: Rect,
    radius: f32,
    color_at: impl Fn(egui::Pos2) -> Color32,
) {
    let radius = radius.min(rect.height() / 2.0).min(rect.width() / 2.0);
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.center(), color_at(rect.center()));
    for (center, start) in [
        (rect.left_top() + Vec2::splat(radius), std::f32::consts::PI),
        (
            rect.right_top() + Vec2::new(-radius, radius),
            std::f32::consts::PI * 1.5,
        ),
        (rect.right_bottom() - Vec2::splat(radius), 0.0),
        (
            rect.left_bottom() + Vec2::new(radius, -radius),
            std::f32::consts::FRAC_PI_2,
        ),
    ] {
        for step in 0..=8 {
            let a = start + step as f32 / 8.0 * std::f32::consts::FRAC_PI_2;
            let pos = center + Vec2::new(a.cos(), a.sin()) * radius;
            mesh.colored_vertex(pos, color_at(pos));
        }
    }
    let len = mesh.vertices.len() as u32 - 1;
    for n in 1..=len {
        mesh.add_triangle(0, n, if n == len { 1 } else { n + 1 });
    }
    p.add(egui::Shape::mesh(mesh));
}

pub fn color_dot(ui: &mut egui::Ui, color: Color32, size: f32) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(size + 2.0), egui::Sense::hover());
    ui.painter().rect_filled(
        Rect::from_center_size(r.center(), Vec2::splat(size)),
        (size * 0.32) as u8,
        color,
    );
}

// Reserve a full icon width instead of using the smaller fallback Command glyph.
fn shortcut_label(text: &str) -> String {
    if let Some(key) = text.strip_prefix('⌘') {
        format!("  {key}")
    } else {
        text.into()
    }
}

fn paint_command(ui: &egui::Ui, position: egui::Pos2, height: f32, color: Color32) {
    let rect = Rect::from_center_size(position, Vec2::splat(height));
    let loop_size = height / 3.0;
    let stroke = Stroke::new(1.0_f32, color);
    for corner in [
        rect.left_top(),
        rect.right_top(),
        rect.left_bottom(),
        rect.right_bottom(),
    ] {
        let center = corner.lerp(rect.center(), 1.0 / 3.0);
        ui.painter().rect_stroke(
            Rect::from_center_size(center, Vec2::splat(loop_size)),
            loop_size / 2.0,
            stroke,
            egui::StrokeKind::Inside,
        );
    }
    ui.painter().rect_stroke(
        rect.shrink(loop_size - stroke.width / 2.0),
        0,
        stroke,
        egui::StrokeKind::Middle,
    );
}

pub fn mono_pill(ui: &mut egui::Ui, text: &str, color: Color32) {
    let colors = crate::theme::palette(ui.ctx());
    let galley = ui
        .painter()
        .layout_no_wrap(shortcut_label(text), FontId::monospace(10.5), color);
    let (rect, _) =
        ui.allocate_exact_size(galley.size() + Vec2::new(12.0, 7.0), egui::Sense::hover());
    keycap(ui.painter(), rect, colors);
    ui.painter().galley(
        rect.center() - galley.size() / 2.0 - Vec2::new(0.0, 0.5),
        galley,
        color,
    );
    if text.starts_with('⌘') {
        paint_command(
            ui,
            rect.left_center() + Vec2::new(10.0, 0.0),
            10.5 * 0.73,
            color,
        );
    }
}
pub fn pill(ui: &mut egui::Ui, text: &str, color: Color32, background: Color32) {
    chip(
        ui,
        text,
        FontId::proportional(11.0),
        color,
        background,
        false,
    );
}
pub fn chip(
    ui: &mut egui::Ui,
    text: &str,
    font: FontId,
    color: Color32,
    background: Color32,
    dot: bool,
) -> Rect {
    let colors = crate::theme::palette(ui.ctx());
    let galley = ui.painter().layout_no_wrap(text.into(), font, color);
    let size = galley.size() + Vec2::new(if dot { 24.0 } else { 14.0 }, 7.0);
    let (r, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    // Chips are fully rounded so they read as tokens, distinct from square controls.
    let radius = (r.height() / 2.0).round() as u8;
    ui.painter().rect_filled(r, radius, background);
    ui.painter().rect_stroke(
        r,
        radius,
        Stroke::new(
            0.6_f32,
            if dot {
                super::mix(background, color, 0.18)
            } else {
                colors.border
            },
        ),
        egui::StrokeKind::Inside,
    );
    if dot {
        ui.painter()
            .circle_filled(r.left_center() + Vec2::new(10.0, 0.0), 2.75, color);
    }
    ui.painter().galley(
        r.left_center() + Vec2::new(if dot { 17.0 } else { 7.0 }, -galley.size().y / 2.0),
        galley,
        color,
    );
    r
}

pub fn tab(ui: &mut egui::Ui, glyph: Icon, text: &str, selected: bool) -> bool {
    let colors = crate::theme::palette(ui.ctx());
    let color = if selected { colors.text } else { colors.muted };
    let label = ui
        .painter()
        .layout_no_wrap(text.into(), FontId::proportional(12.0), color);
    let padding = 12.0;
    let icon_size = 12.0;
    let gap = 8.0;
    let width = padding * 2.0 + icon_size + gap + label.size().x;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 28.0), egui::Sense::click());
    if selected || response.hovered() {
        ui.painter().rect_filled(
            rect,
            7,
            if selected {
                super::mix(colors.card, colors.text, 0.035)
            } else {
                super::mix(colors.bg, colors.text, 0.035)
            },
        );
    }
    if selected {
        ui.painter().rect_stroke(
            rect,
            7,
            Stroke::new(1.0_f32, super::mix(colors.border, colors.text, 0.08)),
            egui::StrokeKind::Inside,
        );
        top_light(ui.painter(), rect, 7.0, colors);
    }
    draw(
        ui.painter(),
        Rect::from_center_size(
            rect.left_center() + Vec2::new(padding + icon_size / 2.0, 0.0),
            Vec2::splat(icon_size),
        ),
        glyph,
        color,
    );
    ui.painter().galley(
        rect.left_center() + Vec2::new(padding + icon_size + gap, -label.size().y / 2.0),
        label,
        color,
    );
    super::keyboard::focus(ui, &response);
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

pub fn priority(ui: &mut egui::Ui, priority: super::Priority) {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(16.0, 14.0), egui::Sense::hover());
    draw_priority(ui.painter(), rect, priority);
    response.on_hover_text(priority.label());
}

pub fn draw_priority(painter: &egui::Painter, rect: Rect, priority: super::Priority) {
    let colors = crate::theme::palette(painter.ctx());
    let active = match priority {
        super::Priority::Urgent | super::Priority::High => 3,
        super::Priority::Medium => 2,
        super::Priority::Low => 1,
        super::Priority::None => 0,
    };
    for bar in 0..4 {
        let height = 3.0 + bar as f32 * 2.0;
        let r = Rect::from_min_size(
            rect.left_bottom() + Vec2::new(bar as f32 * 3.7, -height - 2.0),
            Vec2::new(2.2, height),
        );
        painter.rect_filled(
            r,
            1,
            if bar < active {
                super::priority_color(priority, colors)
            } else {
                super::mix(colors.border, colors.text, 0.05)
            },
        );
    }
}

pub fn check(ui: &mut egui::Ui, color: Color32, size: f32) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let c = r.center();
    ui.painter()
        .circle_stroke(c, size * 0.38, Stroke::new(1.0_f32, color));
    ui.painter().add(egui::Shape::line(
        vec![
            c + Vec2::new(-2.0, 0.0),
            c + Vec2::new(-0.5, 1.5),
            c + Vec2::new(2.0, -1.5),
        ],
        Stroke::new(1.0_f32, color),
    ));
}
pub fn star(p: &egui::Painter, r: Rect, color: Color32, filled: bool) {
    if !filled {
        draw(p, r, Icon::Star, color);
        return;
    }
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(r.center(), color);
    for n in 0..10 {
        let a = n as f32 * std::f32::consts::TAU / 10.0 - std::f32::consts::FRAC_PI_2;
        let radius = r.width() * if n % 2 == 0 { 0.45 } else { 0.21 };
        mesh.colored_vertex(r.center() + Vec2::new(a.cos(), a.sin()) * radius, color);
    }
    for n in 1..=10 {
        mesh.add_triangle(0, n, if n == 10 { 1 } else { n + 1 });
    }
    p.add(egui::Shape::mesh(mesh));
}

pub fn action_button(
    ui: &mut egui::Ui,
    glyph: Icon,
    text: &str,
    shortcut: &str,
    width: f32,
) -> egui::Response {
    let colors = crate::theme::palette(ui.ctx());
    let (r, response) = ui.allocate_exact_size(Vec2::new(width, 32.0), egui::Sense::click());
    ui.painter().rect_filled(
        r,
        8,
        super::mix(
            colors.sidebar,
            colors.text,
            if response.hovered() { 0.065 } else { 0.035 },
        ),
    );
    ui.painter().rect_stroke(
        r,
        8,
        Stroke::new(1.0_f32, colors.border),
        egui::StrokeKind::Inside,
    );
    top_light(ui.painter(), r, 8.0, colors);
    draw(
        ui.painter(),
        Rect::from_center_size(
            if text.is_empty() && shortcut.is_empty() {
                r.center()
            } else {
                r.left_center() + Vec2::new(17.0, 0.0)
            },
            Vec2::splat(14.0),
        ),
        glyph,
        if text.is_empty() {
            colors.muted
        } else {
            colors.accent
        },
    );
    if !text.is_empty() {
        ui.painter().text(
            r.left_center() + Vec2::new(32.0, 0.0),
            Align2::LEFT_CENTER,
            text,
            FontId::proportional(12.0),
            colors.text,
        );
    }
    if !shortcut.is_empty() {
        let font = FontId::monospace(10.5);
        let galley = ui
            .painter()
            .layout_no_wrap(shortcut_label(shortcut), font, colors.muted);
        let key = Rect::from_center_size(
            r.right_center() - Vec2::new(9.0 + (galley.size().x + 12.0) / 2.0, 0.0),
            galley.size() + Vec2::new(12.0, 6.0),
        );
        keycap(ui.painter(), key, colors);
        if shortcut.starts_with('⌘') {
            paint_command(
                ui,
                key.left_center() + Vec2::new(10.0, 0.0),
                10.5 * 0.73,
                colors.muted,
            );
        }
        ui.painter().galley(
            key.center() - galley.size() / 2.0 - Vec2::new(0.0, 0.5),
            galley,
            colors.muted,
        );
    }
    super::keyboard::focus(ui, &response);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn filter_tab(ui: &mut egui::Ui, text: &str, dot: Option<Color32>, selected: bool) -> bool {
    let colors = crate::theme::palette(ui.ctx());
    let color = if selected { colors.text } else { colors.muted };
    let galley = ui
        .painter()
        .layout_no_wrap(text.into(), FontId::proportional(11.5), color);
    let (r, response) = ui.allocate_exact_size(
        galley.size() + Vec2::new(if dot.is_some() { 24.0 } else { 18.0 }, 10.0),
        egui::Sense::click(),
    );
    if selected || response.hovered() {
        let radius = (r.height() / 2.0).round() as u8;
        ui.painter().rect_filled(
            r,
            radius,
            super::mix(colors.bg, colors.text, if selected { 0.08 } else { 0.035 }),
        );
        if selected {
            ui.painter().rect_stroke(
                r,
                radius,
                Stroke::new(0.7_f32, super::mix(colors.border, colors.text, 0.1)),
                egui::StrokeKind::Inside,
            );
        }
    }
    if let Some(dot) = dot {
        ui.painter()
            .circle_filled(r.left_center() + Vec2::new(8.0, 0.0), 2.75, dot);
    }
    ui.painter().galley(
        r.left_center()
            + Vec2::new(
                if dot.is_some() { 16.0 } else { 9.0 },
                -galley.size().y / 2.0,
            ),
        galley,
        color,
    );
    super::keyboard::focus(ui, &response);
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}
/// A one-point highlight along a raised surface's top edge, as if lit from above.
pub fn top_light(p: &egui::Painter, rect: Rect, radius: f32, colors: crate::theme::Palette) {
    p.line_segment(
        [
            rect.left_top() + Vec2::new(radius, 0.5),
            rect.right_top() + Vec2::new(-radius, 0.5),
        ],
        Stroke::new(1.0_f32, mix(colors.border, colors.text, 0.12)),
    );
}

/// A small keycap for shortcut hints: a raised face with a darker lower lip.
pub fn keycap(p: &egui::Painter, rect: Rect, colors: crate::theme::Palette) {
    p.rect_filled(rect, 4, mix(colors.recessed, colors.border, 0.9));
    p.rect_filled(
        Rect::from_min_max(rect.min, rect.max - Vec2::new(0.0, 1.5)),
        4,
        mix(colors.card, colors.text, 0.05),
    );
    p.rect_stroke(
        rect,
        4,
        Stroke::new(0.7_f32, mix(colors.border, colors.text, 0.07)),
        egui::StrokeKind::Inside,
    );
}

/// Tackle's identifier tag: a clipped-corner label with a punched hole in the
/// project's color, so mixed-project lists stay legible at a glance.
pub fn id_tag(ui: &mut egui::Ui, text: &str, hole: Color32, size: f32) -> Rect {
    let (width, height) = id_tag_size(ui.painter(), text, size);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    id_tag_at(ui.painter(), rect.left_center(), text, hole, size)
}

fn id_tag_size(p: &egui::Painter, text: &str, size: f32) -> (f32, f32) {
    let galley = p.layout_no_wrap(text.into(), FontId::monospace(size), Color32::WHITE);
    let height = (galley.size().y + 5.0).round();
    (galley.size().x + (height * 0.42).round() + 14.0, height)
}

/// Paints an identifier tag whose left point sits at `anchor`.
pub fn id_tag_at(
    p: &egui::Painter,
    anchor: egui::Pos2,
    text: &str,
    hole: Color32,
    size: f32,
) -> Rect {
    let colors = crate::theme::palette(p.ctx());
    let (width, height) = id_tag_size(p, text, size);
    let rect = Rect::from_min_size(
        anchor - Vec2::new(0.0, height / 2.0),
        Vec2::new(width, height),
    );
    let notch = (height * 0.42).round();
    paint_id_tag(p, rect, notch, hole, colors);
    let galley = p.layout_no_wrap(text.into(), FontId::monospace(size), colors.muted);
    p.galley(
        egui::pos2(
            rect.left() + notch + 8.5,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        colors.muted,
    );
    rect
}

/// Paints only the tag silhouette, for callers that lay out their own contents.
pub fn tag_outline(p: &egui::Painter, rect: Rect, hole: Color32) -> f32 {
    let colors = crate::theme::palette(p.ctx());
    let notch = (rect.height() * 0.42).round();
    paint_id_tag(p, rect, notch, hole, colors);
    notch + 6.0
}

fn paint_id_tag(
    p: &egui::Painter,
    rect: Rect,
    notch: f32,
    hole: Color32,
    colors: crate::theme::Palette,
) {
    let r = 3.0;
    // A pointed luggage-tag silhouette; the hole is punched near the point.
    let outline = vec![
        egui::pos2(rect.left(), rect.center().y),
        egui::pos2(rect.left() + notch, rect.top()),
        egui::pos2(rect.right() - r, rect.top()),
        egui::pos2(rect.right(), rect.top() + r),
        egui::pos2(rect.right(), rect.bottom() - r),
        egui::pos2(rect.right() - r, rect.bottom()),
        egui::pos2(rect.left() + notch, rect.bottom()),
    ];
    p.add(egui::Shape::convex_polygon(
        outline,
        mix(colors.card, colors.text, 0.035),
        Stroke::new(0.8_f32, mix(colors.border, colors.text, 0.12)),
    ));
    let hole_center = egui::pos2(rect.left() + notch + 1.5, rect.center().y);
    p.circle_filled(hole_center, 2.4, mix(colors.recessed, hole, 0.25));
    p.circle_stroke(hole_center, 2.4, Stroke::new(1.1_f32, hole));
}

/// A soft elliptical light that fades to transparent at its edge.
pub fn radial_glow(p: &egui::Painter, center: egui::Pos2, radius: Vec2, color: Color32, alpha: u8) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(
        center,
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha),
    );
    for n in 0..=48 {
        let a = n as f32 * std::f32::consts::TAU / 48.0;
        mesh.colored_vertex(
            center + Vec2::new(a.cos() * radius.x, a.sin() * radius.y),
            Color32::TRANSPARENT,
        );
    }
    for n in 1..=48 {
        mesh.add_triangle(0, n, n + 1);
    }
    p.add(egui::Shape::mesh(mesh));
}
