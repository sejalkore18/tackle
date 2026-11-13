//! Remote mirror of one saved workspace; local records and embedded PNGs stay unchanged.
use std::collections::HashSet;

use mongodb::{
    bson::{self, Document, doc},
    sync::{Client, ClientSession, Database},
};
use tackle::model::{Issue, Project, Workspace};

#[derive(Clone)]
pub(super) struct Snapshot {
    local_id: u64,
    name: String,
    version: u32,
    next_id: u64,
    projects: Vec<Project>,
    issues: Vec<Issue>,
    expected_revision: Option<Option<String>>,
    base: Option<Workspace>,
}
impl Snapshot {
    pub fn capture(state: &Workspace, local_id: u64) -> Option<Self> {
        let team = state.teamspaces.iter().find(|team| team.id == local_id)?;
        let projects: Vec<_> = state
            .projects
            .iter()
            .filter(|p| p.teamspace_id == local_id)
            .cloned()
            .collect();
        let ids: HashSet<_> = projects.iter().map(|p| p.id).collect();
        Some(Self {
            local_id,
            name: team.name.clone(),
            version: state.version,
            next_id: state.next_id,
            projects,
            expected_revision: None,
            base: None,
            issues: state
                .issues
                .iter()
                .filter(|issue| ids.contains(&issue.project_id))
                .cloned()
                .collect(),
        })
    }
    pub fn capture_link(
        state: &Workspace,
        link: &super::workspace_accounts::Link,
    ) -> Result<Option<Self>, String> {
        let Some(mut snapshot) = Self::capture(state, link.local_id) else {
            return Ok(None);
        };
        if !link.id_map.is_empty() {
            let inverse = link
                .id_map
                .iter()
                .map(|(remote, local)| (*local, *remote))
                .collect();
            let mut scoped = Workspace {
                version: snapshot.version,
                next_id: snapshot.next_id,
                teamspaces: vec![tackle::model::Teamspace {
                    id: snapshot.local_id,
                    name: snapshot.name,
                }],
                projects: snapshot.projects,
                issues: snapshot.issues,
            };
            super::workspace_identity::translate(&mut scoped, &inverse)?;
            scoped.next_id = link.remote_next_id;
            scoped.validate()?;
            snapshot = Self::capture(&scoped, scoped.teamspaces[0].id)
                .ok_or("Workspace snapshot is missing.")?;
        }
        snapshot.expected_revision = Some(link.remote_revision.clone());
        snapshot.base = link.base.clone();
        if let Some(base) = &mut snapshot.base
            && !link.id_map.is_empty()
        {
            let inverse = link
                .id_map
                .iter()
                .map(|(remote, local)| (*local, *remote))
                .collect();
            super::workspace_identity::translate(base, &inverse)?;
        }
        Ok(Some(snapshot))
    }
    fn workspace(&self) -> Workspace {
        Workspace {
            version: self.version,
            next_id: self.next_id,
            teamspaces: vec![tackle::model::Teamspace {
                id: self.local_id,
                name: self.name.clone(),
            }],
            projects: self.projects.clone(),
            issues: self.issues.clone(),
        }
    }
    fn documents(mut self, username: &str, workspace_id: &str) -> Result<Documents, String> {
        let mut projects = vec![];
        let mut issues = vec![];
        let mut pictures = vec![];
        for project in self.projects {
            let mut document = bson::to_document(&project)
                .map_err(|_| "Could not encode a project for MongoDB.".to_string())?;
            document.insert("_id", project.id.to_string());
            projects.push(document);
        }
        for issue in &mut self.issues {
            // Pictures get their own bounded documents, never a large embedded issue document.
            let mut references = vec![];
            for picture in std::mem::take(&mut issue.pictures) {
                let key = format!("{}:{}", issue.id, picture.id);
                let mut document = bson::to_document(&picture)
                    .map_err(|_| "Could not encode a picture for MongoDB.".to_string())?;
                document.insert("_id", &key);
                document.insert("issue_id", issue.id.to_string());
                references.push(key);
                pictures.push(document);
            }
            let mut document = bson::to_document(issue)
                .map_err(|_| "Could not encode an issue for MongoDB.".to_string())?;
            document.insert("_id", issue.id.to_string());
            document.insert("picture_ids", references);
            issues.push(document);
        }
        let metadata = doc! {"_id": workspace_id, "workspace_id": workspace_id, "username": username,
        "name": self.name, "local_id": self.local_id.to_string(), "format_version": self.version, "next_id": self.next_id.to_string(),
        "project_order": projects.iter().filter_map(|p| p.get_str("_id").ok()).collect::<Vec<_>>(),
        "issue_order": issues.iter().filter_map(|i| i.get_str("_id").ok()).collect::<Vec<_>>()};
        for document in projects
            .iter()
            .chain(&issues)
            .chain(&pictures)
            .chain(std::iter::once(&metadata))
        {
            let bytes = bson::to_vec(document)
                .map_err(|_| "Could not encode workspace data for MongoDB.".to_string())?;
            if bytes.len() > 16 * 1024 * 1024 {
                return Err("A workspace record exceeds MongoDB's 16 MiB document limit. Local data has been preserved.".into());
            }
        }
        Ok(Documents {
            projects,
            issues,
            pictures,
            metadata,
        })
    }
}
struct Documents {
    projects: Vec<Document>,
    issues: Vec<Document>,
    pictures: Vec<Document>,
    metadata: Document,
}

