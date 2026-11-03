use eframe::egui::{self, FontId, Id, RichText, Vec2};
use mongodb::bson::{Document, doc};
use std::sync::mpsc;

#[derive(Default)]
pub(super) struct Form {
    workspace: Option<u64>,
    username: String,
    error: String,
    message: String,
    pending: Option<mpsc::Receiver<Result<String, String>>>,
    #[cfg(test)]
    pub test_result: Option<Result<String, String>>,
}
impl Form {
    #[cfg(feature = "snapshots")]
    pub fn preview(workspace: u64, show_error: bool) -> Self {
        Self {
            workspace: Some(workspace),
            username: if show_error { "test" } else { "teammate" }.into(),
            error: if show_error {
                "No Tackle user named “test” was found.".into()
            } else {
                String::new()
            },
            ..Default::default()
        }
    }
    pub fn show(&mut self, ui: &mut egui::Ui, workspace: u64, enabled: bool) -> bool {
        if self.workspace != Some(workspace) {
            self.workspace = Some(workspace);
            self.username.clear();
            self.error.clear();
            self.message.clear();
            self.pending = None;
        }
        if let Some(receiver) = &self.pending {
            let result = match receiver.try_recv() {
                Ok(result) => Some(result),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => Some(Err(
                    "Adding the collaborator was interrupted. Please retry.".into(),
                )),
            };
            if let Some(result) = result {
                self.pending = None;
                match result {
                    Ok(message) => {
                        self.message = message;
                        self.username.clear();
                    }
                    Err(error) => self.error = error,
                }
            }
        }
        ui.label(RichText::new("Username").font(super::design::medium(11.0)));
        ui.add_space(8.0);
        let busy = self.pending.is_some();
        let ready = enabled && !busy && !self.username.trim().is_empty();
        let mut submit = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            let width = (ui.available_width() - 168.0).clamp(80.0, 320.0);
            let input = ui.add_sized(
                [width, 36.0],
                egui::TextEdit::singleline(&mut self.username)
                    .id(Id::new("collaborator_username"))
                    .interactive(enabled && !busy)
                    .font(FontId::proportional(12.0))
                    .horizontal_align(egui::Align::Min)
                    .hint_text("Enter a Tackle username")
                    .margin(Vec2::new(10.0, 9.0)),
            );
            let button = ui
                .add_enabled_ui(ready, |ui| {
                    super::primary(
                        ui,
                        if busy {
                            "Adding…"
                        } else {
                            "Add collaborator"
                        },
                    )
                })
                .inner;
            ui.interact(
                button.rect,
                Id::new("settings_add_collaborator"),
                egui::Sense::hover(),
            );
            let enter = (input.has_focus() || input.lost_focus())
                && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
            submit = ready && (button.clicked() || enter);
        });
        if !enabled || !self.error.is_empty() || !self.message.is_empty() {
            ui.add_space(8.0);
        }
        if !enabled {
            ui.add(
                egui::Label::new(
                    RichText::new("This workspace must finish syncing before you can share it.")
                        .size(11.0)
                        .color(super::MUTED),
                )
                .wrap()
                .halign(egui::Align::Min),
            );
        }
        if !self.error.is_empty() {
            ui.add(
                egui::Label::new(
                    RichText::new(&self.error)
                        .size(11.0)
                        .color(egui::Color32::LIGHT_RED),
                )
                .wrap()
                .halign(egui::Align::Min),
            );
        }
        if !self.message.is_empty() {
            ui.add(
                egui::Label::new(
                    RichText::new(&self.message)
                        .size(11.0)
                        .color(super::COLORS[1]),
                )
                .wrap()
                .halign(egui::Align::Min),
            );
        }
        submit
    }
    pub fn start(&mut self, actor: String, workspace_id: String, ctx: &egui::Context) {
        if self.pending.is_some() {
            return;
        }
        self.error.clear();
        self.message.clear();
        let target = self.username.trim().to_owned();
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        #[cfg(test)]
        if let Some(result) = self.test_result.clone() {
            let _ = tx.send(result);
            ctx.request_repaint();
            return;
        }
        let ctx = ctx.clone();
        if std::thread::Builder::new()
            .name("tackle-add-collaborator".into())
            .spawn(move || {
                let _ = tx.send(add(&actor, &workspace_id, &target));
                ctx.request_repaint();
            })
            .is_err()
        {
            self.pending = None;
            self.error = "Could not start adding the collaborator. Please retry.".into();
        }
    }
}

