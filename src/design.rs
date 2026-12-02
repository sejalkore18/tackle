use eframe::egui::{self, Align2, Color32, FontId, Rect, Stroke, Vec2, emath::GuiRounding};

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
    // Keyboard symbols, drawn as vectors so every keycap uses one stroke style.
    Command,
    Option,
    Shift,
    Return,
    KeyUp,
    KeyDown,
    KeyLeft,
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
    use std::f32::consts::{FRAC_PI_2, PI, TAU};
    // Icons use a 16-point grid centered on the rect, with round caps and joins.
    let c = rect.center();
    let s = rect.width().min(rect.height()) / 16.0;
    let width = 1.35 * s;
    let stroke = Stroke::new(width, color);
    let point = |x: f32, y: f32| c + Vec2::new(x * s, y * s);
    let dots = |points: &[egui::Pos2]| {
        for point in points {
            p.circle_filled(*point, width / 2.0, color);
        }
    };
    let path = |points: &[[f32; 2]]| {
        let points: Vec<_> = points.iter().map(|[x, y]| point(*x, *y)).collect();
        dots(&points);
        p.add(egui::Shape::line(points, stroke));
    };
    let closed = |points: &[[f32; 2]]| {
        let points: Vec<_> = points.iter().map(|[x, y]| point(*x, *y)).collect();
        dots(&points);
        p.add(egui::Shape::closed_line(points, stroke));
    };
    let arc = |cx: f32, cy: f32, r: f32, from: f32, to: f32| -> Vec<[f32; 2]> {
        let steps = ((to - from).abs() / TAU * 40.0).ceil().max(4.0) as usize;
        (0..=steps)
            .map(|n| {
                let a = from + (to - from) * n as f32 / steps as f32;
                [cx + a.cos() * r, cy + a.sin() * r]
            })
            .collect()
    };
    let circle = |x: f32, y: f32, r: f32| p.circle_stroke(point(x, y), r * s, stroke);
    let rounded = |x: f32, y: f32, w: f32, h: f32, r: f32| {
        p.rect_stroke(
            Rect::from_min_size(point(x, y), Vec2::new(w * s, h * s)),
            egui::CornerRadius::same((r * s).round() as u8),
            stroke,
            egui::StrokeKind::Middle,
        );
    };
    let arrow = |dx: f32, dy: f32| {
        // A straight shaft with a chevron head, pointing along (dx, dy).
        let (nx, ny) = (-dy, dx);
        path(&[[-5.5 * dx, -5.5 * dy], [5.5 * dx, 5.5 * dy]]);
        path(&[
            [1.5 * dx + 4.0 * nx, 1.5 * dy + 4.0 * ny],
            [5.5 * dx, 5.5 * dy],
            [1.5 * dx - 4.0 * nx, 1.5 * dy - 4.0 * ny],
        ]);
    };
    let eye = || {
        let edge = (3.6_f32 / 7.6).asin();
        let mut top = arc(0.0, 3.6, 7.6, PI + edge, TAU - edge);
        let mut bottom = arc(0.0, -3.6, 7.6, edge, PI - edge);
        top.append(&mut bottom);
        closed(&top);
        circle(0.0, 0.0, 2.0);
    };
    match icon {
        Icon::Search => {
            circle(-1.0, -1.0, 4.6);
            path(&[[2.4, 2.4], [6.0, 6.0]]);
        }
        Icon::Compose => {
            path(&[
                [-0.5, -5.5],
                [-4.0, -5.5],
                [-5.5, -4.0],
                [-5.5, 4.0],
                [-4.0, 5.5],
                [4.0, 5.5],
                [5.5, 4.0],
                [5.5, 0.5],
            ]);
            closed(&[
                [-1.5, 2.0],
                [-1.0, -0.5],
                [4.5, -6.0],
                [6.5, -4.0],
                [1.0, 1.5],
            ]);
        }
        Icon::Image => {
            rounded(-6.0, -5.5, 12.0, 11.0, 2.0);
            circle(-2.3, -2.0, 1.2);
            path(&[[-6.0, 4.0], [-1.0, -0.5], [2.0, 2.2]]);
            path(&[[0.6, 1.0], [2.8, -1.0], [6.0, 2.0]]);
        }
        Icon::Sidebar => {
            rounded(-6.5, -5.5, 13.0, 11.0, 2.0);
            path(&[[-2.0, -5.5], [-2.0, 5.5]]);
        }
        Icon::Star => {
            let points: Vec<_> = (0..10)
                .map(|n| {
                    let a = n as f32 * TAU / 10.0 - FRAC_PI_2;
                    let r = if n % 2 == 0 { 6.5 } else { 3.0 };
                    [a.cos() * r, a.sin() * r + 0.5]
                })
                .collect();
            closed(&points);
        }
        #[cfg(feature = "snapshots")]
        Icon::ChevronUp => path(&[[-4.5, 2.25], [0.0, -2.25], [4.5, 2.25]]),
        Icon::ChevronDown => path(&[[-4.5, -2.25], [0.0, 2.25], [4.5, -2.25]]),
        Icon::Board => {
            rounded(-5.75, -5.5, 4.75, 11.0, 1.5);
            rounded(1.0, -5.5, 4.75, 11.0, 1.5);
        }
        Icon::List => {
            path(&[[-6.0, -4.0], [6.0, -4.0]]);
            path(&[[-6.0, 0.0], [6.0, 0.0]]);
            path(&[[-6.0, 4.0], [2.0, 4.0]]);
        }
        Icon::Projects => {
            for x in [-5.75, 1.0] {
                for y in [-5.75, 1.0] {
                    rounded(x, y, 4.75, 4.75, 1.4);
                }
            }
        }
        Icon::Plus => {
            path(&[[-5.0, 0.0], [5.0, 0.0]]);
            path(&[[0.0, -5.0], [0.0, 5.0]]);
        }
        Icon::Arrow => arrow(1.0, 0.0),
        Icon::KeyUp => arrow(0.0, -1.0),
        Icon::KeyDown => arrow(0.0, 1.0),
        Icon::KeyLeft => arrow(-1.0, 0.0),
        Icon::Person => {
            circle(0.0, -3.0, 2.6);
            path(&arc(0.0, 6.5, 5.0, PI + 0.15, TAU - 0.15));
        }
        Icon::Close => {
            path(&[[-4.5, -4.5], [4.5, 4.5]]);
            path(&[[-4.5, 4.5], [4.5, -4.5]]);
        }
        Icon::Trash => {
            path(&[[-5.5, -3.5], [5.5, -3.5]]);
            path(&[
                [-2.0, -3.5],
                [-2.0, -5.0],
                [-1.2, -5.8],
                [1.2, -5.8],
                [2.0, -5.0],
                [2.0, -3.5],
            ]);
            path(&[
                [-4.2, -3.5],
                [-3.7, 5.0],
                [-2.9, 5.8],
                [2.9, 5.8],
                [3.7, 5.0],
                [4.2, -3.5],
            ]);
            path(&[[-1.5, -0.8], [-1.5, 3.2]]);
            path(&[[1.5, -0.8], [1.5, 3.2]]);
        }
        Icon::Calendar => {
            rounded(-6.0, -4.5, 12.0, 10.5, 2.0);
            path(&[[-6.0, -1.0], [6.0, -1.0]]);
            path(&[[-3.0, -6.5], [-3.0, -3.0]]);
            path(&[[3.0, -6.5], [3.0, -3.0]]);
            p.circle_filled(point(-2.5, 2.5), 1.0 * s, color);
        }
        Icon::Settings => {
            // A single closed gear contour avoids overlapping radial strokes at small sizes.
            let mut teeth = Vec::with_capacity(32);
            for tooth in 0..8 {
                let angle = tooth as f32 * TAU / 8.0;
                for (offset, radius) in [(-0.36, 4.8), (-0.20, 6.4), (0.20, 6.4), (0.36, 4.8)] {
                    let a = angle + offset;
                    teeth.push(point(a.cos() * radius, a.sin() * radius));
                }
            }
            p.add(egui::Shape::closed_line(teeth, stroke));
            circle(0.0, 0.0, 2.0);
        }
        Icon::Copy => {
            // The back sheet stops short of the front one instead of crossing it.
            rounded(-1.5, -1.5, 7.5, 7.5, 1.8);
            let mut back = vec![[-3.0, 1.5]];
            back.extend(arc(-4.2, 0.3, 1.2, FRAC_PI_2, PI));
            back.extend(arc(-4.2, -4.2, 1.2, PI, PI + FRAC_PI_2));
            back.extend(arc(0.3, -4.2, 1.2, PI + FRAC_PI_2, TAU));
            back.push([1.5, -3.0]);
            path(&back);
        }
        Icon::Check => path(&[[-5.0, 0.2], [-1.6, 3.6], [5.0, -3.4]]),
        Icon::Document => {
            closed(&[
                [-4.5, -6.0],
                [1.5, -6.0],
                [4.5, -3.0],
                [4.5, 6.0],
                [-4.5, 6.0],
            ]);
            path(&[[1.5, -6.0], [1.5, -3.0], [4.5, -3.0]]);
            path(&[[-2.0, 0.0], [2.0, 0.0]]);
            path(&[[-2.0, 3.0], [2.0, 3.0]]);
        }
        Icon::Expand => {
            for x in [-1.0, 1.0] {
                for y in [-1.0, 1.0] {
                    path(&[[x * 2.5, y * 5.5], [x * 5.5, y * 5.5], [x * 5.5, y * 2.5]]);
                }
            }
        }
        Icon::Link => {
            // Two open chain halves joined by a short bar.
            for (side, to) in [(-1.0_f32, -3.0 * FRAC_PI_2), (1.0, FRAC_PI_2)] {
                let mut half = vec![[side * 1.5, -3.2]];
                half.extend(arc(side * 3.8, 0.0, 3.2, -FRAC_PI_2, to));
                half.push([side * 1.5, 3.2]);
                path(&half);
            }
            path(&[[-3.0, 0.0], [3.0, 0.0]]);
        }
        Icon::Filter => {
            path(&[[-6.0, -4.5], [6.0, -4.5]]);
            path(&[[-4.0, 0.0], [4.0, 0.0]]);
            path(&[[-1.5, 4.5], [1.5, 4.5]]);
        }
        Icon::Reload => {
            // Rotate clockwise: an open circle that runs into a corner arrowhead.
            let mut ring = arc(0.0, 0.0, 5.5, 0.0, TAU - std::f32::consts::FRAC_PI_4);
            ring.push([5.5, -2.4]);
            path(&ring);
            path(&[[5.5, -5.8], [5.5, -2.4], [2.1, -2.4]]);
        }
        Icon::Alert => {
            circle(0.0, 0.0, 6.0);
            path(&[[0.0, -3.0], [0.0, 0.6]]);
            p.circle_filled(point(0.0, 3.2), 0.85 * s, color);
        }
        Icon::Lock => {
            rounded(-5.0, -1.0, 10.0, 7.5, 1.8);
            let mut shackle = vec![[-3.2, -1.0]];
            shackle.extend(arc(0.0, -3.4, 3.2, PI, TAU));
            shackle.push([3.2, -1.0]);
            path(&shackle);
            p.circle_filled(point(0.0, 2.6), 0.95 * s, color);
        }
        Icon::Eye => eye(),
        Icon::EyeOff => {
            eye();
            path(&[[-6.0, 6.0], [6.0, -6.0]]);
        }
        Icon::Command => {
            path(&[[-2.2, -5.0], [-2.2, 5.0]]);
            path(&[[2.2, -5.0], [2.2, 5.0]]);
            path(&[[-5.0, -2.2], [5.0, -2.2]]);
            path(&[[-5.0, 2.2], [5.0, 2.2]]);
            // Each corner loop is three quarters of a circle, open toward the center.
            for (sx, sy) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let inward = (-sy).atan2(-sx);
                path(&arc(
                    sx * 4.4,
                    sy * 4.4,
                    2.2,
                    inward + FRAC_PI_2,
                    inward + TAU - FRAC_PI_2,
                ));
            }
        }
        Icon::Option => {
            path(&[[-6.0, -4.0], [-2.0, -4.0], [2.0, 4.0], [6.0, 4.0]]);
            path(&[[2.0, -4.0], [6.0, -4.0]]);
        }
        Icon::Shift => closed(&[
            [0.0, -6.0],
            [6.0, 0.5],
            [3.0, 0.5],
            [3.0, 5.5],
            [-3.0, 5.5],
            [-3.0, 0.5],
            [-6.0, 0.5],
        ]),
        Icon::Return => {
            path(&[[5.5, -5.5], [5.5, 0.5], [4.0, 2.0], [-5.5, 2.0]]);
            path(&[[-2.0, -1.5], [-5.5, 2.0], [-2.0, 5.5]]);
        }
    }
}