pub(super) struct Reconciled {
    pub state: Workspace,
    pub base: Workspace,
    pub revision: Option<String>,
    pub conflicts: Vec<String>,
}

// Download a consistent snapshot, merge against the durable common ancestor, then
// use the existing transactional revision guard. A writer racing this read still
// cannot be overwritten by the upload.
pub(super) fn reconcile(
    username: &str,
    workspace_id: &str,
    snapshot: Snapshot,
    registered: bool,
) -> Result<Reconciled, String> {
    let mut state = snapshot.workspace();
    let mut snapshot = snapshot;
    if registered {
        let (remote, revision) = download(&super::auth::client()?, username, workspace_id)?;
        if snapshot.expected_revision.as_ref() != Some(&revision) {
            let merged = match snapshot.base.as_ref() {
                Some(base) => super::workspace_merge::workspace(base, &state, &remote)?,
                None => super::workspace_merge::without_base(&state, &remote)?,
            };
            state = merged.state;
            if !merged.conflicts.is_empty() {
                return Ok(Reconciled {
                    state,
                    base: remote,
                    revision,
                    conflicts: merged.conflicts,
                });
            }
        }
        snapshot = Snapshot::capture(&state, state.teamspaces[0].id)
            .ok_or("Workspace snapshot is missing.")?;
        snapshot.expected_revision = Some(revision);
    }
    let revision = sync(username, workspace_id, snapshot)?;
    Ok(Reconciled {
        base: state.clone(),
        state,
        revision: Some(revision),
        conflicts: vec![],
    })
}

