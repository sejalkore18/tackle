//! Reload complete account data without racing local saves or background uploads.
use std::sync::mpsc;

use eframe::egui;
use tackle::storage::Repository;

use super::{Tackle, View, account_loading::Loaded};

#[derive(Default)]
pub(super) struct Service {
    requested: bool,
    pending: Option<mpsc::Receiver<Result<Loaded, String>>>,
    focused: Option<bool>,
    #[cfg(test)]
    pub test_result: Option<Result<tackle::model::Workspace, String>>,
}

impl Service {
    pub fn request(&mut self) {
        if !self.busy() {
            self.requested = true;
        }
    }

    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    pub fn requested(&self) -> bool {
        self.requested
    }

    fn start(&mut self, base: &Repository, username: &str, ctx: &egui::Context) {
        self.requested = false;
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        ctx.request_repaint();
        #[cfg(test)]
        {
            let result = match self.test_result.take() {
                Some(result) => result.and_then(|state| Loaded::for_test(base, username, state)),
                None => Loaded::cached(base, username),
            };
            let _ = tx.send(result);
            ctx.request_repaint();
        }
        #[cfg(not(test))]
        {
            let base = Repository::new(base.path.clone());
            let username = username.to_owned();
            let ctx = ctx.clone();
            if std::thread::Builder::new()
                .name("tackle-reload".into())
                .spawn(move || {
                    let _ = tx.send(Loaded::load(&base, &username, false));
                    ctx.request_repaint();
                })
                .is_err()
            {
                let (tx, rx) = mpsc::channel();
                let _ = tx.send(Err("Could not start reloading. Please try again.".into()));
                self.pending = Some(rx);
            }
        }
    }

    fn poll(&mut self) -> Option<Result<Loaded, String>> {
        let result = match self.pending.as_ref()?.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(mpsc::TryRecvError::Disconnected) => {
                Err("Reload was interrupted. Please try again.".into())
            }
        };
        self.pending = None;
        Some(result)
    }
}

impl Tackle {
    pub(super) fn update_refresh(&mut self, ctx: &egui::Context) {
        let focused = ctx.input(|input| input.focused);
        if self.account_refresh.focused.replace(focused) == Some(false)
            && focused
            && self.auth.username.is_some()
        {
            self.account_refresh.request();
        }
        if let Some(result) = self.account_refresh.poll() {
            match result {
                Ok(loaded) => {
                    self.state = loaded.state;
                    self.repo = loaded.repo;
                    self.workspace_accounts = loaded.registry;
                    self.column_preferences = loaded.preferences;
                    self.preferences_blocked = false;
                    self.storage_blocked = self.base_storage_error.is_some();
                    self.error.clear();
                    let missing_teamspace = !self
                        .state
                        .teamspaces
                        .iter()
                        .any(|team| team.id == self.teamspace);
                    if missing_teamspace {
                        self.teamspace = self.state.teamspaces.first().map_or(0, |team| team.id);
                    }
                    if missing_teamspace
                        || self.project.is_some_and(|id| {
                            !self.state.projects.iter().any(|project| {
                                project.id == id && project.teamspace_id == self.teamspace
                            })
                        })
                    {
                        let view = self.view;
                        self.select_project(
                            self.state
                                .projects
                                .iter()
                                .find(|project| project.teamspace_id == self.teamspace)
                                .map(|project| project.id),
                        );
                        self.view = view;
                    }
                    if self.teamspace == 0 {
                        self.view = View::Settings;
                    }
                    self.board_state = super::board::State::default();
                    self.collaborators.reload();
                }
                Err(error) => {
                    // Network failures keep offline editing available. Corrupt local files
                    // must retain the same read-only protection as a failed initial load.
                    self.storage_blocked |= !matches!(self.repo.load(), Ok(Some(_)))
                        || super::workspace_accounts::Registry::read_links(&self.repo).is_err();
                    self.preferences_blocked |= self
                        .repo
                        .load_view_preferences::<super::filter_preferences::Preferences>()
                        .and_then(|preferences| preferences.unwrap_or_default().validate())
                        .is_err();
                    self.error = format!(
                        "Could not reload your data. Cached data remains available. {error}"
                    );
                }
            }
        }
        self.collaborators.poll();
    }

    pub(super) fn start_refresh_if_ready(&mut self, ctx: &egui::Context) {
        if self.account_refresh.requested
            && self.auth.username.is_some()
            && self.view != View::SignIn
            && self.dialog.is_none()
            && !self.board_state.is_dragging()
            && !egui::Popup::is_any_open(ctx)
            && !self.workspace_accounts.busy()
            && !self.workspace_deletion.pending()
            && !self.collaborators.busy()
            && let Some(username) = self.auth.username.as_deref()
        {
            self.account_refresh.start(&self.base_repo, username, ctx);
        }
    }
}
