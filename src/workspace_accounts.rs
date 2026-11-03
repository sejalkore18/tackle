use std::sync::mpsc;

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

#[derive(Clone, Serialize, Deserialize)]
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
    #[serde(skip)]
    pub revision: u64,
}

struct Pending {
    id: String,
    revision: u64,
    removing: bool,
    receiver: mpsc::Receiver<Result<Option<String>, String>>,
}

#[derive(Default)]
pub(super) struct Registry {
    links: Vec<Link>,
    blocked: Option<String>,
    failed: bool,
    pending: Option<Pending>,
}

impl Registry {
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
                link.local_id == 0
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
                links,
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
            revision: 0,
        }])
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
            None => Ok(registry.links),
        }
    }
    pub fn from_links(links: Vec<Link>) -> Self {
        Self {
            links,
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
        let mut next = self.links.clone();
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
            }
            (Storage::Mongo, Storage::MovingToLocal) => {}
            _ => return Err("This workspace storage change is not available.".into()),
        }
        link.storage = storage;
        repo.save_workspace_links(&next)?;
        self.links = next;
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
        let mut next = self.links.clone();
        for link in &mut next {
            if link.storage != Storage::Mongo {
                continue;
            }
            if super::workspace_identity::same_scope(before, state, link.local_id) {
                continue;
            }
            super::workspace_identity::prepare(link, state)?;
            link.synced = false;
            link.revision = link.revision.wrapping_add(1);
        }
        repo.save_workspace_links(&next)?;
        self.links = next;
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
        let mut next = self.links.clone();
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
            revision: 0,
        });
        repo.save_workspace_links(&next)?;
        self.links = next;
        Ok(())
    }
    #[cfg(test)]
    pub fn changed(&mut self) {
        for link in &mut self.links {
            link.synced = false;
            link.revision = link.revision.wrapping_add(1);
        }
    }
    pub fn retry(&mut self) {
        self.failed = false;
    }
    pub fn update(
        &mut self,
        repo: &Repository,
        state: &Workspace,
        username: Option<&str>,
        ctx: &eframe::egui::Context,
    ) -> Option<String> {
        if let Some(Pending {
            id,
            revision,
            removing,
            receiver: rx,
        }) = &self.pending
        {
            let result = match rx.try_recv() {
                Ok(result) => Some(result),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => {
                    Some(Err("Workspace account update was interrupted.".into()))
                }
            };
            if let Some(result) = result {
                let result = result.and_then(|remote_revision| {
                    let mut next = self.links.clone();
                    if *removing {
                        next.retain(|link| {
                            !(link.workspace_id == *id && link.revision == *revision)
                        });
                    } else if let Some(link) = next.iter_mut().find(|link| link.workspace_id == *id)
                    {
                        link.registered = true;
                        link.remote_revision = remote_revision;
                        if link.revision == *revision {
                            link.synced = true;
                        }
                    }
                    repo.save_workspace_links(&next)?;
                    self.links = next;
                    Ok(())
                });
                self.pending = None;
                if let Err(error) = result {
                    self.failed = true;
                    return Some(format!(
                        "Workspace saved locally, but its database sync is pending. {error} Sign out and sign in to retry."
                    ));
                }
            }
        }
        if !self.failed
            && let Some(error) = &self.blocked
        {
            self.failed = true;
            return Some(error.clone());
        }
        if self.failed || self.pending.is_some() || self.blocked.is_some() {
            return None;
        }
        let link = self
            .links
            .iter()
            .find(|link| {
                link.storage == Storage::Mongo
                    && !link.synced
                    && Some(link.username.as_str()) == username
                    && (link.registered
                        || state.teamspaces.iter().any(|team| team.id == link.local_id))
            })?
            .clone();
        let snapshot = match super::workspace_database::Snapshot::capture_link(state, &link) {
            Ok(snapshot) => snapshot,
            Err(error) => {
                self.failed = true;
                return Some(error);
            }
        };
        let (tx, rx) = mpsc::channel();
        self.pending = Some(Pending {
            id: link.workspace_id.clone(),
            revision: link.revision,
            removing: snapshot.is_none(),
            receiver: rx,
        });
        #[cfg(test)]
        {
            let _ = snapshot;
            let _ = tx.send(Ok(Some(ObjectId::new().to_hex())));
            ctx.request_repaint();
        }
        #[cfg(not(test))]
        {
            let ctx = ctx.clone();
            if std::thread::Builder::new()
                .name("tackle-workspace-account".into())
                .spawn(move || {
                    let result = match snapshot {
                        Some(snapshot) => super::workspace_database::sync(
                            &link.username,
                            &link.workspace_id,
                            snapshot,
                        )
                        .map(Some),
                        None => unregister(&link.username, &link.workspace_id).map(|()| None),
                    };
                    let _ = tx.send(result);
                    ctx.request_repaint();
                })
                .is_err()
            {
                self.pending = None;
                self.failed = true;
                return Some("Workspace saved locally. Could not start account sync; sign in again to retry.".into());
            }
        }
        None
    }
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
            removing: false,
            receiver: rx,
        });
        let error = registry.update(&repo, &state, Some("alice"), &ctx).unwrap();
        assert!(error.contains("pending"));
        let reloaded = Registry::load(&repo);
        assert_eq!(reloaded.links[0].workspace_id, first_id);
        assert!(!reloaded.links[0].synced);
        assert!(registry.failed);
        registry.retry();
        registry.update(&repo, &state, Some("bob"), &ctx);
        assert!(registry.pending.is_none());
        registry.update(&repo, &state, Some("alice"), &ctx);
        registry.update(&repo, &state, Some("alice"), &ctx);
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
            &Workspace::empty(),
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
        registry.update(&repo, &state, Some("alice"), &ctx);
        state.teamspaces[0].name = "Newer name".into();
        repo.save(&state).unwrap();
        registry.changed();
        registry.update(&repo, &state, Some("alice"), &ctx);
        assert!(!Registry::load(&repo).links[0].synced);
        assert!(registry.pending.is_some());
        registry.update(&repo, &state, Some("alice"), &ctx);
        assert!(Registry::load(&repo).links[0].synced);
        std::fs::remove_dir_all(repo.path.parent().unwrap()).unwrap();
    }

    #[test]
    fn completed_workspace_removal_clears_the_local_link() {
        let repo = repo("deleted-workspace");
        let state = Workspace::empty();
        repo.save(&state).unwrap();
        let mut registry = Registry::load(&repo);
        registry.prepare(&repo, 1, "alice", Storage::Mongo).unwrap();
        registry.links[0].registered = true;
        let ctx = eframe::egui::Context::default();
        registry.update(&repo, &state, Some("alice"), &ctx);
        assert!(registry.pending.as_ref().unwrap().removing);
        registry.update(&repo, &state, Some("alice"), &ctx);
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
        for link in &mut registry.links {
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
        registry.update(&repo, &after, Some("alice"), &ctx);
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
        registry.update(&repo, &after, Some("alice"), &ctx);
        assert!(registry.busy());
        registry.update(&repo, &after, Some("alice"), &ctx);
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