pub(super) fn sync(
    username: &str,
    workspace_id: &str,
    snapshot: Snapshot,
) -> Result<String, String> {
    mongodb::bson::oid::ObjectId::parse_str(workspace_id)
        .map_err(|_| "Invalid workspace database ID.".to_string())?;
    let expected_revision = snapshot.expected_revision.clone();
    let mut documents = snapshot.documents(username, workspace_id)?;
    let client = super::auth::client()?;
    let owner = super::workspace_access::claim_or_authorize(
        &client,
        username,
        workspace_id,
        &documents.metadata,
    )?;
    documents.metadata.insert("username", owner);
    upload(
        &client,
        username,
        workspace_id,
        documents,
        expected_revision,
    )
}
fn upload(
    client: &Client,
    username: &str,
    workspace_id: &str,
    mut documents: Documents,
    expected_revision: Option<Option<String>>,
) -> Result<String, String> {
    let db = client.database(workspace_id);
    let mut session = client
        .start_session()
        .run()
        .map_err(|_| "Could not start workspace synchronization.".to_string())?;
    session.start_transaction().run().map_err(|_| {
        "MongoDB transactions are required for workspace synchronization.".to_string()
    })?;
    let revision = bson::oid::ObjectId::new().to_hex();
    let mut conflict = false;
    let mut access_denied = false;
    let result = (|| {
        let current = db
            .collection::<Document>("workspace_metadata")
            .find_one(doc! {"_id": workspace_id})
            .session(&mut session)
            .run()?
            .ok_or_else(|| mongodb::error::Error::custom("Missing workspace metadata"))?;
        if current.get_bool("deleting").ok() == Some(true) {
            return Err(mongodb::error::Error::custom("Workspace deleted"));
        }
        let members = super::workspace_members::Members::read(&current)
            .map_err(mongodb::error::Error::custom)?;
        if !members.contains(username) {
            access_denied = true;
            return Err(mongodb::error::Error::custom(
                "Workspace access was removed",
            ));
        }
        if let Some(expected) = expected_revision {
            let actual = match current.get("revision") {
                Some(value) => Some(
                    value
                        .as_str()
                        .ok_or_else(|| mongodb::error::Error::custom("Invalid revision"))?
                        .to_owned(),
                ),
                None => None,
            };
            if actual != expected {
                conflict = true;
                return Err(mongodb::error::Error::custom("Shared workspace conflict"));
            }
        }
        documents.metadata.insert("revision", &revision);
        replace_collection(&db, "projects", documents.projects, &mut session)?;
        replace_collection(&db, "issues", documents.issues, &mut session)?;
        replace_collection(&db, "pictures", documents.pictures, &mut session)?;
        // Access fields are owned by invitations/removals, never by a saved content snapshot.
        documents.metadata.remove("_id");
        documents.metadata.remove("username");
        db.collection::<Document>("workspace_metadata")
            .update_one(
                doc! {"_id": workspace_id},
                doc! {"$set": documents.metadata},
            )
            .session(&mut session)
            .run()?;
        session.commit_transaction().run()
    })();
    if result.is_err() {
        let _ = session.abort_transaction().run();
    }
    result.map(|()| revision).map_err(|_| {
        if access_denied { "You no longer have access to this workspace. Your local edits were preserved.".into() }
        else if conflict { "409 Conflict: This shared workspace changed elsewhere. Your local edits were preserved. Retry sync to merge the latest changes.".into() }
        else { "Could not sync workspace data. Check MongoDB write permissions and transaction support; sign in again to retry.".into() }
    })
}
fn replace_collection(
    db: &Database,
    name: &str,
    documents: Vec<Document>,
    session: &mut ClientSession,
) -> mongodb::error::Result<()> {
    let collection = db.collection::<Document>(name);
    let ids: Vec<_> = documents
        .iter()
        .filter_map(|doc| doc.get_str("_id").ok().map(str::to_owned))
        .collect();
    for document in documents {
        collection
            .replace_one(doc! {"_id": document.get("_id").cloned()}, document)
            .upsert(true)
            .session(&mut *session)
            .run()?;
    }
    collection
        .delete_many(doc! {"_id": {"$nin": ids}})
        .session(session)
        .run()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn workspace_snapshot_scopes_records_and_separates_lossless_pictures() {
        let mut state = Workspace::demo();
        let id = state.teamspaces[0].id;
        let other = state.add_teamspace("Other").unwrap();
        state.add_project(other, "Private", "PRV", "", 0).unwrap();
        let picture = tackle::pictures::Picture::from_rgba(1, 1, &[1, 2, 3, 255]).unwrap();
        state.issues[0].pictures.push(picture.clone());
        let before = serde_json::to_value(&state).unwrap();
        let snapshot = Snapshot::capture(&state, id)
            .unwrap()
            .documents("alice", "012345678901234567890123")
            .unwrap();
        assert!(
            snapshot
                .projects
                .iter()
                .all(|p| p.get_str("key").unwrap() != "PRV")
        );
        let issue = snapshot
            .issues
            .iter()
            .find(|doc| doc.get_str("_id").unwrap() == state.issues[0].id.to_string())
            .unwrap();
        assert!(!issue.contains_key("pictures"));
        assert_eq!(issue.get_array("picture_ids").unwrap().len(), 1);
        assert_eq!(
            snapshot.pictures[0].get_str("png_base64").unwrap(),
            picture.png_base64
        );
        let restored = snapshot
            .restore("alice", "012345678901234567890123")
            .unwrap();
        assert_eq!(
            restored.issues[0].pictures[0].png_base64,
            picture.png_base64
        );
        assert_eq!(restored.next_id, state.next_id);
        assert_eq!(
            restored.issues.iter().map(|i| i.id).collect::<Vec<_>>(),
            state.issues.iter().map(|i| i.id).collect::<Vec<_>>()
        );
        assert_eq!(serde_json::to_value(state).unwrap(), before);
    }
}

