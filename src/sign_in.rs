use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Id, Layout, Margin, Rect, RichText, Stroke, Vec2,
};

use super::design::{self, Icon, mix};

#[derive(Default)]
pub(super) struct Draft {
    username: String,
    password: String,
    focused: bool,
    creating_user: bool,
    show_password: bool,
    error: String,
}

impl Draft {
    pub(super) fn set_error(&mut self, message: String) {
        self.error = message;
    }
}

pub(super) fn header(ui: &mut egui::Ui) {
    let (header, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), super::HEADER_HEIGHT),
        egui::Sense::hover(),
    );
    let drag = ui.interact(
        header,
        Id::new("sign_in_title_drag"),
        egui::Sense::CLICK | egui::Sense::DRAG,
    );
    super::titlebar_drag(ui.ctx(), &drag);
}

pub(super) fn show(
    ui: &mut egui::Ui,
    draft: &mut Draft,
    busy: bool,
) -> Option<super::auth::Request> {
    let colors = crate::theme::palette(ui.ctx());
    let area = ui.available_rect_before_wrap();
    backdrop(ui.painter(), area, colors);
    // Short windows drop the standalone brand row so every control stays visible.
    let compact = area.height() < 640.0;
    let width = 420.0_f32.min(ui.available_width() - 36.0);
    let padding = if compact { 26.0 } else { 34.0 };
    let field_height = if compact { 44.0 } else { 48.0 };
    let estimate =
        if compact { 430.0 } else { 540.0 } + if draft.error.is_empty() { 0.0 } else { 76.0 };
    ui.add_space(((ui.available_height() - estimate) / 2.0).max(12.0));
    let mut sign_in = false;
    ui.horizontal(|ui| {
        ui.add_space(((ui.available_width() - width) / 2.0).max(0.0));
        ui.allocate_ui_with_layout(Vec2::new(width, 0.0), Layout::top_down(Align::Min), |ui| {
            if !compact {
                brand(ui, width);
                ui.add_space(26.0);
            }
            let card = Frame::new()
                .fill(colors.modal)
                .stroke(Stroke::new(
                    1.0_f32,
                    mix(colors.border, colors.accent, 0.15),
                ))
                .corner_radius(16)
                .inner_margin(Margin {
                    left: padding as i8,
                    right: padding as i8,
                    top: padding as i8,
                    bottom: (padding - 12.0) as i8,
                })
                .shadow(egui::epaint::Shadow {
                    offset: [0, 20],
                    blur: 50,
                    spread: 0,
                    color: Color32::from_black_alpha(140),
                })
                .show(ui, |ui| {
                    let field_width = width - padding * 2.0;
                    ui.set_width(field_width);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    if compact {
                        ui.horizontal(|ui| {
                            super::logo(ui, 26.0);
                            ui.label(RichText::new("Tackle").font(design::semibold(15.0)));
                        });
                        ui.add_space(14.0);
                    }
                    ui.label(
                        RichText::new(if draft.creating_user {
                            "Create your account"
                        } else {
                            "Welcome back"
                        })
                        .font(design::semibold(24.0)),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(if draft.creating_user {
                            "Create an account to start a workspace."
                        } else {
                            "Sign in to access your workspaces."
                        })
                        .size(13.5)
                        .color(colors.muted),
                    );
                    ui.add_space(if compact { 18.0 } else { 26.0 });
                    let username = field(
                        ui,
                        Field {
                            id: "sign_in_username",
                            label: "Username",
                            glyph: Icon::Person,
                            hint: "Enter your username",
                            size: Vec2::new(field_width, field_height),
                            password: None,
                        },
                        &mut draft.username,
                        busy,
                    );
                    if !draft.focused {
                        username.request_focus();
                        draft.focused = true;
                    }
                    ui.add_space(18.0);
                    let password = field(
                        ui,
                        Field {
                            id: "sign_in_password",
                            label: "Password",
                            glyph: Icon::Lock,
                            hint: "••••••••",
                            size: Vec2::new(field_width, field_height),
                            password: Some(&mut draft.show_password),
                        },
                        &mut draft.password,
                        busy,
                    );
                    if !draft.error.is_empty() {
                        ui.add_space(18.0);
                        super::feedback::error(
                            ui,
                            "sign_in_error",
                            if draft.creating_user {
                                "Couldn’t create your account"
                            } else {
                                "Couldn’t sign in"
                            },
                            &draft.error,
                        );
                    }
                    ui.add_space(24.0);
                    let ready = !busy
                        && !draft.username.trim().is_empty()
                        && !draft.password.trim().is_empty();
                    let response = submit(
                        ui,
                        Vec2::new(field_width, field_height),
                        if busy {
                            "Connecting…"
                        } else if draft.creating_user {
                            "Create account"
                        } else {
                            "Sign in"
                        },
                        ready,
                        !busy,
                    );
                    ui.interact(
                        response.rect,
                        Id::new("sign_in_submit"),
                        egui::Sense::hover(),
                    );
                    ui.add_space(10.0);
                    let switch = text_link(
                        ui,
                        Vec2::new(field_width, 40.0),
                        if draft.creating_user {
                            "Back to sign in"
                        } else {
                            "Create new user"
                        },
                        !busy,
                    );
                    ui.interact(
                        switch.rect,
                        Id::new("sign_in_create_user"),
                        egui::Sense::hover(),
                    );
                    if switch.clicked() {
                        let creating_user = !draft.creating_user;
                        *draft = Draft {
                            creating_user,
                            ..Default::default()
                        };
                        ui.ctx().request_repaint();
                    }
                    let enter = (username.has_focus()
                        || username.lost_focus()
                        || password.has_focus()
                        || password.lost_focus())
                        && ui.input_mut(|input| {
                            input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                        });
                    sign_in = ready && (response.clicked() || enter);
                });
            // The card's top edge catches the violet light from behind it.
            let rect = card.response.rect;
            let edge = Rect::from_min_max(
                rect.left_top() + Vec2::new(16.0, -0.5),
                rect.right_top() + Vec2::new(-16.0, 0.5),
            );
            let mut mesh = egui::Mesh::default();
            let lit = colors.accent.gamma_multiply(0.6);
            for (x, color) in [
                (edge.left(), Color32::TRANSPARENT),
                (edge.center().x, lit),
                (edge.right(), Color32::TRANSPARENT),
            ] {
                mesh.colored_vertex(egui::pos2(x, edge.top()), color);
                mesh.colored_vertex(egui::pos2(x, edge.bottom()), color);
            }
            for n in [0, 2] {
                mesh.add_triangle(n, n + 1, n + 2);
                mesh.add_triangle(n + 1, n + 2, n + 3);
            }
            ui.painter().add(egui::Shape::mesh(mesh));
        });
    });
    sign_in.then(|| {
        draft.error.clear();
        draft.show_password = false;
        super::auth::Request {
            username: draft.username.trim().to_owned(),
            password: zeroize::Zeroizing::new(std::mem::take(&mut draft.password)),
            create: draft.creating_user,
        }
    })
}

