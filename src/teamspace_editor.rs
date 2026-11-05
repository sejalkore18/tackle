use super::{
    design::{self, Icon, icon_button, mix},
    primary,
};
use eframe::egui::{self, Align, FontId, Frame, Id, Layout, Margin, RichText, Stroke, Vec2};

#[derive(Default)]
pub struct Actions {
    pub close: bool,
    pub save: bool,
}

pub fn show(
    ui: &mut egui::Ui,
    name: &mut String,
    focus_name: &mut bool,
    storage: &mut super::Storage,
    error: &str,
) -> Actions {
    let colors = crate::theme::palette(ui.ctx());
    let mut actions = Actions::default();
    ui.set_width(480.0);
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    Frame::new()
        .inner_margin(Margin::symmetric(24, 18))
        .show(ui, |ui| {
            ui.set_width(432.0);
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(36.0), egui::Sense::hover());
                ui.painter()
                    .rect_filled(rect, 9, mix(colors.card, colors.accent, 0.12));
                ui.painter().rect_stroke(
                    rect,
                    9,
                    Stroke::new(1.0_f32, mix(colors.border, colors.accent, 0.25)),
                    egui::StrokeKind::Inside,
                );
                super::design::draw(
                    ui.painter(),
                    rect.shrink(9.0),
                    Icon::Projects,
                    colors.accent,
                );
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 5.0;
                    ui.label(RichText::new("Create a workspace").font(design::semibold(18.0)));
                    ui.label(
                        RichText::new("A home for your projects and ideas.")
                            .size(10.0)
                            .color(colors.muted),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, Icon::Close, "Close · Escape").clicked() {
                        actions.close = true;
                    }
                });
            });
        });
    rule(ui);
    Frame::new().inner_margin(24).show(ui, |ui| {
        ui.set_width(432.0);
        ui.spacing_mut().item_spacing.y = 7.0;
        ui.label(
            RichText::new("Workspace name")
                .size(11.0)
                .color(colors.text),
        );
        let response = ui.add_sized(
            [432.0, 40.0],
            egui::TextEdit::singleline(name)
                .id(Id::new("teamspace_name"))
                .font(FontId::proportional(13.0))
                .margin(Vec2::new(12.0, 11.0))
                .hint_text(RichText::new("e.g. Acme Studio").color(colors.muted)),
        );
        if *focus_name {
            response.request_focus();
            *focus_name = false;
        }
        ui.add_space(2.0);
        if error.is_empty() {
            ui.label(
                RichText::new("Use your team, company, or personal workspace name.")
                    .size(10.0)
                    .color(colors.muted),
            );
        } else {
            ui.add(
                egui::Label::new(
                    RichText::new(error)
                        .size(10.5)
                        .color(ui.visuals().error_fg_color),
                )
                .wrap(),
            );
        }
        ui.add_space(13.0);
        ui.label(RichText::new("Storage").size(11.0));
        if let Some(selected) =
            super::workspace_storage::picker(ui, "new_workspace_storage", *storage, true)
        {
            *storage = selected;
        }
        ui.label(
            RichText::new(super::workspace_storage::description(*storage))
                .size(10.5)
                .color(colors.muted),
        );
        ui.add_space(13.0);
        Frame::new()
            .fill(mix(colors.bg, colors.card, 0.7))
            .stroke(Stroke::new(1.0_f32, colors.border))
            .corner_radius(7)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.set_width(408.0);
                ui.horizontal(|ui| {
                    super::design::icon(ui, Icon::Board, colors.muted, 15.0);
                    ui.add_space(8.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new("Add projects and issues once your workspace is ready.")
                                .size(10.5)
                                .color(colors.muted),
                        )
                        .wrap(),
                    );
                });
            });
    });
    rule(ui);
    Frame::new()
        .inner_margin(Margin::symmetric(24, 14))
        .show(ui, |ui| {
            ui.set_width(432.0);
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.horizontal(|ui| {
                design::mono_pill(ui, "⌘↵", colors.muted);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary(ui, "Create workspace").clicked() {
                        actions.save = true;
                    }
                    if ui
                        .add(egui::Button::new("Cancel").min_size(Vec2::new(64.0, 30.0)))
                        .clicked()
                    {
                        actions.close = true;
                    }
                });
            });
        });
    actions
}

fn rule(ui: &mut egui::Ui) {
    let colors = crate::theme::palette(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(Vec2::new(480.0, 1.0), egui::Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0_f32, colors.border),
    );
}