#[cfg(test)]
mod live_tests {
    use super::*;
    #[test]
    #[ignore = "Creates and removes a uniquely named workspace test database"]
    fn mongo_live_workspace_database() {
        let id = bson::oid::ObjectId::new().to_hex();
        let username = format!("__tackle_database_test_{id}");
        let client = super::super::auth::client().unwrap();
        struct Cleanup {
            client: Client,
            id: String,
            username: String,
        }
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let db = self.client.database(&self.id).drop().run();
                let receipt = self
                    .client
                    .database("tackle_users")
                    .collection::<Document>("workspace_lifecycle")
                    .delete_one(doc! {"_id": &self.id})
                    .run();
                let owner = self
                    .client
                    .database("tackle_users")
                    .collection::<Document>("user_workspaces")
                    .delete_one(doc! {"username": &self.username})
                    .run();
                assert!(
                    db.is_ok() && owner.is_ok() && receipt.is_ok(),
                    "Temporary database cleanup failed"
                );
            }
        }
        let _cleanup = Cleanup {
            client: client.clone(),
            id: id.clone(),
            username: username.clone(),
        };
        let mut state = Workspace::empty();
        let local_id = state.add_teamspace("Empty workspace").unwrap();
        sync(&username, &id, Snapshot::capture(&state, local_id).unwrap()).unwrap();
        let db = client.database(&id);
        let names = db.list_collection_names().run().unwrap();
        assert_eq!(names.len(), 4);
        for name in ["projects", "issues", "pictures", "workspace_metadata"] {
            assert!(names.iter().any(|item| item == name));
        }
        let metadata = db
            .collection::<Document>("workspace_metadata")
            .find_one(doc! {})
            .run()
            .unwrap()
            .unwrap();
        assert_eq!(metadata.get_str("name").unwrap(), "Empty workspace");
        state = Workspace::demo();
        let local_id = state.teamspaces[0].id;
        let picture = tackle::pictures::Picture::from_rgba(1, 1, &[1, 2, 3, 255]).unwrap();
        state.issues[0].pictures.push(picture.clone());
        sync(&username, &id, Snapshot::capture(&state, local_id).unwrap()).unwrap();
        sync(&username, &id, Snapshot::capture(&state, local_id).unwrap()).unwrap();
        let projects = db.collection::<Document>("projects");
        let issues = db.collection::<Document>("issues");
        let pictures = db.collection::<Document>("pictures");
        assert_eq!(projects.count_documents(doc! {}).run().unwrap(), 3);
        assert_eq!(pictures.count_documents(doc! {}).run().unwrap(), 1);
        assert_eq!(
            pictures
                .find_one(doc! {})
                .run()
                .unwrap()
                .unwrap()
                .get_str("png_base64")
                .unwrap(),
            picture.png_base64
        );
        // Simulate an MCP/other-desktop write after this desktop captured its draft.
        let base = state.clone();
        let revision = download(&client, &username, &id).unwrap().1;
        let mut local = base.clone();
        local.issues[0].title = "Local issue title".into();
        local.projects[0].name = "Local project name".into();
        let mut remote = base.clone();
        remote.issues[0].description = "Agent description".into();
        remote.projects[0].description = "Remote project details".into();
        sync(
            &username,
            &id,
            Snapshot::capture(&remote, local_id).unwrap(),
        )
        .unwrap();
        let mut stale = Snapshot::capture(&local, local_id).unwrap();
        stale.expected_revision = Some(revision);
        stale.base = Some(base);
        assert!(
            sync(&username, &id, stale.clone())
                .unwrap_err()
                .contains("409 Conflict")
        );
        let merged = reconcile(&username, &id, stale, true).unwrap();
        assert!(merged.conflicts.is_empty());
        state = download(&client, &username, &id).unwrap().0;
        assert_eq!(state.issues[0].title, "Local issue title");
        assert_eq!(state.issues[0].description, "Agent description");
        assert_eq!(state.projects[0].name, "Local project name");
        assert_eq!(state.projects[0].description, "Remote project details");
        let base = state.clone();
        local = base.clone();
        local.issues[0].title = "Conflicting local title".into();
        remote = base.clone();
        remote.issues[0].title = "Conflicting agent title".into();
        let mut stale = Snapshot::capture(&local, local_id).unwrap();
        stale.expected_revision = Some(merged.revision);
        stale.base = Some(base);
        sync(
            &username,
            &id,
            Snapshot::capture(&remote, local_id).unwrap(),
        )
        .unwrap();
        let conflict = reconcile(&username, &id, stale, true).unwrap();
        assert_eq!(conflict.conflicts.len(), 1);
        assert_eq!(conflict.state.issues[0].title, "Conflicting local title");
        state = download(&client, &username, &id).unwrap().0;
        assert_eq!(state.issues[0].title, "Conflicting agent title");
        let original_name = state.projects[0].name.clone();
        // Fail after project writes and prove the transaction rolls them back.
        db.run_command(
            doc! {"collMod": "issues", "validator": {"title": {"$ne": "Reject this test"}}},
        )
        .run()
        .unwrap();
        state.projects[0].name = "Must roll back".into();
        state.issues[0].title = "Reject this test".into();
        assert!(sync(&username, &id, Snapshot::capture(&state, local_id).unwrap()).is_err());
        let project = projects
            .find_one(doc! {"_id": state.projects[0].id.to_string()})
            .run()
            .unwrap()
            .unwrap();
        assert_eq!(project.get_str("name").unwrap(), original_name);
        state.issues[0].title = "Accepted change".into();
        state.teamspaces[0].name = "Renamed workspace".into();
        sync(&username, &id, Snapshot::capture(&state, local_id).unwrap()).unwrap();
        state.delete_project(state.projects[0].id).unwrap();
        sync(&username, &id, Snapshot::capture(&state, local_id).unwrap()).unwrap();
        assert_eq!(pictures.count_documents(doc! {}).run().unwrap(), 0);
        assert_eq!(projects.count_documents(doc! {}).run().unwrap(), 2);
        assert_eq!(issues.count_documents(doc! {}).run().unwrap(), 1);
        let metadata = db
            .collection::<Document>("workspace_metadata")
            .find_one(doc! {})
            .run()
            .unwrap()
            .unwrap();
        assert_eq!(metadata.get_str("name").unwrap(), "Renamed workspace");
    }
}