pub fn icon(ui: &mut egui::Ui, glyph: Icon, color: Color32, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    draw(ui.painter(), rect, glyph, color);
}

pub fn icon_button(ui: &mut egui::Ui, glyph: Icon, label: &str) -> egui::Response {
    icon_button_sized(ui, glyph, label, 25.0)
}

/// An icon button with a custom square hit size; the glyph keeps its 1/5 inset.
pub fn icon_button_sized(ui: &mut egui::Ui, glyph: Icon, label: &str, size: f32) -> egui::Response {
    let (_, response) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::click());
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
        ui.painter()
            .rect_filled(rect, (rect.width() * 0.24).round() as u8, colors.hover);
    }
    draw(
        ui.painter(),
        rect.shrink(rect.width() / 5.0),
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

/// Caret extent above and below the baseline, in ems. Together they span one em,
/// which covers IBM Plex ascenders and descenders without the line gap.
const CARET_ASCENT: f32 = 0.78;
const CARET_DESCENT: f32 = 0.22;
const CARET_WIDTH: f32 = 1.0;

/// Adds a text field whose caret matches its glyphs.
///
/// egui 0.33 draws the caret across the full row height, including any custom
/// `line_height`, extends it 1.5pt past both ends, and centres a 2pt stroke on
/// the character boundary so it overlaps neighbouring glyphs. Tackle hides
/// that caret and paints a one-em, one-pixel-aligned caret instead.
pub fn text_field<'t>(edit: egui::TextEdit<'t>) -> impl egui::Widget + 't {
    move |ui: &mut egui::Ui| {
        let style = ui.visuals().text_cursor.clone();
        ui.visuals_mut().text_cursor.stroke = Stroke::NONE;
        ui.visuals_mut().text_cursor.blink = false;
        let output = edit.show(ui);
        ui.visuals_mut().text_cursor = style.clone();
        paint_caret(ui, &output, &style);
        output.response
    }
}