/// A faint violet light with a dot grid that fades out toward the window edges.
fn backdrop(p: &egui::Painter, area: Rect, colors: crate::theme::Palette) {
    let center = egui::pos2(area.center().x, area.top() + area.height() * 0.4);
    design::radial_glow(p, center, Vec2::new(560.0, 360.0), colors.accent, 26);
    let reach = Vec2::new(640.0_f32.min(area.width() * 0.6), 390.0);
    let spacing = 24.0;
    let mut y = area.top() + (center.y - area.top()) % spacing;
    while y < area.bottom() {
        let mut x = area.left() + (center.x - area.left()) % spacing;
        while x < area.right() {
            let d = ((x - center.x) / reach.x).powi(2) + ((y - center.y) / reach.y).powi(2);
            if d < 1.0 {
                p.circle_filled(
                    egui::pos2(x, y),
                    1.0,
                    colors.accent.gamma_multiply(0.22 * (1.0 - d)),
                );
            }
            x += spacing;
        }
        y += spacing;
    }
}

fn brand(ui: &mut egui::Ui, width: f32) {
    let colors = crate::theme::palette(ui.ctx());
    let label = ui
        .painter()
        .layout_no_wrap("Tackle".into(), design::semibold(24.0), colors.text);
    let total = 44.0 + 12.0 + label.size().x;
    let (row, _) = ui.allocate_exact_size(Vec2::new(width, 44.0), egui::Sense::hover());
    let tile = Rect::from_min_size(
        egui::pos2(row.center().x - total / 2.0, row.top()),
        Vec2::splat(44.0),
    );
    design::radial_glow(
        ui.painter(),
        tile.center(),
        Vec2::splat(40.0),
        colors.accent,
        34,
    );
    design::gradient(
        ui.painter(),
        tile,
        14.0,
        mix(colors.card, colors.accent, 0.13),
        colors.card,
    );
    ui.painter().rect_stroke(
        tile,
        14,
        Stroke::new(1.0_f32, mix(colors.border, colors.accent, 0.26)),
        egui::StrokeKind::Inside,
    );
    let texture = super::brand_texture(ui.ctx());
    ui.painter().image(
        texture.id(),
        Rect::from_center_size(tile.center(), Vec2::splat(24.0)),
        Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    ui.painter().galley(
        egui::pos2(tile.right() + 12.0, row.center().y - label.size().y / 2.0),
        label,
        colors.text,
    );
}

struct Field<'a> {
    id: &'static str,
    label: &'static str,
    glyph: Icon,
    hint: &'static str,
    size: Vec2,
    password: Option<&'a mut bool>,
}

