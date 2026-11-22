//! Inline notices and global toasts with full diagnostics available on demand.
use std::{borrow::Cow, time::Duration};

use eframe::egui::{self, Frame, Id, Margin, RichText, Stroke, Vec2};

use super::{design, keyboard};

enum Details<'a> {
    Text(&'a str),
    Conflicts(Vec<&'a str>),
}

enum Tone {
    Error,
    Warning,
    Success,
}

pub(super) struct Confirmation {
    message: String,
    expires_at: Option<f64>,
}

struct Notice<'a> {
    title: &'a str,
    body: Cow<'a, str>,
    details: Option<Details<'a>>,
    tone: Tone,
    compact: bool,
}

impl<'a> Notice<'a> {
    fn error(title: &'a str, message: &'a str) -> Self {
        let original = message;
        let message = message.trim();
        if let Some(details) = message.strip_prefix("409 Conflict:") {
            let deleted = details.contains("deleted elsewhere");
            return Self {
                title: if deleted {
                    "Item no longer available"
                } else {
                    "Changes need review"
                },
                body: Cow::Borrowed(if deleted {
                    "Your draft is still open. Copy any text you need before closing it."
                } else {
                    "Your draft is safe. Review the latest values in Details, then save again to keep or merge your changes."
                }),
                details: Some(Details::Text(details.trim())),
                tone: Tone::Warning,
                compact: true,
            };
        }
        let database = message.contains("MongoDB");
        let diagnostic = message.contains("os error")
            || message.contains(" at line ")
            || message.contains(" at column ")
            || message.contains("BSON");
        let extensive = database
            || diagnostic
            || message.chars().take(191).count() > 190
            || message.lines().take(3).count() > 2;
        let body = if database {
            Cow::Borrowed(
                "The database request couldn’t finish. Check Details for the cause and recovery steps, then try again.",
            )
        } else if diagnostic {
            let context = message
                .split_once(':')
                .map(|(context, _)| context)
                .filter(|context| {
                    context.chars().take(141).count() <= 140 && !context.contains('\n')
                });
            context.map_or(
                Cow::Borrowed("Open Details for the full message and recovery steps."),
                |context| {
                    Cow::Owned(format!(
                        "{}. See Details for the full cause.",
                        context.trim_end_matches('.')
                    ))
                },
            )
        } else if extensive {
            let first = message.split_once(". ").map_or(message, |(first, _)| first);
            if first.chars().take(171).count() <= 170 && !first.contains('\n') {
                Cow::Owned(format!("{}.", first.trim_end_matches('.')))
            } else {
                Cow::Borrowed("Open Details for the full message and recovery steps.")
            }
        } else {
            Cow::Borrowed(message)
        };
        Self {
            title,
            body,
            details: extensive.then_some(Details::Text(original)),
            tone: Tone::Error,
            compact: true,
        }
    }

    fn show(
        self,
        ui: &mut egui::Ui,
        id: Id,
        actions: bool,
        add_actions: impl FnOnce(&mut egui::Ui),
    ) {
        let colors = crate::theme::palette(ui.ctx());
        let (tint, fill, icon) = match self.tone {
            Tone::Error => (
                colors.danger,
                design::mix(colors.card, colors.error_bg, 0.16),
                design::Icon::Alert,
            ),
            Tone::Warning => (
                colors.high,
                design::mix(colors.card, colors.high, 0.035),
                design::Icon::Alert,
            ),
            Tone::Success => (
                colors.categories[1],
                design::mix(colors.card, colors.categories[1], 0.035),
                design::Icon::Check,
            ),
        };
        let width = ui.available_width();
        let frame = Frame::new()
            .fill(fill)
            .stroke(Stroke::new(1.0_f32, design::mix(colors.border, tint, 0.22)))
            .corner_radius(8)
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.set_width((width - 26.0).max(100.0));
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
                ui.horizontal_top(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(20.0), egui::Sense::hover());
                    ui.painter()
                        .rect_filled(rect, 5, design::mix(colors.card, tint, 0.10));
                    design::draw(ui.painter(), rect.shrink(2.0), icon, tint);
                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width());
                        if !self.compact || self.details.is_some() {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(self.title)
                                        .font(design::semibold(12.0))
                                        .color(colors.text),
                                )
                                .wrap(),
                            );
                        }
                        ui.add(
                            egui::Label::new(
                                RichText::new(self.body.as_ref())
                                    .size(11.5)
                                    .color(colors.muted),
                            )
                            .wrap(),
                        );
                        if self.details.is_some() || actions {
                            ui.add_space(3.0);
                            ui.horizontal_wrapped(|ui| {
                                if let Some(details) = &self.details {
                                    details_button(ui, id, details);
                                }
                                add_actions(ui);
                            });
                        }
                    });
                });
            });
        ui.interact(frame.response.rect, id, egui::Sense::hover());
    }
}