fn paint_caret(
    ui: &egui::Ui,
    output: &egui::text_edit::TextEditOutput,
    style: &egui::style::TextCursorStyle,
) {
    let response = &output.response;
    // egui hides the caret for non-interactive fields, which only sense hover.
    if !response.has_focus() || !response.sense.senses_click() {
        return;
    }
    let Some(range) = output.cursor_range else {
        return;
    };
    let now = ui.input(|input| input.time);
    let key = response.id.with("tackle_caret");
    // Read focus state before locking memory; `gained_focus` locks it too.
    let interacted = response.changed() || response.gained_focus();
    let idle = ui.data_mut(|data| {
        let last = data.get_temp_mut_or_insert_with(key, || (range, now));
        if last.0 != range || interacted {
            *last = (range, now);
        }
        now - last.1
    });
    // Like egui, only show (and blink) the caret while the window has focus.
    if !ui.input(|input| input.focused) {
        return;
    }
    if style.blink {
        let on = f64::from(style.on_duration);
        let cycle = on + f64::from(style.off_duration);
        let phase = idle % cycle;
        let visible = phase < on;
        ui.ctx()
            .request_repaint_after_secs((if visible { on } else { cycle } - phase) as f32);
        if !visible {
            return;
        }
    }
    let caret =
        caret_rect(ui, &output.galley, range.primary).translate(output.galley_pos.to_vec2());
    let painter = ui.painter().with_clip_rect(output.text_clip_rect);
    let ppp = ui.pixels_per_point();
    let width = (CARET_WIDTH * ppp).round().max(1.0) / ppp;
    let left = (caret.left() - width / 2.0).round_to_pixels(ppp);
    painter.rect_filled(
        Rect::from_min_max(
            egui::pos2(left, caret.top().round_to_pixels(ppp)),
            egui::pos2(left + width, caret.bottom().round_to_pixels(ppp)),
        ),
        0,
        style.stroke.color,
    );
}