fn field(ui: &mut egui::Ui, field: Field<'_>, text: &mut String, busy: bool) -> egui::Response {
    let colors = crate::theme::palette(ui.ctx());
    ui.label(
        RichText::new(field.label)
            .font(design::semibold(13.0))
            .color(colors.text),
    );
    ui.add_space(8.0);
    let (rect, _) = ui.allocate_exact_size(field.size, egui::Sense::hover());
    let id = Id::new(field.id);
    let focused = ui.ctx().memory(|memory| memory.has_focus(id));
    ui.painter().rect_filled(rect, 10, colors.recessed);
    // An inset shadow along the top edge makes the field read as recessed.
    ui.painter().line_segment(
        [
            rect.left_top() + Vec2::new(8.0, 1.5),
            rect.right_top() + Vec2::new(-8.0, 1.5),
        ],
        Stroke::new(2.0_f32, Color32::from_black_alpha(70)),
    );
    ui.painter().rect_stroke(
        rect,
        10,
        Stroke::new(
            1.0_f32,
            if focused {
                colors.accent
            } else {
                mix(colors.border, colors.text, 0.04)
            },
        ),
        egui::StrokeKind::Inside,
    );
    design::draw(
        ui.painter(),
        Rect::from_center_size(rect.left_center() + Vec2::new(22.0, 0.0), Vec2::splat(15.0)),
        field.glyph,
        if focused { colors.accent } else { colors.muted },
    );
    let toggle_width = if field.password.is_some() { 76.0 } else { 0.0 };
    let input = Rect::from_min_max(
        rect.left_top() + Vec2::new(40.0, 0.0),
        rect.right_bottom() - Vec2::new(12.0 + toggle_width, 0.0),
    );
    let hidden = field.password.as_deref().is_some_and(|shown| !*shown);
    let response = ui.put(
        input,
        crate::design::text_field(
            egui::TextEdit::singleline(text)
                .id(id)
                .interactive(!busy)
                .frame(false)
                .font(FontId::proportional(14.0))
                .hint_text(field.hint)
                .password(hidden)
                .vertical_align(Align::Center)
                .margin(Vec2::new(0.0, 0.0)),
        ),
    );
    if let Some(shown) = field.password {
        let toggle = Rect::from_min_max(
            egui::pos2(rect.right() - toggle_width, rect.top()),
            rect.max,
        );
        let button = ui.interact(
            toggle,
            Id::new("sign_in_password_visibility"),
            if busy {
                egui::Sense::hover()
            } else {
                egui::Sense::click()
            },
        );
        let color = if button.hovered() || button.has_focus() {
            colors.text
        } else {
            colors.muted
        };
        design::draw(
            ui.painter(),
            Rect::from_center_size(
                toggle.left_center() + Vec2::new(18.0, 0.0),
                Vec2::splat(15.0),
            ),
            if *shown { Icon::EyeOff } else { Icon::Eye },
            color,
        );
        ui.painter().text(
            toggle.left_center() + Vec2::new(31.0, 0.0),
            Align2::LEFT_CENTER,
            if *shown { "Hide" } else { "Show" },
            FontId::proportional(12.0),
            color,
        );
        crate::keyboard::focus(ui, &button);
        let label = if *shown {
            "Hide password"
        } else {
            "Show password"
        };
        button.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, !busy, label));
        if button
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            *shown = !*shown;
        }
    }
    response
}