fn details_button(ui: &mut egui::Ui, id: Id, details: &Details<'_>) {
    let response = action(ui, "Details");
    ui.interact(response.rect, id.with("details"), egui::Sense::hover());
    let popup_width = (ui.ctx().content_rect().width() - 48.0).clamp(220.0, 520.0);
    keyboard::property_menu(ui, &response, popup_width, |ui| {
        let colors = crate::theme::palette(ui.ctx());
        Frame::new().inner_margin(10).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            ui.label(
                RichText::new("Error details")
                    .font(design::semibold(12.0))
                    .color(colors.text),
            );
            egui::ScrollArea::vertical()
                .id_salt(id.with("details_scroll"))
                .max_height((ui.ctx().content_rect().height() * 0.35).clamp(100.0, 260.0))
                .show(ui, |ui| {
                    ui.style_mut().interaction.selectable_labels = false;
                    match details {
                        Details::Text(text) => {
                            detail_text(ui, text);
                        }
                        Details::Conflicts(fields) => {
                            for field in fields {
                                detail_text(ui, field);
                                ui.add_space(6.0);
                            }
                        }
                    }
                });
            let copy = action(ui, "Copy details");
            ui.interact(copy.rect, id.with("copy_details"), egui::Sense::hover());
            if keyboard::menu_choice(ui, copy).clicked() {
                let text = match details {
                    Details::Text(text) => (*text).to_owned(),
                    Details::Conflicts(fields) => fields.join("\n\n"),
                };
                ui.ctx().copy_text(text);
                ui.close();
            }
        });
    });
}

fn detail_text(ui: &mut egui::Ui, text: &str) {
    let colors = crate::theme::palette(ui.ctx());
    if let Some((label, value)) = text.split_once(": remote value “") {
        ui.label(
            RichText::new(label.replace('_', " "))
                .font(design::medium(11.5))
                .color(colors.text),
        );
        ui.label(
            RichText::new("Latest saved value")
                .size(10.5)
                .color(colors.subtle),
        );
        ui.add(
            egui::Label::new(
                RichText::new(
                    value
                        .rsplit_once("”. Your draft is preserved.")
                        .map_or(value, |(value, _)| value)
                        .trim_end_matches('”'),
                )
                .size(11.5)
                .color(colors.muted),
            )
            .wrap(),
        );
    } else {
        ui.add(egui::Label::new(RichText::new(text).size(11.5).color(colors.muted)).wrap());
    }
}

fn action(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let response =
        ui.add(egui::Button::new(RichText::new(label).size(11.5)).min_size(Vec2::new(0.0, 28.0)));
    keyboard::focus(ui, &response);
    response
}

pub(super) fn error(ui: &mut egui::Ui, id: impl std::hash::Hash, title: &str, message: &str) {
    if !message.trim().is_empty() {
        let id = Id::new(id);
        ui.push_id(id, |ui| {
            Notice::error(title, message).show(ui, id, false, |_| {})
        });
    }
}