/// Returns the zero-width caret at `cursor`, in galley coordinates, spanning one
/// em around the baseline of the cursor's row and clamped to that row.
fn caret_rect(ui: &egui::Ui, galley: &egui::Galley, cursor: egui::text::CCursor) -> Rect {
    let at = galley.pos_from_cursor(cursor);
    let Some(format) = galley.job.sections.first().map(|section| &section.format) else {
        return at;
    };
    let row = galley.rows.get(galley.layout_from_cursor(cursor).row);
    let baseline = row
        .and_then(|row| row.glyphs.first().map(|glyph| row.min_y() + glyph.pos.y))
        .or_else(|| baseline_offset(galley).map(|offset| at.top() + offset))
        .unwrap_or_else(|| {
            // An empty field has no glyphs; measure where one would sit.
            let mut job = (*galley.job).clone();
            job.text = "x".into();
            job.sections.truncate(1);
            if let Some(section) = job.sections.first_mut() {
                section.byte_range = 0..1;
            }
            let probe = ui.fonts_mut(|fonts| fonts.layout_job(job));
            at.top() + baseline_offset(&probe).unwrap_or(at.height())
        });
    let size = format.font_id.size;
    Rect::from_x_y_ranges(
        at.left()..=at.left(),
        (baseline - size * CARET_ASCENT).max(at.top())
            ..=(baseline + size * CARET_DESCENT).min(at.bottom()),
    )
}