fn add(actor: &str, workspace_id: &str, target: &str) -> Result<String, String> {
    let target = target.trim();
    if target.is_empty() {
        return Err("Enter the collaborator's username.".into());
    }
    mongodb::bson::oid::ObjectId::parse_str(workspace_id)
        .map_err(|_| "Invalid workspace ID.".to_string())?;
    let client = super::auth::client()?;
    let exists = client
        .database("tackle_users")
        .collection::<Document>("user_auth")
        .find_one(doc! {"username": target})
        .run()
        .map_err(|_| {
            "Could not check that username. Check your connection and retry.".to_string()
        })?;
    if exists.is_none() {
        return Err(format!("No Tackle user named “{target}” was found."));
    }
    if !super::workspace_access::member(&client, actor, workspace_id)? {
        return Err("You no longer have access to this workspace.".into());
    }
    let metadata = client
        .database(workspace_id)
        .collection::<Document>("workspace_metadata")
        .find_one(doc! {"_id": workspace_id, "workspace_id": workspace_id})
        .run()
        .map_err(|_| "Could not verify the workspace. Please retry.".to_string())?
        .ok_or("This workspace has not finished syncing. Please retry once it is saved.")?;
    if metadata
        .get_str("username")
        .ok()
        .is_none_or(|owner| owner.trim().is_empty())
        || metadata.get("format_version").is_none()
    {
        return Err("This workspace is not ready to share.".into());
    }
    if super::workspace_access::member(&client, target, workspace_id)? {
        return Ok(format!("{target} already has access to this workspace."));
    }
    super::workspace_access::grant(&client, target, workspace_id)?;
    Ok(format!(
        "Added {target}. They’ll see this workspace when they next sign in."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mongodb::bson::oid::ObjectId;
    use tackle::{model::Workspace, storage::Repository};
    #[test]
    fn changing_workspace_clears_the_collaborator_draft_and_feedback() {
        let ctx = egui::Context::default();
        super::super::configure(&ctx);
        let mut form = Form::default();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                form.show(ui, 1, true);
            });
        });
        form.username = "someone".into();
        form.error = "Previous workspace error".into();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                form.show(ui, 2, true);
            });
        });
        assert!(form.username.is_empty() && form.error.is_empty() && form.message.is_empty());
    }
    #[test]
    #[ignore = "Creates and removes temporary users and shared workspace databases"]
    fn mongo_live_collaborators() {
        let token = ObjectId::new().to_hex();
        let alice = format!("__tackle_share_alice_{token}");
        let bob = format!("__tackle_share_bob_{token}");
        let outsider = format!("__tackle_share_outsider_{token}");
        let missing = format!("__tackle_share_missing_{token}");
        let shared = ObjectId::new().to_hex();
        let private = ObjectId::new().to_hex();
        let dir = std::env::temp_dir().join(format!("tackle-share-{token}"));
        let base = Repository::new(dir.join("workspace.json"));
        let client = super::super::auth::client().unwrap();
        struct Cleanup {
            client: mongodb::sync::Client,
            names: Vec<String>,
            ids: Vec<String>,
            dir: std::path::PathBuf,
        }
        impl Drop for Cleanup {
            fn drop(&mut self) {
                for id in &self.ids {
                    let _ = self.client.database(id).drop().run();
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
            names: vec![
                alice.clone(),
                bob.clone(),
                outsider.clone(),
                missing.clone(),
            ],
            ids: vec![shared.clone(), private.clone()],
            dir,
        };
        for username in [&alice, &bob, &outsider] {
            super::super::auth::test_account(username).unwrap();
        }
        let mut source = Workspace::demo();
        source.teamspaces[0].name = "Alice shared".into();
        let mut bob_source = Workspace::demo();
        bob_source.teamspaces[0].name = "Bob private".into();
        let local = source.teamspaces[0].id;
        super::super::workspace_database::sync(
            &alice,
            &shared,
            super::super::workspace_database::Snapshot::capture(&source, local).unwrap(),
        )
        .unwrap();
        super::super::workspace_database::sync(
            &bob,
            &private,
            super::super::workspace_database::Snapshot::capture(&bob_source, local).unwrap(),
        )
        .unwrap();
        assert!(
            add(&alice, &shared, &missing)
                .unwrap_err()
                .contains("was found")
        );
        assert!(!super::super::workspace_access::member(&client, &missing, &shared).unwrap());
        assert!(add(&outsider, &shared, &bob).is_err());
        assert!(
            super::super::workspace_database::sync(
                &outsider,
                &shared,
                super::super::workspace_database::Snapshot::capture(&source, local).unwrap()
            )
            .is_err()
        );
        add(&alice, &shared, &bob).unwrap();
        assert!(
            add(&alice, &shared, &bob)
                .unwrap()
                .contains("already has access")
        );
        let users = client
            .database("tackle_users")
            .collection::<Document>("user_workspaces");
        let bob_record = users
            .find_one(doc! {"username": &bob})
            .run()
            .unwrap()
            .unwrap();
        assert_eq!(bob_record.get_array("workspace_ids").unwrap().len(), 2);
        let loaded = super::super::account_loading::Loaded::load(&base, &bob, false).unwrap();
        assert_eq!(loaded.state.teamspaces.len(), 2);
        loaded.state.validate().unwrap();
        let shared_local = loaded
            .state
            .teamspaces
            .iter()
            .find(|t| t.name == "Alice shared")
            .unwrap()
            .id;
        assert_ne!(
            shared_local, local,
            "Colliding IDs must be mapped in the collaborator's cache"
        );
        let stable_project = loaded
            .state
            .projects
            .iter()
            .find(|p| p.teamspace_id == shared_local)
            .unwrap()
            .id;
        let mut edited = loaded.state;
        let issue = edited
            .issues
            .iter_mut()
            .find(|i| i.project_id == stable_project)
            .unwrap();
        let original_remote_issue = source.issues[0].id;
        issue.title = "Edited by collaborator".into();
        let new_project = edited
            .add_project(shared_local, "New collaborator project", "COL", "", 0)
            .unwrap();
        let mut new_issue = source.issues[0].clone();
        new_issue.project_id = new_project;
        new_issue.title = "New collaborator issue".into();
        new_issue.pictures.clear();
        edited.add_issue(new_issue).unwrap();
        let mut registry = loaded.registry;
        registry
            .prepare_change(&loaded.repo, &loaded.repo.load().unwrap().unwrap(), &edited)
            .unwrap();
        assert!(
            super::super::workspace_accounts::Registry::read_links(&loaded.repo)
                .unwrap()
                .iter()
                .find(|link| link.workspace_id == private)
                .unwrap()
                .synced
        );
        let link = super::super::workspace_accounts::Registry::read_links(&loaded.repo)
            .unwrap()
            .into_iter()
            .find(|l| l.workspace_id == shared)
            .unwrap();
        let upload = super::super::workspace_database::Snapshot::capture_link(&edited, &link)
            .unwrap()
            .unwrap();
        super::super::workspace_database::sync(&bob, &shared, upload).unwrap();
        let metadata = client
            .database(&shared)
            .collection::<Document>("workspace_metadata")
            .find_one(doc! {})
            .run()
            .unwrap()
            .unwrap();
        assert_eq!(metadata.get_str("username").unwrap(), alice);
        let original_issue = client
            .database(&shared)
            .collection::<Document>("issues")
            .find_one(doc! {"_id": original_remote_issue.to_string()})
            .run()
            .unwrap()
            .unwrap();
        assert_eq!(
            original_issue.get_str("title").unwrap(),
            "Edited by collaborator"
        );
        let owner_loaded =
            super::super::account_loading::Loaded::load(&base, &alice, false).unwrap();
        assert!(
            owner_loaded
                .state
                .issues
                .iter()
                .any(|issue| issue.title == "New collaborator issue")
        );
        let stale = super::super::workspace_database::Snapshot::capture_link(&edited, &link)
            .unwrap()
            .unwrap();
        assert!(
            super::super::workspace_database::sync(&bob, &shared, stale)
                .unwrap_err()
                .contains("changed elsewhere")
        );
        add(&bob, &shared, &outsider).unwrap();
        assert_eq!(
            super::super::account_loading::Loaded::load(&base, &outsider, false)
                .unwrap()
                .state
                .teamspaces
                .len(),
            1
        );
        assert!(!super::super::workspace_access::member(&client, &outsider, &private).unwrap());
    }
}
