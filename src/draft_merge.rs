//! Keep the editor's original record separate from its unsaved controls.
use super::{Dialog, Tackle, workspace_merge};
use tackle::model::{Issue, Project};

#[derive(Clone)]
pub(super) enum Base {
    Issue(Issue),
    Project(Project),
}

impl Tackle {
    pub(super) fn save_issue_draft(&mut self, draft: &mut Issue) -> Result<(), String> {
        let base = match &self.dialog_base {
            Some(Base::Issue(base)) if base.id == draft.id => base,
            _ => {
                return Err(
                    "The original issue draft is missing. Close and reopen the editor.".into(),
                );
            }
        };
        let current = self
            .state
            .issues
            .iter()
            .find(|issue| issue.id == draft.id)
            .ok_or("409 Conflict: This issue was deleted elsewhere. Your draft is preserved.")?;
        let merged = if base == current {
            draft.clone()
        } else {
            let mut conflicts = vec![];
            let merged = workspace_merge::record(base, draft, current, "Issue", &mut conflicts)?;
            if let Err(error) = workspace_merge::require_clean(&conflicts) {
                // Show the conflict before letting the next explicit Save accept the rebased draft.
                self.dialog_base = Some(Base::Issue(current.clone()));
                *draft = merged;
                return Err(error);
            }
            merged
        };
        let id = current.id;
        let expected = self.state.clone();
        self.commit(move |state| {
            let expected = expected
                .issues
                .iter()
                .find(|issue| issue.id == id)
                .ok_or("The original issue draft is missing. Close and reopen the editor.")?;
            let latest = state.issues.iter().find(|issue| issue.id == id).ok_or(
                "409 Conflict: This issue was deleted elsewhere. Your draft is preserved.",
            )?;
            let mut conflicts = vec![];
            let merged = if latest == expected {
                merged
            } else {
                workspace_merge::record(expected, &merged, latest, "Issue", &mut conflicts)?
            };
            workspace_merge::require_clean(&conflicts)?;
            state.update_issue(merged)
        })
    }

    pub(super) fn delete_issue_draft(&mut self, id: u64) -> Result<(), String> {
        let Some(Base::Issue(base)) = &self.dialog_base else {
            return Err("The original issue draft is missing. Close and reopen the editor.".into());
        };
        let current = self.state.issues.iter().find(|issue| issue.id == id);
        if current != Some(base) {
            return Err(
                "409 Conflict: This issue changed elsewhere. Close and reopen it before deleting."
                    .into(),
            );
        }
        let expected = base.clone();
        self.commit(move |state| {
            if state.issues.iter().find(|issue| issue.id == id) != Some(&expected) {
                return Err("409 Conflict: This issue changed elsewhere. Close and reopen it before deleting.".into());
            }
            state.issues.retain(|issue| issue.id != id);
            Ok(())
        })
    }

    pub(super) fn save_project_draft(&mut self, dialog: &mut Dialog) -> Result<(), String> {
        let Dialog::EditProject {
            id,
            name,
            key,
            description,
            color,
        } = dialog
        else {
            return Ok(());
        };
        let base = match &self.dialog_base {
            Some(Base::Project(base)) if base.id == *id => base,
            _ => {
                return Err(
                    "The original project draft is missing. Close and reopen the editor.".into(),
                );
            }
        };
        let current = self
            .state
            .projects
            .iter()
            .find(|project| project.id == *id)
            .ok_or("409 Conflict: This project was deleted elsewhere. Your draft is preserved.")?;
        let mut draft = base.clone();
        draft.name = name.trim().into();
        draft.key = key.clone();
        draft.description = description.trim().into();
        draft.color = *color;
        let mut conflicts = vec![];
        let merged = workspace_merge::record(base, &draft, current, "Project", &mut conflicts)?;
        if let Err(error) = workspace_merge::require_clean(&conflicts) {
            self.dialog_base = Some(Base::Project(current.clone()));
            *name = merged.name;
            *key = merged.key;
            *description = merged.description;
            *color = merged.color;
            return Err(error);
        }
        let expected = current.clone();
        self.commit(move |state| {
            let latest = state
                .projects
                .iter()
                .find(|project| project.id == expected.id)
                .ok_or(
                    "409 Conflict: This project was deleted elsewhere. Your draft is preserved.",
                )?;
            let mut conflicts = vec![];
            let merged = if latest == &expected {
                merged
            } else {
                workspace_merge::record(&expected, &merged, latest, "Project", &mut conflicts)?
            };
            workspace_merge::require_clean(&conflicts)?;
            state.update_project_details(
                merged.id,
                &merged.name,
                &merged.key,
                &merged.description,
                merged.color,
            )
        })
    }
}