/// Baseline position relative to the top of the first row that has glyphs.
fn baseline_offset(galley: &egui::Galley) -> Option<f32> {
    galley
        .rows
        .iter()
        .find_map(|row| row.glyphs.first().map(|glyph| glyph.pos.y))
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

fn key_symbol(ch: char) -> Option<Icon> {
    Some(match ch {
        '⌘' => Icon::Command,
        '⌥' => Icon::Option,
        '⇧' => Icon::Shift,
        '↵' | '⏎' => Icon::Return,
        '↑' => Icon::KeyUp,
        '↓' => Icon::KeyDown,
        '←' => Icon::KeyLeft,
        '→' => Icon::Arrow,
        _ => return None,
    })
}

/// Lays out a shortcut such as `⌘⇧N`, drawing modifier and arrow symbols as vectors
/// and other characters as monospace text. Returns the width; paints only when
/// `origin` is set (left-center anchor).
pub fn paint_keys(
    p: &egui::Painter,
    origin: Option<egui::Pos2>,
    text: &str,
    size: f32,
    color: Color32,
) -> f32 {
    let glyph = (size * 0.95).round();
    let mut x = 0.0;
    let mut run = String::new();
    let flush = |run: &mut String, x: &mut f32| {
        if run.is_empty() {
            return;
        }
        let galley = p.layout_no_wrap(std::mem::take(run), FontId::monospace(size), color);
        if let Some(origin) = origin {
            p.galley(
                origin + Vec2::new(*x, -galley.size().y / 2.0),
                galley.clone(),
                color,
            );
        }
        *x += galley.size().x;
    };
    for (index, ch) in text.chars().enumerate() {
        if let Some(symbol) = key_symbol(ch) {
            flush(&mut run, &mut x);
            if index > 0 {
                x += 1.5;
            }
            if let Some(origin) = origin {
                draw(
                    p,
                    Rect::from_min_size(origin + Vec2::new(x, -glyph / 2.0), Vec2::splat(glyph)),
                    symbol,
                    color,
                );
            }
            x += glyph + 1.5;
        } else {
            run.push(ch);
        }
    }
    flush(&mut run, &mut x);
    x
}

pub fn mono_pill(ui: &mut egui::Ui, text: &str, color: Color32) {
    mono_pill_sized(ui, text, color, 10.5);
}

/// A keycap pill whose padding follows its monospace text size.
pub fn mono_pill_sized(ui: &mut egui::Ui, text: &str, color: Color32, size: f32) {
    let colors = crate::theme::palette(ui.ctx());
    let scale = size / 10.5;
    let width = paint_keys(ui.painter(), None, text, size, color);
    let height = ui.fonts_mut(|fonts| fonts.row_height(&FontId::monospace(size)));
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(width + 12.0 * scale, height + 7.0 * scale),
        egui::Sense::hover(),
    );
    keycap(ui.painter(), rect, colors);
    paint_keys(
        ui.painter(),
        Some(rect.left_center() + Vec2::new(6.0 * scale, -0.5)),
        text,
        size,
        color,
    );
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
    let padding = if dot { 24.0 } else { 14.0 };
    // Like the web chip, text that cannot fit the available width ends in an ellipsis.
    let mut job = egui::text::LayoutJob::simple_singleline(text.into(), font, color);
    job.wrap =
        egui::text::TextWrapping::truncate_at_width((ui.available_width() - padding).max(0.0));
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let size = galley.size() + Vec2::new(padding, 7.0);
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
        let width = paint_keys(ui.painter(), None, shortcut, 10.5, colors.muted);
        let height = ui.fonts_mut(|fonts| fonts.row_height(&FontId::monospace(10.5)));
        let key = Rect::from_center_size(
            r.right_center() - Vec2::new(9.0 + (width + 12.0) / 2.0, 0.0),
            Vec2::new(width + 12.0, height + 6.0),
        );
        keycap(ui.painter(), key, colors);
        paint_keys(
            ui.painter(),
            Some(key.left_center() + Vec2::new(6.0, -0.5)),
            shortcut,
            10.5,
            colors.muted,
        );
    }
    super::keyboard::focus(ui, &response);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn filter_tab(ui: &mut egui::Ui, text: &str, dot: Option<Color32>, selected: bool) -> bool {
    filter_tab_sized(ui, text, dot, selected, 11.5, 18.0)
}

