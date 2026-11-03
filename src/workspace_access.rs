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
    let collection = client
        .database(id)
        .collection::<Document>("workspace_metadata");
    // The first atomic insert reserves ownership. Existing ownership is never replaced here.
    let mut initial = metadata.clone();
    initial.insert("owner", username);
    initial.insert("collaborators", Vec::<String>::new());
    collection
        .update_one(doc! {"_id": id}, doc! {"$setOnInsert": initial})
        .upsert(true)
        .run()
        .map_err(|_| "Could not reserve the workspace database.".to_string())?;
    let saved = collection
        .find_one(doc! {"_id": id})
        .run()
        .map_err(|_| "Could not verify workspace ownership.".to_string())?
        .ok_or("Workspace metadata is missing.")?;
    let owner = saved
        .get_str("username")
        .map_err(|_| "Invalid workspace owner.")?
        .to_owned();
    if owner.is_empty()
        || saved.get_str("workspace_id").ok() != Some(id)
        || saved.get_str("local_id").ok() != metadata.get_str("local_id").ok()
    {
        return Err("Invalid workspace ownership metadata.".into());
    }
    if owner == username {
        grant(client, username, id)?;
    } else if !member(client, username, id)? {
        return Err("You do not have access to this workspace.".into());
    }
    super::workspace_members::migrate(client, id)?;
    Ok(owner)
}
