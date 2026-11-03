//! Serialize creation against permanent deletion. Receipts retain IDs, never workspace contents.
use mongodb::{
    bson::{Document, doc},
    sync::{Client, ClientSession},
};
use sha2::{Digest, Sha256};

const UNAVAILABLE: &str =
    "Could not update workspace deletion status. Check your connection and retry.";
pub(super) const DELETED: &str = "This workspace has been permanently deleted.";
const COLLECTION: &str = "workspace_lifecycle";

pub(super) fn prepare(client: &Client) -> Result<(), String> {
    if let Err(error) = client
        .database("tackle_users")
        .create_collection(COLLECTION)
        .run()
        && !matches!(error.kind.as_ref(), mongodb::error::ErrorKind::Command(error) if error.code == 48)
    {
        return Err(UNAVAILABLE.into());
    }
    Ok(())
}
pub(super) fn deleted_ids(client: &Client, ids: &[String]) -> Result<Vec<String>, String> {
    if ids.is_empty() {
        return Ok(vec![]);
    }
    client
        .database("tackle_users")
        .collection::<Document>(COLLECTION)
        .find(doc! {"_id": {"$in": ids}, "deleted": true})
        .run()
        .map_err(|_| UNAVAILABLE)?
        .map(|row| {
            row.map_err(|_| UNAVAILABLE.to_string()).and_then(|row| {
                row.get_str("_id")
                    .map(str::to_owned)
                    .map_err(|_| "Invalid deletion receipt.".into())
            })
        })
        .collect()
}
pub(super) fn is_deleted(client: &Client, id: &str) -> Result<bool, String> {
    Ok(!deleted_ids(client, &[id.into()])?.is_empty())
}
pub(super) fn fence(client: &Client, id: &str, session: &mut ClientSession) -> Result<(), String> {
    let records = client
        .database("tackle_users")
        .collection::<Document>(COLLECTION);
    let current = records
        .find_one(doc! {"_id": id})
        .session(&mut *session)
        .run()
        .map_err(|_| UNAVAILABLE)?;
    if current
        .as_ref()
        .is_some_and(|row| row.get_bool("deleted").ok() == Some(true))
    {
        return Err(DELETED.into());
    }
    records
        .update_one(
            doc! {"_id": id, "deleted": {"$ne": true}},
            doc! {"$inc": {"generation": 1}, "$setOnInsert": {"deleted": false}},
        )
        .upsert(true)
        .session(session)
        .run()
        .map_err(|_| UNAVAILABLE)?;
    Ok(())
}

pub(super) fn delete(actor: &str, id: &str) -> Result<(), String> {
    mongodb::bson::oid::ObjectId::parse_str(id).map_err(|_| "Invalid workspace database ID.")?;
    let client = super::auth::client()?;
    prepare(&client)?;
    begin_delete(&client, actor, id)?;
    client.database(id).drop().run().map_err(|_|
        "Workspace access was revoked, but its database deletion is pending. Retry Delete workspace to finish.".to_string())?;
    client.database("tackle_users").collection::<Document>(COLLECTION)
        .update_one(doc! {"_id": id}, doc! {"$set": {"pending": false}}).run()
        .map_err(|_| "The database was deleted, but its deletion receipt still needs to be finalized. Retry deletion.")?;
    Ok(())
}

pub(super) fn resume_pending(actor: &str, client: &Client) -> Result<Vec<String>, String> {
    let hash = format!("{:x}", Sha256::digest(actor.as_bytes()));
    let rows = client
        .database("tackle_users")
        .collection::<Document>(COLLECTION)
        .find(doc! {"owner_hash": hash, "deleted": true, "pending": true})
        .run()
        .map_err(|_| UNAVAILABLE)?;
    let mut ids = vec![];
    for row in rows {
        let row = row.map_err(|_| UNAVAILABLE)?;
        let id = row
            .get_str("_id")
            .map_err(|_| "Invalid workspace deletion receipt.")?;
        delete(actor, id)?;
        ids.push(id.to_owned());
    }
    Ok(ids)
}

