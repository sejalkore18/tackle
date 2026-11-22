use std::sync::{Arc, mpsc};

use mongodb::bson::{Document, doc, oid::ObjectId};
use serde::{Deserialize, Serialize};
use tackle::{model::Workspace, storage::Repository};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Storage {
    Local,
    #[default]
    Mongo,
    // Durable intent: retain this device's current data when deletion cleanup resumes.
    MovingToLocal,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Link {
    #[serde(default)]
    pub storage: Storage,
    pub local_id: u64,
    pub username: String,
    pub workspace_id: String,
    pub synced: bool,
    #[serde(default)]
    pub registered: bool,
    #[serde(default)]
    pub id_map: std::collections::BTreeMap<u64, u64>,
    #[serde(default)]
    pub remote_next_id: u64,
    #[serde(default)]
    pub remote_revision: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<Workspace>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conflicts: Vec<String>,
    #[serde(skip)]
    pub revision: u64,
}

type Upload = Result<Option<(Workspace, super::workspace_database::Reconciled)>, String>;

struct Pending {
    id: String,
    revision: u64,
    receiver: mpsc::Receiver<Upload>,
}

pub(super) struct FinishedUpload {
    id: String,
    revision: u64,
    upload: Upload,
}

#[derive(Default)]
pub(super) struct Registry {
    links: Arc<Vec<Link>>,
    blocked: Option<String>,
    failed: bool,
    pending: Option<Pending>,
}

impl Registry {
    #[cfg(test)]
    pub fn receive_remote(&mut self, state: &Workspace, remote: Workspace) {
        let link = &self.links[0];
        let sent = super::account_loading::owned_scope(state, link.local_id).unwrap();
        let merged =
            super::workspace_merge::workspace(link.base.as_ref().unwrap(), &sent, &remote).unwrap();
        let base = if merged.conflicts.is_empty() {
            merged.state.clone()
        } else {
            remote
        };
        let (tx, rx) = mpsc::channel();
        tx.send(Ok(Some((
            sent,
            super::workspace_database::Reconciled {
                state: merged.state,
                base,
                revision: Some(ObjectId::new().to_hex()),
                conflicts: merged.conflicts,
            },
        ))))
        .unwrap();
        self.pending = Some(Pending {
            id: link.workspace_id.clone(),
            revision: link.revision,
            receiver: rx,
        });
    }
    pub fn for_write(&self) -> Self {
        Self {
            links: self.links.clone(),
            blocked: self.blocked.clone(),
            ..Self::default()
        }
    }
    pub fn install_links(&mut self, saved: Self) {
        self.links = saved.links;
    }
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    pub fn load(repo: &Repository) -> Self {
        let loaded = repo.load_workspace_links::<Vec<Link>>().and_then(|links| {
            let mut links = links.unwrap_or_default();
            for link in &mut links {
                link.registered |= link.synced;
            }
            let mut local = std::collections::HashSet::new();
            let mut remote = std::collections::HashSet::new();
            if links.iter().any(|link| {
                link.base.as_ref().is_some_and(|base| {
                    base.validate().is_err()
                        || base.teamspaces.len() != 1
                        || base.teamspaces[0].id != link.local_id
                }) || link.local_id == 0
                    || link.username.trim().is_empty()
                    || ObjectId::parse_str(&link.workspace_id).is_err()
                    || !local.insert(link.local_id)
                    || !remote.insert(&link.workspace_id)
                    || link
                        .id_map
                        .iter()
                        .any(|(remote, local)| *remote == 0 || *local == 0)
                    || link
                        .id_map
                        .values()
                        .collect::<std::collections::HashSet<_>>()
                        .len()
                        != link.id_map.len()
            }) {
                return Err("Invalid workspace account links. The file has been preserved.".into());
            }
            Ok(links)
        });
        match loaded {
            Ok(links) => Self {
                links: Arc::new(links),
                ..Default::default()
            },
            Err(error) => Self {
                blocked: Some(error),
                ..Default::default()
            },
        }
    }
    #[cfg(feature = "snapshots")]
    pub fn preview(local_id: u64, username: &str) -> Self {
        Self::from_links(vec![Link {
            storage: Storage::Mongo,
            local_id,
            username: username.into(),
            workspace_id: ObjectId::new().to_hex(),
            synced: true,
            registered: true,
            id_map: Default::default(),
            remote_next_id: 0,
            remote_revision: None,
            base: None,
            conflicts: vec![],
            revision: 0,
        }])
    }
    #[cfg(feature = "snapshots")]
    pub fn preview_conflict(local_id: u64) -> Self {
        let mut registry = Self::preview(local_id, "preview");
        Arc::make_mut(&mut registry.links)[0].synced = false;
        Arc::make_mut(&mut registry.links)[0].conflicts =
            vec!["Issue WEB-1 · title: remote value “Agent updated the title”".into()];
        registry
    }
    #[cfg(feature = "snapshots")]
    pub fn preview_failure(local_id: u64) -> Self {
        let mut registry = Self::preview(local_id, "preview");
        registry.failed = true;
        Arc::make_mut(&mut registry.links)[0].synced = false;
        registry
    }
    pub fn shareable_id(&self, local_id: u64, username: &str) -> Option<&str> {
        self.links
            .iter()
            .find(|link| {
                link.storage == Storage::Mongo
                    && link.local_id == local_id
                    && link.username == username
                    && link.registered
            })
            .map(|link| link.workspace_id.as_str())
    }
    pub fn remote_id(&self, local_id: u64) -> Option<&str> {
        self.links
            .iter()
            .find(|link| link.local_id == local_id && link.storage != Storage::Local)
            .map(|link| link.workspace_id.as_str())
    }
    pub fn remote_ids(&self) -> Vec<String> {
        self.links
            .iter()
            .filter(|link| link.storage != Storage::Local)
            .map(|link| link.workspace_id.clone())
            .collect()
    }
    pub fn read_links(repo: &Repository) -> Result<Vec<Link>, String> {
        let registry = Self::load(repo);
        match registry.blocked {
            Some(error) => Err(error),
            None => Ok(Arc::unwrap_or_clone(registry.links)),
        }
    }
    pub fn from_links(links: Vec<Link>) -> Self {
        Self {
            links: Arc::new(links),
            ..Default::default()
        }
    }
    pub fn storage(&self, local_id: u64) -> Storage {
        self.links
            .iter()
            .find(|link| link.local_id == local_id)
            .map_or(Storage::Local, |link| link.storage)
    }
    pub fn set_storage(
        &mut self,
        repo: &Repository,
        local_id: u64,
        storage: Storage,
    ) -> Result<(), String> {
        if let Some(error) = &self.blocked {
            return Err(error.clone());
        }
        if self.busy() {
            return Err("Wait for workspace sync to finish and retry.".into());
        }
        let mut next = self.links.as_ref().clone();
        let link = next
            .iter_mut()
            .find(|link| link.local_id == local_id)
            .ok_or("The workspace storage record is missing.")?;
        if link.storage == storage {
            return Ok(());
        }
        match (link.storage, storage) {
            (Storage::Local, Storage::Mongo) => {
                // A new remote identity can never revive a permanently deleted database.
                link.workspace_id = ObjectId::new().to_hex();
                link.registered = false;
                link.synced = false;
                link.id_map.clear();
                link.remote_next_id = 0;
                link.remote_revision = None;
                link.base = None;
                link.conflicts.clear();
            }
            (Storage::Mongo, Storage::MovingToLocal) => {}
            _ => return Err("This workspace storage change is not available.".into()),
        }
        link.storage = storage;
        repo.save_workspace_links(&next)?;
        self.links = Arc::new(next);
        self.failed = false;
        Ok(())
    }
    pub fn prepare_change(
        &mut self,
        repo: &Repository,
        before: &Workspace,
        state: &Workspace,
    ) -> Result<(), String> {
        if let Some(error) = &self.blocked {
            return Err(error.clone());
        }
        let mut next = self.links.as_ref().clone();
        for link in &mut next {
            if link.storage != Storage::Mongo {
                continue;
            }
            if super::workspace_identity::same_scope(before, state, link.local_id) {
                continue;
            }
            if link.synced && link.base.is_none() {
                link.base = Some(super::account_loading::owned_scope(before, link.local_id)?);
            }
            super::workspace_identity::prepare(link, state)?;
            link.synced = false;
            link.revision = link.revision.wrapping_add(1);
        }
        repo.save_workspace_links(&next)?;
        self.links = Arc::new(next);
        Ok(())
    }
    pub fn prepare(
        &mut self,
        repo: &Repository,
        local_id: u64,
        username: &str,
        storage: Storage,
    ) -> Result<(), String> {
        if let Some(error) = &self.blocked {
            return Err(error.clone());
        }
        let mut next = self.links.as_ref().clone();
        // An entry left by a failed local save has never been sent; replace it on retry.
        next.retain(|link| link.local_id != local_id);
        let workspace_id = loop {
            let id = ObjectId::new().to_hex();
            if !next.iter().any(|link| link.workspace_id == id) {
                break id;
            }
        };
        next.push(Link {
            storage,
            local_id,
            username: username.into(),
            workspace_id,
            synced: false,
            registered: false,
            id_map: Default::default(),
            remote_next_id: 0,
            remote_revision: None,
            base: None,
            conflicts: vec![],
            revision: 0,
        });
        repo.save_workspace_links(&next)?;
        self.links = Arc::new(next);
        Ok(())
    }
    #[cfg(test)]
    pub fn changed(&mut self) {
        for link in Arc::make_mut(&mut self.links) {
            link.synced = false;
            link.revision = link.revision.wrapping_add(1);
        }
    }
    pub fn retry(&mut self) {
        self.failed = false;
    }
    pub fn needs_retry(&self) -> bool {
        self.failed || self.links.iter().any(|link| !link.conflicts.is_empty())
    }
    pub fn has_conflicts(&self) -> bool {
        self.links.iter().any(|link| !link.conflicts.is_empty())
    }
    pub fn conflict_fields(&self) -> impl Iterator<Item = &str> {
        self.links
            .iter()
            .flat_map(|link| link.conflicts.iter().map(String::as_str))
    }
    pub fn conflict_message(&self) -> Option<String> {
        let fields: Vec<_> = self.conflict_fields().collect();
        (!fields.is_empty()).then(|| format!("409 Conflict: {}. Local edits are preserved. Review the remote values above and edit the saved item to merge, or keep your local choices and retry sync.", fields.join("; ")))
    }
    pub fn confirm_local_and_retry(&mut self, repo: &Repository) -> Result<(), String> {
        let mut next = self.links.as_ref().clone();
        for link in &mut next {
            link.conflicts.clear();
        }
        repo.save_workspace_links(&next)?;
        self.links = Arc::new(next);
        self.retry();
        Ok(())
    }
    fn accept_sync(
        &mut self,
        repo: &Repository,
        state: &mut Workspace,
        id: &str,
        sent: &Workspace,
        mut result: super::workspace_database::Reconciled,
    ) -> Result<(), String> {
        let mut next = self.links.as_ref().clone();
        let link = next
            .iter_mut()
            .find(|link| link.workspace_id == id)
            .ok_or("Workspace link is missing.")?;
        let mut reserved = state
            .teamspaces
            .iter()
            .map(|t| t.id)
            .chain(state.projects.iter().map(|p| p.id))
            .chain(state.issues.iter().map(|i| i.id))
            .collect();
        let mut next_id = state.next_id;
        let remote_next_id = result.base.next_id;
        link.id_map = super::workspace_identity::import(
            &mut result.state,
            Some(link),
            Some(state),
            &mut reserved,
            &mut next_id,
        )?;
        super::workspace_identity::translate(&mut result.base, &link.id_map)?;
        result.base.next_id = next_id;
        let current = super::account_loading::owned_scope(state, link.local_id)?;
        let merged = super::workspace_merge::workspace(sent, &current, &result.state)?;
        result.conflicts.extend(merged.conflicts);
        result.conflicts.sort();
        result.conflicts.dedup();
        let mut combined = state.clone();
        let project_ids: std::collections::HashSet<_> = combined
            .projects
            .iter()
            .filter(|p| p.teamspace_id == link.local_id)
            .map(|p| p.id)
            .collect();
        fn replace_scope<T>(items: &mut Vec<T>, incoming: Vec<T>, belongs: impl Fn(&T) -> bool) {
            let count = items.iter().filter(|item| belongs(item)).count();
            let mut incoming = incoming.into_iter();
            let mut remaining = count;
            let mut result = Vec::with_capacity(items.len());
            for item in std::mem::take(items) {
                if belongs(&item) {
                    remaining -= 1;
                    if let Some(next) = incoming.next() {
                        result.push(next);
                    }
                    if remaining == 0 {
                        result.extend(incoming.by_ref());
                    }
                } else {
                    result.push(item);
                }
            }
            result.extend(incoming);
            *items = result;
        }
        replace_scope(&mut combined.projects, merged.state.projects, |p| {
            p.teamspace_id == link.local_id
        });
        replace_scope(&mut combined.issues, merged.state.issues, |i| {
            project_ids.contains(&i.project_id)
        });
        let team = combined
            .teamspaces
            .iter_mut()
            .find(|t| t.id == link.local_id)
            .ok_or("Workspace no longer exists.")?;
        *team = merged.state.teamspaces[0].clone();
        combined.next_id = combined.next_id.max(merged.state.next_id);
        combined.version = combined.version.max(merged.state.version);
        combined.validate()?;
        link.remote_revision = result.revision;
        link.remote_next_id = remote_next_id.max(link.remote_next_id);
        link.registered = true;
        link.synced = result.conflicts.is_empty()
            && super::workspace_identity::same_scope(&combined, &result.base, link.local_id);
        link.base = Some(result.base);
        link.conflicts = result.conflicts;
        // Write content before advancing the merge ancestor. If the receipt fails,
        // retain the old ancestor: the already-saved merge is safe to retry.
        if state.version != combined.version
            || state.next_id != combined.next_id
            || !super::workspace_identity::same_scope(state, &combined, link.local_id)
        {
            repo.save(&combined)?;
            *state = combined;
        }
        repo.save_workspace_links(&next)?;
        self.links = Arc::new(next);
        Ok(())
    }
    pub fn finished_upload(&mut self) -> Option<FinishedUpload> {
        let pending = self.pending.as_ref()?;
        let upload = match pending.receiver.try_recv() {
            Ok(upload) => upload,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(mpsc::TryRecvError::Disconnected) => {
                Err("Workspace account update was interrupted.".into())
            }
        };
        let pending = self.pending.take()?;
        Some(FinishedUpload {
            id: pending.id,
            revision: pending.revision,
            upload,
        })
    }

    pub fn apply_upload(
        &mut self,
        repo: &Repository,
        state: &mut Workspace,
        finished: FinishedUpload,
    ) -> Result<(), String> {
        match finished.upload? {
            Some((sent, result)) => self.accept_sync(repo, state, &finished.id, &sent, result),
            None => {
                let mut next = self.links.as_ref().clone();
                next.retain(|link| {
                    !(link.workspace_id == finished.id && link.revision == finished.revision)
                });
                repo.save_workspace_links(&next)?;
                self.links = Arc::new(next);
                Ok(())
            }
        }
    }

    pub fn upload_failed(&mut self) {
        self.failed = true;
    }

    pub fn start_upload(
        &mut self,
        state: Arc<Workspace>,
        username: Option<&str>,
        ctx: &eframe::egui::Context,
    ) -> Option<String> {
        if !self.failed
            && let Some(error) = &self.blocked
        {
            self.failed = true;
            return Some(error.clone());
        }
        if self.failed || self.pending.is_some() {
            return None;
        }
        let index = self.links.iter().position(|link| {
            link.storage == Storage::Mongo
                && !link.synced
                && link.conflicts.is_empty()
                && Some(link.username.as_str()) == username
                && (link.registered || state.teamspaces.iter().any(|team| team.id == link.local_id))
        })?;
        let link = &self.links[index];
        let (send, receiver) = mpsc::channel();
        let pending = Pending {
            id: link.workspace_id.clone(),
            revision: link.revision,
            receiver,
        };
        let links = self.links.clone();
        let ctx = ctx.clone();
        let run = move || {
            let link = &links[index];
            let result = (|| {
                let Some(snapshot) =
                    super::workspace_database::Snapshot::capture_link(&state, link)?
                else {
                    #[cfg(not(test))]
                    unregister(&link.username, &link.workspace_id)?;
                    return Ok(None);
                };
                let sent = super::account_loading::owned_scope(&state, link.local_id)?;
                #[cfg(test)]
                let reconciled = {
                    let _ = snapshot;
                    super::workspace_database::Reconciled {
                        state: sent.clone(),
                        base: sent.clone(),
                        revision: Some(ObjectId::new().to_hex()),
                        conflicts: vec![],
                    }
                };
                #[cfg(not(test))]
                let reconciled = super::workspace_database::reconcile(
                    &link.username,
                    &link.workspace_id,
                    snapshot,
                    link.registered,
                )?;
                Ok(Some((sent, reconciled)))
            })();
            let _ = send.send(result);
            ctx.request_repaint();
        };
        #[cfg(test)]
        run();
        #[cfg(not(test))]
        if std::thread::Builder::new()
            .name("tackle-workspace-account".into())
            .spawn(run)
            .is_err()
        {
            self.failed = true;
            return Some(
                "Workspace saved locally. Could not start account sync. Retry sync when ready."
                    .into(),
            );
        }
        self.pending = Some(pending);
        None
    }

    #[cfg(test)]
    pub fn update(
        &mut self,
        repo: &Repository,
        state: &mut Workspace,
        username: Option<&str>,
        ctx: &eframe::egui::Context,
    ) -> Option<String> {
        if let Some(finished) = self.finished_upload() {
            if let Err(error) = self.apply_upload(repo, state, finished) {
                self.upload_failed();
                return Some(sync_failure(&error));
            }
            if let Some(message) = self.conflict_message() {
                self.upload_failed();
                return Some(message);
            }
        }
        self.start_upload(Arc::new(state.clone()), username, ctx)
    }
}

pub(super) fn sync_failure(error: &str) -> String {
    format!(
        "Workspace saved locally, but its database sync is pending. {error} Retry sync when ready."
    )
}

#[cfg(test)]
pub(super) fn register(username: &str, workspace_id: &str) -> Result<(), String> {
    super::workspace_access::grant(&super::auth::client()?, username, workspace_id)
}

fn unregister(username: &str, workspace_id: &str) -> Result<(), String> {
    let client = super::auth::client()?;
    if super::workspace_lifecycle::is_deleted(&client, workspace_id)? {
        return Ok(());
    }
    if client
        .database(workspace_id)
        .collection::<Document>("workspace_metadata")
        .find_one(doc! {"_id": workspace_id})
        .run()
        .map_err(|_| "Could not verify workspace metadata.".to_string())?
        .is_some()
    {
        return super::workspace_members::change(
            username,
            workspace_id,
            super::workspace_members::Change::Leave,
        )
        .map(|_| ());
    }
    client
        .database("tackle_users")
        .collection::<Document>("user_workspaces")
        .update_one(
            doc! {"username": username},
            doc! {"$pull": {"workspace_ids": workspace_id}},
        )
        .run()
        .map_err(|_| {
            "Could not remove the deleted workspace from your account list.".to_string()
        })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn repo(name: &str) -> Repository {
        let dir = std::env::temp_dir().join(format!(
            "tackle-account-links-{name}-{}",
            ObjectId::new().to_hex()
        ));
        Repository::new(dir.join("workspace.json"))
    }
    #[test]
    fn identity_and_pending_registration_survive_restart_without_changing_workspace_data() {
        let repo = repo("restart");
        let mut state = Workspace::empty();
        let id = state.add_teamspace("First").unwrap();
        repo.save(&state).unwrap();
        let before = std::fs::read(&repo.path).unwrap();
        let mut registry = Registry::load(&repo);
        registry
            .prepare(&repo, id, "alice", Storage::Mongo)
            .unwrap();
        let first_id = registry.links[0].workspace_id.clone();
        let second = state.add_teamspace("Second").unwrap();
        registry
            .prepare(&repo, second, "alice", Storage::Mongo)
            .unwrap();
        assert_ne!(first_id, registry.links[1].workspace_id);
        let mut registry = Registry::load(&repo);
        assert_eq!(first_id, registry.links[0].workspace_id);
        let ctx = eframe::egui::Context::default();
        let (tx, rx) = mpsc::channel();
        tx.send(Err("Database unavailable".into())).unwrap();
        registry.pending = Some(Pending {
            id: first_id.clone(),
            revision: registry.links[0].revision,
            receiver: rx,
        });
        let error = registry
            .update(&repo, &mut state, Some("alice"), &ctx)
            .unwrap();
        assert!(error.contains("pending"));
        let reloaded = Registry::load(&repo);
        assert_eq!(reloaded.links[0].workspace_id, first_id);
        assert!(!reloaded.links[0].synced);
        assert!(registry.failed);
        registry.retry();
        registry.update(&repo, &mut state, Some("bob"), &ctx);
        assert!(registry.pending.is_none());
        registry.update(&repo, &mut state, Some("alice"), &ctx);
        registry.update(&repo, &mut state, Some("alice"), &ctx);
        assert!(Registry::load(&repo).links[0].synced);
        assert_eq!(std::fs::read(&repo.path).unwrap(), before);
        std::fs::remove_dir_all(repo.path.parent().unwrap()).unwrap();
    }
    #[test]
    fn malformed_links_are_preserved_and_failed_local_creation_is_never_registered() {
        let repo = repo("failure");
        std::fs::create_dir_all(repo.path.parent().unwrap()).unwrap();
        let path = repo.path.with_file_name("workspace-links.json");
        std::fs::write(&path, b"bad json").unwrap();
        let mut registry = Registry::load(&repo);
        assert!(registry.prepare(&repo, 1, "alice", Storage::Mongo).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"bad json");
        std::fs::remove_file(path).unwrap();
        let mut registry = Registry::load(&repo);
        registry.prepare(&repo, 1, "alice", Storage::Mongo).unwrap();
        registry.update(
            &repo,
            &mut Workspace::empty(),
            Some("alice"),
            &eframe::egui::Context::default(),
        );
        assert!(registry.pending.is_none());
        std::fs::remove_dir_all(repo.path.parent().unwrap()).unwrap();
    }
    #[test]
    fn completing_an_older_upload_does_not_acknowledge_newer_local_changes() {
        let repo = repo("stale-upload");
        let mut state = Workspace::empty();
        let id = state.add_teamspace("First name").unwrap();
        repo.save(&state).unwrap();
        let ctx = eframe::egui::Context::default();
        let mut registry = Registry::load(&repo);
        registry
            .prepare(&repo, id, "alice", Storage::Mongo)
            .unwrap();
        registry.update(&repo, &mut state, Some("alice"), &ctx);
        state.teamspaces[0].name = "Newer name".into();
        repo.save(&state).unwrap();
        registry.changed();
        registry.update(&repo, &mut state, Some("alice"), &ctx);
        assert!(!Registry::load(&repo).links[0].synced);
        assert!(registry.pending.is_some());
        registry.update(&repo, &mut state, Some("alice"), &ctx);
        assert!(Registry::load(&repo).links[0].synced);
        std::fs::remove_dir_all(repo.path.parent().unwrap()).unwrap();
    }

    #[test]
    fn completed_workspace_removal_clears_the_local_link() {
        let repo = repo("deleted-workspace");
        let mut state = Workspace::empty();
        repo.save(&state).unwrap();
        let mut registry = Registry::load(&repo);
        registry.prepare(&repo, 1, "alice", Storage::Mongo).unwrap();
        Arc::make_mut(&mut registry.links)[0].registered = true;
        let ctx = eframe::egui::Context::default();
        registry.update(&repo, &mut state, Some("alice"), &ctx);
        assert!(registry.busy());
        registry.update(&repo, &mut state, Some("alice"), &ctx);
        assert!(Registry::read_links(&repo).unwrap().is_empty());
        std::fs::remove_dir_all(repo.path.parent().unwrap()).unwrap();
    }

    #[test]
    fn saving_one_workspace_does_not_queue_unrelated_shared_workspaces() {
        let repo = repo("scope-invalidation");
        let mut before = Workspace::demo();
        let first = before.teamspaces[0].id;
        let second = before.add_teamspace("Unchanged shared workspace").unwrap();
        repo.save(&before).unwrap();
        let mut registry = Registry::load(&repo);
        registry
            .prepare(&repo, first, "alice", Storage::Mongo)
            .unwrap();
        registry
            .prepare(&repo, second, "alice", Storage::Mongo)
            .unwrap();
        for link in Arc::make_mut(&mut registry.links) {
            link.synced = true;
        }
        let mut after = before.clone();
        after.issues[0].title = "Changed in first workspace".into();
        registry.prepare_change(&repo, &before, &after).unwrap();
        let links = Registry::read_links(&repo).unwrap();
        assert!(
            !links
                .iter()
                .find(|link| link.local_id == first)
                .unwrap()
                .synced
        );
        assert!(
            links
                .iter()
                .find(|link| link.local_id == second)
                .unwrap()
                .synced
        );
        std::fs::remove_dir_all(repo.path.parent().unwrap()).unwrap();
    }

    #[test]
    fn local_workspaces_never_upload_and_promotion_captures_every_record() {
        let repo = repo("local-promotion");
        let before = Workspace::demo();
        let id = before.teamspaces[0].id;
        repo.save(&before).unwrap();
        let mut registry = Registry::load(&repo);
        registry
            .prepare(&repo, id, "alice", Storage::Local)
            .unwrap();
        let mut after = before.clone();
        after.issues[0].description = "Private local edits".into();
        after.issues[0]
            .pictures
            .push(tackle::pictures::Picture::from_rgba(1, 1, &[1, 2, 3, 255]).unwrap());
        registry.prepare_change(&repo, &before, &after).unwrap();
        repo.save(&after).unwrap();
        let ctx = eframe::egui::Context::default();
        let mut registry = Registry::load(&repo);
        registry.update(&repo, &mut after, Some("alice"), &ctx);
        assert!(!registry.busy());
        assert!(registry.remote_ids().is_empty());
        assert!(registry.shareable_id(id, "alice").is_none());
        let old_id = registry.links[0].workspace_id.clone();
        registry.set_storage(&repo, id, Storage::Mongo).unwrap();
        assert_ne!(old_id, registry.remote_id(id).unwrap());
        assert!(
            super::super::workspace_database::Snapshot::capture_link(&after, &registry.links[0])
                .unwrap()
                .is_some()
        );
        registry.update(&repo, &mut after, Some("alice"), &ctx);
        assert!(registry.busy());
        registry.update(&repo, &mut after, Some("alice"), &ctx);
        assert!(Registry::read_links(&repo).unwrap()[0].synced);
        assert_eq!(
            serde_json::to_value(repo.load().unwrap().unwrap()).unwrap(),
            serde_json::to_value(after).unwrap()
        );
        std::fs::remove_dir_all(repo.path.parent().unwrap()).unwrap();
    }

    #[test]
    fn legacy_links_still_sync_and_failed_mode_save_preserves_the_choice() {
        let repo = repo("storage-failure");
        let state = Workspace::demo();
        let id = state.teamspaces[0].id;
        repo.save(&state).unwrap();
        let legacy = serde_json::json!([{"local_id": id, "username": "alice", "workspace_id": ObjectId::new().to_hex(), "synced": true}]);
        repo.save_workspace_links(&legacy).unwrap();
        let mut registry = Registry::load(&repo);
        assert_eq!(registry.storage(id), Storage::Mongo);
        let saved = std::fs::read(repo.path.with_file_name("workspace-links.json")).unwrap();
        std::fs::create_dir(repo.path.with_file_name("workspace-links.json.tmp")).unwrap();
        assert!(
            registry
                .set_storage(&repo, id, Storage::MovingToLocal)
                .is_err()
        );
        assert_eq!(registry.storage(id), Storage::Mongo);
        assert_eq!(
            std::fs::read(repo.path.with_file_name("workspace-links.json")).unwrap(),
            saved
        );
        std::fs::remove_dir_all(repo.path.parent().unwrap()).unwrap();
    }

    #[test]
    fn sync_merges_remote_fields_and_preserves_saves_made_during_upload() {
        let repo = repo("concurrent-sync");
        let mut state = Workspace::demo();
        repo.save(&state).unwrap();
        let mut registry = Registry::default();
        registry
            .prepare(&repo, state.teamspaces[0].id, "alice", Storage::Mongo)
            .unwrap();
        let ctx = eframe::egui::Context::default();
        registry.update(&repo, &mut state, Some("alice"), &ctx);
        registry.update(&repo, &mut state, Some("alice"), &ctx);
        let base = state.clone();
        state.issues[0].title = "Saved locally".into();
        registry.prepare_change(&repo, &base, &state).unwrap();
        repo.save(&state).unwrap();
        let mut remote = base.clone();
        remote.issues[0].description = "Agent update".into();
        registry.receive_remote(&state, remote);
        let before = state.clone();
        state.issues[0].label = "Saved while upload runs".into();
        let mut new_issue = state.issues[0].clone();
        new_issue.title = "Created while upload runs".into();
        let created_id = state.add_issue(new_issue).unwrap();
        registry.prepare_change(&repo, &before, &state).unwrap();
        repo.save(&state).unwrap();
        assert!(
            registry
                .update(&repo, &mut state, Some("alice"), &ctx)
                .is_none()
        );
        assert_eq!(state.issues[0].title, "Saved locally");
        assert_eq!(state.issues[0].description, "Agent update");
        assert_eq!(state.issues[0].label, "Saved while upload runs");
        assert_eq!(repo.load().unwrap().unwrap().issues[0], state.issues[0]);
        assert!(!Registry::load(&repo).links[0].synced);
        assert!(
            registry.busy(),
            "Newly allocated remote IDs must remain valid for the next upload"
        );
        assert!(state.issues.iter().any(|issue| issue.id == created_id));
        std::fs::remove_dir_all(repo.path.parent().unwrap()).unwrap();
    }

    #[test]
    fn sync_conflicts_survive_restart_and_failed_merge_save_preserves_content() {
        let repo = repo("sync-conflict");
        let mut state = Workspace::demo();
        repo.save(&state).unwrap();
        let mut registry = Registry::default();
        registry
            .prepare(&repo, state.teamspaces[0].id, "alice", Storage::Mongo)
            .unwrap();
        let ctx = eframe::egui::Context::default();
        registry.update(&repo, &mut state, Some("alice"), &ctx);
        registry.update(&repo, &mut state, Some("alice"), &ctx);
        let base = state.clone();
        state.issues[0].title = "My title".into();
        registry.prepare_change(&repo, &base, &state).unwrap();
        repo.save(&state).unwrap();
        let mut remote = base.clone();
        remote.issues[0].title = "Agent title".into();
        remote.issues[0].description = "Independent update".into();
        registry.receive_remote(&state, remote.clone());
        let disk = std::fs::read(&repo.path).unwrap();
        let links = std::fs::read(repo.path.with_file_name("workspace-links.json")).unwrap();
        std::fs::create_dir(repo.path.with_extension("json.tmp")).unwrap();
        assert!(
            registry
                .update(&repo, &mut state, Some("alice"), &ctx)
                .unwrap()
                .contains("pending")
        );
        assert_eq!(state.issues[0].description, base.issues[0].description);
        assert_eq!(std::fs::read(&repo.path).unwrap(), disk);
        assert_eq!(
            std::fs::read(repo.path.with_file_name("workspace-links.json")).unwrap(),
            links
        );
        std::fs::remove_dir(repo.path.with_extension("json.tmp")).unwrap();
        registry.receive_remote(&state, remote);
        assert!(
            registry
                .update(&repo, &mut state, Some("alice"), &ctx)
                .unwrap()
                .contains("Agent title")
        );
        assert_eq!(state.issues[0].title, "My title");
        assert_eq!(state.issues[0].description, "Independent update");
        let mut restarted = Registry::load(&repo);
        assert!(
            restarted
                .conflict_message()
                .unwrap()
                .contains("Agent title")
        );
        restarted.retry();
        restarted.update(&repo, &mut state, Some("alice"), &ctx);
        assert!(
            !restarted.busy(),
            "A generic retry cannot acknowledge unresolved conflicts"
        );
        restarted.confirm_local_and_retry(&repo).unwrap();
        assert!(restarted.conflict_message().is_none());
        restarted.update(&repo, &mut state, Some("alice"), &ctx);
        assert!(restarted.busy());
        std::fs::remove_dir_all(repo.path.parent().unwrap()).unwrap();
    }

    #[test]
    #[ignore = "Creates and removes temporary user_workspaces test documents"]
    fn mongo_live_workspace_registration() {
        let username = format!("__tackle_workspace_test_{}", ObjectId::new().to_hex());
        let other = format!("{username}_other");
        let first = ObjectId::new().to_hex();
        let second = ObjectId::new().to_hex();
        let a = register(&username, &first);
        let retry = register(&username, &first);
        let b = register(&username, &second);
        let collision = register(&other, &first);
        let users = super::super::auth::client()
            .unwrap()
            .database("tackle_users")
            .collection::<Document>("user_workspaces");
        let saved = users.find_one(doc! {"username": &username}).run();
        let unregistered = unregister(&username, &first);
        let after_remove = users.find_one(doc! {"username": &username}).run();
        let cleaned = users
            .delete_many(doc! {"username": {"$in": [&username, &other]}})
            .run();
        assert!(cleaned.is_ok());
        assert!(unregistered.is_ok());
        assert_eq!(
            after_remove
                .unwrap()
                .unwrap()
                .get_array("workspace_ids")
                .unwrap()
                .len(),
            1
        );
        assert!(a.is_ok(), "{a:?}");
        assert!(retry.is_ok());
        assert!(b.is_ok());
        assert!(
            collision.is_ok(),
            "Workspace IDs may be shared across memberships"
        );
        let saved = saved.unwrap().unwrap();
        let ids = saved.get_array("workspace_ids").unwrap();
        assert_eq!(ids.len(), 2);
        assert!(ids.iter().any(|id| id.as_str() == Some(&first)));
        assert!(ids.iter().any(|id| id.as_str() == Some(&second)));
    }
}
