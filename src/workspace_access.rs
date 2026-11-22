//! Membership and immutable ownership checks shared by loading, syncing and invitations.
use mongodb::{
    IndexModel,
    bson::{Document, doc},
    options::IndexOptions,
    sync::Client,
};

pub(super) fn indexes(client: &Client) -> Result<(), String> {
    let users = client
        .database("tackle_users")
        .collection::<Document>("user_workspaces");
    users
        .create_index(
            IndexModel::builder()
                .keys(doc! {"username": 1})
                .options(IndexOptions::builder().unique(true).build())
                .build(),
        )
        .run()
        .map_err(|_| "Could not prepare workspace memberships.".to_string())?;
    // Earlier Tackle versions prohibited shared IDs. Remove only our known legacy index.
    let existing = users
        .list_indexes()
        .run()
        .map_err(|_| "Could not inspect workspace membership indexes.".to_string())?;
    for index in existing {
        let index =
            index.map_err(|_| "Could not inspect workspace membership indexes.".to_string())?;
        if index.keys == doc! {"workspace_ids": 1}
            && index.options.as_ref().is_some_and(|options| {
                options.name.as_deref() == Some("workspace_ids_1") && options.unique == Some(true)
            })
            && let Err(error) = users.drop_index("workspace_ids_1").run()
            && !matches!(error.kind.as_ref(), mongodb::error::ErrorKind::Command(error) if error.code == 27)
        {
            return Err("Could not enable shared workspace memberships.".into());
        }
    }
    users
        .create_index(
            IndexModel::builder()
                .keys(doc! {"workspace_ids": 1})
                .options(
                    IndexOptions::builder()
                        .name("workspace_ids_lookup".to_string())
                        .build(),
                )
                .build(),
        )
        .run()
        .map_err(|_| "Could not prepare shared workspace lookup.".to_string())?;
    Ok(())
}

pub(super) fn member(client: &Client, username: &str, workspace_id: &str) -> Result<bool, String> {
    if super::workspace_lifecycle::is_deleted(client, workspace_id)? {
        return Ok(false);
    }
    let linked = client
        .database("tackle_users")
        .collection::<Document>("user_workspaces")
        .find_one(doc! {"username": username, "workspace_ids": workspace_id})
        .run()
        .map(|record| record.is_some())
        .map_err(|_| "Could not verify workspace access.".to_string())?;
    if !linked {
        return Ok(false);
    }
    if let Some(metadata) = client
        .database(workspace_id)
        .collection::<Document>("workspace_metadata")
        .find_one(doc! {"_id": workspace_id})
        .run()
        .map_err(|_| "Could not verify workspace access.".to_string())?
    {
        let members = super::workspace_members::Members::read(&metadata)?;
        if metadata.contains_key("collaborators") {
            return Ok(members.contains(username));
        }
    }
    Ok(true)
}

#[cfg(test)]
pub(super) fn grant(client: &Client, username: &str, workspace_id: &str) -> Result<(), String> {
    indexes(client)?;
    let users = client
        .database("tackle_users")
        .collection::<Document>("user_workspaces");
    let update =
        doc! {"$setOnInsert": {"username": username}, "$addToSet": {"workspace_ids": workspace_id}};
    if users
        .update_one(doc! {"username": username}, update.clone())
        .upsert(true)
        .run()
        .is_err()
    {
        let result = users
            .update_one(doc! {"username": username}, update)
            .run()
            .map_err(|_| "Could not add workspace access. Please retry.".to_string())?;
        if result.matched_count == 0 {
            return Err("Could not create the workspace membership record.".into());
        }
    }
    Ok(())
}

pub(super) fn claim_or_authorize(
    client: &Client,
    username: &str,
    id: &str,
    metadata: &Document,
) -> Result<String, String> {
    super::workspace_lifecycle::prepare(client)?;
    indexes(client)?;
    let db = client.database(id);
    let names = db
        .list_collection_names()
        .run()
        .map_err(|_| "Could not inspect the workspace database.".to_string())?;
    let collection = db.collection::<Document>("workspace_metadata");
    let mut initial = metadata.clone();
    initial.insert("owner", username);
    initial.insert("collaborators", Vec::<String>::new());
    let mut session = client
        .start_session()
        .run()
        .map_err(|_| "Could not reserve the workspace database.")?;
    session
        .start_transaction()
        .run()
        .map_err(|_| "Could not reserve the workspace database.")?;
    let result = (|| {
        super::workspace_lifecycle::fence(client, id, &mut session)?;
        // Collection creation is fenced in the same transaction as ownership reservation.
        // A delayed upload can never recreate collections after a database is dropped.
        for name in ["projects", "issues", "pictures", "workspace_metadata"] {
            if !names.iter().any(|existing| existing == name) {
                db.create_collection(name)
                    .session(&mut session)
                    .run()
                    .map_err(|_| "Could not create the workspace collections. Please retry.")?;
                if name == "pictures" {
                    db.collection::<Document>(name).create_index(IndexModel::builder()
                        .keys(doc!{"issue_id":1,"_id":1,"id":1,"width":1,"height":1,"base64_sha256":1})
                        .options(IndexOptions::builder().name("picture_headers_v1".to_string()).build()).build())
                        .session(&mut session).run().map_err(|_| "Could not prepare the picture index.")?;
                }
            }
        }
        collection
            .update_one(doc! {"_id": id}, doc! {"$setOnInsert": initial})
            .upsert(true)
            .session(&mut session)
            .run()
            .map_err(|_| "Could not reserve workspace ownership.")?;
        let saved = collection
            .find_one(doc! {"_id": id})
            .session(&mut session)
            .run()
            .map_err(|_| "Could not verify workspace ownership.")?
            .ok_or("Workspace metadata is missing.")?;
        if saved.get_bool("deleting").ok() == Some(true) {
            return Err(super::workspace_lifecycle::DELETED.into());
        }
        let owner = super::workspace_members::Members::read(&saved)?.owner;
        if saved.get_str("workspace_id").ok() != Some(id)
            || saved.get_str("local_id").ok() != metadata.get_str("local_id").ok()
        {
            return Err("Invalid workspace ownership metadata.".into());
        }
        let users = client
            .database("tackle_users")
            .collection::<Document>("user_workspaces");
        if owner == username {
            users.update_one(doc! {"username": username}, doc! {"$setOnInsert": {"username": username}, "$addToSet": {"workspace_ids": id}})
                .upsert(true).session(&mut session).run().map_err(|_| "Could not register workspace ownership.")?;
        } else {
            if saved.contains_key("collaborators")
                && !super::workspace_members::Members::read(&saved)?.contains(username)
            {
                return Err("You do not have access to this workspace.".into());
            }
            if users
                .find_one(doc! {"username": username, "workspace_ids": id})
                .session(&mut session)
                .run()
                .map_err(|_| "Could not verify workspace access.")?
                .is_none()
            {
                return Err("You do not have access to this workspace.".into());
            }
        }
        session
            .commit_transaction()
            .run()
            .map_err(|_| "Could not reserve the workspace database. Please retry.")?;
        Ok::<_, String>(owner)
    })();
    if result.is_err() {
        let _ = session.abort_transaction().run();
    }
    let owner = result?;
    super::workspace_members::migrate(client, id)?;
    Ok(owner)
}
