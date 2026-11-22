//! Permanent deletion jobs and scoped cleanup of this Mac's account caches.
use super::{
    filter_preferences::Preferences,
    workspace_accounts::{Link, Registry, Storage},
};
use eframe::egui;
#[cfg(not(any(test, feature = "snapshots")))]
use std::time::{Duration, Instant};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
};
use tackle::{
    model::Workspace,
    storage::{PreparedPurge, Repository},
};

#[derive(Clone)]
pub(super) struct Request {
    pub local_id: u64,
    pub name: String,
    pub remote: Option<String>,
    pub actor: String,
    pub base: PathBuf,
    pub current: PathBuf,
}
struct CachePurge {
    repo: Repository,
    purge: PreparedPurge,
    links: Vec<Link>,
    preferences: Preferences,
}
fn repositories(base: &Repository) -> Result<Vec<Repository>, String> {
    let mut repos = vec![Repository::new(base.path.clone())];
    let accounts = base
        .path
        .parent()
        .unwrap_or(Path::new("."))
        .join("accounts");
    if accounts.exists() {
        for entry in std::fs::read_dir(accounts)
            .map_err(|e| format!("Could not inspect account caches: {e}"))?
        {
            let entry = entry.map_err(|e| format!("Could not inspect account caches: {e}"))?;
            let key = entry.file_name();
            if key
                .to_str()
                .is_some_and(|key| key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit()))
                && entry.file_type().map_err(|e| e.to_string())?.is_dir()
            {
                repos.push(Repository::new(entry.path().join("workspace.json")));
            }
        }
    }
    Ok(repos)
}
fn prepare_local(request: &Request) -> Result<Vec<CachePurge>, String> {
    let mut repos = repositories(&Repository::new(&request.base))?;
    if !repos.iter().any(|repo| repo.path == request.current) {
        repos.push(Repository::new(&request.current));
    }
    let mut plans = vec![];
    for repo in repos {
        let mut links = Registry::read_links(&repo)?;
        let local = if repo.path == request.current {
            Some(request.local_id)
        } else {
            request.remote.as_ref().and_then(|remote| {
                links
                    .iter()
                    .find(|link| &link.workspace_id == remote)
                    .map(|link| link.local_id)
            })
        };
        let Some(local) = local else {
            continue;
        };
        let keep_local = links
            .iter()
            .any(|link| link.local_id == local && link.storage == Storage::MovingToLocal);
        let purge = if keep_local {
            // The durable intent belongs only to the initiating cache. All other
            // linked caches and all managed backups still undergo normal deletion.
            let state = repo
                .load()?
                .ok_or("The workspace to keep locally is missing.")?;
            if !state.teamspaces.iter().any(|team| team.id == local) {
                return Err("The workspace to keep locally is missing.".into());
            }
            repo.prepare_purge_teamspace_backups(local)?
        } else {
            repo.prepare_purge_teamspace(local)?
        };
        if keep_local {
            for link in &mut links {
                if link.local_id == local {
                    link.storage = Storage::Local;
                    link.workspace_id = mongodb::bson::oid::ObjectId::new().to_hex();
                    link.registered = false;
                    link.synced = false;
                    link.id_map.clear();
                    link.remote_next_id = 0;
                    link.remote_revision = None;
                }
            }
        } else {
            links.retain(|link| link.local_id != local);
        }
        let mut preferences = repo
            .load_view_preferences::<Preferences>()?
            .unwrap_or_default();
        preferences.validate()?;
        if !keep_local {
            preferences.remove_workspace(local);
        }
        plans.push(CachePurge {
            repo,
            purge,
            links,
            preferences,
        });
    }
    Ok(plans)
}
fn commit_local(plans: Vec<CachePurge>) -> Result<(), String> {
    for plan in plans {
        plan.purge.commit()?;
        plan.repo.save_view_preferences(&plan.preferences)?;
        // Keep the discovery link until every content file in this cache is purged.
        plan.repo.save_workspace_links(&plan.links)?;
    }
    Ok(())
}
fn finish_local(request: &Request, plans: Vec<CachePurge>) -> Result<(), String> {
    if let Some(id) = &request.remote {
        remember(&Repository::new(&request.base), std::slice::from_ref(id))?;
    }
    commit_local(plans)
}
pub(super) fn purge_known_deleted(
    base: &Repository,
    account: &Repository,
    actor: &str,
    client: &mongodb::sync::Client,
    before_write: &mut impl FnMut() -> Result<(), String>,
) -> Result<Vec<String>, String> {
    let mut links = Registry::read_links(account)?;
    if !account.path.exists() {
        links.extend(Registry::read_links(base)?);
    }
    let ids: Vec<_> = links
        .iter()
        .filter(|link| link.storage != Storage::Local)
        .map(|link| link.workspace_id.clone())
        .collect();
    let mut deleted = super::workspace_lifecycle::deleted_ids(client, &ids)?;
    deleted.extend(super::workspace_lifecycle::resume_pending(actor, client)?);
    deleted.extend(recorded_ids(base)?);
    purge_ids_when_ready(base, &deleted, before_write)?;
    Ok(deleted)
}
fn recorded_ids(base: &Repository) -> Result<Vec<String>, String> {
    let ids = base.load_deleted_workspace_ids()?;
    for id in &ids {
        mongodb::bson::oid::ObjectId::parse_str(id)
            .map_err(|_| "Invalid local deletion receipt. The file was preserved.")?;
    }
    Ok(ids)
}
fn remember(base: &Repository, ids: &[String]) -> Result<(), String> {
    if ids.is_empty() {
        return Ok(());
    }
    let mut recorded = recorded_ids(base)?;
    let before = recorded.len();
    for id in ids {
        if !recorded.contains(id) {
            recorded.push(id.clone());
        }
    }
    if recorded.len() != before {
        base.save_deleted_workspace_ids(&recorded)?;
    }
    Ok(())
}
#[cfg(any(not(feature = "snapshots"), test))]
pub(super) fn purge_recorded(base: &Repository) -> Result<(), String> {
    purge_ids(base, &recorded_ids(base)?)
}
#[cfg(any(not(feature = "snapshots"), test))]
pub(super) fn purge_ids(base: &Repository, ids: &[String]) -> Result<(), String> {
    purge_ids_when_ready(base, ids, &mut || Ok(()))
}
fn purge_ids_when_ready(
    base: &Repository,
    ids: &[String],
    before_write: &mut impl FnMut() -> Result<(), String>,
) -> Result<(), String> {
    if ids.is_empty() {
        return Ok(());
    }
    let recorded = recorded_ids(base)?;
    if ids.iter().any(|id| !recorded.contains(id)) {
        before_write()?;
        remember(base, ids)?;
    }
    for repo in repositories(base)? {
        for link in Registry::read_links(&repo)? {
            if link.storage != Storage::Local && ids.contains(&link.workspace_id) {
                let request = Request {
                    local_id: link.local_id,
                    name: String::new(),
                    remote: Some(link.workspace_id),
                    actor: link.username,
                    base: base.path.clone(),
                    current: repo.path.clone(),
                };
                before_write()?;
                commit_local(prepare_local(&request)?)?;
            }
        }
    }
    Ok(())
}

