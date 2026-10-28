use eframe::egui::{self, Align2, Color32, FontId, Rect, Stroke, Vec2};

#[derive(Clone, Copy)]
pub enum Icon {
    Search,
    Board,
    List,
    Projects,
    Plus,
    Arrow,
    Person,
    Close,
    Trash,
    Tag,
    Document,
    Calendar,
    Settings,
    Copy,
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
    let stroke = Stroke::new(1.25 * s, color);
    let line = |a: [f32; 2], b: [f32; 2]| {
        p.line_segment([point(a[0], a[1]), point(b[0], b[1])], stroke);
    };
    let box_at = |x: f32, y: f32, w: f32, h: f32| {
        p.rect_stroke(
            Rect::from_min_size(point(x, y), Vec2::new(w * s, h * s)),
            1,
            stroke,
            egui::StrokeKind::Inside,
        );
    };
    match icon {
        Icon::Search => {
            p.circle_stroke(point(-1.5, -1.5), 4.2 * s, stroke);
            line([2.0, 2.0], [6.0, 6.0]);
        }
        Icon::Board => {
            for x in [-6.0, -1.5, 3.0] {
                box_at(x, -5.0, 3.0, 10.0);
            }
        }
        Icon::List => {
            for y in [-4.0, 0.0, 4.0] {
                line([-3.0, y], [6.0, y]);
                p.circle_filled(point(-6.0, y), 0.8 * s, color);
            }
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
            p.circle_stroke(point(0.0, -2.5), 2.0 * s, stroke);
            line([-4.0, 5.0], [-3.0, 2.0]);
            line([-3.0, 2.0], [3.0, 2.0]);
            line([3.0, 2.0], [4.0, 5.0]);
        }
        Icon::Close => {
            line([-4.0, -4.0], [4.0, 4.0]);
            line([-4.0, 4.0], [4.0, -4.0]);
        }
        Icon::Trash => {
            line([-5.0, -3.5], [5.0, -3.5]);
            line([-2.0, -6.0], [2.0, -6.0]);
            line([-4.0, -3.5], [-3.5, 6.0]);
            line([-3.5, 6.0], [3.5, 6.0]);
            line([3.5, 6.0], [4.0, -3.5]);
            line([-1.5, -1.0], [-1.5, 3.5]);
            line([1.5, -1.0], [1.5, 3.5]);
        }
        Icon::Tag => {
            line([-6.0, -5.0], [0.0, -5.0]);
            line([0.0, -5.0], [6.0, 1.0]);
            line([6.0, 1.0], [0.0, 6.0]);
            line([0.0, 6.0], [-6.0, 0.0]);
            line([-6.0, 0.0], [-6.0, -5.0]);
            p.circle_filled(point(-2.5, -1.5), s, color);
        }
        Icon::Copy => {
            box_at(-2.0, -2.0, 8.0, 8.0);
            line([-5.0, 3.0], [-5.0, -5.0]);
            line([-5.0, -5.0], [3.0, -5.0]);
            line([3.0, -5.0], [3.0, -3.5]);
        }
        Icon::Settings => {
            p.circle_stroke(c, 4.6 * s, stroke);
            p.circle_stroke(c, 1.7 * s, stroke);
            for index in 0..8 {
                let angle = index as f32 * std::f32::consts::TAU / 8.0;
                let direction = Vec2::new(angle.cos(), angle.sin());
                p.line_segment(
                    [c + direction * (4.6 * s), c + direction * (6.5 * s)],
                    stroke,
                );
            }
        }
        Icon::Calendar => {
            box_at(-6.0, -4.0, 12.0, 10.0);
            line([-6.0, -1.0], [6.0, -1.0]);
            line([-3.0, -6.0], [-3.0, -2.0]);
            line([3.0, -6.0], [3.0, -2.0]);
            p.circle_filled(point(-2.0, 2.5), s, color);
        }
        Icon::Document => {
            box_at(-5.0, -6.0, 10.0, 12.0);
            line([-2.0, -2.0], [2.0, -2.0]);
            line([-2.0, 1.0], [2.0, 1.0]);
            line([-2.0, 4.0], [1.0, 4.0]);
        }
    }
}

pub fn icon(ui: &mut egui::Ui, glyph: Icon, color: Color32, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    draw(ui.painter(), rect, glyph, color);
}

pub fn icon_button(ui: &mut egui::Ui, glyph: Icon, label: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(25.0), egui::Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(rect, 5, super::CARD);
    }
    draw(
        ui.painter(),
        rect.shrink(5.0),
        glyph,
        if response.hovered() {
            super::TEXT
        } else {
            super::MUTED
        },
    );
    response
        .on_hover_text(label)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn pill(ui: &mut egui::Ui, text: &str, color: Color32, background: Color32) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.into(), FontId::proportional(10.0), color);
    let size = galley.size() + Vec2::new(12.0, 6.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect_filled(rect, 4, background);
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, color);
}

pub fn tab(ui: &mut egui::Ui, glyph: Icon, text: &str, selected: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(78.0, 34.0), egui::Sense::click());
    let color = if selected { super::TEXT } else { super::MUTED };
    if response.hovered() {
        ui.painter()
            .rect_filled(rect.shrink2(Vec2::new(0.0, 3.0)), 4, super::CARD);
    }
    draw(
        ui.painter(),
        Rect::from_center_size(rect.left_center() + Vec2::new(14.0, 0.0), Vec2::splat(13.0)),
        glyph,
        color,
    );
    ui.painter().text(
        rect.left_center() + Vec2::new(27.0, 0.0),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(11.5),
        color,
    );
    if selected {
        ui.painter().line_segment(
            [rect.left_bottom(), rect.right_bottom()],
            Stroke::new(2.0_f32, super::ACCENT),
        );
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

pub fn priority(ui: &mut egui::Ui, priority: super::Priority) {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(15.0, 14.0), egui::Sense::hover());
    let active = match priority {
        super::Priority::Urgent | super::Priority::High => 3,
        super::Priority::Medium => 2,
        super::Priority::Low => 1,
        super::Priority::None => 0,
    };
    for bar in 0..3 {
        let height = 4.0 + bar as f32 * 3.0;
        let r = Rect::from_min_size(
            rect.left_bottom() + Vec2::new(bar as f32 * 4.5, -height - 2.0),
            Vec2::new(3.0, height),
        );
        ui.painter().rect_filled(
            r,
            1,
            if bar < active {
                super::priority_color(priority)
            } else {
                super::BORDER
            },
        );
    }
    response.on_hover_text(priority.label());
}
