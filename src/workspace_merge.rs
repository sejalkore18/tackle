//! Three-way field merges. Conflicting local values remain available for review.
use std::collections::{BTreeMap, HashSet};

use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use tackle::model::Workspace;

pub(super) struct Merged {
    pub state: Workspace,
    pub conflicts: Vec<String>,
}

fn preview(field: &str, value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(items)) if field == "pictures" => format!("{} images", items.len()),
        Some(value) => value.to_string(),
        None => "empty".into(),
    }
}

pub(super) fn record<T: Serialize + DeserializeOwned>(
    base: &T,
    local: &T,
    remote: &T,
    label: &str,
    conflicts: &mut Vec<String>,
) -> Result<T, String> {
    let encode = |value: &T| serde_json::to_value(value).map_err(|error| error.to_string());
    let base = encode(base)?;
    let local = encode(local)?;
    let mut remote = encode(remote)?;
    let fields = local.as_object().ok_or("Invalid merge record.")?;
    let keys: HashSet<_> = fields
        .keys()
        .chain(base.as_object().ok_or("Invalid merge base.")?.keys())
        .cloned()
        .collect();
    for key in keys {
        if key == "completed_at" && local.get("status").is_some() {
            continue;
        }
        let original = base.get(&key);
        let ours = local.get(&key);
        let theirs = remote.get(&key);
        if ours == original || ours == theirs {
            continue;
        }
        // Counters only advance; neither client can roll back allocated identifiers.
        if key == "next_issue" {
            remote[&key] = Value::from(
                ours.and_then(Value::as_u64)
                    .unwrap_or(0)
                    .max(theirs.and_then(Value::as_u64).unwrap_or(0)),
            );
            continue;
        }
        if theirs != original {
            conflicts.push(format!(
                "{label} · {key}: remote value “{}”",
                preview(&key, theirs)
            ));
        }
        let object = remote.as_object_mut().ok_or("Invalid merge record.")?;
        if let Some(value) = ours {
            object.insert(key, value.clone());
        } else {
            object.remove(&key);
        }
    }
    if local.get("status").is_some() {
        let completion = if remote.get("status") == Some(&Value::String("Done".into())) {
            if local.get("status") == base.get("status") {
                remote.get("completed_at").cloned()
            } else {
                local.get("completed_at").cloned()
            }
        } else {
            None
        };
        let object = remote.as_object_mut().ok_or("Invalid merge record.")?;
        if let Some(value) = completion {
            object.insert("completed_at".into(), value);
        } else {
            object.remove("completed_at");
        }
    }
    serde_json::from_value(remote).map_err(|error| error.to_string())
}

fn records<T: Serialize + DeserializeOwned + Clone + PartialEq>(
    base: &[T],
    local: &[T],
    remote: &[T],
    id: impl Fn(&T) -> u64,
    label: impl Fn(&T) -> String,
    conflicts: &mut Vec<String>,
) -> Result<Vec<T>, String> {
    let index = |items: &[T]| {
        items
            .iter()
            .map(|item| (id(item), item.clone()))
            .collect::<BTreeMap<_, _>>()
    };
    let original = index(base);
    let ours = index(local);
    let theirs = index(remote);
    let mut merged = BTreeMap::new();
    for key in original
        .keys()
        .chain(ours.keys())
        .chain(theirs.keys())
        .copied()
        .collect::<HashSet<_>>()
    {
        let b = original.get(&key);
        let l = ours.get(&key);
        let r = theirs.get(&key);
        let value = if l == b || l == r {
            r.cloned()
        } else if r == b {
            l.cloned()
        } else if let (Some(b), Some(l), Some(r)) = (b, l, r) {
            Some(record(b, l, r, &label(l), conflicts)?)
        } else {
            conflicts.push(format!(
                "Record {key}: concurrent creation or deletion; local choice preserved"
            ));
            l.cloned()
        };
        if let Some(value) = value {
            merged.insert(key, value);
        }
    }
    // Compare relative order of surviving original records, independently of additions/deletions.
    let order = |items: &[T]| {
        items
            .iter()
            .map(&id)
            .filter(|key| original.contains_key(key) && merged.contains_key(key))
            .collect::<Vec<_>>()
    };
    let b = order(base);
    let l = order(local);
    let r = order(remote);
    let primary = if l == b || l == r {
        remote
    } else {
        if r != b {
            conflicts.push("Concurrent record reordering; local order preserved".into());
        }
        local
    };
    let mut result = Vec::with_capacity(merged.len());
    for item in primary.iter().chain(local).chain(remote) {
        if let Some(value) = merged.remove(&id(item)) {
            result.push(value);
        }
    }
    Ok(result)
}