pub(super) struct Cache {
    pub state: Arc<Workspace>,
    pub registry: Registry,
    pub preferences: Preferences,
}

impl Cache {
    pub fn read(repo: &Repository) -> Result<Self, String> {
        let state = repo
            .load()?
            .ok_or("The account cache is missing after workspace deletion.")?;
        let registry = Registry::from_links(Registry::read_links(repo)?);
        let preferences = repo
            .load_view_preferences::<Preferences>()?
            .unwrap_or_default();
        preferences.validate()?;
        Ok(Self {
            state: state.into(),
            registry,
            preferences,
        })
    }
}

fn verify_current(request: &Request, expected: Option<Arc<Workspace>>) -> Result<(), String> {
    if let Some(expected) = expected {
        let repo = Repository::new(request.current.clone());
        if repo.load()?.is_some_and(|saved| saved != *expected) {
            return Err("The saved workspace changed in another app instance. Reopen Tackle before deleting it.".into());
        }
        let mut next = (*expected).clone();
        next.delete_teamspace(request.local_id)?;
        next.validate()?;
    }
    Ok(())
}

pub(super) enum Event {
    Deleted(Request, Result<Box<Cache>, String>),
    #[cfg(not(any(test, feature = "snapshots")))]
    Observed(Vec<String>),
}
struct Failure {
    message: String,
    remote_started: bool,
}
enum Pending {
    Delete(
        Request,
        mpsc::Receiver<Result<Result<Cache, String>, Failure>>,
    ),
    #[cfg(not(any(test, feature = "snapshots")))]
    Check(mpsc::Receiver<Result<Vec<String>, String>>),
}
#[derive(Default)]
pub(super) struct Service {
    pending: Option<Pending>,
    retry: Option<Request>,
    #[cfg(not(any(test, feature = "snapshots")))]
    checked: Option<Instant>,
    #[cfg(test)]
    pub test_result: Option<Result<(), String>>,
}
impl Service {
    pub fn pending(&self) -> bool {
        self.pending.is_some()
    }
    pub fn busy(&self) -> bool {
        matches!(self.pending, Some(Pending::Delete(..)))
    }
    pub fn retry_for(&self, id: u64) -> Option<Request> {
        self.retry
            .as_ref()
            .filter(|request| request.local_id == id)
            .cloned()
    }
    pub fn start(
        &mut self,
        request: Request,
        expected: Option<Arc<Workspace>>,
        ctx: &egui::Context,
    ) -> Result<(), String> {
        if request.actor.trim().is_empty() {
            return Err("Sign in before deleting a workspace.".into());
        }
        if self.busy() {
            return Err("Workspace deletion is already in progress.".into());
        }
        let load = |request: &Request| Cache::read(&Repository::new(request.current.clone()));
        #[cfg(test)]
        verify_current(&request, expected)?;
        let (tx, rx) = mpsc::channel();
        self.retry = Some(request.clone());
        self.pending = Some(Pending::Delete(request.clone(), rx));
        #[cfg(test)]
        {
            let result = prepare_local(&request)
                .map_err(|message| Failure {
                    message,
                    remote_started: false,
                })
                .and_then(|plans| {
                    self.test_result
                        .clone()
                        .unwrap_or(Ok(()))
                        .map_err(|message| Failure {
                            message,
                            remote_started: false,
                        })
                        .and_then(|()| {
                            finish_local(&request, plans).map_err(|message| Failure {
                                message,
                                remote_started: true,
                            })
                        })
                });
            let _ = tx.send(result.map(|()| load(&request)));
            ctx.request_repaint();
        }
        #[cfg(not(test))]
        {
            let ctx = ctx.clone();
            std::thread::Builder::new().name("tackle-delete-workspace".into()).spawn(move || {
                let result = verify_current(&request, expected).and_then(|()| prepare_local(&request))
                    .map_err(|message| Failure { message, remote_started: false })
                    .and_then(|plans| {
                        if let Some(id) = &request.remote {
                            super::workspace_lifecycle::delete(&request.actor, id)
                                .map_err(|message| Failure { message, remote_started: true })?;
                        }
                        finish_local(&request, plans).map_err(|error| Failure {
                            message: format!("Remote deletion finished, but local cleanup is pending. Retry Delete workspace. {error}"), remote_started: true
                        })
                    });
                let _ = tx.send(result.map(|()| load(&request))); ctx.request_repaint();
            }).map_err(|_| { self.pending = None; "Could not start workspace deletion.".to_string() })?;
        }
        Ok(())
    }
    pub fn poll(&mut self) -> Option<Result<Event, String>> {
        let result = match self.pending.as_ref()? {
            Pending::Delete(request, rx) => match rx.try_recv() {
                Ok(result) => {
                    if result
                        .as_ref()
                        .is_err_and(|failure| !failure.remote_started)
                    {
                        self.retry = None;
                    }
                    Some(
                        result
                            .map(|cache| Event::Deleted(request.clone(), cache.map(Box::new)))
                            .map_err(|failure| failure.message),
                    )
                }
                Err(mpsc::TryRecvError::Disconnected) => Some(Err(
                    "Workspace deletion was interrupted. Retry Delete workspace.".into(),
                )),
                Err(mpsc::TryRecvError::Empty) => None,
            },
            #[cfg(not(any(test, feature = "snapshots")))]
            Pending::Check(rx) => match rx.try_recv() {
                Ok(result) => Some(result.map(Event::Observed)),
                Err(mpsc::TryRecvError::Disconnected) => Some(Ok(Event::Observed(vec![]))),
                Err(mpsc::TryRecvError::Empty) => None,
            },
        };
        if let Some(result) = &result {
            self.pending = None;
            if result.is_ok() && matches!(result, Ok(Event::Deleted(..))) {
                self.retry = None;
            }
        }
        result
    }
    pub fn check(
        &mut self,
        actor: String,
        ids: Vec<String>,
        base: &Repository,
        ctx: &egui::Context,
    ) {
        #[cfg(any(test, feature = "snapshots"))]
        {
            let _ = (actor, ids, base, ctx);
        }
        #[cfg(not(any(test, feature = "snapshots")))]
        {
            if self.pending.is_some() {
                return;
            }
            let interval = Duration::from_secs(30);
            if self
                .checked
                .is_some_and(|checked| checked.elapsed() < interval)
            {
                ctx.request_repaint_after(interval);
                return;
            }
            self.checked = Some(Instant::now());
            let (tx, rx) = mpsc::channel();
            self.pending = Some(Pending::Check(rx));
            let ctx = ctx.clone();
            let base = Repository::new(&base.path);
            let _ = std::thread::Builder::new()
                .name("tackle-workspace-deletion-check".into())
                .spawn(move || {
                    // An offline account remains usable; connectivity failures retry on the next check.
                    let result = recorded_ids(&base).map(|mut deleted| {
                        if let Ok(client) = super::auth::client() {
                            if let Ok(ids) = super::workspace_lifecycle::deleted_ids(&client, &ids)
                            {
                                deleted.extend(ids);
                            }
                            if let Ok(ids) =
                                super::workspace_lifecycle::resume_pending(&actor, &client)
                            {
                                deleted.extend(ids);
                            }
                        }
                        deleted
                    });
                    let _ = tx.send(result);
                    ctx.request_repaint();
                });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tackle::model::Workspace;

    #[test]
    fn moving_to_local_retains_only_the_initiating_cache_and_purges_all_linked_history() {
        let dir = std::env::temp_dir().join(format!(
            "tackle-move-local-{}",
            mongodb::bson::oid::ObjectId::new().to_hex()
        ));
        let base = Repository::new(dir.join("workspace.json"));
        let owner = base.account(&"a".repeat(64));
        let member = base.account(&"b".repeat(64));
        let mut state = Workspace::demo();
        state.issues[0]
            .pictures
            .push(tackle::pictures::Picture::from_rgba(1, 1, &[2, 4, 6, 255]).unwrap());
        let id = state.teamspaces[0].id;
        owner.save(&state).unwrap();
        member.save(&state).unwrap();
        let mut registry = Registry::load(&owner);
        registry
            .prepare(&owner, id, "alice", Storage::Mongo)
            .unwrap();
        let remote = registry.remote_id(id).unwrap().to_string();
        let mut links = Registry::read_links(&owner).unwrap();
        links[0].username = "bob".into();
        member.save_workspace_links(&links).unwrap();
        let owner_backup = owner.save_with_backup(&state).unwrap();
        let member_backup = member.save_with_backup(&state).unwrap();
        registry
            .set_storage(&owner, id, Storage::MovingToLocal)
            .unwrap();
        let request = Request {
            local_id: id,
            name: state.teamspaces[0].name.clone(),
            remote: Some(remote.clone()),
            actor: "alice".into(),
            base: base.path.clone(),
            current: owner.path.clone(),
        };
        finish_local(&request, prepare_local(&request).unwrap()).unwrap();
        assert_eq!(
            serde_json::to_value(owner.load().unwrap().unwrap()).unwrap(),
            serde_json::to_value(&state).unwrap()
        );
        assert_eq!(Registry::load(&owner).storage(id), Storage::Local);
        assert!(member.load().unwrap().unwrap().teamspaces.is_empty());
        assert!(Registry::read_links(&member).unwrap().is_empty());
        assert!(!owner_backup.exists());
        assert!(!member_backup.exists());
        assert!(recorded_ids(&base).unwrap().contains(&remote));
        // Repeated receipt cleanup cannot remove the newly independent local data.
        purge_recorded(&base).unwrap();
        assert_eq!(
            serde_json::to_value(owner.load().unwrap().unwrap()).unwrap(),
            serde_json::to_value(state).unwrap()
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