impl super::Tackle {
    pub(super) fn confirm(&mut self, message: impl Into<String>) {
        self.confirmation = Some(Confirmation {
            message: message.into(),
            expires_at: None,
        });
    }

    pub(super) fn show_toasts(&mut self, ctx: &egui::Context, enabled: bool) {
        if let Some(confirmation) = &mut self.confirmation {
            let now = ctx.input(|input| input.time);
            let expires_at = *confirmation.expires_at.get_or_insert(now + 8.0);
            if now >= expires_at {
                self.confirmation = None;
            } else {
                ctx.request_repaint_after(Duration::from_secs_f64(expires_at - now));
            }
        }
        let conflicts = self.workspace_accounts.has_conflicts();
        let show_error = !self.error.is_empty() || conflicts || self.edits.has_failed_draft();
        if !show_error && self.confirmation.is_none() {
            return;
        }
        egui::Area::new(Id::new("global_toasts"))
            .order(egui::Order::Middle)
            .anchor(egui::Align2::RIGHT_BOTTOM, Vec2::splat(-20.0))
            .default_width(400.0)
            .enabled(enabled)
            .show(ctx, |ui| {
                ui.set_width(400.0);
                ui.spacing_mut().item_spacing.y = 8.0;
                if let Some(confirmation) = &self.confirmation {
                    let mut dismiss = false;
                    Notice {
                        title: "",
                        body: Cow::Borrowed(&confirmation.message),
                        details: None,
                        tone: Tone::Success,
                        compact: true,
                    }
                    .show(ui, Id::new("workspace_confirmation"), true, |ui| {
                        dismiss = action(ui, "Dismiss").clicked();
                    });
                    if dismiss {
                        self.confirmation = None;
                    }
                }
                if show_error {
                    self.error_toast(ui, conflicts);
                }
            });
    }