pub(super) fn download(
    client: &Client,
    username: &str,
    workspace_id: &str,
) -> Result<(Workspace, Option<String>), String> {
    bson::oid::ObjectId::parse_str(workspace_id)
        .map_err(|_| "Invalid workspace database ID.".to_string())?;
    if !super::workspace_access::member(client, username, workspace_id)? {
        return Err("You do not have access to this workspace.".into());
    }
    let db = client.database(workspace_id);
    let mut session = client
        .start_session()
        .run()
        .map_err(|_| "Could not start workspace loading.".to_string())?;
    session
        .start_transaction()
        .read_concern(mongodb::options::ReadConcern::snapshot())
        .run()
        .map_err(|_| "Could not start a consistent workspace read.".to_string())?;
    let fetched = (|| -> mongodb::error::Result<Documents> {
        let metadata = db
            .collection::<Document>("workspace_metadata")
            .find_one(doc! {"_id": workspace_id})
            .session(&mut session)
            .run()?
            .ok_or_else(|| {
                mongodb::error::Error::custom(
                    "Workspace metadata is missing or belongs to another account",
                )
            })?;
        if metadata.get_bool("deleting").ok() == Some(true) {
            return Err(mongodb::error::Error::custom("Workspace deleted"));
        }
        if metadata.contains_key("collaborators")
            && !super::workspace_members::Members::read(&metadata)
                .map_err(mongodb::error::Error::custom)?
                .contains(username)
        {
            return Err(mongodb::error::Error::custom(
                "Workspace access was removed",
            ));
        }
        fn records(
            db: &Database,
            name: &str,
            session: &mut ClientSession,
        ) -> mongodb::error::Result<Vec<Document>> {
            db.collection::<Document>(name)
                .find(doc! {})
                .session(&mut *session)
                .run()?
                .iter(session)
                .collect()
        }
        let documents = Documents {
            metadata,
            projects: records(&db, "projects", &mut session)?,
            issues: records(&db, "issues", &mut session)?,
            pictures: records(&db, "pictures", &mut session)?,
        };
        session.commit_transaction().run()?;
        Ok(documents)
    })();
    if fetched.is_err() {
        let _ = session.abort_transaction().run();
    }
    let documents = fetched.map_err(|_| {
        "Could not load workspace data. Check your connection and database permissions.".to_string()
    })?;
    let owner = documents
        .metadata
        .get_str("username")
        .map_err(|_| "Invalid workspace owner.")?
        .to_owned();
    if owner.trim().is_empty() {
        return Err("Invalid workspace owner.".into());
    }
    let revision = match documents.metadata.get("revision") {
        Some(value) => Some(
            value
                .as_str()
                .ok_or("Invalid workspace revision.")?
                .to_owned(),
        ),
        None => None,
    };
    Ok((documents.restore(&owner, workspace_id)?, revision))
}
impl Documents {
    fn restore(self, username: &str, workspace_id: &str) -> Result<Workspace, String> {
        use std::collections::HashMap;
        let invalid =
            || "Invalid or incomplete workspace data. No saved data was changed.".to_string();
        if self.metadata.get_str("username").ok() != Some(username)
            || self.metadata.get_str("workspace_id").ok() != Some(workspace_id)
        {
            return Err(invalid());
        }
        let local_id: u64 = self
            .metadata
            .get_str("local_id")
            .map_err(|_| invalid())?
            .parse()
            .map_err(|_| invalid())?;
        let version = self
            .metadata
            .get_i64("format_version")
            .or_else(|_| self.metadata.get_i32("format_version").map(i64::from))
            .map_err(|_| invalid())?;
        let version = u32::try_from(version).map_err(|_| invalid())?;
        fn ordered(
            metadata: &Document,
            field: &str,
            records: Vec<Document>,
        ) -> Result<Vec<Document>, String> {
            let mut map = HashMap::new();
            for record in records {
                let id = record
                    .get_str("_id")
                    .map_err(|_| "Missing record ID.")?
                    .to_owned();
                if map.insert(id, record).is_some() {
                    return Err("Duplicate remote record ID.".into());
                }
            }
            let mut result = vec![];
            for id in metadata
                .get_array(field)
                .map_err(|_| "Missing saved record order.")?
            {
                let id = id.as_str().ok_or("Invalid record order.")?;
                result.push(map.remove(id).ok_or("Incomplete workspace records.")?);
            }
            if !map.is_empty() {
                return Err("Incomplete saved record order.".into());
            }
            Ok(result)
        }
        let mut projects: Vec<Project> = vec![];
        for doc in ordered(&self.metadata, "project_order", self.projects)? {
            let key = doc.get_str("_id").map_err(|_| invalid())?.to_owned();
            let project: Project = bson::from_document(doc).map_err(|_| invalid())?;
            if project.teamspace_id != local_id || project.id.to_string() != key {
                return Err(invalid());
            }
            projects.push(project);
        }
        let mut pictures = HashMap::new();
        for doc in self.pictures {
            let key = doc.get_str("_id").map_err(|_| invalid())?.to_owned();
            if pictures.insert(key, doc).is_some() {
                return Err(invalid());
            }
        }
        let mut issues = vec![];
        for mut doc in ordered(&self.metadata, "issue_order", self.issues)? {
            let key = doc.get_str("_id").map_err(|_| invalid())?.to_owned();
            let refs = doc.remove("picture_ids").ok_or_else(invalid)?;
            let mut issue: Issue = bson::from_document(doc).map_err(|_| invalid())?;
            if issue.id.to_string() != key || !issue.pictures.is_empty() {
                return Err(invalid());
            }
            for reference in refs.as_array().ok_or_else(invalid)? {
                let reference = reference.as_str().ok_or_else(invalid)?;
                let picture = pictures.remove(reference).ok_or_else(invalid)?;
                if picture.get_str("issue_id").ok() != Some(&key) {
                    return Err(invalid());
                }
                let picture: tackle::pictures::Picture =
                    bson::from_document(picture).map_err(|_| invalid())?;
                if format!("{}:{}", issue.id, picture.id) != reference {
                    return Err(invalid());
                }
                issue.pictures.push(picture);
            }
            issues.push(issue);
        }
        if !pictures.is_empty() {
            return Err(invalid());
        }
        let max_id = projects
            .iter()
            .map(|p| p.id)
            .chain(issues.iter().map(|i| i.id))
            .chain(std::iter::once(local_id))
            .max()
            .unwrap_or(0);
        let minimum_next = max_id.checked_add(1).ok_or_else(invalid)?;
        let next_id = match self.metadata.get("next_id") {
            Some(value) => value
                .as_str()
                .ok_or_else(invalid)?
                .parse::<u64>()
                .map_err(|_| invalid())?,
            None => minimum_next,
        };
        let workspace = Workspace {
            version,
            next_id,
            teamspaces: vec![tackle::model::Teamspace {
                id: local_id,
                name: self
                    .metadata
                    .get_str("name")
                    .map_err(|_| invalid())?
                    .to_owned(),
            }],
            projects,
            issues,
        };
        workspace.validate()?;
        Ok(workspace)
    }
}

