use super::workspace_members::{Change, Members};
use eframe::egui::{self, FontId, Id, RichText, Vec2};
use std::sync::mpsc;

pub(super) fn member_assignees<'a>(
    username: &'a str,
    members: Option<&'a Members>,
) -> impl Iterator<Item = &'a str> {
    std::iter::once(username)
        .chain(
            members
                .into_iter()
                .flat_map(|members| std::iter::once(&members.owner).chain(&members.collaborators))
                .map(String::as_str)
                .filter(move |member| *member != username),
        )
        .map(tackle::model::member_assignee)
}

#[derive(Clone)]
pub(super) enum Action {
    Add,
    Remove(String),
    Refresh,
}
struct Outcome {
    members: Members,
    message: String,
}
#[derive(Default)]
pub(super) struct Form {
    workspace: Option<u64>,
    actor: String,
    remote: Option<String>,
    username: String,
    error: String,
    message: String,
    members: Option<Members>,
    attempted_load: bool,
    active: Option<Action>,
    pending: Option<mpsc::Receiver<Result<Outcome, String>>>,
    #[cfg(feature = "snapshots")]
    preview: bool,
    #[cfg(test)]
    pub test_result: Option<Result<String, String>>,
    #[cfg(test)]
    pub test_members: Option<Members>,
}
impl Form {
    pub fn reload(&mut self) {
        self.members = None;
        self.attempted_load = false;
        self.error.clear();
        self.message.clear();
    }
    pub fn refresh_next_use(&mut self) {
        if !self.busy() {
            self.attempted_load = false;
        }
    }
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    pub fn members(&self) -> Option<&Members> {
        self.members.as_ref()
    }
    pub fn members_for(&self, workspace: u64, actor: &str) -> Option<&Members> {
        self.members()
            .filter(|_| self.workspace == Some(workspace) && self.actor == actor)
    }
    pub fn loading_status(&self) -> Option<&'static str> {
        if self.remote.is_none() || self.members.is_some() {
            None
        } else if self.busy() {
            Some("Loading workspace access…")
        } else {
            Some("Workspace access could not be loaded.")
        }
    }
    pub fn is_owner(&self) -> Option<bool> {
        self.members
            .as_ref()
            .map(|members| members.owner == self.actor)
    }
    #[cfg(feature = "snapshots")]
    pub fn preview(workspace: u64, show_error: bool) -> Self {
        Self {
            workspace: Some(workspace),
            actor: "preview".into(),
            preview: true,
            members: Some(Members {
                owner: "preview".into(),
                collaborators: vec!["teammate".into(), "design-partner".into()],
            }),
            username: if show_error { "test" } else { "" }.into(),
            error: if show_error {
                "No Tackle user named “test” was found.".into()
            } else {
                String::new()
            },
            ..Default::default()
        }
    }
    #[cfg(feature = "snapshots")]
    pub fn preview_empty(workspace: u64) -> Self {
        let mut form = Self::preview(workspace, false);
        if let Some(members) = &mut form.members {
            members.collaborators.clear();
        }
        form
    }
    fn reset(&mut self, workspace: u64) {
        #[cfg(test)]
        let test_result = self.test_result.take();
        #[cfg(test)]
        let test_members = self.test_members.take();
        *self = Self {
            workspace: Some(workspace),
            ..Default::default()
        };
        #[cfg(test)]
        {
            self.test_result = test_result;
            self.test_members = test_members;
        }
    }
    pub fn prepare(
        &mut self,
        workspace: u64,
        actor: &str,
        remote: Option<&str>,
        ctx: &egui::Context,
    ) {
        #[cfg(feature = "snapshots")]
        if self.preview {
            return;
        }
        if self.workspace != Some(workspace)
            || self.actor != actor
            || self.remote.as_deref() != remote
        {
            self.reset(workspace);
            self.actor = actor.into();
            self.remote = remote.map(str::to_owned);
        }
        if !self.attempted_load
            && let Some(remote) = remote
        {
            self.attempted_load = true;
            self.start(Action::Refresh, actor.into(), remote.into(), ctx);
        }
    }
    pub fn poll(&mut self) {
        let Some(receiver) = &self.pending else {
            return;
        };
        let result = match receiver.try_recv() {
            Ok(result) => Some(result),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(Err(
                "Updating workspace access was interrupted. Please retry.".into(),
            )),
        };
        if let Some(result) = result {
            self.pending = None;
            match result {
                Ok(outcome) => {
                    self.members = Some(outcome.members);
                    self.message = outcome.message;
                    if matches!(self.active, Some(Action::Add)) {
                        self.username.clear();
                    }
                }
                Err(error) => self.error = error,
            }
            self.active = None;
        }
    }
    pub fn show(&mut self, ui: &mut egui::Ui, workspace: u64, enabled: bool) -> Option<Action> {
        let colors = crate::theme::palette(ui.ctx());
        if self.workspace != Some(workspace) {
            self.reset(workspace);
        }
        self.poll();
        ui.label(RichText::new("Username").font(super::design::medium(11.0)));
        ui.add_space(8.0);
        let busy = self.pending.is_some();
        let ready = enabled && !busy && !self.username.trim().is_empty();
        let mut action = None;
        let access_width = ui
            .horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                let width = (ui.available_width() - 168.0).clamp(80.0, 320.0);
                let input = ui.add_sized(
                    [width, 36.0],
                    crate::design::text_field(
                        egui::TextEdit::singleline(&mut self.username)
                            .id(Id::new("collaborator_username"))
                            .interactive(enabled && !busy)
                            .font(FontId::proportional(12.0))
                            .horizontal_align(egui::Align::Min)
                            .hint_text("Enter a Tackle username")
                            .margin(Vec2::new(10.0, 9.0)),
                    ),
                );
                let button = ui
                    .add_enabled_ui(ready, |ui| {
                        super::primary(
                            ui,
                            if matches!(self.active, Some(Action::Add)) {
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
                    && ui.input_mut(|input| {
                        input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                    });
                if ready && (button.clicked() || enter) {
                    action = Some(Action::Add);
                }
                button.rect.right() - input.rect.left()
            })
            .inner;
        if !enabled || !self.error.is_empty() || !self.message.is_empty() {
            ui.add_space(8.0);
        }
        if !enabled {
            ui.add(
                egui::Label::new(
                    RichText::new("This workspace must finish syncing before you can share it.")
                        .size(11.0)
                        .color(colors.muted),
                )
                .wrap()
                .halign(egui::Align::Min),
            );
        }
        super::feedback::error(
            ui,
            "workspace_access_error",
            "Couldn’t update workspace access",
            &self.error,
        );
        if !self.message.is_empty() {
            ui.add(
                egui::Label::new(
                    RichText::new(&self.message)
                        .size(11.0)
                        .color(colors.categories[1]),
                )
                .wrap()
                .halign(egui::Align::Min),
            );
        }
        if self
            .members
            .as_ref()
            .map_or(enabled, |members| !members.collaborators.is_empty())
        {
            ui.scope(|ui| {
                ui.set_width(access_width.min(ui.available_width()));
                ui.add_space(28.0);
                ui.label(RichText::new("Workspace access").font(super::design::medium(11.0)));
                if let Some(members) = &self.members {
                    member_row(ui, &members.owner, true, false, false, false);
                    for username in &members.collaborators {
                        let removing =
                            matches!(&self.active, Some(Action::Remove(target)) if target == username);
                        if member_row(
                            ui,
                            username,
                            false,
                            self.actor == members.owner,
                            enabled && !busy,
                            removing,
                        ) {
                            action = Some(Action::Remove(username.clone()));
                        }
                    }
                } else {
                    ui.label(
                        RichText::new(if busy {
                            "Loading workspace access…"
                        } else {
                            "Workspace access could not be loaded."
                        })
                        .size(11.0)
                        .color(colors.muted),
                    );
                }
            });
        }
        action
    }
    pub fn start(
        &mut self,
        action: Action,
        actor: String,
        workspace_id: String,
        ctx: &egui::Context,
    ) {
        if self.pending.is_some() {
            return;
        }
        self.error.clear();
        self.message.clear();
        let target = self.username.trim().to_owned();
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        self.active = Some(action.clone());
        #[cfg(test)]
        {
            let mut members = self
                .members
                .clone()
                .or_else(|| self.test_members.clone())
                .unwrap_or(Members {
                    owner: actor.clone(),
                    collaborators: vec![],
                });
            let result = if matches!(action, Action::Refresh) {
                Ok(String::new())
            } else {
                self.test_result
                    .clone()
                    .unwrap_or(Ok("Workspace access updated.".into()))
            };
            if result.is_ok() {
                match &action {
                    Action::Add if !members.contains(&target) => {
                        members.collaborators.push(target.clone())
                    }
                    Action::Remove(name) => members.collaborators.retain(|member| member != name),
                    _ => {}
                }
            }
            let _ = tx.send(result.map(|message| Outcome { members, message }));
            ctx.request_repaint();
            let _ = workspace_id;
        }
        #[cfg(not(test))]
        {
            let ctx = ctx.clone();
            if std::thread::Builder::new()
                .name("tackle-workspace-access".into())
                .spawn(move || {
                    let result = match action {
                        Action::Refresh => super::workspace_members::load(&actor, &workspace_id)
                            .map(|members| Outcome {
                                members,
                                message: String::new(),
                            }),
                        Action::Add => super::workspace_members::change(
                            &actor,
                            &workspace_id,
                            Change::Add(&target),
                        )
                        .map(|members| Outcome {
                            members,
                            message: format!("{target} has access to this workspace."),
                        }),
                        Action::Remove(name) => super::workspace_members::change(
                            &actor,
                            &workspace_id,
                            Change::Remove(&name),
                        )
                        .map(|members| Outcome {
                            members,
                            message: format!("Removed {name} from this workspace."),
                        }),
                    };
                    let _ = tx.send(result);
                    ctx.request_repaint();
                })
                .is_err()
            {
                self.pending = None;
                self.active = None;
                self.error = "Could not start updating workspace access. Please retry.".into();
            }
        }
    }
}
fn member_row(
    ui: &mut egui::Ui,
    username: &str,
    owner: bool,
    can_remove: bool,
    enabled: bool,
    removing: bool,
) -> bool {
    let colors = crate::theme::palette(ui.ctx());
    ui.push_id(("workspace_member", username), |ui| {
        ui.horizontal(|ui| {
            ui.set_min_height(32.0);
            let width = (ui.available_width() - 100.0).max(40.0);
            let name = ui
                .allocate_ui_with_layout(
                    Vec2::new(width, 24.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_width(width);
                        ui.add(egui::Label::new(RichText::new(username).size(12.0)).truncate())
                    },
                )
                .inner;
            ui.interact(
                name.rect,
                Id::new(("settings_workspace_member", username)),
                egui::Sense::hover(),
            );
            name.on_hover_text(username);
            if owner {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new("Owner").size(11.0).color(colors.muted));
                });
            } else if can_remove {
                let response = ui
                    .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if removing {
                            ui.add(egui::Spinner::new().size(25.0))
                                .on_hover_text(format!("Removing {username}…"))
                        } else {
                            ui.add_enabled_ui(enabled, |ui| {
                                super::design::icon_button(
                                    ui,
                                    super::design::Icon::Trash,
                                    &format!("Remove {username} from this workspace"),
                                )
                            })
                            .inner
                        }
                    })
                    .inner;
                ui.interact(
                    response.rect,
                    Id::new(("settings_remove_collaborator", username)),
                    egui::Sense::hover(),
                );
                return !removing && response.clicked();
            } else {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new("Collaborator").size(11.0).color(colors.muted));
                });
            }
            false
        })
        .inner
    })
    .inner
}