    fn error_toast(&mut self, ui: &mut egui::Ui, conflicts: bool) {
        if let Some(error) = self.edits.failed_draft_error() {
            let mut reopen = false;
            Notice {
                title: "Couldn’t save your changes",
                body: Cow::Borrowed("Your draft is available to reopen."),
                details: Some(Details::Text(error)),
                tone: Tone::Error,
                compact: false,
            }
            .show(ui, Id::new("unsaved_workspace_draft"), true, |ui| {
                let response = action(ui, "Reopen draft");
                ui.interact(
                    response.rect,
                    Id::new("reopen_unsaved_draft"),
                    egui::Sense::hover(),
                );
                reopen = response.clicked();
            });
            if reopen {
                self.reopen_failed_edit();
            }
            return;
        }
        let reload_failed = self.error.starts_with(super::account_refresh::ERROR_PREFIX);
        let mut notice = Notice::error("Something needs attention", &self.error);
        if conflicts {
            notice = Notice {
                title: "Changes need review",
                body: Cow::Borrowed(
                    "Your changes are saved on this device. Review the conflicting fields before syncing.",
                ),
                details: Some(Details::Conflicts(
                    self.workspace_accounts.conflict_fields().collect(),
                )),
                tone: Tone::Warning,
                compact: false,
            };
        } else if self.storage_blocked {
            notice.title = "Storage needs attention";
            notice.body = Cow::Borrowed(
                "Editing is paused to protect your saved data. Check Details for the cause and recovery steps.",
            );
            notice.details = Some(Details::Text(&self.error));
        } else if self.error.starts_with("Workspace saved locally") {
            notice.title = "Changes saved on this device";
            notice.body = Cow::Borrowed(
                "Sync couldn’t finish. Your local changes are safe; try syncing again when you’re ready.",
            );
            notice.details = Some(Details::Text(&self.error));
        } else if reload_failed {
            notice.title = "Couldn’t reload your data";
            notice.body =
                Cow::Borrowed("Your cached data is still available. Check Details or retry sync.");
            notice.details = Some(Details::Text(&self.error));
        }
        notice.compact = false;
        if !conflicts && self.error.trim_start().starts_with("409 Conflict:") {
            notice.body = Cow::Borrowed(
                "Review Details before retrying this action. Reload the workspace if the item has changed or is no longer available.",
            );
        }
        let retry_reloads = reload_failed && !conflicts && !self.storage_blocked;
        let retry_available = retry_reloads || self.workspace_accounts.needs_retry();
        let retrying = retry_reloads && self.account_refresh.manual();
        let dismissible = !conflicts && !self.storage_blocked;
        let mut retry = false;
        let mut dismiss = false;
        notice.show(
            ui,
            Id::new("workspace_error"),
            retry_available || dismissible,
            |ui| {
                if retry_available {
                    let (label, hint) = if conflicts {
                        ("Keep local and sync", "Use your local choices for the reviewed conflicts. New remote changes will be checked again.")
                    } else if retry_reloads {
                        ("Retry sync", "Reload your data and resume syncing saved local changes.")
                    } else {
                        ("Retry sync", "Try syncing your saved local changes again.")
                    };
                    let button = ui.add_enabled_ui(!retrying, |ui| action(ui, label)).inner;
                    ui.interact(button.rect, Id::new("retry_workspace_sync"), egui::Sense::hover());
                    retry = button.on_hover_text(hint).clicked();
                }
                if dismissible {
                    let button = action(ui, "Dismiss");
                    ui.interact(button.rect, Id::new("dismiss_workspace_error"), egui::Sense::hover());
                    dismiss = button.clicked();
                }
            },
        );
        if retry && retry_reloads {
            self.account_refresh.request_full();
        } else if retry {
            match self.queue_write(
                |_, repo, _, registry| {
                    registry.confirm_local_and_retry(repo)?;
                    Ok(super::workspace_edits::Effect::ResumeSync)
                },
                super::workspace_edits::WriteKind::Edit,
            ) {
                Ok(()) => self.error.clear(),
                Err(error) => self.error = error,
            }
        } else if dismiss {
            self.error.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validation_stays_actionable_and_unknown_diagnostics_are_retained_in_full() {
        let validation = "Estimate bounds must be positive whole numbers or zero.";
        let notice = Notice::error("Check your filters", validation);
        assert_eq!(notice.body, validation);
        assert!(notice.details.is_none());
        let diagnostic = format!(
            "Unexpected response: {}",
            "long technical context café ☕\n".repeat(100)
        );
        let notice = Notice::error("Couldn’t save issue", &diagnostic);
        assert!(notice.body.chars().count() < 190);
        assert!(
            !notice.body.contains("safe"),
            "Unknown failures must not invent a data-safety guarantee"
        );
        assert!(matches!(notice.details, Some(Details::Text(text)) if text == diagnostic));
    }

    #[test]
    fn conflict_and_database_notices_separate_guidance_from_diagnostics() {
        let conflict =
            "409 Conflict: Issue PLT-1 · title: remote value “New title”. Your draft is preserved.";
        let notice = Notice::error("Couldn’t save issue", conflict);
        assert_eq!(notice.title, "Changes need review");
        assert!(!notice.body.contains("409"));
        assert!(notice.body.contains("save again"));
        assert!(matches!(notice.details, Some(Details::Text(text)) if text.contains("New title")));
        let filesystem = "Could not save workspace: Permission denied (os error 13).";
        let notice = Notice::error("Couldn’t save issue", filesystem);
        assert!(!notice.body.contains("os error"));
        assert!(matches!(notice.details, Some(Details::Text(text)) if text == filesystem));
        let database = "MongoDB transactions are required for workspace synchronization.";
        let notice = Notice::error("Couldn’t sign in", database);
        assert!(!notice.body.contains("MongoDB"));
        assert!(matches!(notice.details, Some(Details::Text(text)) if text == database));
    }
}