fn submit(ui: &mut egui::Ui, size: Vec2, text: &str, ready: bool, arrow: bool) -> egui::Response {
    let colors = crate::theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(
        size,
        if ready {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    let pressed = ready && response.is_pointer_button_down_on();
    let lit = ready && (response.hovered() || response.has_focus());
    let painter = ui.painter();
    if ready && !pressed {
        design::radial_glow(
            painter,
            rect.center() + Vec2::new(0.0, 6.0),
            Vec2::new(rect.width() * 0.55, 30.0),
            colors.primary,
            if lit { 70 } else { 48 },
        );
    }
    let start = if lit {
        mix(colors.primary_hover, colors.sidebar, 0.15)
    } else {
        mix(colors.primary, colors.sidebar, 0.03)
    };
    if pressed {
        painter.rect_filled(rect, 10, colors.primary_pressed);
    } else {
        design::horizontal_gradient(painter, rect, 10.0, start, colors.primary_pressed);
    }
    painter.line_segment(
        [
            rect.left_top() + Vec2::new(10.0, 0.5),
            rect.right_top() + Vec2::new(-10.0, 0.5),
        ],
        Stroke::new(1.0_f32, Color32::from_white_alpha(36)),
    );
    let text_color = if ready {
        Color32::WHITE
    } else {
        Color32::WHITE.gamma_multiply(0.6)
    };
    let label = painter.layout_no_wrap(text.into(), design::semibold(14.0), text_color);
    let arrow_width = if arrow { 22.0 } else { 0.0 };
    let left = rect.center().x - (label.size().x + arrow_width) / 2.0;
    let label_width = label.size().x;
    painter.galley(
        egui::pos2(left, rect.center().y - label.size().y / 2.0),
        label,
        text_color,
    );
    if arrow {
        design::draw(
            painter,
            Rect::from_center_size(
                egui::pos2(left + label_width + 14.0, rect.center().y),
                Vec2::splat(14.0),
            ),
            Icon::Arrow,
            text_color,
        );
    }
    if !ready {
        painter.rect_filled(rect, 10, colors.modal.gamma_multiply(0.35));
    }
    crate::keyboard::focus(ui, &response);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ready, text));
    if ready {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

fn text_link(ui: &mut egui::Ui, size: Vec2, text: &str, enabled: bool) -> egui::Response {
    let colors = crate::theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(
        size,
        if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    if enabled && response.hovered() {
        ui.painter()
            .rect_filled(rect, 10, mix(colors.modal, colors.accent, 0.08));
    }
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        design::semibold(13.0),
        if enabled {
            colors.accent
        } else {
            colors.subtle
        },
    );
    crate::keyboard::focus(ui, &response);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, text));
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}