/// The toolbar's label tabs, matching the web's 11-point text and 4 × 6 padding.
pub fn label_tab(ui: &mut egui::Ui, text: &str, dot: Option<Color32>, selected: bool) -> bool {
    filter_tab_sized(ui, text, dot, selected, 11.0, 14.0)
}

fn filter_tab_sized(
    ui: &mut egui::Ui,
    text: &str,
    dot: Option<Color32>,
    selected: bool,
    size: f32,
    padding: f32,
) -> bool {
    let colors = crate::theme::palette(ui.ctx());
    let color = if selected { colors.text } else { colors.muted };
    let galley = ui
        .painter()
        .layout_no_wrap(text.into(), FontId::proportional(size), color);
    let (r, response) = ui.allocate_exact_size(
        galley.size()
            + Vec2::new(
                if dot.is_some() {
                    padding + 6.0
                } else {
                    padding
                },
                10.0,
            ),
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
    let inset = padding / 2.0;
    if let Some(dot) = dot {
        ui.painter()
            .circle_filled(r.left_center() + Vec2::new(inset - 1.0, 0.0), 2.75, dot);
    }
    ui.painter().galley(
        r.left_center()
            + Vec2::new(
                if dot.is_some() { inset + 7.0 } else { inset },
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

/// The width and height an identifier tag will occupy.
pub fn id_tag_size(p: &egui::Painter, text: &str, size: f32) -> (f32, f32) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use egui::text::{CCursor, LayoutJob};
    use std::sync::Arc;

    fn with_ui(check: impl FnOnce(&mut egui::Ui)) {
        let ctx = egui::Context::default();
        let mut check = Some(check);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                if let Some(check) = check.take() {
                    check(ui);
                }
            });
        });
    }

    fn layout(ui: &egui::Ui, text: &str, size: f32, line_height: Option<f32>) -> Arc<egui::Galley> {
        let format = egui::TextFormat {
            font_id: FontId::proportional(size),
            line_height,
            ..Default::default()
        };
        let mut job = LayoutJob::single_section(text.to_owned(), format);
        job.wrap.max_width = f32::INFINITY;
        ui.fonts_mut(|fonts| fonts.layout_job(job))
    }

    #[test]
    fn caret_spans_one_em_inside_tall_rows() {
        with_ui(|ui| {
            let galley = layout(ui, "Title\n\nSecond line", 14.0, Some(23.0));
            for (index, row) in [(0, 0), (6, 1), (8, 2)] {
                let caret = caret_rect(ui, &galley, CCursor::new(index));
                let row = &galley.rows[row];
                assert!(caret.height() <= 14.0 + 0.01, "{caret:?}");
                assert!(caret.height() > 10.0, "{caret:?}");
                assert!(caret.top() >= row.min_y() && caret.bottom() <= row.max_y());
            }
        });
    }

    #[test]
    fn caret_sits_on_the_character_boundary() {
        with_ui(|ui| {
            let galley = layout(ui, "Tackle", 13.0, None);
            let boundary = galley.pos_from_cursor(CCursor::new(3));
            let caret = caret_rect(ui, &galley, CCursor::new(3));
            assert_eq!(caret.left(), boundary.left());
            assert_eq!(caret.width(), 0.0);
        });
    }

    #[test]
    fn empty_field_caret_matches_typed_text() {
        with_ui(|ui| {
            let empty = caret_rect(ui, &layout(ui, "", 12.0, Some(21.0)), CCursor::new(0));
            let typed = caret_rect(ui, &layout(ui, "x", 12.0, Some(21.0)), CCursor::new(0));
            assert_eq!(empty.y_range(), typed.y_range());
        });
    }
}