fn begin_delete(client: &Client, actor: &str, id: &str) -> Result<(), String> {
    let records = client
        .database("tackle_users")
        .collection::<Document>(COLLECTION);
    let owner_hash = format!("{:x}", Sha256::digest(actor.as_bytes()));
    let mut session = client.start_session().run().map_err(|_| UNAVAILABLE)?;
    session.start_transaction().run().map_err(|_| UNAVAILABLE)?;
    let result = (|| {
        let receipt = records
            .find_one(doc! {"_id": id})
            .session(&mut session)
            .run()
            .map_err(|_| UNAVAILABLE)?;
        if receipt
            .as_ref()
            .is_some_and(|row| row.get_bool("deleted").ok() == Some(true))
        {
            if receipt
                .as_ref()
                .and_then(|row| row.get_str("owner_hash").ok())
                != Some(owner_hash.as_str())
            {
                return Err("Only the workspace owner can permanently delete it.".into());
            }
        } else {
            let metadata = client
                .database(id)
                .collection::<Document>("workspace_metadata")
                .find_one(doc! {"_id": id, "workspace_id": id})
                .session(&mut session)
                .run()
                .map_err(|_| UNAVAILABLE)?
                .ok_or("Workspace metadata is missing; deletion was stopped.")?;
            let members = super::workspace_members::Members::read(&metadata)?;
            if members.owner != actor {
                return Err("Only the workspace owner can permanently delete it.".into());
            }
            records
                .update_one(
                    doc! {"_id": id},
                    doc! {"$set": {"deleted": true, "pending": true, "owner_hash": &owner_hash}},
                )
                .upsert(true)
                .session(&mut session)
                .run()
                .map_err(|_| UNAVAILABLE)?;
            client
                .database(id)
                .collection::<Document>("workspace_metadata")
                .update_one(doc! {"_id": id}, doc! {"$set": {"deleting": true}})
                .session(&mut session)
                .run()
                .map_err(|_| UNAVAILABLE)?;
        }
        client
            .database("tackle_users")
            .collection::<Document>("user_workspaces")
            .update_many(
                doc! {"workspace_ids": id},
                doc! {"$pull": {"workspace_ids": id}},
            )
            .session(&mut session)
            .run()
            .map_err(|_| UNAVAILABLE)?;
        session
            .commit_transaction()
            .run()
            .map_err(|_| UNAVAILABLE)?;
        Ok::<_, String>(())
    })();
    if result.is_err() {
        let _ = session.abort_transaction().run();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use tackle::{model::Workspace, storage::Repository};
    #[test]
    #[ignore = "Creates and permanently deletes isolated MongoDB test databases and temporary accounts"]
    fn mongo_live_permanent_workspace_deletion() {
        let token = mongodb::bson::oid::ObjectId::new().to_hex();
        let shared = mongodb::bson::oid::ObjectId::new().to_hex();
        let private = mongodb::bson::oid::ObjectId::new().to_hex();
        let owner = format!("__tackle_delete_owner_{token}");
        let member = format!("__tackle_delete_member_{token}");
        let client = super::super::auth::client().unwrap();
        let dir = std::env::temp_dir().join(format!("tackle-delete-{token}"));
        let base = Repository::new(dir.join("workspace.json"));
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
                        .collection::<Document>(COLLECTION)
                        .delete_one(doc! {"_id": id})
                        .run();
                }
                for collection in ["user_auth", "user_workspaces"] {
                    let _ = self
                        .client
                        .database("tackle_users")
                        .collection::<Document>(collection)
                        .delete_many(doc! {"username": {"$in": &self.names}})
                        .run();
                }
                let _ = std::fs::remove_dir_all(&self.dir);
            }
        }
        let _cleanup = Cleanup {
            client: client.clone(),
            ids: vec![shared.clone(), private.clone()],
            names: vec![owner.clone(), member.clone()],
            dir: dir.clone(),
        };
        super::super::auth::test_account(&owner).unwrap();
        super::super::auth::test_account(&member).unwrap();
        let state = Workspace::demo();
        let local = state.teamspaces[0].id;
        let mut unrelated = Workspace::empty();
        let other_local = unrelated.add_teamspace("Unrelated workspace").unwrap();
        super::super::workspace_database::sync(
            &owner,
            &shared,
            super::super::workspace_database::Snapshot::capture(&state, local).unwrap(),
        )
        .unwrap();
        super::super::workspace_database::sync(
            &owner,
            &private,
            super::super::workspace_database::Snapshot::capture(&unrelated, other_local).unwrap(),
        )
        .unwrap();
        super::super::workspace_members::change(
            &owner,
            &shared,
            super::super::workspace_members::Change::Add(&member),
        )
        .unwrap();
        let owner_cache =
            super::super::account_loading::Loaded::load(&base, &owner, false).unwrap();
        let mut member_cache =
            super::super::account_loading::Loaded::load(&base, &member, false).unwrap();
        owner_cache
            .repo
            .save_with_backup(&owner_cache.state)
            .unwrap();
        let member_backup = member_cache
            .repo
            .save_with_backup(&member_cache.state)
            .unwrap();
        let before = member_cache.state.clone();
        member_cache.state.issues[0].title =
            "Offline edits must not resurrect a deleted workspace".into();
        member_cache
            .registry
            .prepare_change(&member_cache.repo, &before, &member_cache.state)
            .unwrap();
        member_cache.repo.save(&member_cache.state).unwrap();
        let metadata = client
            .database(&shared)
            .collection::<Document>("workspace_metadata");
        let saved = metadata.find_one(doc! {}).run().unwrap().unwrap();
        assert!(delete(&member, &shared).is_err());
        assert_eq!(metadata.find_one(doc! {}).run().unwrap().unwrap(), saved);
        // Simulate interruption after the durable deletion marker, before dropDatabase.
        begin_delete(&client, &owner, &shared).unwrap();
        assert!(is_deleted(&client, &shared).unwrap());
        assert!(!super::super::workspace_access::member(&client, &member, &shared).unwrap());
        assert!(!super::super::workspace_access::member(&client, &owner, &shared).unwrap());
        assert!(
            super::super::workspace_database::sync(
                &owner,
                &shared,
                super::super::workspace_database::Snapshot::capture(&state, local).unwrap()
            )
            .is_err()
        );
        assert_eq!(
            resume_pending(&owner, &client).unwrap(),
            vec![shared.clone()]
        );
        delete(&owner, &shared).unwrap();
        assert!(
            !client
                .list_database_names()
                .run()
                .unwrap()
                .contains(&shared)
        );
        assert!(
            client
                .database(&shared)
                .list_collection_names()
                .run()
                .unwrap()
                .is_empty()
        );
        assert!(
            super::super::workspace_database::sync(
                &owner,
                &shared,
                super::super::workspace_database::Snapshot::capture(&state, local).unwrap()
            )
            .is_err()
        );
        assert!(
            client
                .database(&shared)
                .list_collection_names()
                .run()
                .unwrap()
                .is_empty()
        );
        let membership = client
            .database("tackle_users")
            .collection::<Document>("user_workspaces");
        assert_eq!(
            membership
                .count_documents(doc! {"workspace_ids": &shared})
                .run()
                .unwrap(),
            0
        );
        assert!(super::super::workspace_access::member(&client, &owner, &private).unwrap());
        let reloaded = super::super::account_loading::Loaded::load(&base, &member, false).unwrap();
        assert!(reloaded.state.teamspaces.is_empty());
        assert!(!member_backup.exists());
        let owner_after = owner_cache.repo.load().unwrap().unwrap();
        assert_eq!(owner_after.teamspaces.len(), 1);
        assert_eq!(owner_after.teamspaces[0].name, "Unrelated workspace");
        for backup in
            std::fs::read_dir(owner_cache.repo.path.parent().unwrap().join("backups")).unwrap()
        {
            let content = Repository::new(backup.unwrap().path())
                .load()
                .unwrap()
                .unwrap();
            assert_eq!(content.teamspaces.len(), 1);
            assert_eq!(content.teamspaces[0].name, "Unrelated workspace");
        }
    }
}