#[cfg(test)]
mod identity_tests {
    use super::super::{workspace_accounts::Link, workspace_identity};
    use super::*;
    #[test]
    fn colliding_workspace_records_roundtrip_through_a_stable_local_mapping() {
        let mut original = Workspace::demo();
        let mut imported = original.clone();
        let team = original.teamspaces[0].id;
        let mut reserved = workspace_identity::ids(&original, team)
            .into_iter()
            .collect();
        let mut next = original.next_id;
        let id_map =
            workspace_identity::import(&mut imported, None, None, &mut reserved, &mut next)
                .unwrap();
        assert_ne!(imported.teamspaces[0].id, team);
        let mut link = Link {
            storage: crate::workspace_accounts::Storage::Mongo,
            local_id: imported.teamspaces[0].id,
            username: "bob".into(),
            workspace_id: "012345678901234567890123".into(),
            synced: false,
            registered: true,
            id_map,
            remote_next_id: original.next_id,
            remote_revision: None,
            base: None,
            conflicts: vec![],
            revision: 0,
        };
        let new_id = imported
            .add_project(link.local_id, "Additional project", "AD", "", 0)
            .unwrap();
        workspace_identity::prepare(&mut link, &imported).unwrap();
        let remote_id = *link
            .id_map
            .iter()
            .find(|(_, local)| **local == new_id)
            .unwrap()
            .0;
        original
            .add_project(team, "Additional project", "AD", "", 0)
            .unwrap();
        assert_eq!(remote_id, original.projects.last().unwrap().id);
        let restored = Snapshot::capture_link(&imported, &link)
            .unwrap()
            .unwrap()
            .documents("alice", &link.workspace_id)
            .unwrap()
            .restore("alice", &link.workspace_id)
            .unwrap();
        assert_eq!(
            serde_json::to_value(restored).unwrap(),
            serde_json::to_value(&original).unwrap()
        );
        let mut refreshed = original.clone();
        let cached = imported.clone();
        workspace_identity::import(
            &mut refreshed,
            Some(&link),
            Some(&cached),
            &mut reserved,
            &mut next,
        )
        .unwrap();
        assert_eq!(refreshed.projects.last().unwrap().id, new_id);
        assert_eq!(refreshed.teamspaces[0].id, link.local_id);
    }
}
