//! Serialize local workspace writes independently of the renderer and the network.
use std::{
    collections::VecDeque,
    sync::{Arc, mpsc},
};

use eframe::egui;
use tackle::{model::Workspace, storage::Repository};

use super::{Dialog, Tackle, View, draft_merge, workspace_accounts::Registry};

type Task = Box<
    dyn FnOnce(
            &Repository,
            &Repository,
            &mut Arc<Workspace>,
            &mut Registry,
        ) -> Result<Effect, String>
        + Send,
>;

pub(super) enum Effect {
    Saved,
    SelectWorkspace(u64),
    SelectProject {
        workspace: u64,
        project: u64,
    },
    ProjectDeleted {
        id: u64,
        name: String,
    },
    Upload(Result<(), String>),
    ResumeSync,
    StorageEnabled,
    ViewPreferences(super::filter_preferences::Preferences),
    #[cfg(not(any(test, feature = "snapshots")))]
    DeletedElsewhere(super::filter_preferences::Preferences),
    #[cfg(not(any(test, feature = "snapshots")))]
    Protected(String),
}

struct Draft {
    dialog: Dialog,
    base: Option<draft_merge::Base>,
    error: String,
}

#[derive(PartialEq)]
struct Selection {
    workspace: u64,
    project: Option<u64>,
    view: View,
}

