//! Fully validate an account's datasets before exposing any of them to the UI.
use super::{
    filter_preferences::Preferences,
    workspace_accounts::{Link, Registry, Storage},
};
use mongodb::{
    bson::{Document, doc, oid::ObjectId},
    sync::Client,
};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use tackle::{model::Workspace, storage::Repository};

pub(super) struct Loaded {
    pub username: String,
    pub state: Workspace,
    pub repo: Repository,
    pub registry: Registry,
    pub preferences: Preferences,
}

pub(super) enum Refresh {
    Unchanged(Loaded),
    Updated(Loaded),
}

fn account_repo(base: &Repository, username: &str) -> Repository {
    let key = format!("{:x}", Sha256::digest(username.as_bytes()));
    base.account(&key)
}
impl Loaded {
    #[cfg(any(not(feature = "snapshots"), test))]
    pub fn cached(base: &Repository, username: &str) -> Result<Self, String> {
        super::workspace_deletion::purge_recorded(base)?;
        let repo = account_repo(base, username);
        let state = repo
            .load()?
            .ok_or("The saved account cache is missing. Please sign in again.")?;
        let links = Registry::read_links(&repo)?;
        if links.iter().any(|link| link.username != username)
            || state
                .teamspaces
                .iter()
                .any(|team| !links.iter().any(|link| link.local_id == team.id))
        {
            return Err(
                "The saved workspace cache does not match this account. Please sign in again."
                    .into(),
            );
        }
        let preferences = repo
            .load_view_preferences::<Preferences>()?
            .unwrap_or_default();
        preferences.validate()?;
        Ok(Self {
            username: username.into(),
            state,
            repo,
            registry: Registry::from_links(links),
            preferences,
        })
    }
    pub fn load(base: &Repository, username: &str, created: bool) -> Result<Self, String> {
        if created {
            let target = account_repo(base, username);
            if target.load()?.is_some() {
                return Err("The account was created, but an existing local cache was preserved. Sign in to continue.".into());
            }
            return Self::persist(base, username, Workspace::empty(), vec![]);
        }
        Self::refresh(base, username, false, || Ok(())).map(|result| match result {
            Refresh::Unchanged(loaded) | Refresh::Updated(loaded) => loaded,
        })
    }
    pub fn refresh(
        base: &Repository,
        username: &str,
        full: bool,
        mut before_write: impl FnMut() -> Result<(), String>,
    ) -> Result<Refresh, String> {
        let client = super::auth::client()?;
        super::workspace_deletion::purge_known_deleted(
            base,
            &account_repo(base, username),
            username,
            &client,
            &mut before_write,
        )?;
        let ids = workspace_ids(&client, username)?;
        let repo = account_repo(base, username);
        let cached = repo.load()?;
        let (cached, links) = if let Some(cached) = cached {
            (Some(cached), Registry::read_links(&repo)?)
        } else {
            // Import only explicitly owned legacy records; never infer an owner for the demo.
            let links: Vec<_> = Registry::read_links(base)?
                .into_iter()
                .filter(|link| link.username == username)
                .collect();
            let cached = if links.is_empty() { None } else { base.load()? };
            (cached, links)
        };
        let mut ordered = ids.clone();
        for link in &links {
            if link.storage != Storage::Mongo {
                continue;
            }
            if link.username == username
                && link.registered
                && !link.synced
                && !ids.contains(&link.workspace_id)
                && cached.as_ref().is_some_and(|state| {
                    state.teamspaces.iter().any(|team| team.id == link.local_id)
                })
            {
                return Err("Access to a workspace with pending local changes was removed. Your local files were preserved.".into());
            }
            if link.username == username
                && !link.synced
                && !ordered.contains(&link.workspace_id)
                && cached.as_ref().is_some_and(|state| {
                    state.teamspaces.iter().any(|team| team.id == link.local_id)
                })
            {
                ordered.push(link.workspace_id.clone());
            }
        }
        let (mut combined, mut selected_links) =
            local_workspaces(cached.as_ref(), &links, username)?;
        let mut reserved = HashSet::new();
        let mut next_id = cached.as_ref().map_or(1, |state| state.next_id);
        if let Some(state) = &cached {
            reserved.extend(state.teamspaces.iter().map(|team| team.id));
            reserved.extend(state.projects.iter().map(|project| project.id));
            reserved.extend(state.issues.iter().map(|issue| issue.id));
        }
        for link in &links {
            reserved.extend(link.id_map.values().copied());
        }
        ordered.retain(|id| !selected_links.iter().any(|link| &link.workspace_id == id));
        for id in ordered {
            let known = links
                .iter()
                .find(|link| link.username == username && link.workspace_id == id);
            let pending = known.filter(|link| !link.synced);
            if let Some(link) = pending
                && cached.as_ref().is_some_and(|state| {
                    !state.teamspaces.iter().any(|team| team.id == link.local_id)
                })
            {
                let mut tombstone = link.clone();
                tombstone.registered = true;
                selected_links.push(tombstone);
                continue;
            }
            let (state, link) = if let Some(link) = pending {
                let state = cached
                    .as_ref()
                    .ok_or("Pending workspace data is missing. Local files have been preserved.")?;
                (owned_scope(state, link.local_id)?, link.clone())
            } else {
                let previous = known.filter(|link| {
                    cached.as_ref().is_some_and(|state| {
                        state.teamspaces.iter().any(|team| team.id == link.local_id)
                    })
                });
                let revision = previous
                    .filter(|link| {
                        !full
                            && link.base.as_ref().zip(cached.as_ref()).is_some_and(
                                |(base, local)| {
                                    super::workspace_identity::same_scope(
                                        base,
                                        local,
                                        link.local_id,
                                    )
                                },
                            )
                    })
                    .and_then(|link| link.remote_revision.as_deref());
                let Some((mut state, remote_revision)) =
                    super::workspace_database::download_if_changed(
                        &client,
                        username,
                        &id,
                        revision,
                        previous
                            .filter(|_| !full)
                            .and_then(|link| link.base.as_ref()),
                    )?
                else {
                    let link = previous.ok_or("Workspace cache is missing.")?;
                    append(
                        &mut combined,
                        owned_scope(
                            cached.as_ref().ok_or("Workspace cache is missing.")?,
                            link.local_id,
                        )?,
                    );
                    selected_links.push(link.clone());
                    continue;
                };
                let remote_next_id = state.next_id;
                let id_map = super::workspace_identity::import(
                    &mut state,
                    known,
                    cached.as_ref(),
                    &mut reserved,
                    &mut next_id,
                )?;
                let local_id = state.teamspaces[0].id;
                let base = Some(state.clone());
                (
                    state,
                    Link {
                        storage: crate::workspace_accounts::Storage::Mongo,
                        local_id,
                        username: username.into(),
                        workspace_id: id,
                        synced: true,
                        registered: true,
                        id_map,
                        remote_next_id,
                        remote_revision,
                        base,
                        conflicts: vec![],
                        revision: 0,
                    },
                )
            };
            append(&mut combined, state);
            selected_links.push(link);
        }
        if let Some(cached) = &cached {
            let order: std::collections::HashMap<_, _> = cached
                .teamspaces
                .iter()
                .enumerate()
                .map(|(position, team)| (team.id, position))
                .collect();
            combined
                .teamspaces
                .sort_by_key(|team| order.get(&team.id).copied().unwrap_or(usize::MAX));
        }
        combined.next_id = combined.next_id.max(next_id);
        if cached.as_ref() == Some(&combined) && links == selected_links && repo.path.is_file() {
            let preferences = repo
                .load_view_preferences::<Preferences>()?
                .unwrap_or_default();
            preferences.validate()?;
            let loaded = Self {
                username: username.to_owned(),
                state: combined,
                repo,
                registry: Registry::from_links(selected_links),
                preferences,
            };
            if full {
                before_write()?;
                return Ok(Refresh::Updated(loaded));
            }
            return Ok(Refresh::Unchanged(loaded));
        }
        Self::persist_when(base, username, combined, selected_links, before_write)
            .map(Refresh::Updated)
    }
    fn persist(
        base: &Repository,
        username: &str,
        state: Workspace,
        links: Vec<Link>,
    ) -> Result<Self, String> {
        Self::persist_when(base, username, state, links, || Ok(()))
    }
    fn persist_when(
        base: &Repository,
        username: &str,
        state: Workspace,
        links: Vec<Link>,
        mut before_write: impl FnMut() -> Result<(), String>,
    ) -> Result<Self, String> {
        state.validate()?;
        let repo = account_repo(base, username);
        // Refuse to overwrite malformed account data, including during account creation.
        let previous = repo.load()?;
        let existing_links = Registry::read_links(&repo)?;
        let preferences = repo
            .load_view_preferences::<Preferences>()?
            .unwrap_or_default();
        preferences.validate()?;
        before_write()?;
        if previous.as_ref().is_some_and(|previous| {
            previous
                .teamspaces
                .iter()
                .any(|team| !state.teamspaces.iter().any(|next| next.id == team.id))
        }) {
            repo.save_with_backup(&state)?;
        } else if previous.as_ref() != Some(&state) {
            repo.save(&state)?;
        }
        // Advance the cached revision only after its content is durable.
        if links != existing_links {
            repo.save_workspace_links(&links)?;
        }
        Ok(Self {
            username: username.into(),
            state,
            repo,
            registry: Registry::from_links(links),
            preferences,
        })
    }
    #[cfg(test)]
    pub fn for_test(base: &Repository, username: &str, state: Workspace) -> Result<Self, String> {
        Self::persist(base, username, state, vec![])
    }
}
fn workspace_ids(client: &Client, username: &str) -> Result<Vec<String>, String> {
    let record = client
        .database("tackle_users")
        .collection::<Document>("user_workspaces")
        .find_one(doc! {"username": username})
        .run()
        .map_err(|_| {
            "Could not load your workspace list. Check your connection and retry.".to_string()
        })?;
    let Some(record) = record else {
        return Ok(vec![]);
    };
    let mut ids = vec![];
    let mut seen = HashSet::new();
    for id in record
        .get_array("workspace_ids")
        .map_err(|_| "Invalid workspace list. No data was changed.")?
    {
        let id = id.as_str().ok_or("Invalid workspace ID in your account.")?;
        ObjectId::parse_str(id).map_err(|_| "Invalid workspace database ID in your account.")?;
        if !seen.insert(id.to_owned()) {
            return Err("Duplicate workspace IDs in your account.".into());
        }
        ids.push(id.to_owned());
    }
    Ok(ids)
}
fn local_workspaces(
    cached: Option<&Workspace>,
    links: &[Link],
    username: &str,
) -> Result<(Workspace, Vec<Link>), String> {
    let mut combined = Workspace::empty();
    let mut selected = vec![];
    for link in links
        .iter()
        .filter(|link| link.username == username && link.storage != Storage::Mongo)
    {
        // Creation prepares a link before saving content. A failed save leaves no workspace to restore.
        if link.storage == Storage::Local
            && !cached
                .is_some_and(|state| state.teamspaces.iter().any(|team| team.id == link.local_id))
        {
            continue;
        }
        let state = cached.ok_or("Local workspace data is missing.")?;
        append(&mut combined, owned_scope(state, link.local_id)?);
        selected.push(link.clone());
    }
    Ok((combined, selected))
}

