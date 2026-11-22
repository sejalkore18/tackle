//! Workspace storage controls; persistence and remote work stay with the coordinator.
use super::workspace_accounts::Storage;
use eframe::egui::{self, Id, RichText, Stroke, Vec2};

pub(super) fn picker(
    ui: &mut egui::Ui,
    id_salt: &str,
    selected: Storage,
    allow_local: bool,
) -> Option<Storage> {
    let colors = crate::theme::palette(ui.ctx());
    let mut choice = None;
    ui.allocate_ui_with_layout(
        Vec2::new(158.0, 30.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for (mode, label, key) in [
                (Storage::Local, "Local", "local"),
                (Storage::Mongo, "MongoDB", "mongo"),
            ] {
                let active = selected == mode
                    || (selected == Storage::MovingToLocal && mode == Storage::Mongo);
                let response = ui
                    .push_id(("workspace_storage", key), |ui| {
                        ui.add_enabled(
                            mode != Storage::Local || allow_local,
                            egui::Button::new(RichText::new(label).size(11.0))
                                .fill(colors.card)
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    if active { colors.accent } else { colors.border },
                                ))
                                .min_size(Vec2::new(76.0, 30.0)),
                        )
                    })
                    .inner;
                // Settings and the creation dialog can render in the same frame.
                ui.interact(response.rect, Id::new((id_salt, key)), egui::Sense::hover());
                if mode == Storage::Local && !allow_local {
                    response.clone().on_disabled_hover_text(
                        "Only the owner can move this workspace to Local after access has loaded.",
                    );
                }
                crate::keyboard::focus(ui, &response);
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::RadioButton,
                        ui.is_enabled(),
                        active,
                        label,
                    )
                });
                if response.clicked() && (!active || selected == Storage::MovingToLocal) {
                    choice = Some(mode);
                }
            }
        },
    );
    choice
}

pub(super) fn description(storage: Storage) -> &'static str {
    match storage {
        Storage::Local => "Stored only on this computer. Workspace data is never uploaded.",
        Storage::Mongo => {
            "Saved on this computer and synced to MongoDB. Reopen or reload on other devices to see updates."
        }
        Storage::MovingToLocal => {
            "Cloud deletion is pending. Choose Local to retry the confirmed move."
        }
    }
}

impl super::Tackle {
    pub(super) fn enable_workspace_sync(&mut self) -> Result<(), String> {
        let username = self
            .auth
            .username
            .clone()
            .ok_or("Sign in before changing workspace storage.")?;
        if self.storage_blocked || self.workspace_deletion.busy() {
            return Err("Workspace storage is unavailable.".into());
        }
        if self.workspace_accounts.busy() || self.collaborators.busy() {
            return Err("Wait for the workspace operation to finish and retry.".into());
        }
        let workspace = self.teamspace;
        self.queue_write(
            move |base, repo, state, registry| {
                super::workspace_edits::reject_deleted(base, registry)?;
                if registry.storage(workspace) != Storage::Local {
                    return Err("Finish the pending move to Local before enabling sync.".into());
                }
                verify_saved(repo, state)?;
                if super::workspace_accounts::Registry::read_links(repo)?
                    .iter()
                    .any(|link| link.local_id == workspace)
                {
                    registry.set_storage(repo, workspace, Storage::Mongo)?;
                } else {
                    registry.prepare(repo, workspace, &username, Storage::Mongo)?;
                }
                Ok(super::workspace_edits::Effect::StorageEnabled)
            },
            super::workspace_edits::WriteKind::Edit,
        )
    }

    pub(super) fn move_workspace_local(
        &mut self,
        id: u64,
        confirmation: &str,
        ctx: &egui::Context,
    ) -> Result<(), String> {
        self.check_storage_change(self.workspace_accounts.storage(id) == Storage::MovingToLocal)?;
        let team = self
            .state
            .teamspaces
            .iter()
            .find(|team| team.id == id)
            .ok_or("This workspace no longer exists.")?;
        if confirmation.trim() != team.name {
            return Err("Type the workspace name exactly to confirm the move to Local.".into());
        }
        match self.workspace_accounts.storage(id) {
            Storage::Local => return Ok(()),
            Storage::Mongo => {
                if self.collaborators.is_owner() != Some(true) {
                    return Err("Only the workspace owner can move it to Local. Wait for workspace access to load and retry.".into());
                }
                self.workspace_accounts
                    .set_storage(&self.repo, id, Storage::MovingToLocal)?;
            }
            Storage::MovingToLocal => {}
        }
        self.delete_workspace(id, confirmation, ctx)
    }

    fn check_storage_change(&self, resuming: bool) -> Result<(), String> {
        if self.storage_blocked {
            return Err(
                "Storage is unavailable. Existing workspace files have been preserved.".into(),
            );
        }
        if !resuming {
            self.reject_deleted_workspace_edits()?;
        }
        if self.workspace_accounts.busy()
            || self.workspace_deletion.busy()
            || self.collaborators.busy()
            || self.account_refresh.writing()
            || self.edits.busy()
        {
            return Err("Wait for the workspace operation to finish and retry.".into());
        }
        verify_saved(&self.repo, &self.state)
    }
}

fn verify_saved(
    repo: &tackle::storage::Repository,
    state: &tackle::model::Workspace,
) -> Result<(), String> {
    let saved = repo.load()?.ok_or("Saved workspace data is missing.")?;
    if &saved != state {
        return Err("The saved workspace changed in another app instance. Reopen Tackle before changing storage.".into());
    }
    Ok(())
}
