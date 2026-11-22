//! Reload complete account data without racing local saves or background uploads.
use std::sync::mpsc;

use eframe::egui;
use tackle::storage::Repository;

use super::{Tackle, View, account_loading};

pub(super) const ERROR_PREFIX: &str = "Could not reload your data.";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Request {
    Check,
    Full,
}

struct Failure {
    message: String,
    storage_blocked: bool,
    preferences_blocked: bool,
}

impl Failure {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            storage_blocked: false,
            preferences_blocked: false,
        }
    }

    fn check_cache(message: String, repo: &Repository) -> Self {
        Self {
            message,
            storage_blocked: !matches!(repo.load(), Ok(Some(_)))
                || super::workspace_accounts::Registry::read_links(repo).is_err(),
            preferences_blocked: repo
                .load_view_preferences::<super::filter_preferences::Preferences>()
                .and_then(|preferences| preferences.unwrap_or_default().validate())
                .is_err(),
        }
    }
}

// A successful check only carries a replacement when the UI needs to install it.
type ResultMessage = Result<Option<account_loading::Loaded>, Failure>;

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
    requested: Option<Request>,
    running: Option<Request>,
    writing: bool,
    stamp: Option<CacheStamp>,
    ready: Option<mpsc::Receiver<()>>,
    grant: Option<mpsc::Sender<()>>,
    waiting: bool,
    pending: Option<mpsc::Receiver<ResultMessage>>,
    #[cfg(any(not(feature = "snapshots"), test))]
    last_check: Option<f64>,
    #[cfg(test)]
    pub test_result: Option<Result<tackle::model::Workspace, String>>,
}

impl Service {
    #[cfg(any(not(feature = "snapshots"), test))]
    pub fn request(&mut self) {
        if !self.busy() {
            self.requested.get_or_insert(Request::Check);
        }
    }

    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    pub fn writing(&self) -> bool {
        self.writing
    }

    pub fn request_full(&mut self) {
        if !self.manual() {
            self.requested = Some(Request::Full);
        }
    }

    pub fn requested(&self) -> bool {
        self.requested.is_some()
    }

    pub fn reloading(&self) -> bool {
        self.running == Some(Request::Full)
    }

    pub fn manual(&self) -> bool {
        self.reloading() || self.requested == Some(Request::Full)
    }

    fn start(
        &mut self,
        base: &Repository,
        repo: &Repository,
        username: &str,
        revalidate_cache: bool,
        ctx: &egui::Context,
    ) {
        self.running = self.requested.take();
        let full = self.reloading() || revalidate_cache;
        #[cfg(any(not(feature = "snapshots"), test))]
        {
            self.last_check = Some(ctx.input(|input| input.time));
        }
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        self.stamp = match CacheStamp::read(repo, base) {
            Ok(stamp) => Some(stamp),
            Err(error) => {
                let _ = tx.send(Err(Failure::new(format!(
                    "Could not inspect the account cache: {error}"
                ))));
                ctx.request_repaint();
                return;
            }
        };
        ctx.request_repaint();
        #[cfg(test)]
        {
            let result = match self.test_result.take() {
                Some(Ok(state)) => {
                    self.writing = true;
                    account_loading::Loaded::for_test(base, username, state).map(Some)
                }
                Some(Err(error)) => Err(error),
                None => account_loading::Loaded::cached(base, username)
                    .map(|loaded| full.then_some(loaded)),
            }
            .map_err(|error| Failure::check_cache(error, repo));
            let _ = tx.send(result);
            ctx.request_repaint();
        }
        #[cfg(not(test))]
        {
            let base = Repository::new(base.path.clone());
            let repo = Repository::new(repo.path.clone());
            let username = username.to_owned();
            let ctx = ctx.clone();
            let (notify, ready) = mpsc::channel();
            let (grant, permission) = mpsc::channel();
            self.ready = Some(ready);
            self.grant = Some(grant);
            if std::thread::Builder::new()
                .name("tackle-reload".into())
                .spawn(move || {
                    let mut authorized = false;
                    let result = account_loading::Loaded::refresh(&base, &username, full, || {
                        if !authorized {
                            notify.send(()).map_err(|_| "Refresh superseded.")?;
                            ctx.request_repaint();
                            permission.recv().map_err(|_| "Refresh superseded.")?;
                            authorized = true;
                        }
                        Ok(())
                    })
                    .map(|result| match result {
                        account_loading::Refresh::Unchanged(_) if !authorized => None,
                        account_loading::Refresh::Unchanged(loaded)
                        | account_loading::Refresh::Updated(loaded) => Some(loaded),
                    })
                    .map_err(|error| Failure::check_cache(error, &repo));
                    let _ = tx.send(result);
                    ctx.request_repaint();
                })
                .is_err()
            {
                let (tx, rx) = mpsc::channel();
                let _ = tx.send(Err(Failure::new(
                    "Could not start reloading. Please try again.",
                )));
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
                self.ready = None;
                let superseded = self.running.take().unwrap_or(Request::Check);
                self.requested.get_or_insert(superseded);
            }
        }
    }

