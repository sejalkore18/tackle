//! Load and validate the remembered account before exposing its data to the UI.
use std::sync::mpsc;

use eframe::egui;
#[cfg(any(not(feature = "snapshots"), test))]
use tackle::storage::Repository;

use super::{Tackle, account_loading::Loaded, filter_preferences::Preferences, theme};

pub(super) struct Opened {
    appearance: theme::Appearance,
    preferences: Result<Preferences, String>,
    appearance_error: Option<String>,
    account: Result<Option<Loaded>, String>,
}

#[cfg(any(not(feature = "snapshots"), test))]
fn read_account(base: &Repository) -> Result<Option<Loaded>, String> {
    super::session::username(base)?
        .map(|username| Loaded::cached(base, &username))
        .transpose()
}

#[cfg(any(not(feature = "snapshots"), test))]
pub(super) fn open(
    base: &Repository,
    ctx: &egui::Context,
) -> Result<mpsc::Receiver<Opened>, String> {
    let base = Repository::new(base.path.clone());
    let ctx = ctx.clone();
    let (send, receive) = mpsc::channel();
    std::thread::Builder::new()
        .name("tackle-open-account".into())
        .spawn(move || {
            let (appearance, appearance_error) = theme::Appearance::load(&base);
            let preferences = base
                .load_view_preferences::<Preferences>()
                .and_then(|preferences| {
                    let preferences = preferences.unwrap_or_default();
                    preferences.validate()?;
                    Ok(preferences)
                });
            let account = read_account(&base);
            let _ = send.send(Opened {
                appearance,
                preferences,
                appearance_error,
                account,
            });
            ctx.request_repaint();
        })
        .map_err(|error| format!("Could not start opening saved data: {error}"))?;
    Ok(receive)
}

impl Tackle {
    pub(super) fn poll_startup(&mut self, ctx: &egui::Context) {
        let Some(receiver) = &self.startup else {
            return;
        };
        match receiver.try_recv() {
            Ok(opened) => {
                self.startup = None;
                self.appearance = opened.appearance;
                match opened.preferences {
                    Ok(preferences) => self.column_preferences = preferences,
                    Err(error) => {
                        self.preferences_blocked = true;
                        self.error = error;
                    }
                }
                self.install_remembered(opened.account, ctx);
                if let Some(error) = opened.appearance_error {
                    self.error = error;
                }
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.startup = None;
                self.sign_in
                    .set_error("Opening saved data was interrupted. Please sign in again.".into());
            }
        }
    }

    fn install_remembered(&mut self, account: Result<Option<Loaded>, String>, ctx: &egui::Context) {
        match account {
            Ok(Some(loaded)) => {
                self.activate_account(loaded);
                #[cfg(any(not(feature = "snapshots"), test))]
                self.account_refresh.request();
                ctx.request_repaint();
            }
            Ok(None) => {}
            Err(error) => self.sign_in.set_error(error),
        }
    }

    #[cfg(test)]
    pub(super) fn restore_session(&mut self, ctx: &egui::Context) {
        if self.base_storage_error.is_none() {
            self.install_remembered(read_account(&self.base_repo), ctx);
        }
    }
}