pub(super) fn workspace(
    base: &Workspace,
    local: &Workspace,
    remote: &Workspace,
) -> Result<Merged, String> {
    let mut conflicts = Vec::new();
    let project_keys: BTreeMap<_, _> = remote
        .projects
        .iter()
        .chain(&local.projects)
        .map(|project| (project.id, project.key.as_str()))
        .collect();
    let state = Workspace {
        version: local.version.max(remote.version),
        next_id: local.next_id.max(remote.next_id),
        teamspaces: records(
            &base.teamspaces,
            &local.teamspaces,
            &remote.teamspaces,
            |t| t.id,
            |t| format!("Workspace {}", t.name),
            &mut conflicts,
        )?,
        projects: records(
            &base.projects,
            &local.projects,
            &remote.projects,
            |p| p.id,
            |p| format!("Project {}", p.key),
            &mut conflicts,
        )?,
        issues: records(
            &base.issues,
            &local.issues,
            &remote.issues,
            |i| i.id,
            |i| {
                format!(
                    "Issue {}-{}",
                    project_keys.get(&i.project_id).copied().unwrap_or("?"),
                    i.number
                )
            },
            &mut conflicts,
        )?,
    };
    // Cross-record collisions (including concurrently allocated issue numbers) need manual review.
    state.validate().map_err(|error| {
        format!(
            "409 Conflict: Could not merge concurrent changes: {error}. Local data was preserved."
        )
    })?;
    conflicts.sort();
    Ok(Merged { state, conflicts })
}

pub(super) fn require_clean(conflicts: &[String]) -> Result<(), String> {
    if conflicts.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "409 Conflict: {}. Your draft is preserved. Review these remote values, then Save again to keep or merge your choices. Close and reopen to use the latest saved version.",
            conflicts.join("; ")
        ))
    }
}