impl Selection {
    fn current(app: &Tackle) -> Self {
        Self {
            workspace: app.teamspace,
            project: app.project,
            view: app.view,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum WriteKind {
    Edit,
    Move,
    Upload,
    #[cfg(not(any(test, feature = "snapshots")))]
    DeletionCleanup,
}

impl WriteKind {
    fn allowed_read_only(self) -> bool {
        #[cfg(not(any(test, feature = "snapshots")))]
        if self == Self::DeletionCleanup {
            return true;
        }
        false
    }
}

struct Edit {
    task: Task,
    selection: Selection,
    draft: Option<Draft>,
    kind: WriteKind,
}

struct Committed {
    state: Arc<Workspace>,
    registry: Registry,
    effect: Effect,
}

struct Pending {
    result: mpsc::Receiver<Result<Committed, String>>,
    selection: Selection,
    draft: Option<Draft>,
    kind: WriteKind,
}

#[derive(Default)]
pub(super) struct Queue {
    queued: VecDeque<Edit>,
    pending: Option<Pending>,
    failed_drafts: VecDeque<Draft>,
    close_requested: bool,
    #[cfg(test)]
    pub background: bool,
}

impl Queue {
    pub fn busy(&self) -> bool {
        self.pending.is_some() || !self.queued.is_empty()
    }

    pub fn writing(&self) -> bool {
        self.pending.is_some()
    }

    pub fn queued(&self) -> usize {
        self.queued.len()
    }

    pub fn retain_draft(&mut self, dialog: Dialog, base: Option<draft_merge::Base>) {
        if let Some(edit) = self.queued.back_mut() {
            edit.draft = Some(Draft {
                dialog,
                base,
                error: String::new(),
            });
        }
    }

    pub fn failed_draft_error(&self) -> Option<&str> {
        self.failed_drafts.front().map(|draft| draft.error.as_str())
    }

    pub fn has_failed_draft(&self) -> bool {
        self.failed_draft_error().is_some()
    }
}

fn execute(
    task: Task,
    base: &Repository,
    repo: &Repository,
    mut state: Arc<Workspace>,
    mut registry: Registry,
) -> Result<Committed, String> {
    let effect = task(base, repo, &mut state, &mut registry)?;
    Ok(Committed {
        state,
        registry,
        effect,
    })
}

impl Tackle {
    pub(super) fn queue_write(
        &mut self,
        task: impl FnOnce(
            &Repository,
            &Repository,
            &mut Arc<Workspace>,
            &mut Registry,
        ) -> Result<Effect, String>
        + Send
        + 'static,
        kind: WriteKind,
    ) -> Result<(), String> {
        let selection = Selection::current(self);
        let task = Box::new(task);
        let inline = cfg!(feature = "snapshots") || cfg!(test);
        #[cfg(test)]
        let inline = inline && !self.edits.background;
        if inline {
            let committed = execute(
                task,
                &self.base_repo,
                &self.repo,
                self.state.clone(),
                self.workspace_accounts.for_write(),
            )?;
            self.adopt_edit(committed, selection);
        } else {
            self.edits.queued.push_back(Edit {
                task,
                selection,
                draft: None,
                kind,
            });
        }
        Ok(())
    }

    fn adopt_edit(&mut self, committed: Committed, selection: Selection) {
        self.state = committed.state;
        self.workspace_accounts.install_links(committed.registry);
        let same_selection = selection == Selection::current(self) && self.dialog.is_none();
        match committed.effect {
            Effect::SelectWorkspace(id) => {
                self.workspace_accounts.retry();
                if same_selection {
                    self.teamspace = id;
                    self.select_project(None);
                    self.view = View::Projects;
                }
            }
            Effect::SelectProject { workspace, project } if same_selection => {
                self.teamspace = workspace;
                self.select_project(Some(project));
            }
            Effect::ProjectDeleted { id, name } => {
                if self.project == Some(id) {
                    let view = self.view;
                    self.select_project(
                        self.state
                            .projects
                            .iter()
                            .find(|project| project.teamspace_id == self.teamspace)
                            .map(|project| project.id),
                    );
                    self.view = view;
                }
                self.confirm(format!(
                    "Deleted project “{name}”. A local backup was saved."
                ));
            }
            Effect::Upload(result) => {
                if let Err(error) = result {
                    self.sync_failed(&error);
                } else if let Some(error) = self.workspace_accounts.conflict_message() {
                    self.workspace_accounts.upload_failed();
                    self.error = error;
                } else if self.error.starts_with("Workspace saved locally") {
                    self.error.clear();
                }
            }
            Effect::ResumeSync => self.workspace_accounts.retry(),
            Effect::StorageEnabled => {
                self.workspace_accounts.retry();
                self.confirm("MongoDB storage selected. The complete workspace will upload. Failed uploads remain saved locally and pending.");
            }
            Effect::ViewPreferences(preferences) => {
                self.column_preferences = preferences;
                self.board_state.cancel();
            }
            #[cfg(not(any(test, feature = "snapshots")))]
            Effect::DeletedElsewhere(preferences) => {
                self.install_deleted_preferences(preferences, false)
            }
            #[cfg(not(any(test, feature = "snapshots")))]
            Effect::Protected(error) => {
                self.storage_blocked = true;
                self.error = error;
            }
            Effect::Saved | Effect::SelectProject { .. } => {}
        }
    }

    pub(super) fn reopen_failed_edit(&mut self) {
        if self.dialog.is_none()
            && let Some(Draft {
                dialog,
                base,
                error,
            }) = self.edits.failed_drafts.pop_front()
        {
            self.show_dialog(dialog);
            self.dialog_base = base;
            self.dialog_error = error;
            if self.edits.failed_drafts.is_empty() {
                self.error.clear();
            }
        }
    }

    pub(super) fn poll_local_edits(&mut self) {
        let Some(pending) = &self.edits.pending else {
            return;
        };
        let result = match pending.result.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                Err("Saving workspace changes was interrupted.".into())
            }
        };
        if let Some(pending) = self.edits.pending.take() {
            if pending.kind == WriteKind::Move {
                self.board_state.finish_drop(result.is_ok());
            }
            match result {
                Ok(committed) => self.adopt_edit(committed, pending.selection),
                Err(error) if pending.kind == WriteKind::Upload => self.sync_failed(&error),
                Err(error) => self.local_edit_failed(error, pending.draft),
            }
        }
    }

    #[cfg(not(any(test, feature = "snapshots")))]
    pub(super) fn queue_observed_deletions(&mut self, ids: Vec<String>) {
        if ids.is_empty() {
            return;
        }
        let result = self.queue_write(
            move |base, repo, state, registry| {
                let affected = registry.remote_ids().iter().any(|id| ids.contains(id));
                let result = super::workspace_deletion::purge_ids(base, &ids).and_then(|()| {
                    if !affected {
                        return Ok(Effect::Saved);
                    }
                    let cache = super::workspace_deletion::Cache::read(repo)?;
                    *state = cache.state;
                    *registry = cache.registry;
                    Ok(Effect::DeletedElsewhere(cache.preferences))
                });
                if affected {
                    Ok(result.unwrap_or_else(Effect::Protected))
                } else {
                    result
                }
            },
            WriteKind::DeletionCleanup,
        );
        match result {
            Ok(()) => {
                // Install deletion receipts before any further queued user edit can write.
                if let Some(edit) = self.edits.queued.pop_back() {
                    self.edits.queued.push_front(edit);
                }
            }
            Err(error) => self.error = error,
        }
    }

    fn sync_failed(&mut self, error: &str) {
        self.workspace_accounts.upload_failed();
        self.error = super::workspace_accounts::sync_failure(error);
    }

    pub(super) fn update_background_sync(&mut self, ctx: &egui::Context) {
        if self.account_refresh.writing() || self.workspace_deletion.busy() {
            return;
        }
        if let Some(finished) = self.workspace_accounts.finished_upload()
            && let Err(error) = self.queue_write(
                move |_, repo, state, registry| {
                    // A merge may already be on disk if saving its receipt fails.
                    let result = registry.apply_upload(repo, Arc::make_mut(state), finished);
                    Ok(Effect::Upload(result))
                },
                WriteKind::Upload,
            )
        {
            self.sync_failed(&error);
        }
        if !self.storage_blocked
            && !self.edits.busy()
            && let Some(error) = self.workspace_accounts.start_upload(
                self.state.clone(),
                self.auth.username.as_deref(),
                ctx,
            )
        {
            self.error = error;
        }
    }

    fn local_edit_failed(&mut self, error: String, draft: Option<Draft>) {
        self.edits.close_requested = false;
        self.error = error.clone();
        if let Some(mut draft) = draft {
            draft.error = error;
            self.edits.failed_drafts.push_back(draft);
        }
    }

    pub(super) fn start_local_edit(&mut self, ctx: &egui::Context) {
        if self.edits.pending.is_some()
            || self.account_refresh.writing()
            || self.workspace_deletion.busy()
        {
            return;
        }
        let Some(edit) = self.edits.queued.pop_front() else {
            return;
        };
        if self.storage_blocked && !edit.kind.allowed_read_only() {
            if edit.kind == WriteKind::Move {
                self.board_state.finish_drop(false);
            }
            self.local_edit_failed(
                "Storage is unavailable. Your existing file has been preserved.".into(),
                edit.draft,
            );
            ctx.request_repaint();
            return;
        }
        let Edit {
            task,
            selection,
            draft,
            kind,
        } = edit;
        let base = Repository::new(self.base_repo.path.clone());
        let repo = Repository::new(self.repo.path.clone());
        let state = self.state.clone();
        let registry = self.workspace_accounts.for_write();
        let (send, result) = mpsc::channel();
        let repaint = ctx.clone();
        match std::thread::Builder::new()
            .name("tackle-save-workspace".into())
            .spawn(move || {
                let _ = send.send(execute(task, &base, &repo, state, registry));
                repaint.request_repaint();
            }) {
            Ok(_) => {
                self.edits.pending = Some(Pending {
                    result,
                    selection,
                    draft,
                    kind,
                })
            }
            Err(error) => {
                if kind == WriteKind::Move {
                    self.board_state.finish_drop(false);
                }
                let error = format!("Could not start saving workspace changes: {error}");
                if kind == WriteKind::Upload {
                    self.sync_failed(&error);
                } else {
                    self.local_edit_failed(error, draft);
                }
            }
        }
    }

    pub(super) fn finish_before_close(&mut self, ctx: &egui::Context) {
        let saving =
            self.edits.busy() || self.account_refresh.writing() || self.workspace_deletion.busy();
        if ctx.input(|input| input.viewport().close_requested())
            && (saving || self.edits.has_failed_draft())
        {
            self.edits.close_requested = saving;
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        if self.edits.close_requested && !saving {
            self.edits.close_requested = false;
            if !self.edits.has_failed_draft() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    pub(super) fn submit_workspace_change(
        &mut self,
        backup: bool,
        drop: bool,
        change: impl FnOnce(
            &Repository,
            &mut Registry,
            &mut Workspace,
        ) -> Result<Option<Effect>, String>
        + Send
        + 'static,
    ) -> Result<(), String> {
        if self.workspace_deletion.busy() {
            return Err("Wait for workspace deletion to finish.".into());
        }
        if self.storage_blocked {
            return Err("Storage is unavailable. Your existing file has been preserved.".into());
        }
        #[cfg(test)]
        if self.account_refresh.writing() && !self.edits.background {
            return Err("Wait for data to finish reloading.".into());
        }
        self.queue_write(move |base, repo, state, registry| {
            reject_deleted(base, registry)?;
            let mut next = (**state).clone();
            let Some(effect) = change(repo, registry, &mut next)? else {
                return Ok(Effect::Saved);
            };
            if backup && repo.load()?.is_some_and(|saved| saved != **state) {
                return Err("The saved workspace changed in another app instance. Reopen Tackle before deleting it.".into());
            }
            next.validate()?;
            registry.prepare_change(repo, state, &next)?;
            if backup {
                repo.save_with_backup(&next)?;
            } else {
                repo.save(&next)?;
            }
            *state = next.into();
            Ok(effect)
        }, if drop { WriteKind::Move } else { WriteKind::Edit })
    }
}

pub(super) fn reject_deleted(base: &Repository, registry: &Registry) -> Result<(), String> {
    let deleted = base.load_deleted_workspace_ids()?;
    if registry.remote_ids().iter().any(|id| deleted.contains(id)) {
        return Err("A workspace in this account was permanently deleted. Cleanup will refresh the account; no edits were saved.".into());
    }
    Ok(())
}