#[cfg(test)]
fn add(actor: &str, id: &str, target: &str) -> Result<Members, String> {
    super::workspace_members::change(actor, id, Change::Add(target))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mongodb::bson::{Document, doc, oid::ObjectId};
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
    fn switching_accounts_discards_an_in_flight_access_list() {
        let ctx = egui::Context::default();
        let (tx, rx) = mpsc::channel();
        let mut form = Form {
            workspace: Some(1),
            actor: "alice".into(),
            remote: Some("old-workspace".into()),
            pending: Some(rx),
            active: Some(Action::Refresh),
            username: "draft".into(),
            ..Default::default()
        };
        form.prepare(2, "bob", None, &ctx);
        assert!(
            tx.send(Ok(Outcome {
                members: Members {
                    owner: "alice".into(),
                    collaborators: vec!["private-member".into()]
                },
                message: String::new()
            }))
            .is_err()
        );
        form.poll();
        assert!(form.members.is_none() && form.pending.is_none());
        assert!(form.username.is_empty());
        assert_eq!(form.actor, "bob");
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
                    let _ = self
                        .client
                        .database("tackle_users")
                        .collection::<Document>("workspace_lifecycle")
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
        let collection = client
            .database(&shared)
            .collection::<Document>("workspace_metadata");
        let saved = collection.find_one(doc! {}).run().unwrap().unwrap();
        assert_eq!(saved.get_str("owner").unwrap(), alice);
        assert!(saved.get_array("collaborators").unwrap().is_empty());
        // A legacy workspace already shared through the account index keeps its owner and members.
        collection
            .update_one(
                doc! {"_id": &shared},
                doc! {"$unset": {"owner": "", "collaborators": ""}},
            )
            .run()
            .unwrap();
        collection
            .update_one(doc! {"_id": &shared}, doc! {"$set": {"format_version": 99}})
            .run()
            .unwrap();
        let unsupported = collection.find_one(doc! {}).run().unwrap().unwrap();
        assert!(super::super::workspace_members::load(&alice, &shared).is_err());
        assert_eq!(
            collection.find_one(doc! {}).run().unwrap().unwrap(),
            unsupported
        );
        collection
            .update_one(
                doc! {"_id": &shared},
                doc! {"$set": {
                    "format_version": saved.get("format_version").unwrap().clone()
                }},
            )
            .run()
            .unwrap();
        super::super::workspace_access::grant(&client, &bob, &shared).unwrap();
        let migrated = super::super::workspace_members::load(&alice, &shared).unwrap();
        assert_eq!(migrated.owner, alice);
        assert_eq!(migrated.collaborators, vec![bob.clone()]);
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
        assert_eq!(
            add(&alice, &shared, &bob).unwrap().collaborators,
            vec![bob.clone()]
        );
        let before = collection.find_one(doc! {}).run().unwrap().unwrap();
        assert!(
            super::super::workspace_members::change(&bob, &shared, Change::Remove(&alice)).is_err()
        );
        assert!(
            super::super::workspace_members::change(&alice, &shared, Change::Remove(&alice))
                .is_err()
        );
        assert_eq!(collection.find_one(doc! {}).run().unwrap().unwrap(), before);
        // Reject a metadata write after the account index write: both must roll back.
        client
            .database(&shared)
            .run_command(doc! {"collMod": "workspace_metadata",
            "validator": {"collaborators": {"$nin": [&outsider]}}})
            .run()
            .unwrap();
        assert!(add(&alice, &shared, &outsider).is_err());
        assert!(!super::super::workspace_access::member(&client, &outsider, &shared).unwrap());
        assert_eq!(collection.find_one(doc! {}).run().unwrap().unwrap(), before);
        client
            .database(&shared)
            .run_command(doc! {"collMod": "workspace_metadata",
            "validator": {"collaborators": &bob}})
            .run()
            .unwrap();
        assert!(
            super::super::workspace_members::change(&alice, &shared, Change::Remove(&bob)).is_err()
        );
        assert!(super::super::workspace_access::member(&client, &bob, &shared).unwrap());
        assert_eq!(collection.find_one(doc! {}).run().unwrap().unwrap(), before);
        client
            .database(&shared)
            .run_command(doc! {"collMod": "workspace_metadata", "validator": {}})
            .run()
            .unwrap();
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
        assert_eq!(metadata.get_str("owner").unwrap(), alice);
        assert_eq!(
            metadata.get_array("collaborators").unwrap(),
            &vec![mongodb::bson::Bson::String(bob.clone())]
        );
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
        loaded.repo.save(&edited).unwrap();
        let revoked =
            super::super::workspace_members::change(&alice, &shared, Change::Remove(&bob)).unwrap();
        assert_eq!(revoked.collaborators, vec![outsider.clone()]);
        assert!(!super::super::workspace_access::member(&client, &bob, &shared).unwrap());
        assert!(super::super::workspace_access::member(&client, &bob, &private).unwrap());
        // A stale legacy account index cannot restore access removed from metadata.
        super::super::workspace_access::grant(&client, &bob, &shared).unwrap();
        assert!(!super::super::workspace_access::member(&client, &bob, &shared).unwrap());
        assert!(add(&bob, &shared, &missing).is_err());
        assert!(super::super::workspace_database::download(&client, &bob, &shared).is_err());
        assert!(
            super::super::workspace_database::sync(
                &bob,
                &shared,
                super::super::workspace_database::Snapshot::capture_link(&edited, &link)
                    .unwrap()
                    .unwrap()
            )
            .is_err()
        );
        super::super::workspace_members::change(&alice, &shared, Change::Remove(&bob)).unwrap();
        let cache_before = std::fs::read(&loaded.repo.path).unwrap();
        let links_before = std::fs::read(
            loaded
                .repo
                .path
                .parent()
                .unwrap()
                .join("workspace-links.json"),
        );
        assert!(
            super::super::account_loading::Loaded::load(&base, &bob, false)
                .err()
                .unwrap()
                .contains("pending local changes")
        );
        assert_eq!(std::fs::read(&loaded.repo.path).unwrap(), cache_before);
        assert_eq!(
            std::fs::read(
                loaded
                    .repo
                    .path
                    .parent()
                    .unwrap()
                    .join("workspace-links.json")
            )
            .ok(),
            links_before.ok()
        );
        // A fully synced cache can drop the revoked workspace at the next explicit sign-in.
        let mut links =
            super::super::workspace_accounts::Registry::read_links(&loaded.repo).unwrap();
        for link in &mut links {
            link.synced = true;
        }
        loaded.repo.save_workspace_links(&links).unwrap();
        let reloaded = super::super::account_loading::Loaded::load(&base, &bob, false).unwrap();
        assert_eq!(reloaded.state.teamspaces.len(), 1);
        assert_eq!(reloaded.state.teamspaces[0].name, "Bob private");
        assert!(
            reloaded
                .repo
                .path
                .parent()
                .unwrap()
                .join("backups")
                .is_dir()
        );
        assert_eq!(
            super::super::workspace_members::load(&alice, &shared).unwrap(),
            revoked
        );
        // A completed deletion with a lost local acknowledgement is not a pending-edit conflict.
        let mut deleted = reloaded.state.clone();
        deleted.delete_teamspace(deleted.teamspaces[0].id).unwrap();
        let mut registry = reloaded.registry;
        registry
            .prepare_change(&reloaded.repo, &reloaded.state, &deleted)
            .unwrap();
        reloaded.repo.save(&deleted).unwrap();
        super::super::workspace_members::change(&bob, &private, Change::Leave).unwrap();
        assert!(
            super::super::account_loading::Loaded::load(&base, &bob, false)
                .unwrap()
                .state
                .teamspaces
                .is_empty()
        );
    }
}