// Old pending caches predate the durable ancestor. Preserve both sides' distinct
// records, keep local choices for overlaps, and require explicit review. Guessing
// which side changed would silently discard somebody's work.
pub(super) fn without_base(local: &Workspace, remote: &Workspace) -> Result<Merged, String> {
    let mut local = local.clone();
    for project in &mut local.projects {
        if let Some(other) = remote.projects.iter().find(|other| other.id == project.id) {
            project.next_issue = project.next_issue.max(other.next_issue);
        }
    }
    let mut merged = workspace(&Workspace::empty(), &local, remote)?;
    fn overlaps<T: Serialize + DeserializeOwned>(
        local: &mut [T],
        remote: &[T],
        id: impl Fn(&T) -> u64,
        label: &str,
        conflicts: &mut Vec<String>,
    ) -> Result<(), String> {
        for item in local {
            if let Some(theirs) = remote.iter().find(|other| id(other) == id(item)) {
                let ours = serde_json::to_value(&*item).map_err(|error| error.to_string())?;
                let theirs = serde_json::to_value(theirs).map_err(|error| error.to_string())?;
                let value = record(
                    &serde_json::json!({}),
                    &ours,
                    &theirs,
                    &format!("{label} {}", id(item)),
                    conflicts,
                )?;
                *item = serde_json::from_value(value).map_err(|error| error.to_string())?;
            }
        }
        Ok(())
    }
    overlaps(
        &mut merged.state.teamspaces,
        &remote.teamspaces,
        |t| t.id,
        "Workspace",
        &mut merged.conflicts,
    )?;
    overlaps(
        &mut merged.state.projects,
        &remote.projects,
        |p| p.id,
        "Project",
        &mut merged.conflicts,
    )?;
    overlaps(
        &mut merged.state.issues,
        &remote.issues,
        |i| i.id,
        "Issue",
        &mut merged.conflicts,
    )?;
    merged.conflicts.push("This older cache has no common ancestor. Review all differences, including additions and deletions, before keeping local choices".into());
    merged.state.validate()?;
    Ok(merged)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tackle::model::Status;

    #[test]
    fn independent_issue_and_project_fields_merge_and_equal_edits_are_idempotent() {
        let base = Workspace::demo();
        let mut local = base.clone();
        let mut remote = base.clone();
        local.issues[0].title = "Local title".into();
        remote.issues[0].description = "Agent description".into();
        local.projects[0].name = "Local project".into();
        remote.projects[0].description = "Remote project description".into();
        local.issues[1].label = "Same edit".into();
        remote.issues[1].label = "Same edit".into();
        let merged = workspace(&base, &local, &remote).unwrap();
        assert!(merged.conflicts.is_empty());
        assert_eq!(merged.state.issues[0].title, local.issues[0].title);
        assert_eq!(
            merged.state.issues[0].description,
            remote.issues[0].description
        );
        assert_eq!(merged.state.projects[0].name, local.projects[0].name);
        assert_eq!(
            merged.state.projects[0].description,
            remote.projects[0].description
        );
        assert_eq!(merged.state.issues[1].label, "Same edit");
    }

    #[test]
    fn same_field_edits_keep_local_values_and_expose_remote_values() {
        let base = Workspace::demo();
        let mut local = base.clone();
        let mut remote = base.clone();
        local.issues[0].description = "My unsynced work".into();
        remote.issues[0].description =
            "Agent work with full Markdown and Unicode café ☕\n".repeat(30);
        local.projects[0].name = "My project".into();
        remote.projects[0].name = "Their project".into();
        let merged = workspace(&base, &local, &remote).unwrap();
        assert_eq!(merged.conflicts.len(), 2);
        assert!(
            merged
                .conflicts
                .iter()
                .any(|field| field.contains("Agent work"))
        );
        assert!(
            merged
                .conflicts
                .iter()
                .any(|field| field.contains(&remote.issues[0].description))
        );
        assert_eq!(merged.state.issues[0].description, "My unsynced work");
        assert_eq!(merged.state.projects[0].name, "My project");
        assert!(
            require_clean(&merged.conflicts)
                .unwrap_err()
                .contains("409 Conflict")
        );
    }

    #[test]
    fn status_and_completion_merge_together_and_remote_deletions_do_not_resurrect() {
        let mut base = Workspace::demo();
        base.issues[0].status = Status::Backlog;
        base.issues[0].completed_at = None;
        let mut local = base.clone();
        let mut remote = base.clone();
        local.issues[0].status = Status::InProgress;
        remote.issues[0].status = Status::Done;
        remote.issues[0].completed_at = Some(123);
        let removed = remote.issues.remove(1).id;
        let merged = workspace(&base, &local, &remote).unwrap();
        assert_eq!(merged.state.issues[0].status, Status::InProgress);
        assert_eq!(merged.state.issues[0].completed_at, None);
        assert!(!merged.state.issues.iter().any(|issue| issue.id == removed));
        assert_eq!(merged.conflicts.len(), 1);
    }

    #[test]
    fn legacy_pending_cache_keeps_both_sides_records_and_requires_review() {
        let local = Workspace::demo();
        let mut remote = local.clone();
        remote.issues[0].title = "Remote title".into();
        let mut additional = remote.issues[0].clone();
        additional.title = "Remote-only issue".into();
        let added_id = remote.add_issue(additional).unwrap();
        let merged = without_base(&local, &remote).unwrap();
        assert_eq!(merged.state.issues[0].title, local.issues[0].title);
        assert!(merged.state.issues.iter().any(|issue| issue.id == added_id));
        assert!(
            merged
                .conflicts
                .iter()
                .any(|field| field.contains("Remote title"))
        );
        assert!(
            merged
                .conflicts
                .iter()
                .any(|field| field.contains("no common ancestor"))
        );
    }
}