    fn poll(&mut self) -> Option<ResultMessage> {
        let result = match self.pending.as_ref()?.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(mpsc::TryRecvError::Disconnected) => {
                Err(Failure::new("Reload was interrupted. Please try again."))
            }
        };
        self.pending = None;
        self.ready = None;
        self.grant = None;
        self.writing = false;
        self.running = None;
        Some(result)
    }
}

impl Tackle {
    pub(super) fn update_refresh(&mut self, ctx: &egui::Context) {
        #[cfg(any(not(feature = "snapshots"), test))]
        if self.auth.username.is_some() && ctx.input(|input| input.focused) {
            let now = ctx.input(|input| input.time);
            let due = *self.account_refresh.last_check.get_or_insert(now) + 60.0;
            if now >= due {
                self.account_refresh.request();
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(due - now));
            }
        }
        let idle = !self.edits.busy()
            && self.dialog.is_none()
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
                Ok(None) => {
                    self.workspace_accounts.retry();
                    self.collaborators.refresh_next_use();
                    if self.error.starts_with(ERROR_PREFIX)
                        || self.error.starts_with("Workspace saved locally")
                    {
                        self.error.clear();
                    }
                }
                Ok(Some(loaded)) => {
                    self.state = loaded.state.into();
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
                    self.collaborators.reload();
                }
                Err(failure) => {
                    // Network failures keep offline editing available. Corrupt local files
                    // must retain the same read-only protection as a failed initial load.
                    self.storage_blocked |= failure.storage_blocked;
                    self.preferences_blocked |= failure.preferences_blocked;
                    self.error = format!(
                        "{ERROR_PREFIX} Cached data remains available. {}",
                        failure.message
                    );
                }
            }
        }
        self.collaborators.poll();
    }

    pub(super) fn start_refresh_if_ready(&mut self, ctx: &egui::Context) {
        if self.account_refresh.requested()
            && !self.account_refresh.busy()
            && !self.edits.busy()
            && self.view != View::SignIn
            && self.dialog.is_none()
            && !self.board_state.is_dragging()
            && !egui::Popup::is_any_open(ctx)
            && !self.workspace_accounts.busy()
            && !self.workspace_deletion.pending()
            && !self.collaborators.busy()
            && let Some(username) = self.auth.username.as_deref()
        {
            self.account_refresh.start(
                &self.base_repo,
                &self.repo,
                username,
                self.storage_blocked || self.preferences_blocked,
                ctx,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_reload_waits_for_the_running_background_check() {
        let (result, pending) = mpsc::channel();
        let mut service = Service {
            running: Some(Request::Check),
            pending: Some(pending),
            ..Default::default()
        };
        service.request_full();
        assert!(service.manual() && !service.reloading());
        assert!(result.send(Ok(None)).is_ok());
        assert!(matches!(service.poll(), Some(Ok(None))));
        assert!(service.requested() && service.manual());
        assert!(!service.busy());
    }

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
