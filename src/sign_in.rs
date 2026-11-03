use eframe::egui::{self, Align, FontId, Frame, Id, Layout, Margin, RichText, Stroke, Vec2};

use super::{BORDER, CARD, MUTED, design};

#[derive(Default)]
pub(super) struct Draft {
    username: String,
    password: String,
    focused: bool,
    creating_user: bool,
    error: String,
}

impl Draft {
    pub(super) fn set_error(&mut self, message: String) {
        self.error = message;
    }
}

pub(super) fn show(
    ui: &mut egui::Ui,
    draft: &mut Draft,
    busy: bool,
) -> Option<super::auth::Request> {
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

    let width = 416.0_f32.min(ui.available_width() - 48.0);
    ui.add_space(((ui.available_height() - 470.0) / 2.0).max(16.0));
    let mut sign_in = false;
    ui.horizontal(|ui| {
        ui.add_space(((ui.available_width() - width) / 2.0).max(0.0));
        ui.allocate_ui_with_layout(Vec2::new(width, 0.0), Layout::top_down(Align::Min), |ui| {
            Frame::new()
                .fill(CARD)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .corner_radius(14)
                .inner_margin(Margin::same(28))
                .show(ui, |ui| {
                    let field_width = width - 56.0;
                    ui.set_width(field_width);
                    ui.spacing_mut().item_spacing.y = 6.0;
                    super::logo(ui, 56.0);
                    ui.add_space(14.0);
                    ui.label(
                        RichText::new(if draft.creating_user {
                            "Create new user"
                        } else {
                            "Welcome to Tackle"
                        })
                        .font(design::semibold(24.0)),
                    );
                    ui.label(
                        RichText::new("A focused space for your projects and issues.")
                            .size(12.0)
                            .color(MUTED),
                    );
                    ui.add_space(20.0);
                    ui.label(RichText::new("Username").font(design::medium(12.0)));
                    let username = ui.add_sized(
                        [field_width, 40.0],
                        egui::TextEdit::singleline(&mut draft.username)
                            .id(Id::new("sign_in_username"))
                            .interactive(!busy)
                            .font(FontId::proportional(13.0))
                            .hint_text("Enter your username")
                            .margin(Vec2::new(12.0, 11.0)),
                    );
                    if !draft.focused {
                        username.request_focus();
                        draft.focused = true;
                    }
                    ui.add_space(10.0);
                    ui.label(RichText::new("Password").font(design::medium(12.0)));
                    let password = ui.add_sized(
                        [field_width, 40.0],
                        egui::TextEdit::singleline(&mut draft.password)
                            .id(Id::new("sign_in_password"))
                            .interactive(!busy)
                            .font(FontId::proportional(13.0))
                            .hint_text("Enter your password")
                            .password(true)
                            .margin(Vec2::new(12.0, 11.0)),
                    );
                    ui.add_space(16.0);
                    let ready = !busy
                        && !draft.username.trim().is_empty()
                        && !draft.password.trim().is_empty();
                    let response = ui
                        .horizontal(|ui| {
                            let response = ui
                                .add_enabled_ui(ready, |ui| {
                                    super::primary(
                                        ui,
                                        if busy {
                                            "Connecting…"
                                        } else if draft.creating_user {
                                            "Create user"
                                        } else {
                                            "Sign in"
                                        },
                                    )
                                })
                                .inner;
                            let switch = ui.add_enabled(
                                !busy,
                                egui::Button::new(if draft.creating_user {
                                    "Back to sign in"
                                } else {
                                    "Create new user"
                                })
                                .min_size(Vec2::new(0.0, response.rect.height())),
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
                            response
                        })
                        .inner;
                    ui.interact(
                        response.rect,
                        Id::new("sign_in_submit"),
                        egui::Sense::hover(),
                    );
                    let enter = (username.has_focus()
                        || username.lost_focus()
                        || password.has_focus()
                        || password.lost_focus())
                        && ui.input_mut(|input| {
                            input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                        });
                    sign_in = ready && (response.clicked() || enter);
                    if !draft.error.is_empty() {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(&draft.error)
                                .size(11.0)
                                .color(egui::Color32::LIGHT_RED),
                        );
                    }
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new("Sign in to your Tackle account.")
                            .size(11.0)
                            .color(MUTED),
                    );
                });
            ui.add_space(14.0);
            ui.with_layout(Layout::top_down(Align::Center), |ui| {
                ui.label(
                    RichText::new("Your workspace stays on this Mac.")
                        .size(11.0)
                        .color(MUTED),
                );
            });
        });
    });
    sign_in.then(|| {
        draft.error.clear();
        super::auth::Request {
            username: draft.username.trim().to_owned(),
            password: zeroize::Zeroizing::new(std::mem::take(&mut draft.password)),
            create: draft.creating_user,
        }
    })
}
