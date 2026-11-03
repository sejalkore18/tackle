//! Workspace metadata owns the access list; account records are its discovery index.
use mongodb::{
    bson::{Document, doc},
    sync::Client,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Members {
    pub owner: String,
    pub collaborators: Vec<String>,
}

impl Members {
    pub fn read(metadata: &Document) -> Result<Self, String> {
        let owner = metadata
            .get_str("username")
            .map_err(|_| "Invalid workspace owner.")?;
        if owner.trim().is_empty()
            || owner != owner.trim()
            || metadata
                .get("owner")
                .is_some_and(|value| value.as_str() != Some(owner))
        {
            return Err("Invalid workspace owner.".into());
        }
        let mut collaborators = vec![];
        if let Some(value) = metadata.get("collaborators") {
            for value in value.as_array().ok_or("Invalid workspace collaborators.")? {
                let username = value.as_str().ok_or("Invalid workspace collaborator.")?;
                if username.trim().is_empty()
                    || username != username.trim()
                    || username == owner
                    || collaborators.iter().any(|name| name == username)
                {
                    return Err("Invalid workspace collaborators.".into());
                }
                collaborators.push(username.to_owned());
            }
        }
        collaborators.sort();
        Ok(Self {
            owner: owner.into(),
            collaborators,
        })
    }

    pub fn contains(&self, username: &str) -> bool {
        self.owner == username || self.collaborators.iter().any(|name| name == username)
    }

    fn authorize_removal(&self, actor: &str, target: &str) -> Result<(), String> {
        if actor != self.owner {
            return Err("Only the workspace owner can remove collaborators.".into());
        }
        if target == self.owner {
            return Err("The workspace owner cannot be removed.".into());
        }
        Ok(())
    }
}

const UNAVAILABLE: &str = "Could not update workspace access. Check your connection and retry.";

/// Add fields to legacy metadata only after validating it and its existing memberships.
pub(super) fn migrate(client: &Client, id: &str) -> Result<Members, String> {
    mongodb::bson::oid::ObjectId::parse_str(id).map_err(|_| "Invalid workspace ID.")?;
    let collection = client
        .database(id)
        .collection::<Document>("workspace_metadata");
    loop {
        let metadata = collection
            .find_one(doc! {"_id": id, "workspace_id": id})
            .run()
            .map_err(|_| UNAVAILABLE)?
            .ok_or("This workspace has not finished syncing. Please retry once it is saved.")?;
        if metadata.get_bool("deleting").ok() == Some(true) {
            return Err(super::workspace_lifecycle::DELETED.into());
        }
        let mut members = Members::read(&metadata)?;
        let version = metadata
            .get_i64("format_version")
            .or_else(|_| metadata.get_i32("format_version").map(i64::from))
            .map_err(|_| "Invalid workspace format version.")?;
        let version = u32::try_from(version).map_err(|_| "Invalid workspace format version.")?;
        tackle::model::Workspace {
            version,
            ..tackle::model::Workspace::empty()
        }
        .validate()?;
        if metadata.contains_key("collaborators") {
            // A missing explicit owner is safe to fill from the immutable legacy owner.
            if !metadata.contains_key("owner") {
                collection
                    .update_one(
                        doc! {"_id": id, "username": &members.owner},
                        doc! {"$set": {"owner": &members.owner}},
                    )
                    .run()
                    .map_err(|_| UNAVAILABLE)?;
            }
            return Ok(members);
        }
        let records = client
            .database("tackle_users")
            .collection::<Document>("user_workspaces")
            .find(doc! {"workspace_ids": id})
            .run()
            .map_err(|_| UNAVAILABLE)?;
        for record in records {
            let record = record.map_err(|_| UNAVAILABLE)?;
            let name = record
                .get_str("username")
                .map_err(|_| "Invalid workspace membership.")?;
            if name.trim().is_empty() || name != name.trim() {
                return Err("Invalid workspace membership.".into());
            }
            if name != members.owner && !members.collaborators.iter().any(|value| value == name) {
                members.collaborators.push(name.into());
            }
        }
        members.collaborators.sort();
        let result = collection
            .update_one(
                doc! {"_id": id, "username": &members.owner, "collaborators": {"$exists": false}},
                doc! {"$set": {"owner": &members.owner, "collaborators": &members.collaborators}},
            )
            .run()
            .map_err(|_| UNAVAILABLE)?;
        if result.matched_count == 1 {
            return Ok(members);
        }
        // Another invitation or migration won the race; read its committed list.
    }
}

pub(super) fn load(actor: &str, id: &str) -> Result<Members, String> {
    let client = super::auth::client()?;
    if !super::workspace_access::member(&client, actor, id)? {
        return Err("You no longer have access to this workspace.".into());
    }
    let members = migrate(&client, id)?;
    if !members.contains(actor) {
        return Err("You no longer have access to this workspace.".into());
    }
    Ok(members)
}

#[derive(Clone, Copy)]
pub(super) enum Change<'a> {
    Add(&'a str),
    Remove(&'a str),
    Leave,
}

pub(super) fn change(actor: &str, id: &str, change: Change<'_>) -> Result<Members, String> {
    let client = super::auth::client()?;
    if !matches!(change, Change::Leave) && !super::workspace_access::member(&client, actor, id)? {
        return Err("You no longer have access to this workspace.".into());
    }
    let change = match change {
        Change::Add(name) => Change::Add(name.trim()),
        Change::Remove(name) => Change::Remove(name.trim()),
        Change::Leave => Change::Leave,
    };
    migrate(&client, id)?;
    super::workspace_access::indexes(&client)?;
    let metadata = client
        .database(id)
        .collection::<Document>("workspace_metadata");
    let users = client
        .database("tackle_users")
        .collection::<Document>("user_workspaces");
    let mut session = client.start_session().run().map_err(|_| UNAVAILABLE)?;
    session.start_transaction().run().map_err(|_| UNAVAILABLE)?;
    let result = (|| {
        let saved = metadata
            .find_one(doc! {"_id": id})
            .session(&mut session)
            .run()
            .map_err(|_| UNAVAILABLE)?
            .ok_or("Workspace metadata is missing.")?;
        if saved.get_bool("deleting").ok() == Some(true) {
            return Err(super::workspace_lifecycle::DELETED.into());
        }
        let mut members = Members::read(&saved)?;
        if !matches!(change, Change::Leave)
            && (!members.contains(actor)
                || users
                    .find_one(doc! {"username": actor, "workspace_ids": id})
                    .session(&mut session)
                    .run()
                    .map_err(|_| UNAVAILABLE)?
                    .is_none())
        {
            return Err("You no longer have access to this workspace.".into());
        }
        match change {
            Change::Add(target) => {
                if target.is_empty() {
                    return Err("Enter the collaborator's username.".into());
                }
                if client
                    .database("tackle_users")
                    .collection::<Document>("user_auth")
                    .find_one(doc! {"username": target})
                    .session(&mut session)
                    .run()
                    .map_err(|_| UNAVAILABLE)?
                    .is_none()
                {
                    return Err(format!("No Tackle user named “{target}” was found."));
                }
                if !members.contains(target) {
                    members.collaborators.push(target.into());
                }
                users.update_one(doc! {"username": target},
                    doc! {"$setOnInsert": {"username": target}, "$addToSet": {"workspace_ids": id}})
                    .upsert(true).session(&mut session).run().map_err(|_| UNAVAILABLE)?;
            }
            Change::Remove(target) => {
                members.authorize_removal(actor, target)?;
                members.collaborators.retain(|name| name != target);
                users
                    .update_one(
                        doc! {"username": target},
                        doc! {"$pull": {"workspace_ids": id}},
                    )
                    .session(&mut session)
                    .run()
                    .map_err(|_| UNAVAILABLE)?;
            }
            Change::Leave => {
                members.collaborators.retain(|name| name != actor);
                users
                    .update_one(
                        doc! {"username": actor},
                        doc! {"$pull": {"workspace_ids": id}},
                    )
                    .session(&mut session)
                    .run()
                    .map_err(|_| UNAVAILABLE)?;
            }
        }
        members.collaborators.sort();
        metadata
            .update_one(
                doc! {"_id": id},
                doc! {"$set": {
                    "owner": &members.owner, "collaborators": &members.collaborators
                }},
            )
            .session(&mut session)
            .run()
            .map_err(|_| UNAVAILABLE)?;
        session
            .commit_transaction()
            .run()
            .map_err(|_| UNAVAILABLE)?;
        Ok(members)
    })();
    if result.is_err() {
        let _ = session.abort_transaction().run();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_ownership_is_preserved_and_malformed_access_is_rejected() {
        let legacy = doc! {"username": "alice"};
        assert_eq!(Members::read(&legacy).unwrap().owner, "alice");
        for extra in [
            doc! {"owner": "bob"},
            doc! {"collaborators": "bob"},
            doc! {"collaborators": ["alice"]},
            doc! {"collaborators": ["bob", "bob"]},
            doc! {"collaborators": [" "]},
            doc! {"collaborators": [1]},
        ] {
            let mut metadata = legacy.clone();
            metadata.extend(extra);
            assert!(Members::read(&metadata).is_err());
        }
    }
    #[test]
    fn only_owner_can_remove_and_owner_cannot_be_removed() {
        let members = Members {
            owner: "alice".into(),
            collaborators: vec!["bob".into()],
        };
        assert!(members.authorize_removal("alice", "bob").is_ok());
        assert!(members.authorize_removal("bob", "bob").is_err());
        assert!(members.authorize_removal("alice", "alice").is_err());
        assert!(members.contains("alice") && members.contains("bob"));
        assert!(!members.contains("outsider"));
    }
}
