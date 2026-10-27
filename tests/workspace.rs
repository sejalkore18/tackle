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
        description: String::new(),
        status: Status::Backlog,
        priority: Priority::High,
        assignee: "You".into(),
        label: "Bug".into(),
    }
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
    state.version = 2;
    assert!(state.validate().is_err());
    state.version = 1;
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
