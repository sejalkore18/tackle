//! Reload complete account data without racing local saves or background uploads.
use std::sync::mpsc;

use eframe::egui;
use tackle::storage::Repository;

use super::{Tackle, View, account_loading::Loaded};

pub(super) const ERROR_PREFIX: &str = "Could not reload your data.";

// Repository saves use atomic rename. File identities let the UI reject a prepared
// refresh if a local save or a completed upload replaced any of its inputs.
#[derive(PartialEq)]
struct CacheStamp(Vec<Option<(u64, std::time::SystemTime)>>);
impl CacheStamp {
    fn read(repo: &Repository, base: &Repository) -> std::io::Result<Self> {
        use std::os::unix::fs::MetadataExt;
        let paths = [
            repo.path.clone(),
            repo.path.with_file_name("workspace-links.json"),
            repo.path.with_file_name("view-filters.json"),
            base.path.with_file_name("deleted-workspaces.json"),
        ];
        paths
            .into_iter()
            .map(|path| match std::fs::metadata(path) {
                Ok(m) => Ok(Some((m.ino(), m.modified()?))),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(e),
            })
            .collect::<Result<_, _>>()
            .map(Self)
    }
}

#[derive(Default)]
pub(super) struct Service {
    requested: bool,
    full: bool,
    writing: bool,
    stamp: Option<CacheStamp>,
    ready: Option<mpsc::Receiver<()>>,
    grant: Option<mpsc::Sender<()>>,
    waiting: bool,
    pending: Option<mpsc::Receiver<Result<Loaded, String>>>,
    focused: Option<bool>,
    #[cfg(not(any(test, feature = "snapshots")))]
    last_check: Option<std::time::Instant>,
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

    pub fn writing(&self) -> bool {
        self.writing
    }

    pub fn request_full(&mut self) {
        self.request();
        self.full = true;
    }

    pub fn requested(&self) -> bool {
        self.requested
    }

    fn start(&mut self, base: &Repository, repo: &Repository, username: &str, ctx: &egui::Context) {
        self.requested = false;
        #[cfg(not(any(test, feature = "snapshots")))]
        {
            self.last_check = Some(std::time::Instant::now());
        }
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        self.stamp = match CacheStamp::read(repo, base) {
            Ok(stamp) => Some(stamp),
            Err(error) => {
                let _ = tx.send(Err(format!("Could not inspect the account cache: {error}")));
                ctx.request_repaint();
                return;
            }
        };
        ctx.request_repaint();
        #[cfg(test)]
        {
            self.writing = true;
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
            let (notify, ready) = mpsc::channel();
            let (grant, permission) = mpsc::channel();
            self.ready = Some(ready);
            self.grant = Some(grant);
            let full = self.full;
            if std::thread::Builder::new()
                .name("tackle-reload".into())
                .spawn(move || {
                    let mut authorized = false;
                    let result = Loaded::refresh(&base, &username, full, || {
                        if !authorized {
                            notify.send(()).map_err(|_| "Refresh superseded.")?;
                            ctx.request_repaint();
                            permission.recv().map_err(|_| "Refresh superseded.")?;
                            authorized = true;
                        }
                        Ok(())
                    });
                    let _ = tx.send(result);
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

    fn allow_write(&mut self, repo: &Repository, base: &Repository, idle: bool) {
        self.waiting |= self.ready.as_ref().is_some_and(|rx| rx.try_recv().is_ok());
        if !self.waiting || !idle {
            return;
        }
        self.waiting = false;
        if let Some(grant) = self.grant.take() {
            if CacheStamp::read(repo, base).ok().as_ref() == self.stamp.as_ref() {
                self.writing = grant.send(()).is_ok();
            } else {
                // Dropping both channels cancels the old worker before its first write.
                self.pending = None;
                self.requested = true;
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
        self.ready = None;
        self.grant = None;
        self.writing = false;
        self.full = false;
        Some(result)
    }
}

impl Tackle {
    pub(super) fn update_refresh(&mut self, ctx: &egui::Context) {
        let focused = ctx.input(|input| input.focused);
        #[cfg(not(any(test, feature = "snapshots")))]
        if focused && self.auth.username.is_some() {
            let interval = std::time::Duration::from_secs(60);
            let elapsed = self
                .account_refresh
                .last_check
                .get_or_insert_with(std::time::Instant::now)
                .elapsed();
            if elapsed >= interval {
                self.account_refresh.request();
            } else {
                ctx.request_repaint_after(interval - elapsed);
            }
        }
        if self.account_refresh.focused.replace(focused) == Some(false)
            && focused
            && self.auth.username.is_some()
        {
            self.account_refresh.request();
        }
        let idle = self.dialog.is_none()
            && !self.board_state.is_dragging()
            && !super::sidebar_projects::is_dragging(ctx)
            && !egui::Popup::is_any_open(ctx)
            && !self.workspace_accounts.busy()
            && !self.workspace_deletion.pending()
            && !self.collaborators.busy();
        self.account_refresh
            .allow_write(&self.repo, &self.base_repo, idle);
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
                    self.error = format!("{ERROR_PREFIX} Cached data remains available. {error}");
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
            self.account_refresh
                .start(&self.base_repo, &self.repo, username, ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prepared_refresh_yields_to_local_saves_and_open_drafts() {
        let dir = std::env::temp_dir().join(format!(
            "tackle-refresh-{}",
            mongodb::bson::oid::ObjectId::new()
        ));
        let repo = Repository::new(dir.join("workspace.json"));
        let mut state = tackle::model::Workspace::demo();
        repo.save(&state).unwrap();
        let (grant, permission) = mpsc::channel();
        let mut service = Service {
            stamp: Some(CacheStamp::read(&repo, &repo).unwrap()),
            grant: Some(grant),
            waiting: true,
            ..Default::default()
        };
        service.allow_write(&repo, &repo, false);
        assert!(!service.writing() && permission.try_recv() == Err(mpsc::TryRecvError::Empty));
        state.issues[0].title = "Saved during network read".into();
        repo.save(&state).unwrap();
        service.allow_write(&repo, &repo, true);
        assert!(service.requested() && !service.writing());
        assert_eq!(permission.try_recv(), Err(mpsc::TryRecvError::Disconnected));
        assert_eq!(repo.load().unwrap(), Some(state));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