pub(super) fn owned_scope(state: &Workspace, local_id: u64) -> Result<Workspace, String> {
    let team = state
        .teamspaces
        .iter()
        .find(|team| team.id == local_id)
        .ok_or("Pending workspace is missing from the local cache.")?;
    let projects: Vec<_> = state
        .projects
        .iter()
        .filter(|project| project.teamspace_id == local_id)
        .cloned()
        .collect();
    let ids: HashSet<_> = projects.iter().map(|project| project.id).collect();
    let scoped = Workspace {
        version: state.version,
        next_id: state.next_id,
        teamspaces: vec![team.clone()],
        projects,
        issues: state
            .issues
            .iter()
            .filter(|issue| ids.contains(&issue.project_id))
            .cloned()
            .collect(),
    };
    scoped.validate()?;
    Ok(scoped)
}
fn append(combined: &mut Workspace, state: Workspace) {
    combined.version = combined.version.max(state.version);
    combined.next_id = combined.next_id.max(state.next_id);
    combined.teamspaces.extend(state.teamspaces);
    combined.projects.extend(state.projects);
    combined.issues.extend(state.issues);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sign_in_retains_device_only_workspaces_and_pending_moves_with_original_ids() {
        let dir =
            std::env::temp_dir().join(format!("tackle-local-sign-in-{}", ObjectId::new().to_hex()));
        let base = Repository::new(dir.join("workspace.json"));
        let mut state = Workspace::demo();
        state.issues[0]
            .pictures
            .push(tackle::pictures::Picture::from_rgba(1, 1, &[9, 8, 7, 255]).unwrap());
        let id = state.teamspaces[0].id;
        let loaded = Loaded::for_test(&base, "alice", state.clone()).unwrap();
        let mut registry = loaded.registry;
        registry
            .prepare(&loaded.repo, id, "alice", Storage::Local)
            .unwrap();
        let cached = Loaded::cached(&base, "alice").unwrap();
        assert_eq!(cached.registry.storage(id), Storage::Local);
        let links = Registry::read_links(&loaded.repo).unwrap();
        let (retained, selected) = local_workspaces(Some(&cached.state), &links, "alice").unwrap();
        assert_eq!(
            serde_json::to_value(&retained).unwrap(),
            serde_json::to_value(&state).unwrap()
        );
        assert_eq!(selected.len(), 1);
        assert!(
            local_workspaces(Some(&cached.state), &links, "bob")
                .unwrap()
                .0
                .teamspaces
                .is_empty()
        );
        registry
            .set_storage(&loaded.repo, id, Storage::Mongo)
            .unwrap();
        registry
            .set_storage(&loaded.repo, id, Storage::MovingToLocal)
            .unwrap();
        let links = Registry::read_links(&loaded.repo).unwrap();
        let (retained, selected) = local_workspaces(Some(&cached.state), &links, "alice").unwrap();
        assert_eq!(
            serde_json::to_value(retained).unwrap(),
            serde_json::to_value(state).unwrap()
        );
        assert_eq!(selected[0].storage, Storage::MovingToLocal);
        // An orphan link from a failed creation does not block future sign-ins.
        registry
            .prepare(&loaded.repo, 9999, "alice", Storage::Local)
            .unwrap();
        let links = Registry::read_links(&loaded.repo).unwrap();
        assert_eq!(
            local_workspaces(Some(&cached.state), &links, "alice")
                .unwrap()
                .1
                .len(),
            1
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn account_paths_cannot_escape_and_malformed_caches_are_preserved() {
        let dir =
            std::env::temp_dir().join(format!("tackle-account-cache-{}", ObjectId::new().to_hex()));
        let base = Repository::new(dir.join("workspace.json"));
        let target = account_repo(&base, "../alice/../../");
        assert!(target.path.starts_with(dir.join("accounts")));
        assert_ne!(target.path, account_repo(&base, "alice").path);
        std::fs::create_dir_all(target.path.parent().unwrap()).unwrap();
        std::fs::write(&target.path, b"not supported data").unwrap();
        assert!(Loaded::for_test(&base, "../alice/../../", Workspace::empty()).is_err());
        assert_eq!(std::fs::read(&target.path).unwrap(), b"not supported data");
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    #[ignore = "Creates and removes isolated MongoDB test databases and local account caches"]
    fn mongo_live_account_workspace_isolation() {
        let stamp = ObjectId::new().to_hex();
        let alice = format!("__tackle_alice_{stamp}");
        let bob = format!("__tackle_bob_{stamp}");
        let newcomer = format!("__tackle_new_{stamp}");
        let ids: Vec<_> = (0..3).map(|_| ObjectId::new().to_hex()).collect();
        let dir = std::env::temp_dir().join(format!("tackle-isolation-{stamp}"));
        let base = Repository::new(dir.join("workspace.json"));
        let client = super::super::auth::client().unwrap();
        struct Cleanup {
            client: Client,
            ids: Vec<String>,
            names: Vec<String>,
            dir: std::path::PathBuf,
        }
        impl Drop for Cleanup {
            fn drop(&mut self) {
                for id in &self.ids {
                    let _ = self.client.database(id).drop().run();
                    let _ = self
                        .client
                        .database("tackle_users")
                        .collection::<Document>("workspace_lifecycle")
                        .delete_one(doc! {"_id": id})
                        .run();
                }
                let _ = self
                    .client
                    .database("tackle_users")
                    .collection::<Document>("user_workspaces")
                    .delete_many(doc! {"username": {"$in": &self.names}})
                    .run();
                let _ = std::fs::remove_dir_all(&self.dir);
            }
        }
        let _cleanup = Cleanup {
            client: client.clone(),
            ids: ids.clone(),
            names: vec![alice.clone(), bob.clone(), newcomer.clone()],
            dir: dir.clone(),
        };
        let mut state = Workspace::demo();
        state.teamspaces[0].name = "Alice first".into();
        let first = state.teamspaces[0].id;
        let second = state.add_teamspace("Alice second").unwrap();
        state
            .add_project(second, "Alice private", "AP", "", 0)
            .unwrap();
        let picture = tackle::pictures::Picture::from_rgba(1, 1, &[9, 8, 7, 255]).unwrap();
        state.issues[0].pictures.push(picture.clone());
        super::super::workspace_database::sync(
            &alice,
            &ids[0],
            super::super::workspace_database::Snapshot::capture(&state, first).unwrap(),
        )
        .unwrap();
        super::super::workspace_database::sync(
            &alice,
            &ids[1],
            super::super::workspace_database::Snapshot::capture(&state, second).unwrap(),
        )
        .unwrap();
        let mut bob_state = Workspace::empty();
        let bob_id = bob_state.add_teamspace("Bob only").unwrap();
        super::super::workspace_database::sync(
            &bob,
            &ids[2],
            super::super::workspace_database::Snapshot::capture(&bob_state, bob_id).unwrap(),
        )
        .unwrap();
        let loaded = Loaded::load(&base, &alice, false).unwrap();
        assert_eq!(loaded.state.teamspaces.len(), 2);
        assert!(
            loaded
                .state
                .teamspaces
                .iter()
                .all(|team| team.name.starts_with("Alice"))
        );
        assert_eq!(
            loaded.state.issues[0].pictures[0].png_base64,
            picture.png_base64
        );
        assert_eq!(
            loaded.state.issues.iter().map(|i| i.id).collect::<Vec<_>>(),
            state.issues.iter().map(|i| i.id).collect::<Vec<_>>()
        );
        assert!(matches!(
            Loaded::refresh(&base, &alice, false, || {
                Err("An unchanged refresh must not request cache write access.".into())
            }),
            Ok(Refresh::Unchanged(_))
        ));
        let mut pending = loaded.state;
        pending.teamspaces[0].name = "Alice unsynced name".into();
        let mut registry = loaded.registry;
        registry
            .prepare_change(
                &loaded.repo,
                &loaded.repo.load().unwrap().unwrap(),
                &pending,
            )
            .unwrap();
        loaded.repo.save(&pending).unwrap();
        let loaded_bob = Loaded::load(&base, &bob, false).unwrap();
        assert_eq!(loaded_bob.state.teamspaces.len(), 1);
        assert_eq!(loaded_bob.state.teamspaces[0].name, "Bob only");
        assert!(loaded_bob.state.projects.is_empty() && loaded_bob.state.issues.is_empty());
        assert_ne!(loaded_bob.repo.path, loaded.repo.path);
        let alice_again = Loaded::load(&base, &alice, false).unwrap();
        assert_eq!(alice_again.state.teamspaces[0].name, "Alice unsynced name");
        let fresh = Loaded::load(&base, &newcomer, true).unwrap();
        assert!(
            fresh.state.teamspaces.is_empty()
                && fresh.state.projects.is_empty()
                && fresh.state.issues.is_empty()
        );
        assert!(
            Loaded::load(&base, &newcomer, false)
                .unwrap()
                .state
                .teamspaces
                .is_empty()
        );
        // A missing or wrong-owner remote workspace must fail without replacing a good cache.
        let before = std::fs::read(&loaded_bob.repo.path).unwrap();
        client
            .database(&ids[2])
            .collection::<Document>("workspace_metadata")
            .update_one(
                doc! {},
                doc! {"$set": {"workspace_id": "invalid-test-identity"}},
            )
            .run()
            .unwrap();
        assert!(Loaded::load(&base, &bob, false).is_err());
        assert_eq!(std::fs::read(&loaded_bob.repo.path).unwrap(), before);
        client
            .database(&ids[2])
            .collection::<Document>("workspace_metadata")
            .update_one(doc! {}, doc! {"$set": {"workspace_id": &ids[2]}})
            .run()
            .unwrap();
        let mut registry = loaded_bob.registry;
        registry
            .prepare_change(&loaded_bob.repo, &loaded_bob.state, &Workspace::empty())
            .unwrap();
        loaded_bob.repo.save(&Workspace::empty()).unwrap();
        let deleted_pending = Loaded::load(&base, &bob, false).unwrap();
        assert!(
            deleted_pending.state.teamspaces.is_empty(),
            "A pending deletion must not resurrect remote data"
        );
        client
            .database("tackle_users")
            .collection::<Document>("user_workspaces")
            .update_one(
                doc! {"username": &bob},
                doc! {"$pull": {"workspace_ids": &ids[2]}},
            )
            .run()
            .unwrap();
        assert!(
            Loaded::load(&base, &bob, false)
                .unwrap()
                .state
                .teamspaces
                .is_empty()
        );
        assert!(
            client
                .database(&ids[2])
                .collection::<Document>("workspace_metadata")
                .find_one(doc! {})
                .run()
                .unwrap()
                .is_some()
        );
    }
}
