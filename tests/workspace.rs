use tackle::{
    model::{Issue, Priority, Status, Workspace},
    storage::Repository,
};

fn issue(project_id: u64, title: &str) -> Issue {
    Issue {
        id: 0,
        project_id,
        number: 0,
        title: title.into(),
        created_at: None,
        completed_at: None,
        description: String::new(),
        pictures: vec![],
        status: Status::Backlog,
        priority: Priority::High,
        assignee: "You".into(),
        label: "Bug".into(),
        starred: false,
        estimate: 0,
        cycle: String::new(),
        subtasks: vec![],
    }
}

#[test]
fn permanent_workspace_purge_removes_history_and_pictures_without_copying_other_workspaces() {
    let dir = std::env::temp_dir().join(format!("tackle-purge-history-{}", std::process::id()));
    let repo = Repository::new(dir.join("workspace.json"));
    let mut state = Workspace::demo();
    let deleted = state.teamspaces[0].id;
    state.issues[0]
        .pictures
        .push(tackle::pictures::Picture::from_rgba(1, 1, &[1, 2, 3, 255]).unwrap());
    let keep = state.add_teamspace("Keep").unwrap();
    state
        .add_project(keep, "Unrelated", "KEEP", "Preserved", 0)
        .unwrap();
    repo.save(&state).unwrap();
    let mixed_backup = repo.save_with_backup(&state).unwrap();
    let mut only_deleted = state.clone();
    only_deleted.delete_teamspace(keep).unwrap();
    let historical = dir.join("backups/workspace-before-delete-old.json");
    Repository::new(&historical).save(&only_deleted).unwrap();
    let before = std::fs::read(&repo.path).unwrap();
    let plan = repo.prepare_purge_teamspace(deleted).unwrap();
    assert_eq!(std::fs::read(&repo.path).unwrap(), before);
    plan.commit().unwrap();
    let mut expected = state;
    expected.delete_teamspace(deleted).unwrap();
    assert_eq!(
        serde_json::to_value(repo.load().unwrap().unwrap()).unwrap(),
        serde_json::to_value(&expected).unwrap()
    );
    assert_eq!(
        serde_json::to_value(Repository::new(mixed_backup).load().unwrap().unwrap()).unwrap(),
        serde_json::to_value(expected).unwrap()
    );
    assert!(!historical.exists());
    assert_eq!(std::fs::read_dir(dir.join("backups")).unwrap().count(), 1);
    assert!(!std::fs::read_dir(&dir).unwrap().any(|entry| {
        entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".tackle-purge-")
    }));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn permanent_purge_preserves_malformed_history_and_concurrent_edits() {
    let dir = std::env::temp_dir().join(format!("tackle-purge-failure-{}", std::process::id()));
    let repo = Repository::new(dir.join("workspace.json"));
    let state = Workspace::demo();
    repo.save(&state).unwrap();
    std::fs::create_dir_all(dir.join("backups")).unwrap();
    let broken = dir.join("backups/workspace-before-delete-broken.json");
    std::fs::write(&broken, "malformed backup").unwrap();
    let original = std::fs::read(&repo.path).unwrap();
    assert!(
        repo.prepare_purge_teamspace(state.teamspaces[0].id)
            .is_err()
    );
    assert_eq!(std::fs::read(&repo.path).unwrap(), original);
    assert_eq!(
        std::fs::read_to_string(&broken).unwrap(),
        "malformed backup"
    );
    std::fs::remove_file(&broken).unwrap();
    let purge = repo
        .prepare_purge_teamspace(state.teamspaces[0].id)
        .unwrap();
    let mut edited = state;
    edited.add_teamspace("Saved elsewhere").unwrap();
    repo.save(&edited).unwrap();
    assert!(purge.commit().is_err());
    assert_eq!(
        serde_json::to_value(repo.load().unwrap().unwrap()).unwrap(),
        serde_json::to_value(edited).unwrap()
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn project_reordering_is_scoped_and_skips_no_ops_between_interleaved_workspaces() {
    let mut state = Workspace::empty();
    let first = state.add_teamspace("First").unwrap();
    let second = state.add_teamspace("Second").unwrap();
    let a = state.add_project(first, "A", "A", "", 0).unwrap();
    let x = state.add_project(second, "X", "X", "", 0).unwrap();
    let b = state.add_project(first, "B", "B", "", 0).unwrap();
    let y = state.add_project(second, "Y", "Y", "", 0).unwrap();
    let c = state.add_project(first, "C", "C", "", 0).unwrap();
    state.add_issue(issue(b, "Stable issue")).unwrap();
    let mut expected = state.clone();
    assert!(!state.move_project(b, a, true).unwrap());
    assert!(!state.move_project(b, c, false).unwrap());
    assert!(!state.move_project(b, b, true).unwrap());
    assert!(state.move_project(b, x, true).is_err());
    assert_eq!(state.projects, expected.projects);
    assert!(state.move_project(a, c, true).unwrap());
    expected.projects.rotate_left(1);
    assert_eq!(state.projects, expected.projects);
    assert_eq!(
        state
            .projects
            .iter()
            .filter(|p| p.teamspace_id == second)
            .map(|p| p.id)
            .collect::<Vec<_>>(),
        [x, y]
    );
    assert_eq!(state.issues, expected.issues);
    state.validate().unwrap();
}

#[test]
fn copying_project_preserves_saved_content_and_numbers_with_fresh_ids() {
    let mut state = Workspace::demo();
    let source = state.projects[0].id;
    let destination = state.add_teamspace("Destination").unwrap();
    state
        .add_project(destination, "Existing", "PLT", "", 0)
        .unwrap();
    let original = state.projects[0].clone();
    let first = state
        .issues
        .iter_mut()
        .find(|issue| issue.project_id == source)
        .unwrap();
    first.created_at = None;
    first.description = "## Notes\n\nPreserve *Markdown*.".into();
    first
        .pictures
        .push(tackle::pictures::Picture::from_rgba(1, 1, &[1, 2, 3, 255]).unwrap());
    first.subtasks.push(tackle::model::Subtask {
        text: "Copied task".into(),
        done: true,
    });
    state.version = 5;
    let before = state.clone();
    assert!(state.copy_project(source, destination, "plt").is_err());
    assert!(
        state
            .copy_project(source, original.teamspace_id, "DUP")
            .is_err()
    );
    assert_eq!(
        serde_json::to_value(&state).unwrap(),
        serde_json::to_value(&before).unwrap()
    );

    let copy = state.copy_project(source, destination, " dup ").unwrap();
    state.validate().unwrap();
    let mut expected = original;
    expected.id = copy;
    expected.teamspace_id = destination;
    expected.key = "DUP".into();
    assert_eq!(state.projects.last(), Some(&expected));
    assert_eq!(&state.projects[..before.projects.len()], &before.projects);
    assert_eq!(&state.issues[..before.issues.len()], &before.issues);
    let expected_issues: Vec<_> = before
        .issues
        .into_iter()
        .filter(|issue| issue.project_id == source)
        .zip(copy + 1..)
        .map(|(mut issue, id)| {
            issue.id = id;
            issue.project_id = copy;
            issue
        })
        .collect();
    assert_eq!(
        &state.issues[state.issues.len() - expected_issues.len()..],
        expected_issues
    );
}

#[test]
fn editing_project_details_preserves_identity_issues_and_numbering() {
    let mut state = Workspace::demo();
    let original = state.projects[0].clone();
    let mut expected = serde_json::to_value(&state).unwrap();
    assert!(
        state
            .update_project_details(original.id, "  ", "REN", "Changed", 4)
            .is_err()
    );
    assert!(
        state
            .update_project_details(u64::MAX, "Unknown", "REN", "Changed", 4)
            .is_err()
    );
    for invalid_key in ["web", "invalid!", ""] {
        assert!(
            state
                .update_project_details(original.id, "Changed", invalid_key, "Changed", 4)
                .is_err()
        );
    }
    assert_eq!(serde_json::to_value(&state).unwrap(), expected);
    state
        .update_project_details(
            original.id,
            "  Renamed platform  ",
            "  ren  ",
            "  New context\n\nMore detail.  ",
            4,
        )
        .unwrap();
    expected["projects"][0]["name"] = "Renamed platform".into();
    expected["projects"][0]["key"] = "REN".into();
    expected["projects"][0]["description"] = "New context\n\nMore detail.".into();
    expected["projects"][0]["color"] = 4.into();
    assert_eq!(serde_json::to_value(&state).unwrap(), expected);
    state.validate().unwrap();
    let next = state.add_issue(issue(original.id, "Next issue")).unwrap();
    assert_eq!(
        state
            .issues
            .iter()
            .find(|issue| issue.id == next)
            .unwrap()
            .number,
        original.next_issue
    );
    let restored: Workspace =
        serde_json::from_value(serde_json::to_value(&state).unwrap()).unwrap();
    restored.validate().unwrap();
    assert_eq!(restored.projects[0].name, "Renamed platform");
    assert_eq!(restored.projects[0].key, "REN");

    let mut legacy = restored;
    legacy.projects[0].key = "long-legacy-prefix".into();
    legacy.projects[0].color = 7;
    legacy.validate().unwrap();
    legacy
        .update_project_details(
            original.id,
            "Updated legacy",
            "long-legacy-prefix",
            "Notes",
            7,
        )
        .unwrap();
    assert_eq!(legacy.projects[0].key, "long-legacy-prefix");
    assert_eq!(legacy.projects[0].color, 7);
}

#[test]
fn teamspaces_isolate_projects_and_project_keys() {
    let mut s = Workspace::empty();
    let a = s.add_teamspace("  Design  ").unwrap();
    let b = s.add_teamspace("Engineering").unwrap();
    assert!(s.add_teamspace("design").is_err());
    assert!(s.add_teamspace("  ").is_err());
    let p = s.add_project(a, "Website", "web", "", 0).unwrap();
    assert_eq!(s.projects[0].key, "WEB");
    assert!(s.add_project(a, "Duplicate", "WEB", "", 0).is_err());
    assert!(s.add_project(b, "Other website", "WEB", "", 0).is_ok());
    assert!(s.add_project(999, "Orphan", "BAD", "", 0).is_err());
    assert!(s.add_project(a, "Bad key", "a-b", "", 0).is_err());
    assert!(s.add_issue(issue(p, " ")).is_err());
    s.validate().unwrap();
}

#[test]
fn issue_numbers_are_per_project_and_never_reused_after_deletion() {
    let mut s = Workspace::empty();
    let t = s.add_teamspace("Team").unwrap();
    let p = s.add_project(t, "Platform", "PLT", "", 0).unwrap();
    let q = s.add_project(t, "Mobile", "MOB", "", 1).unwrap();
    let first = s.add_issue(issue(p, "First")).unwrap();
    s.add_issue(issue(q, "Other project")).unwrap();
    s.issues.retain(|i| i.id != first);
    s.add_issue(issue(p, "Next")).unwrap();
    assert_eq!(s.issues[0].number, 1);
    assert_eq!(s.issues[1].number, 2);
    let mut edited = s.issues[1].clone();
    edited.status = Status::Done;
    edited.project_id = q;
    edited.number = 999;
    s.update_issue(edited).unwrap();
    assert_eq!(s.issues[1].project_id, p);
    assert_eq!(s.issues[1].number, 2);
    assert_eq!(s.issues[1].status, Status::Done);
    s.validate().unwrap();
}

#[test]
fn disk_roundtrip_and_invalid_state_does_not_replace_saved_data() {
    let dir = std::env::temp_dir().join(format!(
        "tackle-test-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let repo = Repository::new(dir.join("workspace.json"));
    let state = Workspace::demo();
    assert!(repo.load().unwrap().is_none());
    repo.save(&state).unwrap();
    let loaded = repo.load().unwrap().unwrap();
    assert_eq!(loaded.issues.len(), 11);
    assert_eq!(loaded.teamspaces[0].name, "Studio");
    let before = std::fs::read(&repo.path).unwrap();
    let mut broken = state.clone();
    broken.issues[0].project_id = 99999;
    assert!(repo.save(&broken).is_err());
    assert_eq!(std::fs::read(&repo.path).unwrap(), before);
    std::fs::write(&repo.path, b"{broken").unwrap();
    assert!(repo.load().is_err());
    assert_eq!(std::fs::read(&repo.path).unwrap(), b"{broken");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn schema_and_duplicate_identifiers_are_rejected() {
    let mut state = Workspace::demo();
    state.version = 7;
    assert!(state.validate().is_err());
    state.version = 5;
    state.issues[0].id = state.projects[0].id;
    assert!(state.validate().is_err());
}

#[test]
fn legacy_todo_issues_become_backlog_without_losing_issue_data() {
    let dir = std::env::temp_dir().join(format!("tackle-legacy-status-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let repo = Repository::new(dir.join("workspace.json"));
    let expected = Workspace::demo();
    let mut legacy = serde_json::to_value(&expected).unwrap();
    for index in [2, 3, 4, 10] {
        legacy["issues"][index]["status"] = "Todo".into();
    }
    std::fs::write(&repo.path, serde_json::to_vec(&legacy).unwrap()).unwrap();
    let loaded = repo.load().unwrap().unwrap();
    assert_eq!(
        serde_json::to_value(&loaded).unwrap(),
        serde_json::to_value(&expected).unwrap()
    );
    assert_eq!(Status::default(), Status::Backlog);
    assert_eq!(
        Status::ALL,
        [
            Status::Backlog,
            Status::InProgress,
            Status::InReview,
            Status::Done
        ]
    );
    repo.save(&loaded).unwrap();
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&repo.path).unwrap()).unwrap();
    assert!(
        saved["issues"]
            .as_array()
            .unwrap()
            .iter()
            .all(|issue| issue["status"] != "Todo")
    );
    assert_eq!(
        repo.load().unwrap().unwrap().issues.len(),
        expected.issues.len()
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn card_order_moves_persist_without_changing_issue_identity_or_hidden_cards() {
    let mut state = Workspace::demo();
    let original = state.clone();
    let dragged = state.issues[2].clone();
    let first = state.issues[0].id;
    assert!(
        state
            .move_issue(dragged.id, Status::Backlog, Some(first))
            .unwrap()
    );
    assert_eq!(state.issues[0].id, dragged.id);
    assert!(
        !state
            .move_issue(dragged.id, Status::Backlog, Some(first))
            .unwrap()
    );
    assert!(
        state
            .move_issue(dragged.id, Status::InProgress, None)
            .unwrap()
    );
    let active: Vec<_> = state
        .issues
        .iter()
        .filter(|i| i.status == Status::InProgress)
        .map(|i| i.id)
        .collect();
    assert_eq!(active.last(), Some(&dragged.id));
    assert!(
        state
            .move_issue(dragged.id, Status::InProgress, Some(active[0]))
            .unwrap()
    );
    let moved = state.issues.iter().find(|i| i.id == dragged.id).unwrap();
    assert_eq!(moved.number, dragged.number);
    assert_eq!(moved.project_id, dragged.project_id);
    for issue in original.issues.iter().filter(|i| i.id != dragged.id) {
        assert_eq!(
            serde_json::to_value(state.issues.iter().find(|i| i.id == issue.id).unwrap()).unwrap(),
            serde_json::to_value(issue).unwrap()
        );
    }
    let before = serde_json::to_value(&state).unwrap();
    assert!(
        state
            .move_issue(dragged.id, Status::Done, Some(first))
            .is_err()
    );
    assert!(
        state
            .move_issue(dragged.id, Status::Done, Some(99999))
            .is_err()
    );
    assert_eq!(serde_json::to_value(&state).unwrap(), before);
    let dir = std::env::temp_dir().join(format!("tackle-order-{}", std::process::id()));
    let repo = Repository::new(dir.join("workspace.json"));
    repo.save(&state).unwrap();
    assert_eq!(
        serde_json::to_value(repo.load().unwrap().unwrap()).unwrap(),
        before
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn pictures_roundtrip_with_workspace_and_upgrade_without_losing_existing_records() {
    use tackle::pictures::Picture;
    let mut state = Workspace::demo();
    let original = state.clone();
    let rgba = [255, 0, 0, 255, 0, 255, 0, 128];
    let picture = Picture::from_rgba(2, 1, &rgba).unwrap();
    assert_eq!(picture.rgba().unwrap(), rgba);
    let mut edited = state.issues[0].clone();
    edited.pictures.push(picture);
    state.update_issue(edited).unwrap();
    assert_eq!(state.version, 5);
    let dir = std::env::temp_dir().join(format!("tackle-pictures-{}", std::process::id()));
    let repo = Repository::new(dir.join("workspace.json"));
    repo.save(&state).unwrap();
    let mut loaded = repo.load().unwrap().unwrap();
    assert_eq!(loaded.issues[0].pictures[0].rgba().unwrap(), rgba);
    for i in 0..original.issues.len() {
        let mut actual = loaded.issues[i].clone();
        actual.pictures.clear();
        assert_eq!(
            serde_json::to_value(actual).unwrap(),
            serde_json::to_value(&original.issues[i]).unwrap()
        );
    }
    let saved = std::fs::read(&repo.path).unwrap();
    let mut invalid = loaded.clone();
    invalid.issues[0].pictures[0].width = 99999;
    assert!(repo.save(&invalid).is_err());
    assert_eq!(std::fs::read(&repo.path).unwrap(), saved);
    invalid.issues[0].pictures[0].width = 2;
    invalid.issues[0].pictures[0].png_base64 = "broken".into();
    assert!(repo.save(&invalid).is_err());
    assert_eq!(std::fs::read(&repo.path).unwrap(), saved);
    loaded.issues[0].pictures.clear();
    repo.save(&loaded).unwrap();
    assert!(repo.load().unwrap().unwrap().issues[0].pictures.is_empty());
    assert!(Picture::from_rgba(0, 1, &[]).is_err());
    assert!(Picture::from_rgba(8193, 1, &[]).is_err());
    assert!(Picture::from_rgba(2, 1, &[0; 3]).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn creation_time_is_assigned_once_and_survives_edits_moves_and_reload() {
    use std::time::{SystemTime, UNIX_EPOCH};
    let mut state = Workspace::demo();
    let project = state.projects[0].id;
    let begin = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let mut draft = issue(project, "Timestamped issue");
    draft.created_at = Some(1);
    let id = state.add_issue(draft).unwrap();
    let mut edited = state.issues.iter().find(|i| i.id == id).unwrap().clone();
    let created = edited.created_at.unwrap();
    let end = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    assert!(created >= begin && created <= end);
    edited.title = "Edited title".into();
    edited.created_at = Some(99);
    state.update_issue(edited).unwrap();
    state.move_issue(id, Status::Done, None).unwrap();
    assert_eq!(
        state.issues.iter().find(|i| i.id == id).unwrap().created_at,
        Some(created)
    );
    let dir = std::env::temp_dir().join(format!("tackle-created-{}", std::process::id()));
    let repo = Repository::new(dir.join("workspace.json"));
    repo.save(&state).unwrap();
    let loaded = repo.load().unwrap().unwrap();
    assert_eq!(
        loaded
            .issues
            .iter()
            .find(|i| i.id == id)
            .unwrap()
            .created_at,
        Some(created)
    );
    assert_eq!(loaded.version, 5);
    let saved = std::fs::read(&repo.path).unwrap();
    let mut broken = loaded.clone();
    broken.issues[0].created_at = Some(-1);
    assert!(repo.save(&broken).is_err());
    broken.issues[0].created_at = Some(i64::MAX);
    assert!(repo.save(&broken).is_err());
    assert_eq!(std::fs::read(&repo.path).unwrap(), saved);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn legacy_workspace_dates_remain_unknown_and_pictures_are_preserved() {
    for version in [1, 2] {
        let mut original = Workspace::demo();
        if version == 2 {
            original.issues[0]
                .pictures
                .push(tackle::pictures::Picture::from_rgba(1, 1, &[255, 0, 0, 255]).unwrap());
        }
        let mut legacy = serde_json::to_value(&original).unwrap();
        for issue in legacy["issues"].as_array_mut().unwrap() {
            let object = issue.as_object_mut().unwrap();
            for key in ["starred", "estimate", "cycle", "subtasks"] {
                object.remove(key);
            }
        }
        legacy["version"] = version.into();
        for issue in legacy["issues"].as_array_mut().unwrap() {
            issue.as_object_mut().unwrap().remove("created_at");
            issue.as_object_mut().unwrap().remove("completed_at");
        }
        let mut state: Workspace = serde_json::from_value(legacy.clone()).unwrap();
        state.validate().unwrap();
        assert!(state.issues.iter().all(|i| i.created_at.is_none()));
        let mut draft = state.issues[0].clone();
        draft.created_at = Some(0);
        state.update_issue(draft).unwrap();
        assert_eq!(serde_json::to_value(&state).unwrap(), legacy);
        let project = state.projects[0].id;
        let id = state.add_issue(issue(project, "A new issue")).unwrap();
        assert_eq!(state.version, 4);
        assert!(
            state
                .issues
                .iter()
                .find(|i| i.id == id)
                .unwrap()
                .created_at
                .is_some()
        );
        assert!(
            state
                .issues
                .iter()
                .filter(|i| i.id != id)
                .all(|i| i.created_at.is_none())
        );
        state.validate().unwrap();
        assert_eq!(
            state.issues[0].pictures.len(),
            if version == 2 { 1 } else { 0 }
        );
    }
}

#[test]
fn deleting_workspace_cascades_only_its_own_projects_issues_and_pictures() {
    let mut state = Workspace::demo();
    let deleting = state.teamspaces[0].id;
    let keep = state.add_teamspace("Keep workspace").unwrap();
    let project = state
        .add_project(keep, "Keep project", "KEEP", "", 0)
        .unwrap();
    let mut draft = issue(project, "Keep issue");
    draft
        .pictures
        .push(tackle::pictures::Picture::from_rgba(1, 1, &[255, 0, 0, 255]).unwrap());
    let id = state.add_issue(draft).unwrap();
    let preserved =
        serde_json::to_value(state.issues.iter().find(|i| i.id == id).unwrap()).unwrap();
    let next = state.next_id;
    let before = serde_json::to_value(&state).unwrap();
    assert!(state.delete_teamspace(999999).is_err());
    assert_eq!(serde_json::to_value(&state).unwrap(), before);
    state.delete_teamspace(deleting).unwrap();
    state.validate().unwrap();
    assert_eq!(state.teamspaces.len(), 1);
    assert_eq!(state.teamspaces[0].id, keep);
    assert_eq!(state.projects.len(), 1);
    assert_eq!(state.projects[0].id, project);
    assert_eq!(state.issues.len(), 1);
    assert_eq!(serde_json::to_value(&state.issues[0]).unwrap(), preserved);
    assert_eq!(state.next_id, next);
    state.delete_teamspace(keep).unwrap();
    state.validate().unwrap();
    assert!(state.teamspaces.is_empty() && state.projects.is_empty() && state.issues.is_empty());
    assert_eq!(state.next_id, next);
}

#[test]
fn deleting_project_preserves_its_workspace_other_projects_and_issue_data() {
    let mut state = Workspace::demo();
    let deleting = state.projects[0].id;
    let team = state.teamspaces[0].id;
    let keep = state.projects[1].id;
    state
        .issues
        .iter_mut()
        .find(|i| i.project_id == keep)
        .unwrap()
        .pictures
        .push(tackle::pictures::Picture::from_rgba(1, 1, &[255, 0, 0, 255]).unwrap());
    let other = state.add_teamspace("Other team").unwrap();
    let project = state
        .add_project(other, "Other project", "OTH", "", 0)
        .unwrap();
    state
        .add_issue(issue(project, "Keep other workspace issue"))
        .unwrap();
    let expected_projects: Vec<_> = state
        .projects
        .iter()
        .filter(|p| p.id != deleting)
        .map(|p| serde_json::to_value(p).unwrap())
        .collect();
    let expected_issues: Vec<_> = state
        .issues
        .iter()
        .filter(|i| i.project_id != deleting)
        .map(|i| serde_json::to_value(i).unwrap())
        .collect();
    let before = serde_json::to_value(&state).unwrap();
    assert!(state.delete_project(999999).is_err());
    assert_eq!(serde_json::to_value(&state).unwrap(), before);
    let next = state.next_id;
    state.delete_project(deleting).unwrap();
    state.validate().unwrap();
    assert_eq!(
        state
            .projects
            .iter()
            .map(|p| serde_json::to_value(p).unwrap())
            .collect::<Vec<_>>(),
        expected_projects
    );
    assert_eq!(
        state
            .issues
            .iter()
            .map(|i| serde_json::to_value(i).unwrap())
            .collect::<Vec<_>>(),
        expected_issues
    );
    assert!(state.teamspaces.iter().any(|t| t.id == team));
    assert_eq!(state.next_id, next);
    let remaining: Vec<_> = state
        .projects
        .iter()
        .filter(|p| p.teamspace_id == team)
        .map(|p| p.id)
        .collect();
    for id in remaining {
        state.delete_project(id).unwrap();
    }
    assert!(state.teamspaces.iter().any(|t| t.id == team));
    state.validate().unwrap();
}

#[test]
fn today_uses_local_calendar_boundaries_and_carries_active_work_forward() {
    use chrono::{FixedOffset, TimeZone};
    let zone = FixedOffset::east_opt(5 * 3600 + 30 * 60).unwrap();
    let now = zone.with_ymd_and_hms(2026, 10, 28, 0, 15, 0).unwrap();
    let midnight = zone
        .with_ymd_and_hms(2026, 10, 28, 0, 0, 0)
        .unwrap()
        .timestamp();
    let mut issue = Workspace::demo().issues[0].clone();
    issue.created_at = Some(midnight - 20 * 86400);
    issue.status = Status::InProgress;
    assert!(issue.is_in_today(&now));
    issue.status = Status::InReview;
    assert!(issue.is_in_today(&now));
    issue.status = Status::Backlog;
    assert!(!issue.is_in_today(&now));
    issue.status = Status::Done;
    for (completed, expected) in [
        (None, false),
        (Some(midnight - 1), false),
        (Some(midnight), true),
        (Some(midnight + 86399), true),
        (Some(midnight + 86400), false),
    ] {
        issue.completed_at = completed;
        assert_eq!(issue.is_in_today(&now), expected, "{completed:?}");
    }
    let west = FixedOffset::west_opt(7 * 3600).unwrap();
    let now = west.with_ymd_and_hms(2026, 10, 27, 23, 30, 0).unwrap();
    issue.completed_at = Some(now.timestamp());
    assert!(issue.is_in_today(&now));
}

#[test]
fn completion_times_follow_status_changes_without_being_reset_by_reorders_or_edits() {
    let mut state = Workspace::demo();
    let id = state.issues[0].id;
    assert!(state.issues[0].completed_at.is_none());
    state.move_issue(id, Status::Done, None).unwrap();
    let completion = state
        .issues
        .iter()
        .find(|i| i.id == id)
        .unwrap()
        .completed_at
        .unwrap();
    let mut edit = state.issues.iter().find(|i| i.id == id).unwrap().clone();
    edit.title = "Edited after completion".into();
    edit.completed_at = Some(0);
    state.update_issue(edit).unwrap();
    assert_eq!(
        state
            .issues
            .iter()
            .find(|i| i.id == id)
            .unwrap()
            .completed_at,
        Some(completion)
    );
    let before = state
        .issues
        .iter()
        .find(|i| i.status == Status::Done && i.id != id)
        .unwrap()
        .id;
    state.move_issue(id, Status::Done, Some(before)).unwrap();
    assert_eq!(
        state
            .issues
            .iter()
            .find(|i| i.id == id)
            .unwrap()
            .completed_at,
        Some(completion)
    );
    state.move_issue(id, Status::InReview, None).unwrap();
    assert!(
        state
            .issues
            .iter()
            .find(|i| i.id == id)
            .unwrap()
            .completed_at
            .is_none()
    );
    let mut edit = state.issues.iter().find(|i| i.id == id).unwrap().clone();
    edit.status = Status::Done;
    state.update_issue(edit).unwrap();
    assert!(
        state
            .issues
            .iter()
            .find(|i| i.id == id)
            .unwrap()
            .completed_at
            .unwrap()
            >= completion
    );
    let dir = std::env::temp_dir().join(format!("tackle-today-{}", std::process::id()));
    let repo = Repository::new(dir.join("workspace.json"));
    repo.save(&state).unwrap();
    assert_eq!(
        serde_json::to_value(repo.load().unwrap().unwrap()).unwrap(),
        serde_json::to_value(&state).unwrap()
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn legacy_done_issues_do_not_get_invented_completion_dates() {
    let mut value = serde_json::to_value(Workspace::demo()).unwrap();
    for issue in value["issues"].as_array_mut().unwrap() {
        let object = issue.as_object_mut().unwrap();
        for key in ["starred", "estimate", "cycle", "subtasks"] {
            object.remove(key);
        }
    }
    value["version"] = 3.into();
    for issue in value["issues"].as_array_mut().unwrap() {
        issue.as_object_mut().unwrap().remove("completed_at");
    }
    let mut loaded: Workspace = serde_json::from_value(value.clone()).unwrap();
    loaded.validate().unwrap();
    assert_eq!(serde_json::to_value(&loaded).unwrap(), value);
    let mut done = loaded
        .issues
        .iter()
        .find(|i| i.status == Status::Done)
        .unwrap()
        .clone();
    assert!(!done.is_in_today(&chrono::Local::now()));
    done.description = "More context".into();
    loaded.update_issue(done.clone()).unwrap();
    assert!(
        loaded
            .issues
            .iter()
            .find(|i| i.id == done.id)
            .unwrap()
            .completed_at
            .is_none()
    );
    loaded
        .move_issue(done.id, Status::InProgress, None)
        .unwrap();
    loaded.move_issue(done.id, Status::Done, None).unwrap();
    assert!(
        loaded
            .issues
            .iter()
            .find(|i| i.id == done.id)
            .unwrap()
            .is_in_today(&chrono::Local::now())
    );
    assert_eq!(loaded.version, 4);
    loaded.validate().unwrap();
}

#[test]
fn detailed_issue_metadata_roundtrips_and_preserves_identity() {
    use tackle::model::Subtask;
    let mut state = Workspace::empty();
    let team = state.add_teamspace("Local").unwrap();
    let project = state.add_project(team, "App", "APP", "", 0).unwrap();
    let id = state
        .add_issue(issue(project, "Ship the redesigned editor"))
        .unwrap();
    assert_eq!(state.version, 4);
    let mut draft = state.issues[0].clone();
    let created = draft.created_at;
    draft.starred = true;
    draft.estimate = 8;
    draft.cycle = "Cycle 2".into();
    draft.subtasks = vec![
        Subtask {
            text: "Verify keyboard controls".into(),
            done: false,
        },
        Subtask {
            text: "Compare reference screenshots".into(),
            done: true,
        },
    ];
    state.update_issue(draft).unwrap();
    assert_eq!(state.version, 5);
    let dir = std::env::temp_dir().join(format!("tackle-issue-details-{}", std::process::id()));
    let repo = Repository::new(dir.join("workspace.json"));
    repo.save(&state).unwrap();
    let mut loaded = repo.load().unwrap().unwrap();
    let mut edited = loaded.issues[0].clone();
    assert!(edited.starred);
    assert_eq!(edited.estimate, 8);
    assert_eq!(edited.cycle, "Cycle 2");
    assert!(!edited.subtasks[0].done);
    assert!(edited.subtasks[1].done);
    edited.subtasks[0].done = true;
    edited.starred = false;
    loaded.update_issue(edited).unwrap();
    repo.save(&loaded).unwrap();
    let saved = repo.load().unwrap().unwrap();
    assert!(saved.issues[0].subtasks.iter().all(|t| t.done));
    assert!(!saved.issues[0].starred);
    assert_eq!(saved.issues[0].id, id);
    assert_eq!(saved.issues[0].number, 1);
    assert_eq!(saved.issues[0].created_at, created);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn version_four_issues_load_without_inventing_detail_metadata() {
    let mut legacy = serde_json::to_value(Workspace::demo()).unwrap();
    legacy["version"] = 4.into();
    for item in legacy["issues"].as_array_mut().unwrap() {
        for key in ["starred", "estimate", "cycle", "subtasks"] {
            item.as_object_mut().unwrap().remove(key);
        }
    }
    let mut state: Workspace = serde_json::from_value(legacy.clone()).unwrap();
    state.validate().unwrap();
    assert!(
        state
            .issues
            .iter()
            .all(|i| !i.starred && i.estimate == 0 && i.cycle.is_empty() && i.subtasks.is_empty())
    );
    assert_eq!(serde_json::to_value(&state).unwrap(), legacy);
    let mut edited = state.issues[0].clone();
    edited.starred = true;
    state.update_issue(edited).unwrap();
    assert_eq!(state.version, 5);
    state.validate().unwrap();
}

#[test]
fn validation_resolves_links_by_record_type_and_preserves_error_order() {
    let state = Workspace::demo();
    let mut shuffled = state.clone();
    shuffled.teamspaces.reverse();
    shuffled.projects.reverse();
    shuffled.validate().unwrap();

    let mut missing_team = state.clone();
    missing_team.projects[0].teamspace_id = state.issues[0].id;
    assert_eq!(
        missing_team.validate().unwrap_err(),
        "A project is missing its teamspace."
    );

    let mut missing_project = state.clone();
    missing_project.issues[0].project_id = state.teamspaces[0].id;
    assert_eq!(
        missing_project.validate().unwrap_err(),
        "An issue is missing its project."
    );

    // Invalid IDs are rejected before relationships, as in existing workspace files.
    missing_team.projects[0].id = state.issues[0].id;
    assert_eq!(
        missing_team.validate().unwrap_err(),
        "Invalid or duplicate record identifier."
    );
}

#[test]
fn project_counts_follow_status_changes_and_preserve_project_identity() {
    let mut state = Workspace::empty();
    let team = state.add_teamspace("Team").unwrap();
    let other = state.add_teamspace("Other").unwrap();
    let project = state.add_project(team, "Project", "PROJ", "", 0).unwrap();
    let empty = state.add_project(team, "Empty", "EMPTY", "", 0).unwrap();
    let foreign = state.add_project(other, "Foreign", "OTHER", "", 0).unwrap();
    let mut ids = Vec::new();
    for status in Status::ALL {
        let mut draft = issue(project, status.label());
        draft.status = status;
        ids.push(state.add_issue(draft).unwrap());
    }
    state.add_issue(issue(foreign, "Other workspace")).unwrap();
    let counts = state.issue_counts_by_project();
    assert_eq!(
        (
            counts[&project].total,
            counts[&project].done,
            counts[&project].active
        ),
        (4, 1, 2)
    );
    assert_eq!(counts[&foreign].total, 1);
    assert!(!counts.contains_key(&empty));
    state.move_issue(ids[0], Status::Done, None).unwrap();
    let counts = state.issue_counts_by_project();
    assert_eq!(
        (
            counts[&project].total,
            counts[&project].done,
            counts[&project].active
        ),
        (4, 2, 2)
    );
    let mut moved = state
        .issues
        .iter()
        .find(|issue| issue.id == ids[1])
        .unwrap()
        .clone();
    moved.project_id = foreign; // Editing preserves the issue's original project.
    moved.status = Status::Backlog;
    state.update_issue(moved).unwrap();
    let counts = state.issue_counts_by_project();
    assert_eq!((counts[&project].total, counts[&project].active), (4, 1));
    assert_eq!((counts[&foreign].total, counts[&foreign].active), (1, 0));
    state.delete_project(project).unwrap();
    assert!(!state.issue_counts_by_project().contains_key(&project));
    state.validate().unwrap();
}

fn day(text: &str) -> chrono::NaiveDate {
    chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap()
}

fn temporary_repository(name: &str) -> (std::path::PathBuf, Repository) {
    let dir = std::env::temp_dir().join(format!("tackle-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let repo = Repository::new(dir.join("workspace.json"));
    (dir, repo)
}

#[test]
fn cycle_records_upgrade_to_version_six_and_roundtrip_byte_identically() {
    let mut state = Workspace::demo();
    let team = state.teamspaces[0].id;
    let next = state.next_id;
    let id = state
        .add_cycle(team, " Cycle 14 ", day("2026-11-23"), day("2026-12-06"))
        .unwrap();
    assert_eq!((id, state.version), (next, 6));
    assert_eq!(state.teamspaces[0].cycles[0].name, "Cycle 14");
    let (dir, repo) = temporary_repository("cycles-v6");
    repo.save(&state).unwrap();
    let saved = std::fs::read(&repo.path).unwrap();
    let text = String::from_utf8(saved.clone()).unwrap();
    assert!(text.contains(r#""start": "2026-11-23""#), "{text}");
    let loaded = repo.load().unwrap().unwrap();
    assert_eq!(loaded, state);
    repo.save(&loaded).unwrap();
    assert_eq!(std::fs::read(&repo.path).unwrap(), saved);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn version_five_free_text_cycles_load_and_save_unchanged() {
    let legacy = Workspace::demo();
    assert_eq!(legacy.version, 5);
    let (dir, repo) = temporary_repository("cycles-v5");
    repo.save(&legacy).unwrap();
    let saved = std::fs::read(&repo.path).unwrap();
    assert!(!String::from_utf8_lossy(&saved).contains("\"cycles\""));
    let mut loaded = repo.load().unwrap().unwrap();
    // Issue cycle text with no matching cycle record stays exactly as saved.
    assert!(loaded.issues.iter().all(|i| i.cycle == "Cycle 14 · Active"));
    let mut edited = loaded.issues[0].clone();
    edited.title = "Explore keyboard-first navigation patterns".into();
    loaded.update_issue(edited).unwrap();
    assert_eq!(loaded.version, 5);
    repo.save(&loaded).unwrap();
    let reloaded = repo.load().unwrap().unwrap();
    assert_eq!(reloaded.version, 5);
    assert_eq!(
        reloaded.issues.iter().map(|i| &i.cycle).collect::<Vec<_>>(),
        legacy.issues.iter().map(|i| &i.cycle).collect::<Vec<_>>()
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn invalid_cycle_records_fail_validation_without_changing_saved_data() {
    let mut state = Workspace::demo();
    let team = state.teamspaces[0].id;
    state
        .add_cycle(team, "Cycle 1", day("2026-11-02"), day("2026-11-15"))
        .unwrap();
    let before = state.clone();
    for (name, start, end) in [
        ("cycle 1", "2026-12-01", "2026-12-14"),
        ("  ", "2026-12-01", "2026-12-14"),
        ("Cycle 2", "2026-12-14", "2026-12-01"),
    ] {
        assert!(state.add_cycle(team, name, day(start), day(end)).is_err());
        assert_eq!(state, before);
    }
    let (dir, repo) = temporary_repository("cycles-invalid");
    repo.save(&state).unwrap();
    let saved = std::fs::read(&repo.path).unwrap();
    let value: serde_json::Value = serde_json::from_slice(&saved).unwrap();
    let original = value["teamspaces"][0]["cycles"][0].clone();
    let cases = [
        ("name", serde_json::json!("")),
        ("end", serde_json::json!("2026-11-01")),
        ("start", serde_json::json!("2026-11-31")),
    ];
    for (field, bad) in cases {
        let mut broken = value.clone();
        broken["teamspaces"][0]["cycles"][0] = original.clone();
        broken["teamspaces"][0]["cycles"][0][field] = bad;
        let bytes = serde_json::to_vec(&broken).unwrap();
        std::fs::write(&repo.path, &bytes).unwrap();
        assert!(repo.load().is_err(), "{field}");
        assert_eq!(std::fs::read(&repo.path).unwrap(), bytes);
    }
    let mut duplicate = value.clone();
    let mut copy = original.clone();
    copy["id"] = state.next_id.into();
    duplicate["next_id"] = (state.next_id + 1).into();
    copy["name"] = "CYCLE 1".into();
    duplicate["teamspaces"][0]["cycles"]
        .as_array_mut()
        .unwrap()
        .push(copy);
    assert!(
        serde_json::from_value::<Workspace>(duplicate)
            .unwrap()
            .validate()
            .is_err()
    );
    let mut legacy = value.clone();
    legacy["version"] = 5.into();
    let error = serde_json::from_value::<Workspace>(legacy)
        .unwrap()
        .validate()
        .unwrap_err();
    assert!(error.contains("format 6"), "{error}");
    let mut reused = value;
    reused["teamspaces"][0]["cycles"][0]["id"] = team.into();
    assert!(
        serde_json::from_value::<Workspace>(reused)
            .unwrap()
            .validate()
            .is_err()
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn replacing_cycles_renames_and_clears_only_matching_issues_in_the_teamspace() {
    use tackle::model::CycleDraft;
    let mut state = Workspace::empty();
    let team = state.add_teamspace("Studio").unwrap();
    let other = state.add_teamspace("Other").unwrap();
    let project = state.add_project(team, "App", "APP", "", 0).unwrap();
    let outside = state.add_project(other, "Ops", "OPS", "", 0).unwrap();
    for (project, title, cycle) in [
        (project, "Renamed", "Cycle 1"),
        (project, "Deleted", "Cycle 2"),
        (project, "Free text", "Someday"),
        (outside, "Other teamspace", "Cycle 1"),
    ] {
        let mut draft = issue(project, title);
        draft.cycle = cycle.into();
        state.add_issue(draft).unwrap();
    }
    let draft = |id, name: &str, start, end| CycleDraft {
        id,
        name: name.into(),
        start: day(start),
        end: day(end),
    };
    state
        .set_cycles(
            team,
            vec![
                draft(None, "Cycle 1", "2026-11-02", "2026-11-15"),
                draft(None, "Cycle 2", "2026-11-16", "2026-11-29"),
            ],
        )
        .unwrap();
    assert_eq!(state.version, 6);
    let ids: Vec<_> = state.teamspaces[0].cycles.iter().map(|c| c.id).collect();
    assert_eq!(state.issues_in_cycle(team, "Cycle 1"), 1);
    let before = state.clone();
    // An invalid replacement leaves the workspace untouched.
    assert!(
        state
            .set_cycles(
                team,
                vec![
                    draft(Some(ids[0]), "Cycle 2", "2026-11-02", "2026-11-15"),
                    draft(Some(ids[1]), "cycle 2", "2026-11-16", "2026-11-29"),
                ],
            )
            .is_err()
    );
    assert!(
        state
            .set_cycles(
                team,
                vec![draft(Some(9999), "Lost", "2026-11-02", "2026-11-15")]
            )
            .is_err()
    );
    assert_eq!(state, before);
    state
        .set_cycles(
            team,
            vec![
                draft(Some(ids[0]), "Sprint 1", "2026-11-02", "2026-11-16"),
                draft(None, "Sprint 3", "2026-11-30", "2026-12-13"),
            ],
        )
        .unwrap();
    let cycles = &state.teamspaces[0].cycles;
    assert_eq!((cycles[0].id, cycles[0].end), (ids[0], day("2026-11-16")));
    assert!(cycles[1].id > ids[1]);
    let by_title = |title: &str| {
        state
            .issues
            .iter()
            .find(|i| i.title == title)
            .unwrap()
            .cycle
            .clone()
    };
    assert_eq!(by_title("Renamed"), "Sprint 1");
    assert_eq!(by_title("Deleted"), "");
    assert_eq!(by_title("Free text"), "Someday");
    assert_eq!(by_title("Other teamspace"), "Cycle 1");
    state.validate().unwrap();
}

/// `web/test/backup.test.ts` writes this file with the web backup serializer.
#[test]
fn web_workspace_backup_loads_in_the_validated_native_loader() {
    let dir = std::env::temp_dir().join(format!("tackle-web-backup-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("workspace.json");
    let backup = include_bytes!("fixtures/web-workspace-backup.json");
    std::fs::write(&path, backup).unwrap();
    let loaded = Repository::new(&path).load().unwrap().unwrap();
    assert_eq!(loaded.version, 6);
    assert_eq!(loaded.teamspaces.len(), 1);
    assert_eq!(loaded.teamspaces[0].cycles.len(), 1);
    assert_eq!(loaded.projects.len(), 3);
    assert_eq!(loaded.issues.len(), 10);
    let picture = &loaded.issues[0].pictures[0];
    use base64::Engine as _;
    let png = include_bytes!("../assets/Tackle-mark.png");
    assert_eq!(
        picture.png_base64,
        base64::engine::general_purpose::STANDARD.encode(png)
    );
    assert!(!picture.rgba().unwrap().is_empty());
    assert_eq!(std::fs::read(&path).unwrap(), backup);
    std::fs::remove_dir_all(dir).unwrap();
}
