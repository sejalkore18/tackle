use super::*;

fn fixture(name: &str) -> (Tackle, egui::Context, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("tackle-ui-{}-{name}", std::process::id()));
    let state = Workspace::demo();
    let repo = Repository::new(dir.join("workspace.json"));
    repo.save(&state).unwrap();
    let teamspace = state.teamspaces[0].id;
    let project = Some(state.projects[0].id);
    let ctx = egui::Context::default();
    configure(&ctx);
    let mut auth = auth::Service::for_test(Ok(()));
    auth.test_state = Some(state.clone());
    let app = Tackle {
        state: state.into(),
        base_repo: Repository::new(repo.path.clone()),
        base_storage_error: None,
        repo,
        storage_blocked: false,
        teamspace,
        project,
        view: View::Board,
        sign_in: sign_in::Draft::default(),
        auth,
        account_refresh: account_refresh::Service::default(),
        workspace_accounts: workspace_accounts::Registry::default(),
        search: String::new(),
        filters: IssueFilter::default(),
        appearance: theme::Appearance::default(),
        column_preferences: filter_preferences::Preferences::default(),
        preferences_blocked: false,
        sidebar_open: true,
        dialog: None,
        dialog_error: String::new(),
        error: String::new(),
        focus_search: false,
        focus_dialog: false,
        dialog_base: None,
        dialog_return_focus: None,
        board_state: board::State::default(),
        picture_editor: description_images::Editor::default(),
        issue_editor: issue_editor::State::default(),
        confirmation: None,
        collaborators: collaborators::Form::default(),
        workspace_deletion: workspace_deletion::Service::default(),
        edits: workspace_edits::Queue::default(),
        startup: None,
        #[cfg(feature = "snapshots")]
        snapshot_frames: 0,
    };
    (app, ctx, dir)
}
fn frame(app: &mut Tackle, ctx: &egui::Context, events: Vec<egui::Event>) {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            Vec2::new(1480.0, 940.0),
        )),
        events,
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| app.render(ctx));
}
fn wait_for_background(app: &mut Tackle, ctx: &egui::Context, done: impl Fn(&Tackle) -> bool) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while !done(app) {
        assert!(
            std::time::Instant::now() < deadline,
            "Background operation timed out"
        );
        frame(app, ctx, vec![]);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[test]
fn remembered_cache_opens_on_the_worker_while_the_window_renders() {
    let (mut app, ctx, dir) = fixture("background_startup");
    let loaded =
        account_loading::Loaded::for_test(&app.base_repo, "alice", Workspace::demo()).unwrap();
    app.finish_sign_in(loaded).unwrap();
    app.workspace_accounts
        .prepare(&app.repo, app.teamspace, "alice", Storage::Local)
        .unwrap();
    let path = app.repo.path.clone();
    app.clear_account(&ctx);
    let (_hold_open, receiver) = std::sync::mpsc::channel();
    app.startup = Some(receiver);
    frame(&mut app, &ctx, vec![]);
    assert!(ctx.read_response(Id::new("sign_in_title_drag")).is_some());
    assert!(app.auth.username.is_none() && app.state.issues.is_empty());

    app.startup = Some(startup::open(&app.base_repo, &ctx).unwrap());
    wait_for_background(&mut app, &ctx, |app| app.startup.is_none());
    assert_eq!(app.auth.username.as_deref(), Some("alice"));
    assert_eq!(app.repo.path, path);
    assert!(app.view == View::Board && !app.state.issues.is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn queued_local_edits_save_in_order_while_navigation_stays_available() {
    let (mut app, ctx, dir) = fixture("ordered_background_edits");
    app.edits.background = true;
    let before = (*app.state).clone();
    let (entered, started) = std::sync::mpsc::channel();
    let (release, wait) = std::sync::mpsc::channel();
    app.commit(move |state| {
        entered.send(()).map_err(|error| error.to_string())?;
        wait.recv_timeout(std::time::Duration::from_secs(3))
            .map_err(|error| error.to_string())?;
        state.issues[0].title = "First background save".into();
        Ok(())
    })
    .unwrap();
    frame(&mut app, &ctx, vec![]);
    started
        .recv_timeout(std::time::Duration::from_secs(3))
        .unwrap();
    press(&mut app, &ctx, egui::Key::Num2, egui::Modifiers::COMMAND);
    assert!(app.view == View::List);
    app.commit(|state| {
        assert_eq!(state.issues[0].title, "First background save");
        state.issues[0].description = "Second background save".into();
        Ok(())
    })
    .unwrap();
    assert_eq!(app.repo.load().unwrap(), Some(before.clone()));
    assert_eq!(*app.state, before);
    release.send(()).unwrap();
    wait_for_background(&mut app, &ctx, |app| !app.edits.busy());
    assert_eq!(app.state.issues[0].title, "First background save");
    assert_eq!(app.state.issues[0].description, "Second background save");
    assert_eq!(app.repo.load().unwrap(), Some((*app.state).clone()));
    assert!(app.view == View::List);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn failed_background_sync_receipt_keeps_the_saved_merge_available() {
    let (mut app, ctx, dir) = fixture("background_receipt_failure");
    app.workspace_accounts
        .prepare(&app.repo, app.teamspace, "alice", Storage::Mongo)
        .unwrap();
    for _ in 0..2 {
        app.workspace_accounts.update(
            &app.repo,
            Arc::make_mut(&mut app.state),
            Some("alice"),
            &ctx,
        );
    }
    app.edits.background = true;
    let mut remote = (*app.state).clone();
    remote.issues[0].description = "Saved remote edit".into();
    app.workspace_accounts.receive_remote(&app.state, remote);
    let temp = app.repo.path.with_file_name("workspace-links.json.tmp");
    std::fs::create_dir(&temp).unwrap();

    frame(&mut app, &ctx, vec![]);
    wait_for_background(&mut app, &ctx, |app| !app.edits.busy());
    assert!(app.error.contains("database sync is pending"));
    assert_eq!(app.state.issues[0].description, "Saved remote edit");
    assert_eq!(app.repo.load().unwrap(), Some((*app.state).clone()));

    std::fs::remove_dir(temp).unwrap();
    app.commit(|state| {
        state.issues[0].title = "Later local edit".into();
        Ok(())
    })
    .unwrap();
    wait_for_background(&mut app, &ctx, |app| !app.edits.busy());
    let saved = app.repo.load().unwrap().unwrap();
    assert_eq!(saved.issues[0].title, "Later local edit");
    assert_eq!(saved.issues[0].description, "Saved remote edit");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn failed_background_save_preserves_disk_and_can_reopen_the_draft() {
    let (mut app, ctx, dir) = fixture("background_save_recovery");
    app.edits.background = true;
    let saved = std::fs::read(&app.repo.path).unwrap();
    std::fs::create_dir(app.repo.path.with_file_name("workspace-links.json")).unwrap();
    let mut draft = app.state.issues[0].clone();
    draft.title = "Keep my draft after a write failure".into();
    app.show_dialog(Dialog::Issue {
        draft,
        is_new: false,
        confirm_delete: false,
    });
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::COMMAND);
    assert!(app.dialog.is_none());
    wait_for_background(&mut app, &ctx, |app| app.edits.has_failed_draft());
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), saved);
    assert_ne!(
        app.state.issues[0].title,
        "Keep my draft after a write failure"
    );
    click_control(&mut app, &ctx, Id::new("reopen_unsaved_draft"));
    assert!(
        matches!(&app.dialog, Some(Dialog::Issue { draft, .. }) if draft.title == "Keep my draft after a write failure")
    );
    std::fs::remove_dir_all(dir).unwrap();
}

fn pointer(pos: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}
fn card(ctx: &egui::Context, id: u64) -> egui::Rect {
    ctx.read_response(Id::new(("issue_click", id)))
        .expect("card rendered")
        .rect
}

fn key(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

fn press(app: &mut Tackle, ctx: &egui::Context, key_code: egui::Key, modifiers: egui::Modifiers) {
    frame(app, ctx, vec![key(key_code, modifiers)]);
    frame(app, ctx, vec![]);
}

#[test]
fn keyboard_creates_issue_edits_properties_and_saves_without_activating_focused_control() {
    let (mut app, ctx, dir) = fixture("keyboard_create");
    frame(&mut app, &ctx, vec![]);
    press(&mut app, &ctx, egui::Key::N, egui::Modifiers::COMMAND);
    assert!(!ctx.memory(|memory| memory.has_focus(Id::new("issue_title"))));
    assert!(app.picture_editor.markdown_preview);
    press(&mut app, &ctx, egui::Key::Num1, egui::Modifiers::COMMAND);
    assert!(ctx.memory(|memory| memory.has_focus(Id::new("issue_title"))));
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::Text("Keyboard issue".into())],
    );
    press(&mut app, &ctx, egui::Key::Num2, egui::Modifiers::COMMAND);
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::Text("Keyboard description".into())],
    );
    press(&mut app, &ctx, egui::Key::Num3, egui::Modifiers::COMMAND);
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(egui::Popup::is_any_open(&ctx));
    press(&mut app, &ctx, egui::Key::ArrowDown, egui::Modifiers::NONE);
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(!egui::Popup::is_any_open(&ctx));
    assert!(ctx.memory(|memory| memory.has_focus(Id::new("status"))));
    let Dialog::Issue { draft, .. } = app.dialog.as_ref().unwrap() else {
        panic!()
    };
    assert_eq!(draft.status, Status::InProgress);
    ctx.memory_mut(|memory| memory.request_focus(Id::new("issue_star")));
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::COMMAND);
    assert!(app.dialog.is_none());
    let saved = app
        .state
        .issues
        .iter()
        .find(|issue| issue.title == "Keyboard issue")
        .unwrap();
    assert_eq!(saved.description, "Keyboard description");
    assert_eq!(saved.status, Status::InProgress);
    assert!(
        !saved.starred,
        "Save must not activate the focused star button"
    );
    assert_eq!(
        serde_json::to_value(app.repo.load().unwrap().unwrap()).unwrap(),
        serde_json::to_value(&*app.state).unwrap()
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn keyboard_search_uses_command_f_and_plain_n_does_not_interrupt_typing() {
    let (mut app, ctx, dir) = fixture("keyboard_search");
    frame(&mut app, &ctx, vec![]);
    press(&mut app, &ctx, egui::Key::K, egui::Modifiers::COMMAND);
    assert!(!ctx.memory(|memory| memory.has_focus(Id::new("search"))));
    press(&mut app, &ctx, egui::Key::F, egui::Modifiers::COMMAND);
    assert!(ctx.memory(|memory| memory.has_focus(Id::new("search"))));
    frame(
        &mut app,
        &ctx,
        vec![
            key(egui::Key::N, egui::Modifiers::NONE),
            egui::Event::Text("n".into()),
        ],
    );
    assert_eq!(app.search, "n");
    assert!(app.dialog.is_none());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn issue_modal_tabs_both_directions_through_fields_and_keeps_focus_inside() {
    let (mut app, ctx, dir) = fixture("keyboard_tab");
    frame(&mut app, &ctx, vec![]);
    press(&mut app, &ctx, egui::Key::N, egui::Modifiers::COMMAND);
    press(&mut app, &ctx, egui::Key::Num2, egui::Modifiers::COMMAND);
    let mut visited = std::collections::HashSet::new();
    for _ in 0..90 {
        if let Some(id) = ctx.memory(|memory| memory.focused()) {
            visited.insert(id);
            let response = ctx.read_response(id).expect("focused widget rendered");
            assert_eq!(
                response.layer_id,
                egui::Modal::default_area(Id::new("editor")).layer()
            );
        }
        press(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
    }
    for (_, id, _) in keyboard::ISSUE_FIELDS {
        assert!(visited.contains(&Id::new(id)), "Tab never reached {id}");
    }
    press(&mut app, &ctx, egui::Key::Num2, egui::Modifiers::COMMAND);
    press(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
    let next = ctx.memory(|memory| memory.focused());
    assert_ne!(next, Some(Id::new("issue_description")));
    press(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::SHIFT);
    assert!(ctx.memory(|memory| memory.has_focus(Id::new("issue_description"))));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn keyboard_opens_original_issue_and_escape_restores_its_focus() {
    let (mut app, ctx, dir) = fixture("keyboard_open");
    let id = app.filtered_issues()[0].id;
    frame(&mut app, &ctx, vec![]);
    let card_id = Id::new(("issue_click", id));
    ctx.memory_mut(|memory| memory.request_focus(card_id));
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    let Dialog::Issue { draft, .. } = app.dialog.as_ref().unwrap() else {
        panic!()
    };
    assert_eq!(draft.id, id);
    press(&mut app, &ctx, egui::Key::Num4, egui::Modifiers::COMMAND);
    press(&mut app, &ctx, egui::Key::Space, egui::Modifiers::NONE);
    press(&mut app, &ctx, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(
        app.dialog.is_some(),
        "First Escape closes only the property menu"
    );
    assert!(ctx.memory(|memory| memory.has_focus(Id::new("priority"))));
    press(&mut app, &ctx, egui::Key::Space, egui::Modifiers::NONE);
    let title = ctx
        .read_response(Id::new("issue_title"))
        .unwrap()
        .rect
        .center();
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(title), pointer(title, true)],
    );
    frame(&mut app, &ctx, vec![pointer(title, false)]);
    assert!(!egui::Popup::is_any_open(&ctx));
    assert!(
        ctx.memory(|memory| memory.has_focus(Id::new("issue_title"))),
        "Clicking outside a menu must keep focus on the clicked field"
    );
    press(&mut app, &ctx, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(app.dialog.is_none());
    assert!(ctx.memory(|memory| memory.has_focus(card_id)));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn keyboard_can_edit_every_issue_property() {
    let (mut app, ctx, dir) = fixture("keyboard_properties");
    seed_cycles(&mut app, &[("Sprint 1", "2026-11-02", "2026-11-15")]);
    frame(&mut app, &ctx, vec![]);
    press(&mut app, &ctx, egui::Key::N, egui::Modifiers::COMMAND);
    press(&mut app, &ctx, egui::Key::Num1, egui::Modifiers::COMMAND);
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::Text("Property tour".into())],
    );
    for key_code in [
        egui::Key::Num4,
        egui::Key::Num5,
        egui::Key::Num7,
        egui::Key::Num8,
    ] {
        press(&mut app, &ctx, key_code, egui::Modifiers::COMMAND);
        press(&mut app, &ctx, egui::Key::Space, egui::Modifiers::NONE);
        assert!(egui::Popup::is_any_open(&ctx), "{key_code:?}");
        // Reverse traversal wraps from the first to the last choice and back.
        press(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::SHIFT);
        press(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
        press(&mut app, &ctx, egui::Key::ArrowDown, egui::Modifiers::NONE);
        press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
        assert!(!egui::Popup::is_any_open(&ctx));
    }
    for (key, field, value) in [
        (egui::Key::Num6, "issue_label_picker", "Feature"),
        (egui::Key::Num9, "issue_estimate", "21"),
    ] {
        press(&mut app, &ctx, key, egui::Modifiers::COMMAND);
        assert!(ctx.memory(|memory| memory.has_focus(Id::new(field))));
        press(&mut app, &ctx, egui::Key::A, egui::Modifiers::COMMAND);
        frame(&mut app, &ctx, vec![egui::Event::Text(value.into())]);
    }
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::COMMAND);
    assert!(app.dialog.is_none(), "{}", app.dialog_error);
    let issue = app
        .state
        .issues
        .iter()
        .find(|issue| issue.title == "Property tour")
        .unwrap();
    assert_eq!(issue.priority, Priority::High);
    assert_eq!(issue.assignee, "test-user");
    assert_eq!(issue.label, "Feature");
    assert_eq!(issue.project_id, app.state.projects[1].id);
    assert_eq!(issue.cycle, "Sprint 1");
    assert_eq!(issue.estimate, 21);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn keyboard_shortcuts_create_project_workspace_and_open_help() {
    let (mut app, ctx, dir) = fixture("keyboard_forms");
    frame(&mut app, &ctx, vec![]);
    press(
        &mut app,
        &ctx,
        egui::Key::N,
        egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
    );
    assert!(ctx.memory(|memory| memory.has_focus(Id::new("project_name"))));
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::Text("Keyboard project".into())],
    );
    press(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
    assert!(ctx.memory(|memory| memory.has_focus(Id::new("project_key"))));
    press(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
    assert!(ctx.memory(|memory| memory.has_focus(Id::new("project_description"))));
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::Text("Project context".into())],
    );
    press(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
    assert!(!ctx.memory(|memory| memory.has_focus(Id::new("project_description"))));
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::COMMAND);
    assert!(app.dialog.is_none(), "{}", app.dialog_error);
    assert_eq!(
        app.state.projects.last().unwrap().description,
        "Project context"
    );
    press(
        &mut app,
        &ctx,
        egui::Key::N,
        egui::Modifiers::COMMAND | egui::Modifiers::ALT,
    );
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::Text("Keyboard workspace".into())],
    );
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::COMMAND);
    assert!(app.dialog.is_none());
    assert_eq!(
        app.state.teamspaces.last().unwrap().name,
        "Keyboard workspace"
    );
    press(&mut app, &ctx, egui::Key::Slash, egui::Modifiers::COMMAND);
    assert!(matches!(app.dialog, Some(Dialog::Shortcuts)));
    press(&mut app, &ctx, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(app.dialog.is_none());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn keyboard_search_opens_list_issue_and_failed_save_keeps_original_data_and_draft() {
    let (mut app, ctx, dir) = fixture("keyboard_failed_save");
    app.view = View::List;
    let id = app.filtered_issues()[0].id;
    let original = serde_json::to_value(&*app.state).unwrap();
    let disk = std::fs::read(dir.join("workspace.json")).unwrap();
    frame(&mut app, &ctx, vec![]);
    press(&mut app, &ctx, egui::Key::F, egui::Modifiers::COMMAND);
    press(&mut app, &ctx, egui::Key::ArrowDown, egui::Modifiers::NONE);
    assert!(ctx.memory(|memory| memory.has_focus(Id::new(("issue_list", id)))));
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    press(&mut app, &ctx, egui::Key::Num1, egui::Modifiers::COMMAND);
    frame(&mut app, &ctx, vec![egui::Event::Text(" changed".into())]);
    app.repo = Repository::new(dir.join("blocked/workspace.json"));
    std::fs::write(dir.join("blocked"), b"occupied").unwrap();
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::COMMAND);
    let Dialog::Issue { draft, .. } = app.dialog.as_ref().unwrap() else {
        panic!()
    };
    assert_eq!(draft.id, id);
    assert!(draft.title.contains("changed"));
    assert!(!app.dialog_error.is_empty());
    assert_eq!(serde_json::to_value(&*app.state).unwrap(), original);
    assert_eq!(std::fs::read(dir.join("workspace.json")).unwrap(), disk);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn keyboard_moves_focused_issue_and_failed_move_preserves_memory_and_disk() {
    let (mut app, ctx, dir) = fixture("keyboard_moves");
    frame(&mut app, &ctx, vec![]);
    let ids: Vec<_> = app
        .filtered_issues()
        .iter()
        .filter(|issue| issue.status == Status::Backlog)
        .map(|issue| issue.id)
        .collect();
    let id = ids[1];
    ctx.memory_mut(|memory| memory.request_focus(Id::new(("issue_click", id))));
    press(
        &mut app,
        &ctx,
        egui::Key::ArrowUp,
        egui::Modifiers::COMMAND | egui::Modifiers::ALT,
    );
    assert_eq!(app.filtered_issues()[0].id, id);
    press(
        &mut app,
        &ctx,
        egui::Key::ArrowRight,
        egui::Modifiers::COMMAND | egui::Modifiers::ALT,
    );
    assert_eq!(
        app.state
            .issues
            .iter()
            .find(|issue| issue.id == id)
            .unwrap()
            .status,
        Status::InProgress
    );
    let original = serde_json::to_value(&*app.state).unwrap();
    let disk = std::fs::read(dir.join("workspace.json")).unwrap();
    app.repo = Repository::new(dir.join("blocked/workspace.json"));
    std::fs::write(dir.join("blocked"), b"occupied").unwrap();
    press(
        &mut app,
        &ctx,
        egui::Key::ArrowRight,
        egui::Modifiers::COMMAND | egui::Modifiers::ALT,
    );
    assert!(!app.error.is_empty());
    assert_eq!(serde_json::to_value(&*app.state).unwrap(), original);
    assert_eq!(std::fs::read(dir.join("workspace.json")).unwrap(), disk);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn keyboard_view_shortcuts_plain_n_and_save_next_keep_the_original_issue_identity() {
    let (mut app, ctx, dir) = fixture("keyboard_navigation");
    frame(&mut app, &ctx, vec![]);
    for (key_code, view) in [
        (egui::Key::Num2, View::List),
        (egui::Key::Num3, View::Today),
        (egui::Key::Num4, View::Projects),
        (egui::Key::Num1, View::Board),
        (egui::Key::Comma, View::Settings),
    ] {
        press(&mut app, &ctx, key_code, egui::Modifiers::COMMAND);
        assert!(app.view == view);
    }
    press(&mut app, &ctx, egui::Key::F, egui::Modifiers::COMMAND);
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    let id = match app.dialog.as_ref().unwrap() {
        Dialog::Issue { draft, .. } => draft.id,
        _ => panic!(),
    };
    let expected = app.filtered_issues()[1].id;
    press(&mut app, &ctx, egui::Key::Num1, egui::Modifiers::COMMAND);
    frame(&mut app, &ctx, vec![egui::Event::Text(" edited".into())]);
    ctx.memory_mut(|memory| memory.request_focus(Id::new("issue_star")));
    press(
        &mut app,
        &ctx,
        egui::Key::ArrowDown,
        egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
    );
    let Dialog::Issue { draft, .. } = app.dialog.as_ref().unwrap() else {
        panic!()
    };
    assert_eq!(draft.id, expected);
    assert!(!ctx.memory(|memory| memory.has_focus(Id::new("issue_title"))));
    assert!(app.picture_editor.markdown_preview);
    assert!(
        app.state
            .issues
            .iter()
            .find(|issue| issue.id == id)
            .unwrap()
            .title
            .contains("edited")
    );
    press(&mut app, &ctx, egui::Key::Escape, egui::Modifiers::NONE);
    // Plain N works when a button/issue has focus and does not type itself.
    let first = app.filtered_issues()[0].id;
    ctx.memory_mut(|memory| memory.request_focus(Id::new(("issue_click", first))));
    frame(
        &mut app,
        &ctx,
        vec![
            key(egui::Key::N, egui::Modifiers::NONE),
            egui::Event::Text("n".into()),
        ],
    );
    let Dialog::Issue { draft, is_new, .. } = app.dialog.as_ref().unwrap() else {
        panic!()
    };
    assert!(is_new);
    assert!(draft.title.is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn shortcut_reference_sections_and_scrolling_work_with_the_keyboard_at_minimum_size() {
    let (mut app, ctx, dir) = fixture("shortcut_reference");
    let mut step = |events| {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT),
                )),
                events,
                ..Default::default()
            },
            |ctx| app.render(ctx),
        );
    };
    step(vec![]);
    step(vec![key(egui::Key::Slash, egui::Modifiers::COMMAND)]);
    step(vec![]);
    let tab = Id::new("keyboard_reference_tab");
    let scroll = Id::new("keyboard_reference_scroll");
    assert_eq!(ctx.data(|data| data.get_temp::<usize>(tab)), Some(0));
    step(vec![key(egui::Key::Num2, egui::Modifiers::COMMAND)]);
    step(vec![]);
    assert_eq!(ctx.data(|data| data.get_temp::<usize>(tab)), Some(1));
    step(vec![key(egui::Key::End, egui::Modifiers::NONE)]);
    step(vec![]);
    let (offset, maximum) = ctx
        .data(|data| data.get_temp::<(f32, f32)>(scroll))
        .unwrap();
    assert!(maximum > 0.0 && (offset - maximum).abs() < 1.0);
    step(vec![key(egui::Key::Home, egui::Modifiers::NONE)]);
    step(vec![]);
    assert_eq!(
        ctx.data(|data| data.get_temp::<(f32, f32)>(scroll))
            .unwrap()
            .0,
        0.0
    );
    step(vec![key(egui::Key::Num3, egui::Modifiers::COMMAND)]);
    step(vec![]);
    assert_eq!(ctx.data(|data| data.get_temp::<usize>(tab)), Some(2));
    step(vec![key(egui::Key::Tab, egui::Modifiers::NONE)]);
    step(vec![]);
    assert!(ctx.memory(|memory| memory.focused().is_some()));
    step(vec![key(egui::Key::Escape, egui::Modifiers::NONE)]);
    step(vec![]);
    assert!(app.dialog.is_none());
    assert!(
        app.view == View::Board,
        "Reference shortcuts must not switch the underlying view"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn header_borders_align_and_native_controls_have_space_in_windowed_mode() {
    let (mut app, ctx, dir) = fixture("header_modes");
    for fullscreen in [false, true, false] {
        for _ in 0..4 {
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(1280.0, 800.0),
                )),
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&egui::ViewportId::ROOT)
                .unwrap()
                .fullscreen = Some(fullscreen);
            let _ = ctx.run(input, |ctx| app.render(ctx));
        }
        let left = ctx
            .read_response(Id::new("sidebar_header_bounds"))
            .unwrap()
            .rect;
        let right = ctx
            .read_response(Id::new("main_header_bounds"))
            .unwrap()
            .rect;
        let logo = ctx.read_response(Id::new("sidebar_logo")).unwrap().rect;
        assert!(
            (left.bottom() - right.bottom()).abs() < 0.1,
            "{left:?} vs {right:?}"
        );
        let toolbar = ctx.read_response(Id::new("toolbar_bounds")).unwrap().rect;
        assert!(
            (toolbar.top() - right.bottom()).abs() < 0.5,
            "{toolbar:?} vs {right:?}"
        );
        let workspace = ctx.read_response(Id::new("workspace_switch")).unwrap().rect;
        assert!(
            (workspace.top() - left.bottom() - 12.0).abs() < 0.5,
            "{workspace:?} vs {left:?}"
        );
        let expected_center = if cfg!(target_os = "macos") && !fullscreen {
            left.top() + NATIVE_CONTROL_CENTER_Y / ctx.zoom_factor()
        } else {
            left.center().y
        };
        assert!(
            (logo.center().y - expected_center).abs() < 0.5,
            "{logo:?} expected {expected_center}"
        );
        let item = ctx
            .read_response(Id::new("header_project_title"))
            .unwrap()
            .rect;
        assert!(
            (item.center().y - expected_center).abs() < 0.5,
            "{item:?} expected {expected_center}"
        );
        assert!(
            item.top() >= left.top() && item.bottom() <= left.bottom(),
            "Title clipped: {item:?}"
        );
        let minimum = if cfg!(target_os = "macos") && !fullscreen {
            98.0
        } else {
            14.0
        };
        assert!(
            (logo.left() - left.left() - minimum).abs() < 0.5,
            "{logo:?} in {left:?}"
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn topbar_creation_action_follows_the_view() {
    // Like the web header: issue views offer New issue, Projects offers New project.
    for view in [View::Board, View::List, View::Today] {
        let (mut app, ctx, dir) = fixture("topbar_issue_creation");
        app.view = view;
        click_control(&mut app, &ctx, Id::new("header_action"));
        assert!(
            matches!(&app.dialog, Some(Dialog::Issue { is_new: true, .. })),
            "header action did not open a new issue"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
    let (mut app, ctx, dir) = fixture("topbar_creation");
    app.view = View::Settings;
    frame(&mut app, &ctx, vec![]);
    assert!(ctx.read_response(Id::new("header_action")).is_none());
    app.view = View::Projects;
    click_control(&mut app, &ctx, Id::new("header_action"));
    assert!(matches!(app.dialog, Some(Dialog::Project { .. })));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn kanban_cards_stack_vertically_in_distinct_columns_and_open_on_click() {
    let (mut app, ctx, dir) = fixture("layout");
    frame(&mut app, &ctx, vec![]);
    frame(&mut app, &ctx, vec![]);
    let search = ctx.read_response(Id::new("search")).unwrap().rect;
    assert!(
        search.width() <= 230.0 && search.right() > 1400.0,
        "{search:?}"
    );
    let a = card(&ctx, app.state.issues[0].id);
    let b = card(&ctx, app.state.issues[1].id);
    let active = card(&ctx, app.state.issues[5].id);
    assert!(a.width() >= 180.0 && a.width() < 300.0, "{a:?}");
    assert!(a.height() >= 80.0 && a.height() < 180.0, "{a:?}");
    assert!((a.left() - b.left()).abs() < 1.0);
    assert!(b.top() > a.bottom());
    assert!(active.left() > a.right());
    let pos = a.center();
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(pos), pointer(pos, true)],
    );
    frame(&mut app, &ctx, vec![pointer(pos, false)]);
    assert!(matches!(
        app.dialog,
        Some(Dialog::Issue { is_new: false, .. })
    ));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn dragging_card_changes_status_and_persists_to_disk() {
    let (mut app, ctx, dir) = fixture("drag");
    frame(&mut app, &ctx, vec![]);
    frame(&mut app, &ctx, vec![]);
    let id = app.state.issues[0].id;
    let start = card(&ctx, id).center();
    let target = card(&ctx, app.state.issues[5].id).center();
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(start), pointer(start, true)],
    );
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(start + Vec2::new(15.0, 0.0))],
    );
    frame(&mut app, &ctx, vec![egui::Event::PointerMoved(target)]);
    frame(&mut app, &ctx, vec![pointer(target, false)]);
    assert!(app.dialog.is_none(), "A drag must not open the editor");
    assert_eq!(
        app.state.issues.iter().find(|i| i.id == id).unwrap().status,
        Status::InProgress
    );
    assert_eq!(
        app.repo
            .load()
            .unwrap()
            .unwrap()
            .issues
            .iter()
            .find(|i| i.id == id)
            .unwrap()
            .status,
        Status::InProgress
    );
    std::fs::remove_dir_all(dir).unwrap();
}

fn begin_drag(app: &mut Tackle, ctx: &egui::Context, id: u64) {
    let start = card(ctx, id).center();
    frame(
        app,
        ctx,
        vec![egui::Event::PointerMoved(start), pointer(start, true)],
    );
    frame(
        app,
        ctx,
        vec![egui::Event::PointerMoved(start + Vec2::new(18.0, 0.0))],
    );
    assert!(app.board_state.is_dragging());
}

#[test]
fn drag_reorders_in_column_and_persists() {
    let (mut app, ctx, dir) = fixture("reorder");
    frame(&mut app, &ctx, vec![]);
    frame(&mut app, &ctx, vec![]);
    let id = app.state.issues[2].id;
    let first = app.state.issues[0].id;
    let target = card(&ctx, first).center_top() + Vec2::new(0.0, 15.0);
    begin_drag(&mut app, &ctx, id);
    frame(&mut app, &ctx, vec![egui::Event::PointerMoved(target)]);
    frame(&mut app, &ctx, vec![pointer(target, false)]);
    assert_eq!(app.filtered_issues()[0].id, id);
    assert_eq!(app.repo.load().unwrap().unwrap().issues[0].id, id);
    assert!(app.dialog.is_none());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn outside_drop_and_escape_leave_order_and_status_unchanged() {
    for cancel in [false, true] {
        let (mut app, ctx, dir) = fixture(if cancel { "escape" } else { "outside" });
        let before = serde_json::to_value(&*app.state).unwrap();
        frame(&mut app, &ctx, vec![]);
        frame(&mut app, &ctx, vec![]);
        let id = app.state.issues[0].id;
        let target = if cancel {
            card(&ctx, app.state.issues[5].id).center()
        } else {
            egui::pos2(100.0, 500.0)
        };
        begin_drag(&mut app, &ctx, id);
        frame(&mut app, &ctx, vec![egui::Event::PointerMoved(target)]);
        if cancel {
            frame(
                &mut app,
                &ctx,
                vec![egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            assert!(!app.board_state.is_dragging());
            frame(
                &mut app,
                &ctx,
                vec![egui::Event::PointerMoved(target + Vec2::new(15.0, 0.0))],
            );
        }
        frame(&mut app, &ctx, vec![pointer(target, false)]);
        assert!(!app.board_state.is_dragging());
        assert!(app.dialog.is_none());
        assert_eq!(serde_json::to_value(&*app.state).unwrap(), before);
        assert_eq!(
            serde_json::to_value(app.repo.load().unwrap().unwrap()).unwrap(),
            before
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn empty_column_accepts_cards_and_crowded_column_scrolls_while_dragging() {
    let (mut app, ctx, dir) = fixture("empty_scroll");
    for issue in &mut Arc::make_mut(&mut app.state).issues {
        if issue.status == Status::InReview {
            issue.status = Status::Done;
        }
    }
    for _ in 0..15 {
        let mut draft = app.state.issues[0].clone();
        draft.id = 0;
        draft.number = 0;
        Arc::make_mut(&mut app.state).add_issue(draft).unwrap();
    }
    app.repo.save(&app.state).unwrap();
    frame(&mut app, &ctx, vec![]);
    frame(&mut app, &ctx, vec![]);
    let id = app.state.issues[0].id;
    let initial = card(&ctx, id).top();
    let column = ctx
        .read_response(Id::new(("column_drop", Status::Backlog.label())))
        .unwrap()
        .rect;
    begin_drag(&mut app, &ctx, id);
    let edge = egui::pos2(column.center().x, column.bottom() - 22.0);
    frame(&mut app, &ctx, vec![egui::Event::PointerMoved(edge)]);
    for _ in 0..15 {
        frame(&mut app, &ctx, vec![]);
    }
    assert!(
        card(&ctx, id).top() < initial - 40.0,
        "Edge scrolling must reveal more cards"
    );
    let empty = ctx
        .read_response(Id::new(("column_drop", Status::InReview.label())))
        .unwrap()
        .rect
        .center();
    frame(&mut app, &ctx, vec![egui::Event::PointerMoved(empty)]);
    frame(&mut app, &ctx, vec![pointer(empty, false)]);
    assert_eq!(
        app.state.issues.iter().find(|i| i.id == id).unwrap().status,
        Status::InReview
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn losing_focus_cancels_drag_without_committing_on_return() {
    let (mut app, ctx, dir) = fixture("focus_cancel");
    frame(&mut app, &ctx, vec![]);
    frame(&mut app, &ctx, vec![]);
    let before = serde_json::to_value(&*app.state).unwrap();
    let id = app.state.issues[0].id;
    let target = card(&ctx, app.state.issues[5].id).center();
    begin_drag(&mut app, &ctx, id);
    frame(&mut app, &ctx, vec![egui::Event::PointerMoved(target)]);
    let _ = ctx.run(
        egui::RawInput {
            focused: false,
            ..Default::default()
        },
        |ctx| app.render(ctx),
    );
    assert!(!app.board_state.is_dragging());
    frame(&mut app, &ctx, vec![pointer(target, false)]);
    assert_eq!(serde_json::to_value(&*app.state).unwrap(), before);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn dragging_at_horizontal_edge_reveals_columns_when_lanes_exceed_the_viewport() {
    let (mut app, ctx, dir) = fixture("horizontal_scroll");
    // Four lanes fit the minimum window; a narrower viewport still needs edge scrolling.
    let small = |app: &mut Tackle, events: Vec<egui::Event>| {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(1000.0, 600.0),
                )),
                events,
                ..Default::default()
            },
            |ctx| app.render(ctx),
        );
    };
    small(&mut app, vec![]);
    small(&mut app, vec![]);
    let id = app.state.issues[0].id;
    let start = card(&ctx, id).center();
    let initial = ctx
        .read_response(Id::new(("column_drop", Status::Done.label())))
        .unwrap()
        .rect;
    small(
        &mut app,
        vec![egui::Event::PointerMoved(start), pointer(start, true)],
    );
    small(
        &mut app,
        vec![egui::Event::PointerMoved(start + Vec2::new(18.0, 0.0))],
    );
    let edge = egui::pos2(972.0, 440.0);
    small(&mut app, vec![egui::Event::PointerMoved(edge)]);
    for _ in 0..15 {
        small(&mut app, vec![]);
    }
    let revealed = ctx
        .read_response(Id::new(("column_drop", Status::Done.label())))
        .unwrap()
        .rect;
    assert!(
        revealed.left() < initial.left() - 10.0,
        "{initial:?} -> {revealed:?}"
    );
    small(&mut app, vec![pointer(edge, false)]);
    assert_eq!(
        app.state.issues.iter().find(|i| i.id == id).unwrap().status,
        Status::Done
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn failed_drop_save_preserves_workspace() {
    let (mut app, _ctx, dir) = fixture("drop_save_failure");
    let before = serde_json::to_value(&*app.state).unwrap();
    let id = app.state.issues[0].id;
    app.repo = Repository::new(dir.join("not-a-directory/workspace.json"));
    std::fs::write(dir.join("not-a-directory"), b"occupied").unwrap();
    assert!(app.move_card(id, Status::Done, None).is_err());
    assert_eq!(serde_json::to_value(&*app.state).unwrap(), before);
    std::fs::remove_dir_all(dir).unwrap();
}

fn save_dialog(app: &mut Tackle, ctx: &egui::Context) {
    frame(app, ctx, vec![]);
    frame(
        app,
        ctx,
        vec![egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        }],
    );
    frame(
        app,
        ctx,
        vec![egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        }],
    );
}

#[test]
fn dialog_flow_creates_teamspace_project_and_issue() {
    let (mut app, ctx, dir) = fixture("create_flow");
    app.show_dialog(Dialog::Teamspace {
        storage: Storage::Local,
        name: "Product team".into(),
        focus_name: true,
    });
    save_dialog(&mut app, &ctx);
    assert!(app.dialog.is_none(), "{}", app.dialog_error);
    let team = app.teamspace;
    assert_eq!(app.state.teamspaces.last().unwrap().name, "Product team");
    app.show_dialog(Dialog::Project {
        name: "Launch".into(),
        key: "LCH".into(),
        description: "A new beginning".into(),
        color: 1,
    });
    save_dialog(&mut app, &ctx);
    assert!(app.dialog.is_none(), "{}", app.dialog_error);
    assert_eq!(app.state.projects.last().unwrap().teamspace_id, team);
    app.new_issue(Status::InProgress);
    if let Some(Dialog::Issue { draft, .. }) = &mut app.dialog {
        draft.title = "Ship the first release".into();
    }
    save_dialog(&mut app, &ctx);
    assert!(app.dialog.is_none(), "{}", app.dialog_error);
    let saved = app.repo.load().unwrap().unwrap();
    let issue = saved.issues.last().unwrap();
    assert_eq!(issue.title, "Ship the first release");
    assert_eq!(issue.status, Status::InProgress);
    assert_eq!(issue.project_id, app.project.unwrap());
    assert_eq!(issue.number, 1);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn issue_editor_keeps_content_and_properties_visible_at_small_window_sizes() {
    let (mut app, ctx, dir) = fixture("editor_layout");
    for size in [
        Vec2::new(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT),
        Vec2::new(1480.0, 940.0),
    ] {
        for is_new in [false, true] {
            if is_new {
                app.new_issue(Status::Backlog);
            } else {
                app.show_dialog(Dialog::Issue {
                    draft: app.state.issues[0].clone(),
                    is_new: false,
                    confirm_delete: false,
                });
            }
            for _ in 0..3 {
                let _ = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                        ..Default::default()
                    },
                    |ctx| app.render(ctx),
                );
            }
            let title = ctx.read_response(Id::new("issue_title")).unwrap().rect;
            assert!(!ctx.memory(|memory| memory.has_focus(Id::new("issue_title"))));
            let description = ctx
                .read_response(Id::new("issue_markdown_preview"))
                .unwrap()
                .rect;
            let assignee = ctx
                .read_response(Id::new("issue_assignee_picker"))
                .unwrap()
                .rect;
            let label = ctx
                .read_response(Id::new("issue_label_picker"))
                .unwrap()
                .rect;
            if !is_new {
                let created = ctx.read_response(Id::new("issue_created_at")).unwrap();
                assert!(created.rect.top() > label.bottom());
                if size.y > MIN_WINDOW_HEIGHT {
                    assert!(created.interact_rect.is_positive());
                }
            }

            assert!(title.left() >= 0.0 && title.top() >= 0.0, "{title:?}");
            assert!(
                description.right() < assignee.left(),
                "{description:?} vs {assignee:?}"
            );
            assert!(
                (assignee.right() - label.right()).abs() < 1.0,
                "{assignee:?} vs {label:?}"
            );
            assert!(assignee.height() >= 20.0 && label.height() >= 20.0);
            assert!(assignee.width() <= 150.0 && assignee.width() > 40.0);
            let save = ctx.read_response(Id::new("issue_save")).unwrap();
            assert!(save.rect.bottom() < size.y && save.interact_rect.is_positive());
            assert!(
                label.right() <= size.x && label.bottom() < size.y - 50.0,
                "{label:?} in {size:?}"
            );
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn issue_focus_expands_the_document_and_keeps_footer_actions_reachable() {
    let (mut app, ctx, dir) = fixture("issue_focus");
    let mut draft = app.state.issues[0].clone();
    draft.description = "A line of notes that should scroll in the main document.\n".repeat(50);
    let description = draft.description.clone();
    app.show_dialog(Dialog::Issue {
        draft,
        is_new: false,
        confirm_delete: false,
    });
    frame(&mut app, &ctx, vec![]);
    frame(&mut app, &ctx, vec![]);
    let title = Id::new("issue_title");
    let save = Id::new("issue_save");
    let focus = Id::new("issue_focus_mode");
    let normal_width = ctx.read_response(title).unwrap().rect.width();
    click_control(&mut app, &ctx, focus);
    for _ in 0..4 {
        frame(&mut app, &ctx, vec![]);
    }
    let expanded = ctx.read_response(title).unwrap().rect.width();
    assert!(
        expanded > normal_width + 100.0,
        "normal {normal_width} expanded {expanded}; focus {:?}; requested modal {:?}",
        ctx.read_response(focus),
        app.issue_editor.size(ctx.content_rect().size())
    );

    assert!(ctx.read_response(save).unwrap().interact_rect.is_positive());
    click_control(&mut app, &ctx, focus);
    for _ in 0..4 {
        frame(&mut app, &ctx, vec![]);
    }
    assert!((ctx.read_response(title).unwrap().rect.width() - normal_width).abs() < 1.0);
    assert!(
        matches!(&app.dialog, Some(Dialog::Issue { draft, .. }) if draft.description == description)
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn deleting_an_issue_requires_its_reference_and_preserves_other_issues() {
    let (mut app, ctx, dir) = fixture("issue_delete_confirmation");
    let original = (*app.state).clone();
    let draft = app.state.issues[0].clone();
    let id = draft.id;
    let project = app
        .state
        .projects
        .iter()
        .find(|project| project.id == draft.project_id)
        .unwrap();
    let reference = format!("{}-{}", project.key, draft.number);
    app.show_dialog(Dialog::Issue {
        draft,
        is_new: false,
        confirm_delete: false,
    });
    click_control(&mut app, &ctx, Id::new("issue_delete"));
    let field = Id::new("issue_delete_reference");
    let confirm = Id::new("issue_confirm_delete");
    assert!(ctx.memory(|memory| memory.has_focus(field)));
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::Text(reference.to_lowercase())],
    );
    click_control(&mut app, &ctx, confirm);
    assert_eq!(app.repo.load().unwrap().unwrap().issues, original.issues);

    click_control(&mut app, &ctx, field);
    press(&mut app, &ctx, egui::Key::A, egui::Modifiers::COMMAND);
    frame(&mut app, &ctx, vec![egui::Event::Text(reference)]);
    click_control(&mut app, &ctx, confirm);
    assert!(app.dialog.is_none());
    let remaining: Vec<_> = original
        .issues
        .into_iter()
        .filter(|issue| issue.id != id)
        .collect();
    assert_eq!(app.repo.load().unwrap().unwrap().issues, remaining);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn markdown_preview_switches_without_changing_or_saving_the_draft() {
    let (mut app, ctx, dir) = fixture("markdown_preview");
    let original = app.state.issues[0].clone();
    let source = "## Heading\n**Bold** and *italic* with `code`.\n\n- [x] Done\n- [ ] Pending";
    let mut draft = original.clone();
    draft.description = source.into();
    app.show_dialog(Dialog::Issue {
        draft,
        is_new: false,
        confirm_delete: false,
    });
    frame(&mut app, &ctx, vec![]);
    assert!(app.picture_editor.markdown_preview);
    assert!(
        ctx.read_response(Id::new("issue_markdown_preview"))
            .is_some()
    );
    for control in ["issue_description_write", "issue_description_preview"] {
        for _ in 0..8 {
            frame(&mut app, &ctx, vec![]);
        }
        let pos = ctx.read_response(Id::new(control)).unwrap().rect.center();
        frame(
            &mut app,
            &ctx,
            vec![egui::Event::PointerMoved(pos), pointer(pos, true)],
        );
        frame(&mut app, &ctx, vec![pointer(pos, false)]);
        frame(&mut app, &ctx, vec![]);
        assert_eq!(
            app.picture_editor.markdown_preview,
            control.ends_with("preview")
        );
        let visible = if app.picture_editor.markdown_preview {
            "issue_markdown_preview"
        } else {
            "issue_description"
        };
        assert!(ctx.read_response(Id::new(visible)).is_some());
        assert!(
            matches!(&app.dialog, Some(Dialog::Issue {draft, ..}) if draft.description == source)
        );
        assert_eq!(
            app.repo.load().unwrap().unwrap().issues[0].description,
            original.description
        );
    }
    click_control(&mut app, &ctx, Id::new("issue_description_write"));
    save_dialog(&mut app, &ctx);
    assert_eq!(
        app.repo.load().unwrap().unwrap().issues[0].description,
        source
    );
    app.new_issue(Status::Backlog);
    assert!(app.picture_editor.markdown_preview);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn modal_dropdowns_open_when_clicking_their_label_centers() {
    let (mut app, ctx, dir) = fixture("modal_dropdown_clicks");
    for is_new in [false, true] {
        for control in [
            "status",
            "priority",
            "issue_assignee_picker",
            "issue_label_suggestions",
            "issue_project",
        ] {
            if !is_new && control == "issue_project" {
                continue;
            }
            egui::Popup::close_all(&ctx);
            if is_new {
                app.new_issue(Status::Backlog);
            } else {
                app.show_dialog(Dialog::Issue {
                    draft: app.state.issues[1].clone(),
                    is_new: false,
                    confirm_delete: false,
                });
            }
            for _ in 0..8 {
                frame(&mut app, &ctx, vec![]);
            }
            let pos = ctx.read_response(Id::new(control)).unwrap().rect.center();
            frame(
                &mut app,
                &ctx,
                vec![egui::Event::PointerMoved(pos), pointer(pos, true)],
            );
            frame(&mut app, &ctx, vec![pointer(pos, false)]);
            frame(&mut app, &ctx, vec![]);
            assert!(egui::Popup::is_any_open(&ctx), "{control} did not open");
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

fn click_control(app: &mut Tackle, ctx: &egui::Context, id: Id) {
    for _ in 0..8 {
        frame(app, ctx, vec![]);
    }
    let pos = ctx
        .read_response(id)
        .expect("control rendered")
        .rect
        .center();
    frame(
        app,
        ctx,
        vec![egui::Event::PointerMoved(pos), pointer(pos, true)],
    );
    frame(app, ctx, vec![pointer(pos, false)]);
    frame(app, ctx, vec![]);
}

#[test]
fn logout_and_local_sign_in_preserve_workspace_and_scope_shortcuts() {
    let (mut app, ctx, dir) = fixture("local_sign_in");
    let before_disk = std::fs::read(&app.base_repo.path).unwrap();
    let before_state = serde_json::to_value(&*app.state).unwrap();
    let teamspace = app.teamspace;
    let project = app.project;
    app.view = View::Settings;
    click_control(&mut app, &ctx, Id::new("settings_logout"));
    assert!(app.view == View::SignIn);
    assert!(app.auth.username.is_none());
    assert!(ctx.memory(|memory| memory.has_focus(Id::new("sign_in_username"))));
    click_control(&mut app, &ctx, Id::new("sign_in_submit"));
    assert!(app.view == View::SignIn, "Empty fields cannot sign in");
    click_control(&mut app, &ctx, Id::new("sign_in_username"));
    frame(&mut app, &ctx, vec![egui::Event::Text("nora".into())]);
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(app.view == View::SignIn, "Both fields are required");
    for shortcut in [
        egui::Key::N,
        egui::Key::Comma,
        egui::Key::F,
        egui::Key::Num1,
        egui::Key::Num2,
        egui::Key::Num3,
        egui::Key::Num4,
        egui::Key::Slash,
    ] {
        press(&mut app, &ctx, shortcut, egui::Modifiers::COMMAND);
        assert!(app.view == View::SignIn);
        assert!(app.dialog.is_none());
    }
    click_control(&mut app, &ctx, Id::new("sign_in_username"));
    press(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
    assert!(ctx.memory(|memory| memory.has_focus(Id::new("sign_in_password"))));
    frame(&mut app, &ctx, vec![egui::Event::Text("local-only".into())]);
    press(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::SHIFT);
    assert!(ctx.memory(|memory| memory.has_focus(Id::new("sign_in_username"))));
    press(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(app.view == View::Board);
    assert_eq!(app.teamspace, teamspace);
    assert_eq!(app.project, project);
    assert_eq!(app.auth.username.as_deref(), Some("nora"));
    assert_eq!(serde_json::to_value(&*app.state).unwrap(), before_state);
    assert_eq!(std::fs::read(&app.base_repo.path).unwrap(), before_disk);

    app.view = View::Settings;
    click_control(&mut app, &ctx, Id::new("settings_logout"));
    // Signing in clears both fields; the next welcome page starts empty.
    click_control(&mut app, &ctx, Id::new("sign_in_submit"));
    assert!(app.view == View::SignIn);
    click_control(&mut app, &ctx, Id::new("sign_in_username"));
    frame(&mut app, &ctx, vec![egui::Event::Text("   ".into())]);
    click_control(&mut app, &ctx, Id::new("sign_in_password"));
    frame(&mut app, &ctx, vec![egui::Event::Text("password".into())]);
    click_control(&mut app, &ctx, Id::new("sign_in_submit"));
    assert!(app.view == View::SignIn, "Whitespace usernames are empty");
    click_control(&mut app, &ctx, Id::new("sign_in_username"));
    frame(&mut app, &ctx, vec![egui::Event::Text("nora".into())]);
    click_control(&mut app, &ctx, Id::new("sign_in_submit"));
    assert!(
        app.view == View::Board,
        "Mouse submission returns to the board"
    );
    assert_eq!(std::fs::read(&app.base_repo.path).unwrap(), before_disk);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn create_user_switches_forms_and_opens_an_empty_account() {
    let (mut app, ctx, dir) = fixture("create_local_user");
    let before = std::fs::read(&app.base_repo.path).unwrap();
    app.log_out(&ctx);
    click_control(&mut app, &ctx, Id::new("sign_in_create_user"));
    assert!(ctx.memory(|memory| memory.has_focus(Id::new("sign_in_username"))));
    click_control(&mut app, &ctx, Id::new("sign_in_submit"));
    assert!(app.view == View::SignIn);
    click_control(&mut app, &ctx, Id::new("sign_in_username"));
    frame(&mut app, &ctx, vec![egui::Event::Text("new-user".into())]);
    press(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::Text("local-password".into())],
    );
    // Returning to sign in discards the creation fields.
    click_control(&mut app, &ctx, Id::new("sign_in_create_user"));
    click_control(&mut app, &ctx, Id::new("sign_in_submit"));
    assert!(app.view == View::SignIn);
    click_control(&mut app, &ctx, Id::new("sign_in_create_user"));
    frame(&mut app, &ctx, vec![egui::Event::Text("new-user".into())]);
    press(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::Text("local-password".into())],
    );
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(app.view == View::Settings);
    assert_eq!(std::fs::read(&app.base_repo.path).unwrap(), before);
    assert!(app.state.teamspaces.is_empty());
    assert!(app.state.projects.is_empty());
    assert!(app.state.issues.is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejected_authentication_keeps_welcome_open_and_workspace_intact() {
    let (mut app, ctx, dir) = fixture("rejected_authentication");
    let before = std::fs::read(&app.base_repo.path).unwrap();
    app.log_out(&ctx);
    app.auth.test_result = Some(Err("Incorrect username or password.".into()));
    click_control(&mut app, &ctx, Id::new("sign_in_username"));
    frame(&mut app, &ctx, vec![egui::Event::Text("user".into())]);
    press(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
    frame(&mut app, &ctx, vec![egui::Event::Text("wrong".into())]);
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(app.view == View::SignIn);
    assert!(!app.auth.busy());
    assert_eq!(std::fs::read(&app.base_repo.path).unwrap(), before);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn welcome_fits_minimum_window_and_retains_read_only_storage_error() {
    let (mut app, ctx, dir) = fixture("sign_in_read_only");
    let malformed = b"Unsupported or damaged workspace";
    std::fs::write(&app.repo.path, malformed).unwrap();
    app.state = Workspace::empty().into();
    app.teamspace = 0;
    app.project = None;
    app.storage_blocked = true;
    app.error = "Saved data could not be loaded. The file has been preserved.".into();
    app.view = View::Settings;
    click_control(&mut app, &ctx, Id::new("settings_logout"));
    assert!(app.view == View::SignIn);
    for size in [
        Vec2::new(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT),
        Vec2::new(1480.0, 940.0),
    ] {
        for _ in 0..3 {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    ..Default::default()
                },
                |ctx| app.render(ctx),
            );
        }
        for id in [
            "sign_in_username",
            "sign_in_password",
            "sign_in_submit",
            "sign_in_create_user",
        ] {
            let rect = ctx.read_response(Id::new(id)).unwrap().rect;
            assert!(
                rect.left() >= 0.0 && rect.right() <= size.x && rect.bottom() < size.y,
                "{id}: {rect:?} in {size:?}"
            );
        }
    }
    click_control(&mut app, &ctx, Id::new("sign_in_username"));
    frame(&mut app, &ctx, vec![egui::Event::Text("local".into())]);
    click_control(&mut app, &ctx, Id::new("sign_in_password"));
    frame(&mut app, &ctx, vec![egui::Event::Text("welcome".into())]);
    click_control(&mut app, &ctx, Id::new("sign_in_submit"));
    assert!(app.view == View::Board);
    assert!(!app.storage_blocked);
    assert!(app.error.is_empty());
    assert_eq!(std::fs::read(&app.base_repo.path).unwrap(), malformed);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn custom_issue_properties_save_and_clear_without_changing_the_saved_draft_early() {
    let (mut app, ctx, dir) = fixture("custom_issue_properties");
    let count = app.state.issues.len();
    app.new_issue(Status::Backlog);
    if let Some(Dialog::Issue { draft, .. }) = &mut app.dialog {
        draft.title = "Plan the launch".into();
    }
    for (field, value) in [
        ("issue_label_picker", "Accessibility"),
        ("issue_estimate", "4294967295"),
    ] {
        click_control(&mut app, &ctx, Id::new(field));
        press(&mut app, &ctx, egui::Key::A, egui::Modifiers::COMMAND);
        frame(&mut app, &ctx, vec![egui::Event::Text(value.into())]);
    }
    assert_eq!(app.repo.load().unwrap().unwrap().issues.len(), count);
    press(&mut app, &ctx, egui::Key::A, egui::Modifiers::COMMAND);
    frame(&mut app, &ctx, vec![egui::Event::Text("4294967296".into())]);
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::COMMAND);
    assert!(app.dialog.is_some());
    assert_eq!(app.repo.load().unwrap().unwrap().issues.len(), count);
    press(&mut app, &ctx, egui::Key::A, egui::Modifiers::COMMAND);
    frame(&mut app, &ctx, vec![egui::Event::Text("4294967295".into())]);
    save_dialog(&mut app, &ctx);
    let saved = app
        .repo
        .load()
        .unwrap()
        .unwrap()
        .issues
        .last()
        .unwrap()
        .clone();
    assert_eq!(saved.label, "Accessibility");
    assert_eq!(saved.estimate, u32::MAX);

    let id = saved.id;
    app.show_dialog(Dialog::Issue {
        draft: saved,
        is_new: false,
        confirm_delete: false,
    });
    for field in ["issue_label_picker", "issue_estimate"] {
        click_control(&mut app, &ctx, Id::new(field));
        press(&mut app, &ctx, egui::Key::A, egui::Modifiers::COMMAND);
        press(&mut app, &ctx, egui::Key::Backspace, egui::Modifiers::NONE);
    }
    save_dialog(&mut app, &ctx);
    let state = app.repo.load().unwrap().unwrap();
    let saved = state.issues.iter().find(|issue| issue.id == id).unwrap();
    assert!(saved.label.is_empty());
    assert_eq!(saved.estimate, 0);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn long_project_and_label_badges_stay_inside_their_modal_columns() {
    let (mut app, ctx, dir) = fixture("long_badges");
    Arc::make_mut(&mut app.state).projects[0].name =
        "Platform infrastructure and developer experience ".repeat(6);
    for size in [
        Vec2::new(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT),
        Vec2::new(1480.0, 940.0),
    ] {
        for is_new in [false, true] {
            let mut draft = app.state.issues[0].clone();
            draft.label = "Developer experience improvements ".repeat(4);
            app.show_dialog(Dialog::Issue {
                draft,
                is_new,
                confirm_delete: false,
            });
            for _ in 0..3 {
                let _ = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                        ..Default::default()
                    },
                    |ctx| app.render(ctx),
                );
            }
            let title = ctx.read_response(Id::new("issue_title")).unwrap().rect;
            let header = ctx
                .read_response(Id::new("issue_header_project"))
                .unwrap()
                .rect;
            assert!(
                header.width() <= 240.0 && header.left() >= title.left() - 12.0,
                "{header:?} vs {title:?}"
            );
            for (control, caption) in [
                ("issue_project", "Project"),
                ("issue_label_picker", "Label"),
            ] {
                let badge = ctx.read_response(Id::new(control)).unwrap().rect;
                let label = ctx
                    .read_response(Id::new(("issue_property_caption", caption)))
                    .unwrap()
                    .rect;
                assert!(badge.left() >= label.right(), "{badge:?} vs {label:?}");
                assert!(
                    badge.right() <= size.x && badge.height() <= 32.0,
                    "{badge:?}"
                );
            }
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn pictures_are_draft_only_until_saved_and_reopen_in_the_editor() {
    let (mut app, ctx, dir) = fixture("image_draft");
    let original = app.state.issues[0].clone();
    let pic =
        tackle::pictures::Picture::from_rgba(2, 1, &[255, 0, 0, 255, 0, 255, 0, 255]).unwrap();
    app.show_dialog(Dialog::Issue {
        draft: original.clone(),
        is_new: false,
        confirm_delete: false,
    });
    if let Some(Dialog::Issue { draft, .. }) = &mut app.dialog {
        draft.pictures.push(pic.clone());
    }
    frame(&mut app, &ctx, vec![]);
    frame(&mut app, &ctx, vec![]);
    assert!(
        app.repo.load().unwrap().unwrap().issues[0]
            .pictures
            .is_empty()
    );
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert!(app.dialog.is_none());
    assert!(app.state.issues[0].pictures.is_empty());
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    app.show_dialog(Dialog::Issue {
        draft: original,
        is_new: false,
        confirm_delete: false,
    });
    if let Some(Dialog::Issue { draft, .. }) = &mut app.dialog {
        draft.pictures.push(pic);
    }
    save_dialog(&mut app, &ctx);
    assert!(app.dialog.is_none(), "{}", app.dialog_error);
    let restored = app.repo.load().unwrap().unwrap().issues[0].clone();
    assert_eq!(restored.pictures.len(), 1);
    app.show_dialog(Dialog::Issue {
        draft: restored,
        is_new: false,
        confirm_delete: false,
    });
    frame(&mut app, &ctx, vec![]);
    assert!(
        ctx.read_response(Id::new("issue_markdown_preview"))
            .is_some()
    );
    frame(&mut app, &ctx, vec![]);
    let picture_id = app.state.issues[0].pictures[0].id.clone();
    let pos = ctx
        .read_response(Id::new(("issue_picture", &picture_id)))
        .unwrap()
        .rect
        .center();
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(pos), pointer(pos, true)],
    );
    frame(&mut app, &ctx, vec![pointer(pos, false)]);
    assert!(app.picture_editor.preview_is_open());
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert!(!app.picture_editor.preview_is_open());
    assert!(
        app.dialog.is_some(),
        "Closing a picture must keep the issue editor open"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn description_pictures_wrap_and_close_button_removes_only_the_draft_picture() {
    let (mut app, ctx, dir) = fixture("picture_wrap");
    let mut draft = app.state.issues[0].clone();
    draft.description.clear();
    for _ in 0..5 {
        draft.pictures.push(
            tackle::pictures::Picture::from_rgba(2, 1, &[255, 0, 0, 255, 0, 255, 0, 255]).unwrap(),
        );
    }
    let ids: Vec<_> = draft.pictures.iter().map(|p| p.id.clone()).collect();
    app.show_dialog(Dialog::Issue {
        draft,
        is_new: false,
        confirm_delete: false,
    });
    for _ in 0..6 {
        frame(&mut app, &ctx, vec![]);
    }
    click_control(&mut app, &ctx, Id::new("issue_description_write"));
    let rects: Vec<_> = ids
        .iter()
        .map(|id| {
            ctx.read_response(Id::new(("issue_picture", id)))
                .unwrap()
                .rect
        })
        .collect();
    assert!((rects[0].top() - rects[1].top()).abs() < 1.0);
    assert!(rects[1].left() > rects[0].right());
    let wrapped = rects
        .iter()
        .find(|rect| rect.top() > rects[0].bottom())
        .expect("Pictures should wrap onto a second row");
    assert!((wrapped.left() - rects[0].left()).abs() < 1.0);
    let remove = ctx
        .read_response(Id::new(("remove_issue_picture", &ids[0])))
        .unwrap()
        .rect;
    assert!(rects[0].contains_rect(remove));
    let pos = remove.center();
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(pos), pointer(pos, true)],
    );
    frame(&mut app, &ctx, vec![pointer(pos, false)]);
    assert!(
        !app.picture_editor.preview_is_open(),
        "The remove button must not also open the picture"
    );
    if let Some(Dialog::Issue { draft, .. }) = &app.dialog {
        assert_eq!(
            draft.pictures.iter().map(|p| &p.id).collect::<Vec<_>>(),
            ids[1..].iter().collect::<Vec<_>>()
        );
    } else {
        panic!("The issue editor must stay open");
    }
    assert!(
        app.repo.load().unwrap().unwrap().issues[0]
            .pictures
            .is_empty()
    );
    save_dialog(&mut app, &ctx);
    assert!(app.dialog.is_none(), "{}", app.dialog_error);
    assert_eq!(
        app.repo.load().unwrap().unwrap().issues[0].pictures.len(),
        ids.len() - 1
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn deletion_dialog_actions_remain_near_the_confirmation_field() {
    let (mut app, ctx, dir) = fixture("deletion_dialog_layout");
    Arc::make_mut(&mut app.state).projects[0].name =
        "Platform infrastructure and developer experience ".repeat(2);
    Arc::make_mut(&mut app.state).teamspaces[0].name =
        "Design and engineering workspace ".repeat(3);
    for size in [
        Vec2::new(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT),
        Vec2::new(1480.0, 940.0),
    ] {
        for kind in ["project", "workspace"] {
            for show_error in [false, true] {
                // Reuse the editor's modal after a taller issue dialog has been
                // opened. egui remembers the Area size across dialog types.
                app.new_issue(Status::Backlog);
                for _ in 0..4 {
                    let _ = ctx.run(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ctx| app.render(ctx),
                    );
                }
                let _ = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                        events: vec![key(egui::Key::Escape, egui::Modifiers::NONE)],
                        ..Default::default()
                    },
                    |ctx| app.render(ctx),
                );
                assert!(app.dialog.is_none());
                let dialog = if kind == "project" {
                    Dialog::DeleteProject {
                        id: app.project.unwrap(),
                        confirmation: String::new(),
                        focus_name: true,
                    }
                } else {
                    Dialog::DeleteWorkspace {
                        id: app.teamspace,
                        confirmation: String::new(),
                        focus_name: true,
                    }
                };
                app.show_dialog(dialog);
                if show_error {
                    app.dialog_error = "The backup could not be saved. Check the folder permissions and try again.".into();
                }
                for _ in 0..4 {
                    let _ = ctx.run(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ctx| app.render(ctx),
                    );
                }
                let field = ctx
                    .read_response(Id::new(format!("delete_{kind}_name")))
                    .unwrap()
                    .rect;
                let cancel = ctx
                    .read_response(Id::new(format!("cancel_delete_{kind}")))
                    .unwrap()
                    .rect;
                let delete = ctx
                    .read_response(Id::new(format!("confirm_delete_{kind}")))
                    .unwrap()
                    .rect;
                let gap = cancel.top() - field.bottom();
                assert!(
                    (0.0..110.0).contains(&gap),
                    "{kind} at {size:?}, error={show_error}: field {field:?}, cancel {cancel:?}"
                );
                assert!((cancel.center().y - delete.center().y).abs() < 1.0);
                assert!(cancel.right() < delete.left() && delete.bottom() < size.y);
                let modal = ctx
                    .memory(|memory| memory.area_rect(Id::new("editor")))
                    .unwrap();
                assert!(
                    (0.0..32.0).contains(&(modal.bottom() - delete.bottom())),
                    "{kind} at {size:?}, error={show_error}: modal {modal:?}, button {delete:?}"
                );
            }
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn settings_scroll_stays_below_the_fixed_header() {
    let (mut app, ctx, dir) = fixture("settings_scroll");
    app.view = View::Settings;
    for number in 1..=5 {
        Arc::make_mut(&mut app.state)
            .add_project(
                app.teamspace,
                "Extra project",
                &format!("EX{number}"),
                "",
                0,
            )
            .unwrap();
    }
    let render = |app: &mut Tackle, events| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT),
                )),
                events,
                ..Default::default()
            },
            |ctx| app.render(ctx),
        )
    };
    render(&mut app, vec![]);
    let logout = || ctx.read_response(Id::new("settings_logout")).unwrap();
    let start = logout().rect.center();
    render(
        &mut app,
        vec![
            egui::Event::PointerMoved(start),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0.0, HEADER_HEIGHT - start.y),
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    for _ in 0..30 {
        render(&mut app, vec![]);
    }
    let output = render(&mut app, vec![]);
    let logout = logout();
    assert!(
        logout.rect.top() < HEADER_HEIGHT && logout.rect.bottom() > HEADER_HEIGHT,
        "wheel scroll from {start:?} should bring Log out across the header edge: {:?}",
        logout.rect
    );
    assert_eq!(logout.interact_rect.top(), HEADER_HEIGHT);
    assert!(output.shapes.iter().any(|shape| {
        matches!(&shape.shape, egui::epaint::Shape::Text(text) if text.galley.text() == "Log out")
            && shape.clip_rect.top() == HEADER_HEIGHT
    }));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn creating_workspace_from_settings_keeps_storage_selection_in_the_draft() {
    let (mut app, ctx, dir) = fixture("settings_create_workspace");
    app.view = View::Settings;
    let current = app.teamspace;
    press(
        &mut app,
        &ctx,
        egui::Key::N,
        egui::Modifiers::COMMAND | egui::Modifiers::ALT,
    );
    click_control(&mut app, &ctx, Id::new(("new_workspace_storage", "mongo")));
    assert!(matches!(
        app.dialog,
        Some(Dialog::Teamspace {
            storage: Storage::Mongo,
            ..
        })
    ));
    press(&mut app, &ctx, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(app.dialog.is_none());
    assert_eq!(app.teamspace, current);
    assert!(app.workspace_accounts.storage(current) == Storage::Local);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn settings_delete_requires_confirmation_without_backup_and_selects_remaining_workspace() {
    let (mut app, ctx, dir) = fixture("settings_delete");
    let deleting = app.teamspace;
    let name = app.state.teamspaces[0].name.clone();
    let keep = Arc::make_mut(&mut app.state)
        .add_teamspace("Keep this workspace")
        .unwrap();
    let project = Arc::make_mut(&mut app.state)
        .add_project(keep, "Keep", "KEEP", "", 0)
        .unwrap();
    app.repo.save(&app.state).unwrap();
    let before = std::fs::read(&app.repo.path).unwrap();
    let click = |app: &mut Tackle, id: &str| {
        let pos = ctx.read_response(Id::new(id)).unwrap().rect.center();
        frame(
            app,
            &ctx,
            vec![egui::Event::PointerMoved(pos), pointer(pos, true)],
        );
        frame(app, &ctx, vec![pointer(pos, false)]);
        for _ in 0..6 {
            frame(app, &ctx, vec![]);
        }
    };
    for _ in 0..6 {
        frame(&mut app, &ctx, vec![]);
    }
    click(&mut app, "open_settings");
    assert!(app.view == View::Settings);
    click(&mut app, "settings_delete");
    assert!(matches!(app.dialog, Some(Dialog::DeleteWorkspace { .. })));
    click(&mut app, "cancel_delete_workspace");
    assert!(app.dialog.is_none());
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), before);
    click(&mut app, "settings_delete");
    if let Some(Dialog::DeleteWorkspace { confirmation, .. }) = &mut app.dialog {
        *confirmation = "wrong name".into();
    }
    save_dialog(&mut app, &ctx);
    assert!(app.dialog.is_some());
    assert!(!app.dialog_error.is_empty());
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), before);
    if let Some(Dialog::DeleteWorkspace { confirmation, .. }) = &mut app.dialog {
        *confirmation = name;
    }
    save_dialog(&mut app, &ctx);
    assert!(app.dialog.is_none(), "{}", app.dialog_error);
    assert!(app.view == View::Settings);
    assert_eq!(app.teamspace, keep);
    assert_eq!(app.project, Some(project));
    assert!(app.state.teamspaces.iter().all(|t| t.id != deleting));
    assert!(!dir.join("backups").exists());
    assert_eq!(app.repo.load().unwrap().unwrap().teamspaces.len(), 1);
    assert!(
        app.delete_workspace(keep, "Keep this workspace", &ctx)
            .is_ok()
    );
    frame(&mut app, &ctx, vec![]);
    assert!(app.state.teamspaces.is_empty());
    assert_eq!(app.teamspace, 0);
    assert!(app.project.is_none());
    for _ in 0..6 {
        frame(&mut app, &ctx, vec![]);
    }
    click(&mut app, "settings_create");
    assert!(matches!(app.dialog, Some(Dialog::Teamspace { .. })));
    assert!(app.repo.load().unwrap().unwrap().teamspaces.is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn settings_deletes_one_project_with_confirmation_backup_and_empty_project_handling() {
    let (mut app, ctx, dir) = fixture("delete_project");
    let team = app.teamspace;
    let deleting = app.project.unwrap();
    let name = app
        .state
        .projects
        .iter()
        .find(|p| p.id == deleting)
        .unwrap()
        .name
        .clone();
    let before = std::fs::read(&app.repo.path).unwrap();
    let kept: Vec<_> = app
        .state
        .issues
        .iter()
        .filter(|i| i.project_id != deleting)
        .map(|i| serde_json::to_value(i).unwrap())
        .collect();
    app.view = View::Settings;
    let click = |app: &mut Tackle, id: Id| {
        let pos = ctx.read_response(id).unwrap().rect.center();
        frame(
            app,
            &ctx,
            vec![egui::Event::PointerMoved(pos), pointer(pos, true)],
        );
        frame(app, &ctx, vec![pointer(pos, false)]);
        for _ in 0..6 {
            frame(app, &ctx, vec![]);
        }
    };
    for _ in 0..6 {
        frame(&mut app, &ctx, vec![]);
    }
    click(&mut app, Id::new(("settings_delete_project", deleting)));
    assert!(matches!(app.dialog, Some(Dialog::DeleteProject { .. })));
    click(&mut app, Id::new("cancel_delete_project"));
    assert!(app.dialog.is_none());
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), before);
    click(&mut app, Id::new(("settings_delete_project", deleting)));
    if let Some(Dialog::DeleteProject { confirmation, .. }) = &mut app.dialog {
        *confirmation = "wrong name".into();
    }
    save_dialog(&mut app, &ctx);
    assert!(app.dialog.is_some());
    assert!(!app.dialog_error.is_empty());
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), before);
    std::fs::write(dir.join("backups"), b"occupied").unwrap();
    assert!(app.delete_project(deleting, &name).is_err());
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), before);
    assert!(app.state.projects.iter().any(|p| p.id == deleting));
    std::fs::remove_file(dir.join("backups")).unwrap();
    if let Some(Dialog::DeleteProject { confirmation, .. }) = &mut app.dialog {
        *confirmation = name;
    }
    save_dialog(&mut app, &ctx);
    assert!(app.dialog.is_none(), "{}", app.dialog_error);
    assert!(app.view == View::Settings);
    assert_eq!(app.teamspace, team);
    assert_ne!(app.project, Some(deleting));
    assert!(!app.state.projects.iter().any(|p| p.id == deleting));
    assert_eq!(
        app.state
            .issues
            .iter()
            .map(|i| serde_json::to_value(i).unwrap())
            .collect::<Vec<_>>(),
        kept
    );
    let backups: Vec<_> = std::fs::read_dir(dir.join("backups"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(backups.len(), 1);
    assert_eq!(std::fs::read(&backups[0]).unwrap(), before);
    let remaining: Vec<_> = app
        .state
        .projects
        .iter()
        .map(|p| (p.id, p.name.clone()))
        .collect();
    for (id, name) in remaining {
        app.delete_project(id, &name).unwrap();
    }
    assert_eq!(app.teamspace, team);
    assert!(app.project.is_none());
    assert_eq!(app.state.teamspaces.len(), 1);
    assert!(app.repo.load().unwrap().unwrap().projects.is_empty());
    app.new_issue(Status::Backlog);
    assert!(matches!(app.dialog, Some(Dialog::Project { .. })));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn workspace_delete_failure_or_external_changes_preserve_app_state() {
    let (mut app, ctx, dir) = fixture("settings_failure");
    let before = serde_json::to_value(&*app.state).unwrap();
    let bytes = std::fs::read(&app.repo.path).unwrap();
    let id = app.teamspace;
    let name = app.state.teamspaces[0].name.clone();
    std::fs::write(dir.join("backups"), b"occupied").unwrap();
    app.delete_workspace(id, &name, &ctx).unwrap();
    frame(&mut app, &ctx, vec![]);
    assert!(!app.dialog_error.is_empty());
    assert_eq!(serde_json::to_value(&*app.state).unwrap(), before);
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), bytes);
    std::fs::remove_file(dir.join("backups")).unwrap();
    std::fs::create_dir(app.repo.path.with_extension("json.tmp")).unwrap();
    app.delete_workspace(id, &name, &ctx).unwrap();
    frame(&mut app, &ctx, vec![]);
    assert!(!app.dialog_error.is_empty());
    assert_eq!(serde_json::to_value(&*app.state).unwrap(), before);
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), bytes);
    std::fs::remove_dir(app.repo.path.with_extension("json.tmp")).unwrap();
    let mut changed = (*app.state).clone();
    changed.add_teamspace("Changed elsewhere").unwrap();
    app.repo.save(&changed).unwrap();
    assert!(
        app.delete_workspace(id, &name, &ctx)
            .unwrap_err()
            .contains("another app instance")
    );
    assert_eq!(serde_json::to_value(&*app.state).unwrap(), before);
    assert_eq!(app.repo.load().unwrap().unwrap().teamspaces.len(), 2);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn permanent_workspace_deletion_failure_keeps_saved_data_and_can_be_retried() {
    let (mut app, ctx, dir) = fixture("permanent_delete_remote_failure");
    let id = app.teamspace;
    let name = app.state.teamspaces[0].name.clone();
    let before = std::fs::read(&app.repo.path).unwrap();
    let memory = serde_json::to_value(&*app.state).unwrap();
    app.workspace_deletion.test_result = Some(Err("Could not connect to MongoDB.".into()));
    app.delete_workspace(id, &name, &ctx).unwrap();
    assert!(app.workspace_deletion.busy());
    frame(&mut app, &ctx, vec![]);
    assert_eq!(serde_json::to_value(&*app.state).unwrap(), memory);
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), before);
    assert!(app.dialog_error.contains("Could not connect"));
    assert!(!dir.join("backups").exists());
    app.workspace_deletion.test_result = Some(Ok(()));
    app.delete_workspace(id, &name, &ctx).unwrap();
    frame(&mut app, &ctx, vec![]);
    assert!(app.state.teamspaces.is_empty());
    assert!(app.repo.load().unwrap().unwrap().teamspaces.is_empty());
    assert!(!dir.join("backups").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn deletion_receipts_prevent_another_instance_from_saving_stale_workspace_contents() {
    let (mut app, ctx, dir) = fixture("permanent_delete_stale_instance");
    app.create_workspace("Shared", Storage::Mongo).unwrap();
    for _ in 0..4 {
        frame(&mut app, &ctx, vec![]);
    }
    let id = app.teamspace;
    let remote = app.workspace_accounts.remote_id(id).unwrap().to_owned();
    app.base_repo.save_deleted_workspace_ids(&[remote]).unwrap();
    let before = std::fs::read(&app.repo.path).unwrap();
    assert!(
        app.commit(move |state| {
            state
                .teamspaces
                .iter_mut()
                .find(|team| team.id == id)
                .unwrap()
                .name = "Must not save".into();
            Ok(())
        })
        .is_err()
    );
    assert!(
        app.commit_with_backup(move |state| state.delete_teamspace(id))
            .is_err()
    );
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), before);
    assert!(!dir.join("backups").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn remembered_account_purges_pending_deleted_workspace_and_backups_without_network_access() {
    let (app, _ctx, dir) = fixture("permanent_delete_offline_receipt");
    let loaded =
        account_loading::Loaded::for_test(&app.base_repo, "receipt-user", Workspace::demo())
            .unwrap();
    let remote = mongodb::bson::oid::ObjectId::new().to_hex();
    loaded
        .repo
        .save_workspace_links(&vec![workspace_accounts::Link {
            storage: crate::workspace_accounts::Storage::Mongo,
            local_id: loaded.state.teamspaces[0].id,
            username: "receipt-user".into(),
            workspace_id: remote.clone(),
            synced: false,
            registered: true,
            id_map: Default::default(),
            remote_next_id: loaded.state.next_id,
            remote_revision: None,
            base: None,
            conflicts: vec![],
            revision: 0,
        }])
        .unwrap();
    let backup = loaded.repo.save_with_backup(&loaded.state).unwrap();
    let unrelated = std::fs::read(&app.base_repo.path).unwrap();
    app.base_repo
        .save_deleted_workspace_ids(std::slice::from_ref(&remote))
        .unwrap();
    let restored = account_loading::Loaded::cached(&app.base_repo, "receipt-user").unwrap();
    assert!(restored.state.teamspaces.is_empty() && restored.state.issues.is_empty());
    assert!(!backup.exists());
    assert!(
        workspace_accounts::Registry::read_links(&loaded.repo)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        app.base_repo.load_deleted_workspace_ids().unwrap(),
        vec![remote]
    );
    assert_eq!(std::fs::read(&app.base_repo.path).unwrap(), unrelated);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn teamspace_editor_focuses_name_and_keeps_validation_in_the_dialog() {
    let (mut app, ctx, dir) = fixture("teamspace_validation");
    let count = app.state.teamspaces.len();
    app.show_dialog(Dialog::Teamspace {
        storage: Storage::Local,
        name: String::new(),
        focus_name: true,
    });
    frame(&mut app, &ctx, vec![]);
    frame(&mut app, &ctx, vec![]);
    assert!(ctx.memory(|m| m.has_focus(Id::new("teamspace_name"))));
    save_dialog(&mut app, &ctx);
    assert!(app.dialog.is_some());
    assert_eq!(app.state.teamspaces.len(), count);
    assert!(app.dialog_error.contains("name"));
    if let Some(Dialog::Teamspace { name, .. }) = &mut app.dialog {
        *name = "Studio".into();
    }
    save_dialog(&mut app, &ctx);
    assert!(app.dialog_error.contains("already exists"));
    assert_eq!(app.repo.load().unwrap().unwrap().teamspaces.len(), count);
    if let Some(Dialog::Teamspace { name, .. }) = &mut app.dialog {
        *name = "Design studio".into();
    }
    save_dialog(&mut app, &ctx);
    assert!(app.dialog.is_none());
    assert_eq!(
        app.repo.load().unwrap().unwrap().teamspaces.len(),
        count + 1
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn workspace_menu_switches_teamspaces_and_opens_creation() {
    let (mut app, ctx, dir) = fixture("workspace_menu");
    let second = Arc::make_mut(&mut app.state)
        .add_teamspace("A second workspace with a long name")
        .unwrap();
    let project = Arc::make_mut(&mut app.state)
        .add_project(second, "Mobile", "MOB", "", 1)
        .unwrap();
    app.search = "PLT".into();
    frame(&mut app, &ctx, vec![]);
    frame(&mut app, &ctx, vec![]);
    let click = |app: &mut Tackle, id: Id| {
        let pos = ctx
            .read_response(id)
            .expect("switcher item rendered")
            .rect
            .center();
        frame(
            app,
            &ctx,
            vec![egui::Event::PointerMoved(pos), pointer(pos, true)],
        );
        frame(app, &ctx, vec![pointer(pos, false)]);
        frame(app, &ctx, vec![]);
    };
    click(&mut app, Id::new("workspace_switch"));
    click(&mut app, Id::new(("workspace_choice", second)));
    assert_eq!(app.teamspace, second);
    assert_eq!(app.project, Some(project));
    assert!(app.search.is_empty());
    click(&mut app, Id::new("workspace_switch"));
    click(&mut app, Id::new("workspace_create"));
    assert!(matches!(app.dialog, Some(Dialog::Teamspace { .. })));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn today_aggregates_workspace_projects_and_excludes_old_done_and_backlog() {
    let (mut app, _ctx, dir) = fixture("today_filter");
    let website = app.state.projects[1].id;
    let id = app
        .state
        .issues
        .iter()
        .find(|i| i.project_id == website)
        .unwrap()
        .id;
    Arc::make_mut(&mut app.state)
        .move_issue(id, Status::InReview, None)
        .unwrap();
    let now = chrono::Utc::now().timestamp();
    let old = Arc::make_mut(&mut app.state)
        .issues
        .iter_mut()
        .find(|i| i.status == Status::Done)
        .unwrap();
    let old_id = old.id;
    old.completed_at = Some(now - 3 * 86400);
    let current = app
        .state
        .issues
        .iter()
        .find(|i| i.status == Status::Done && i.id != old_id)
        .unwrap()
        .id;
    let other = Arc::make_mut(&mut app.state)
        .add_teamspace("Another workspace")
        .unwrap();
    let other_project = Arc::make_mut(&mut app.state)
        .add_project(other, "Other", "OTHER", "", 0)
        .unwrap();
    let mut issue = app.state.issues[0].clone();
    issue.project_id = other_project;
    issue.status = Status::InProgress;
    let foreign = Arc::make_mut(&mut app.state).add_issue(issue).unwrap();
    app.open_today();
    app.project = Some(app.state.projects[0].id);
    let today = app.filtered_issues();
    assert!(today.iter().any(|i| i.id == id));
    assert!(today.iter().any(|i| i.id == current));
    assert!(
        today
            .iter()
            .all(|i| i.id != old_id && i.id != foreign && i.status != Status::Backlog)
    );
    app.search = "WEB-1".into();
    assert_eq!(app.filtered_issues().len(), 1);
    app.search.clear();
    Arc::make_mut(&mut app.state)
        .issues
        .iter_mut()
        .find(|i| i.id == current)
        .unwrap()
        .completed_at = None;
    assert!(!app.filtered_issues().iter().any(|i| i.id == current));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn dragging_today_updates_real_project_and_project_moves_update_today() {
    let (mut app, ctx, dir) = fixture("today_drag");
    let project = app.state.projects[1].id;
    let id = app
        .state
        .issues
        .iter()
        .find(|i| i.project_id == project)
        .unwrap()
        .id;
    let number = app.state.issues.iter().find(|i| i.id == id).unwrap().number;
    Arc::make_mut(&mut app.state)
        .move_issue(id, Status::InProgress, None)
        .unwrap();
    app.repo.save(&app.state).unwrap();
    for _ in 0..6 {
        frame(&mut app, &ctx, vec![]);
    }
    let today = ctx
        .read_response(Id::new("today_nav"))
        .unwrap()
        .rect
        .center();
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(today), pointer(today, true)],
    );
    frame(&mut app, &ctx, vec![pointer(today, false)]);
    for _ in 0..6 {
        frame(&mut app, &ctx, vec![]);
    }
    assert!(app.view == View::Today);
    assert!(
        ctx.read_response(Id::new(("column_drop", Status::Backlog.label())))
            .is_none()
    );
    for status in Status::TODAY {
        assert!(
            ctx.read_response(Id::new(("column_drop", status.label())))
                .is_some()
        );
    }
    let target = ctx
        .read_response(Id::new(("column_drop", Status::InReview.label())))
        .unwrap()
        .rect
        .center();
    begin_drag(&mut app, &ctx, id);
    frame(&mut app, &ctx, vec![egui::Event::PointerMoved(target)]);
    assert!(app.board_state.is_dragging());
    frame(&mut app, &ctx, vec![pointer(target, false)]);
    let saved = app.repo.load().unwrap().unwrap();
    let issue = saved.issues.iter().find(|i| i.id == id).unwrap();
    assert_eq!(issue.status, Status::InReview);
    assert_eq!(issue.project_id, project);
    assert_eq!(issue.number, number);
    app.select_project(Some(project));
    for _ in 0..6 {
        frame(&mut app, &ctx, vec![]);
    }
    assert!(app.view == View::Board);
    let review = ctx
        .read_response(Id::new(("column_drop", Status::InReview.label())))
        .unwrap()
        .rect;
    assert!(review.contains(card(&ctx, id).center()));
    let done = ctx
        .read_response(Id::new(("column_drop", Status::Done.label())))
        .unwrap()
        .rect
        .center();
    begin_drag(&mut app, &ctx, id);
    frame(&mut app, &ctx, vec![egui::Event::PointerMoved(done)]);
    frame(&mut app, &ctx, vec![pointer(done, false)]);
    assert!(
        app.repo
            .load()
            .unwrap()
            .unwrap()
            .issues
            .iter()
            .find(|i| i.id == id)
            .unwrap()
            .completed_at
            .is_some()
    );
    app.open_today();
    for _ in 0..6 {
        frame(&mut app, &ctx, vec![]);
    }
    assert!(
        app.filtered_issues()
            .iter()
            .any(|i| i.id == id && i.status == Status::Done)
    );
    assert!(
        ctx.read_response(Id::new(("column_drop", Status::Done.label())))
            .unwrap()
            .rect
            .contains(card(&ctx, id).center())
    );
    assert_eq!(app.state.issues.len(), 11);
    app.new_issue(app.new_issue_status());
    assert!(matches!(
        app.dialog,
        Some(Dialog::Issue {
            draft: Issue {
                status: Status::InProgress,
                ..
            },
            is_new: true,
            ..
        })
    ));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn filters_respect_teamspace_project_priority_and_search() {
    let (mut app, _ctx, dir) = fixture("filters");
    assert_eq!(app.filtered_issues().len(), 10);
    app.search = "PLT-6".into();
    assert_eq!(
        app.filtered_issues()[0].title,
        "Make search feel instantaneous"
    );
    app.search.clear();
    app.filters.assignee = Some("You".into());
    app.filters.priorities = vec![Priority::High];
    assert_eq!(app.filtered_issues().len(), 1);
    app.select_project(None);
    assert_eq!(app.filtered_issues().len(), 11);
    app.teamspace = Arc::make_mut(&mut app.state)
        .add_teamspace("Another team")
        .unwrap();
    assert!(app.filtered_issues().is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn star_and_subissue_controls_save_and_reopen() {
    let (mut app, ctx, dir) = fixture("issue_detail_controls");
    let original = app.state.issues[1].clone();
    let id = original.id;
    app.show_dialog(Dialog::Issue {
        draft: original,
        is_new: false,
        confirm_delete: false,
    });
    for _ in 0..3 {
        frame(&mut app, &ctx, vec![]);
    }
    let pos = ctx
        .read_response(Id::new("issue_star"))
        .unwrap()
        .rect
        .center();
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(pos), pointer(pos, true)],
    );
    frame(&mut app, &ctx, vec![pointer(pos, false)]);
    assert!(
        !app.state.issues[1].starred,
        "Star changes must stay in the draft until saved"
    );
    click_control(&mut app, &ctx, Id::new(("subtask_add", id)));
    let input = Id::new(("subtask_edit", id, 0_usize));
    assert!(ctx.memory(|memory| memory.has_focus(input)));
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::Text("Verify the reference design".into())],
    );
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    let Some(Dialog::Issue { draft, .. }) = &app.dialog else {
        panic!("Issue editor should remain open")
    };
    assert!(draft.starred);
    assert_eq!(draft.subtasks.len(), 1);
    assert_eq!(draft.subtasks[0].text, "Verify the reference design");
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        }],
    );
    assert!(app.dialog.is_none());
    let saved = app.repo.load().unwrap().unwrap();
    let issue = saved.issues.iter().find(|i| i.id == id).unwrap();
    assert!(issue.starred);
    assert_eq!(issue.subtasks[0].text, "Verify the reference design");
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn drop_settles_after_the_saved_move_and_keeps_click_targets_in_layout() {
    let (mut app, ctx, dir) = fixture("animated_drop");
    for _ in 0..12 {
        frame(&mut app, &ctx, vec![]);
    }
    let id = app.state.issues[0].id;
    let original = card(&ctx, id);
    let target = card(&ctx, app.state.issues[5].id).center();
    begin_drag(&mut app, &ctx, id);
    frame(&mut app, &ctx, vec![egui::Event::PointerMoved(target)]);
    assert_eq!(
        card(&ctx, id),
        original,
        "The source's hit box must not shrink or rotate with its pixels"
    );
    frame(&mut app, &ctx, vec![pointer(target, false)]);
    assert!(!app.board_state.is_dragging());
    assert!(app.board_state.is_settling());
    assert_eq!(
        app.repo
            .load()
            .unwrap()
            .unwrap()
            .issues
            .iter()
            .find(|issue| issue.id == id)
            .unwrap()
            .status,
        Status::InProgress
    );
    // read_response can expose the previous-pass geometry just after a card changes columns.
    frame(&mut app, &ctx, vec![]);
    frame(&mut app, &ctx, vec![]);
    assert!(
        card(&ctx, id).left() > original.right(),
        "source {original:?}, new {:?}, column {:?}",
        card(&ctx, id),
        ctx.read_response(Id::new(("column_drop", Status::InProgress.label())))
            .unwrap()
            .rect
    );
    for _ in 0..20 {
        frame(&mut app, &ctx, vec![]);
    }
    assert!(
        !app.board_state.is_settling(),
        "The settle must finish rather than run an idle animation loop"
    );
    assert!(app.dialog.is_none());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn cancelled_and_failed_drops_return_visually_without_changing_saved_issues() {
    for failed_save in [false, true] {
        let (mut app, ctx, dir) = fixture(if failed_save {
            "animated_failure"
        } else {
            "animated_cancel"
        });
        let saved_path = app.repo.path.clone();
        let before = serde_json::to_value(&*app.state).unwrap();
        frame(&mut app, &ctx, vec![]);
        frame(&mut app, &ctx, vec![]);
        let id = app.state.issues[0].id;
        if failed_save {
            std::fs::write(dir.join("blocked"), b"occupied").unwrap();
            app.repo = Repository::new(dir.join("blocked/workspace.json"));
        }
        let target = if failed_save {
            card(&ctx, app.state.issues[5].id).center()
        } else {
            egui::pos2(100.0, 500.0)
        };
        begin_drag(&mut app, &ctx, id);
        frame(&mut app, &ctx, vec![egui::Event::PointerMoved(target)]);
        frame(&mut app, &ctx, vec![pointer(target, false)]);
        assert!(app.board_state.is_settling());
        assert!(!app.board_state.is_dragging());
        assert_eq!(serde_json::to_value(&*app.state).unwrap(), before);
        for _ in 0..20 {
            frame(&mut app, &ctx, vec![]);
        }
        assert!(!app.board_state.is_settling());
        assert_eq!(
            serde_json::to_value(Repository::new(saved_path).load().unwrap().unwrap()).unwrap(),
            before
        );
        if failed_save {
            assert!(!app.error.is_empty());
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn searching_matches_all_text_fields_and_keeps_workspace_order() {
    let (mut app, _ctx, dir) = fixture("search_fields");
    let project = app.project.unwrap();
    let first = &mut Arc::make_mut(&mut app.state).issues[0];
    first.title = "Café search".into();
    first.description = "Description needle".into();
    first.label = "Label needle".into();
    first.assignee = "Assignee needle".into();
    let id = first.id;
    let identifier = format!("PLT-{} CAFÉ", first.number);
    for query in [
        identifier.as_str(),
        "CAFÉ",
        "description NEEDLE",
        "label needle",
        "assignee NEEDLE",
        "search description", // Preserve matching across neighboring text fields.
    ] {
        app.search = query.into();
        let matches = app.filtered_issues();
        assert_eq!(matches.len(), 1, "query: {query}");
        assert_eq!(matches[0].id, id);
    }
    app.search.clear();
    let expected: Vec<_> = app
        .state
        .issues
        .iter()
        .filter(|issue| issue.project_id == project)
        .map(|issue| issue.id)
        .collect();
    let actual: Vec<_> = app.filtered_issues().iter().map(|issue| issue.id).collect();
    assert_eq!(actual, expected);
    app.filters.label = Some("Label needle".into());
    assert_eq!(app.filtered_issues().len(), 1);
    app.filters.assignee = Some("You".into());
    assert!(app.filtered_issues().is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

fn text_center(output: &egui::FullOutput, label: &str) -> egui::Pos2 {
    fn find(shape: &egui::Shape, label: &str) -> Option<egui::Pos2> {
        match shape {
            egui::Shape::Text(text) if text.galley.text() == label => {
                Some(text.pos + text.galley.size() / 2.0)
            }
            egui::Shape::Vec(shapes) => shapes.iter().find_map(|shape| find(shape, label)),
            _ => None,
        }
    }
    output
        .shapes
        .iter()
        .find_map(|shape| find(&shape.shape, label))
        .unwrap_or_else(|| panic!("text not rendered: {label}"))
}

#[test]
fn filter_panel_footer_actions_share_one_line() {
    let (mut app, ctx, dir) = fixture("filter_footer_alignment");
    app.view = View::Board;
    click_control(&mut app, &ctx, Id::new("issue_filter"));
    let id = Id::new("issue_filter");
    let center = |name: &str| {
        ctx.read_response(id.with(name))
            .unwrap_or_else(|| panic!("{name} rendered"))
            .rect
            .center()
            .y
    };
    let apply = center("apply");
    for name in ["clear", "footer_cancel"] {
        assert!(
            (center(name) - apply).abs() < 0.5,
            "{name} is off the Apply line by {}",
            center(name) - apply
        );
    }
    // Cancel discards the draft: a picked priority is gone after reopening.
    click_control(
        &mut app,
        &ctx,
        Id::new(("filter_option", "Priority", "High")),
    );
    click_control(&mut app, &ctx, id.with("footer_cancel"));
    click_control(&mut app, &ctx, id);
    click_control(&mut app, &ctx, id.with("apply"));
    assert!(app.filters.priorities.is_empty(), "Cancel kept the draft");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn list_priorities_align_across_identifiers_of_different_widths() {
    let (mut app, ctx, dir) = fixture("list_priority_alignment");
    app.view = View::List;
    app.project = None;
    let state = Arc::make_mut(&mut app.state);
    state.issues[0].number = 3;
    state.issues[1].number = 1015;
    let (short, long) = (state.issues[0].id, state.issues[1].id);
    for _ in 0..3 {
        frame(&mut app, &ctx, vec![]);
    }
    let left = |id: u64| {
        ctx.read_response(Id::new(("issue_list_priority", id)))
            .expect("list row rendered")
            .rect
            .left()
    };
    assert!(
        (left(short) - left(long)).abs() < 0.5,
        "priority columns differ: {} vs {}",
        left(short),
        left(long)
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn empty_list_group_lines_up_with_rows() {
    let (mut app, ctx, dir) = fixture("list_empty_group");
    app.view = View::List;
    app.project = None;
    let filter = IssueFilter {
        label: Some("No issue has this label".into()),
        ..IssueFilter::default()
    };
    app.set_column_filter(Status::Backlog, filter).unwrap();
    for _ in 0..3 {
        frame(&mut app, &ctx, vec![]);
    }
    let empty = ctx
        .read_response(Id::new("issue_list_empty_group"))
        .expect("empty group rendered")
        .rect;
    let row = app
        .state
        .issues
        .iter()
        .find(|issue| issue.status == Status::InProgress)
        .and_then(|issue| ctx.read_response(Id::new(("issue_list", issue.id))))
        .expect("an in-progress row rendered")
        .rect;
    // The message occupies a row's frame, so its inset text lines up with row content.
    assert!(
        (empty.left() - row.left()).abs() < 0.5,
        "{empty:?} vs {row:?}"
    );
    assert!(
        (empty.width() - row.width()).abs() < 0.5,
        "{empty:?} vs {row:?}"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

fn rendered_text_center(app: &mut Tackle, ctx: &egui::Context, label: &str) -> egui::Pos2 {
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(1480.0, 940.0),
            )),
            ..Default::default()
        },
        |ctx| app.render(ctx),
    );
    text_center(&output, label)
}

#[test]
fn list_opens_complete_issue_drafts_and_empty_state_creates_an_issue() {
    let (mut app, ctx, dir) = fixture("list_actions");
    app.view = View::List;
    Arc::make_mut(&mut app.state).issues[0]
        .pictures
        .push(tackle::pictures::Picture::from_rgba(1, 1, &[10, 20, 30, 128]).unwrap());
    app.repo.save(&app.state).unwrap();
    let original = app.state.issues[0].clone();
    let saved = std::fs::read(&app.repo.path).unwrap();
    for _ in 0..3 {
        frame(&mut app, &ctx, vec![]);
    }
    let pos = rendered_text_center(&mut app, &ctx, &original.title);
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(pos), pointer(pos, true)],
    );
    frame(&mut app, &ctx, vec![pointer(pos, false)]);
    let Some(Dialog::Issue { draft, is_new, .. }) = &mut app.dialog else {
        panic!("list row should open the issue editor");
    };
    assert!(!*is_new);
    assert_eq!(
        serde_json::to_value(&*draft).unwrap(),
        serde_json::to_value(original).unwrap()
    );
    draft.title = "Unsaved list edit".into();
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert!(app.dialog.is_none());
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), saved);

    app.search = "No issue has this title".into();
    for _ in 0..3 {
        frame(&mut app, &ctx, vec![]);
    }
    let pos = rendered_text_center(&mut app, &ctx, "+  Create issue");
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(pos), pointer(pos, true)],
    );
    frame(&mut app, &ctx, vec![pointer(pos, false)]);
    assert!(
        matches!(&app.dialog, Some(Dialog::Issue { draft, is_new: true, .. })
        if draft.status == Status::Backlog && Some(draft.project_id) == app.project)
    );
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), saved);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn description_toolbar_formats_selected_text_supports_undo_and_keeps_changes_in_the_draft() {
    use egui::text::{CCursor, CCursorRange};
    let (mut app, ctx, dir) = fixture("description_toolbar");
    let original = app.state.issues[0].clone();
    let mut draft = original.clone();
    draft.description = "café ☕\nship it".into();
    app.show_dialog(Dialog::Issue {
        draft,
        is_new: false,
        confirm_delete: false,
    });
    for _ in 0..8 {
        frame(&mut app, &ctx, vec![]);
    }
    click_control(&mut app, &ctx, Id::new("issue_description_write"));
    let select = |start, end| {
        let id = Id::new("issue_description");
        let mut state = egui::TextEdit::load_state(&ctx, id).unwrap();
        state.cursor.set_char_range(Some(CCursorRange::two(
            CCursor::new(start),
            CCursor::new(end),
        )));
        state.store(&ctx, id);
    };
    select(0, 4);
    click_control(&mut app, &ctx, Id::new("description_bold"));
    assert!(
        matches!(&app.dialog, Some(Dialog::Issue { draft, .. }) if draft.description == "**café** ☕\nship it")
    );
    assert!(ctx.memory(|m| m.has_focus(Id::new("issue_description"))));
    assert_eq!(
        egui::TextEdit::load_state(&ctx, Id::new("issue_description"))
            .unwrap()
            .cursor
            .char_range()
            .unwrap()
            .as_sorted_char_range(),
        2..6
    );
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::Key {
            key: egui::Key::Z,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        }],
    );
    assert!(
        matches!(&app.dialog, Some(Dialog::Issue { draft, .. }) if draft.description == "café ☕\nship it")
    );
    select(0, 14);
    click_control(&mut app, &ctx, Id::new("description_checklist"));
    let expected = "- [ ] café ☕\n- [ ] ship it";
    assert!(
        matches!(&app.dialog, Some(Dialog::Issue { draft, .. }) if draft.description == expected)
    );
    click_control(&mut app, &ctx, Id::new("issue_description_preview"));
    assert!(app.picture_editor.markdown_preview);
    assert!(ctx.read_response(Id::new("description_italic")).is_none());
    click_control(&mut app, &ctx, Id::new("issue_description_write"));
    click_control(&mut app, &ctx, Id::new("description_italic"));
    assert!(!app.picture_editor.markdown_preview);
    assert_eq!(
        app.repo.load().unwrap().unwrap().issues[0].description,
        original.description
    );
    save_dialog(&mut app, &ctx);
    assert_eq!(
        app.repo.load().unwrap().unwrap().issues[0].description,
        format!("*{expected}*")
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn new_issues_default_to_ai_and_assignee_pills_fit_the_selected_name() {
    let (mut app, ctx, dir) = fixture("default_assignee");
    app.auth.username = Some("Jo".into());
    app.new_issue(Status::Backlog);
    assert!(matches!(&app.dialog, Some(Dialog::Issue { draft, .. })
        if draft.assignee == tackle::model::AI_ASSIGNEE));
    for _ in 0..4 {
        frame(&mut app, &ctx, vec![]);
    }
    rendered_text_center(&mut app, &ctx, "AI");
    if let Some(Dialog::Issue { draft, .. }) = &mut app.dialog {
        draft.title = "AI by default".into();
    }
    let existing = app.state.issues.clone();
    save_dialog(&mut app, &ctx);
    let saved = app.repo.load().unwrap().unwrap();
    assert_eq!(
        saved
            .issues
            .iter()
            .find(|i| i.title == "AI by default")
            .unwrap()
            .assignee,
        tackle::model::AI_ASSIGNEE
    );
    assert_eq!(&saved.issues[..existing.len()], existing);
    app.new_issue(Status::Backlog);
    let picker = Id::new("issue_assignee_picker");
    click_control(&mut app, &ctx, picker);
    let popup = egui::Popup::default_response_id(&ctx.read_response(picker).unwrap());
    let rows = ctx
        .data(|data| data.get_temp::<Vec<Id>>(popup.with("choices")))
        .unwrap();
    click_control(&mut app, &ctx, rows[0]);
    assert!(matches!(&app.dialog, Some(Dialog::Issue { draft, .. }) if draft.assignee.is_empty()));
    for _ in 0..4 {
        frame(&mut app, &ctx, vec![]);
    }
    rendered_text_center(&mut app, &ctx, "Unassigned");
    let unassigned = ctx.read_response(picker).unwrap().rect;
    assert_eq!(
        ctx.read_response(Id::new("issue_assignee_control"))
            .unwrap()
            .rect,
        unassigned
    );
    if let Some(Dialog::Issue { draft, .. }) = &mut app.dialog {
        draft.title = "Explicitly unassigned".into();
    }
    save_dialog(&mut app, &ctx);
    assert!(app.dialog.is_none());
    let saved = app.repo.load().unwrap().unwrap();
    assert!(
        saved
            .issues
            .iter()
            .find(|i| i.title == "Explicitly unassigned")
            .unwrap()
            .assignee
            .is_empty()
    );
    app.new_issue(Status::InProgress);
    click_control(&mut app, &ctx, picker);
    let popup = egui::Popup::default_response_id(&ctx.read_response(picker).unwrap());
    let rows = ctx
        .data(|data| data.get_temp::<Vec<Id>>(popup.with("choices")))
        .unwrap();
    click_control(&mut app, &ctx, rows[1]);
    assert!(matches!(&app.dialog, Some(Dialog::Issue { draft, .. }) if draft.assignee == "Jo"));
    for _ in 0..4 {
        frame(&mut app, &ctx, vec![]);
    }
    let assigned = ctx.read_response(picker).unwrap().rect;
    assert!(
        assigned.width() + 30.0 < unassigned.width(),
        "{assigned:?} vs {unassigned:?}"
    );
    assert!(
        (assigned.right() - unassigned.right()).abs() < 1.0,
        "{assigned:?} vs {unassigned:?}"
    );
    if let Some(Dialog::Issue { draft, .. }) = &mut app.dialog {
        assert_eq!(draft.assignee, "Jo");
        draft.title = "Assigned to the creator".into();
    }
    save_dialog(&mut app, &ctx);
    let saved = app.repo.load().unwrap().unwrap();
    assert_eq!(
        saved
            .issues
            .iter()
            .find(|i| i.title == "Assigned to the creator")
            .unwrap()
            .assignee,
        "Jo"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn issue_assignee_choices_follow_workspace_access_and_save_ai_separately() {
    let (mut app, ctx, dir) = fixture("workspace_assignees");
    let local_workspace = app.teamspace;
    let local_project = app.project;
    let mut legacy = app.state.issues[0].clone();
    legacy.assignee = "Alex".into();
    app.create_workspace("Shared workspace", Storage::Mongo)
        .unwrap();
    let shared_workspace = app.teamspace;
    app.commit(move |state| {
        state.add_project(shared_workspace, "Shared project", "SHR", "", 0)?;
        Ok(())
    })
    .unwrap();
    let shared_project = app.state.projects.last().unwrap().id;
    app.select_project(Some(shared_project));
    app.collaborators.test_members = Some(workspace_members::Members {
        owner: "workspace-owner".into(),
        collaborators: vec!["AI".into(), "shared-teammate".into(), "test-user".into()],
    });
    for _ in 0..4 {
        frame(&mut app, &ctx, vec![]);
    }
    app.new_issue(Status::Backlog);
    let Some(Dialog::Issue { draft, .. }) = &mut app.dialog else {
        panic!("Expected a new issue draft");
    };
    draft.title = "Shared assignment".into();
    frame(&mut app, &ctx, vec![]);
    press(&mut app, &ctx, egui::Key::Num5, egui::Modifiers::COMMAND);
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(egui::Popup::is_any_open(&ctx));
    assert!(app.collaborators.members().is_some());
    rendered_text_center(&mut app, &ctx, "workspace-owner");
    rendered_text_center(&mut app, &ctx, "shared-teammate");
    let human = rendered_text_center(&mut app, &ctx, "AI (workspace member)");
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(human), pointer(human, true)],
    );
    frame(&mut app, &ctx, vec![pointer(human, false)]);
    assert!(matches!(&app.dialog, Some(Dialog::Issue { draft, .. })
        if draft.assignee == tackle::model::member_assignee("AI")));
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    press(&mut app, &ctx, egui::Key::ArrowUp, egui::Modifiers::NONE);
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    save_dialog(&mut app, &ctx);
    let saved = app.repo.load().unwrap().unwrap();
    let issue = saved
        .issues
        .iter()
        .find(|issue| issue.title == "Shared assignment")
        .unwrap();
    assert_eq!(issue.assignee, "AI");
    assert_eq!(issue.project_id, shared_project);

    app.teamspace = local_workspace;
    app.select_project(local_project);
    app.show_dialog(Dialog::Issue {
        draft: legacy,
        is_new: false,
        confirm_delete: false,
    });
    rendered_text_center(&mut app, &ctx, "Alex");
    click_control(&mut app, &ctx, Id::new("issue_assignee_picker"));
    rendered_text_center(&mut app, &ctx, "AI");
    assert!(app.collaborators.members().is_none());
    assert!(matches!(&app.dialog, Some(Dialog::Issue { draft, .. }) if draft.assignee == "Alex"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn open_assignee_menu_grows_when_workspace_members_load() {
    let (mut app, ctx, dir) = fixture("assignee_menu_height");
    app.create_workspace("Shared workspace", Storage::Mongo)
        .unwrap();
    let workspace = app.teamspace;
    app.commit(move |state| {
        state.add_project(workspace, "Shared project", "SHR", "", 0)?;
        Ok(())
    })
    .unwrap();
    for _ in 0..4 {
        frame(&mut app, &ctx, vec![]);
    }
    app.new_issue(Status::Backlog);
    let picker = Id::new("issue_assignee_picker");
    click_control(&mut app, &ctx, picker);

    app.collaborators.test_members = Some(workspace_members::Members {
        owner: "test-user".into(),
        collaborators: vec!["shared-teammate".into()],
    });
    app.collaborators.reload();
    for _ in 0..4 {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT),
                )),
                ..Default::default()
            },
            |ctx| app.render(ctx),
        );
    }

    let popup = egui::Popup::default_response_id(&ctx.read_response(picker).unwrap());
    let rows = ctx
        .data(|data| data.get_temp::<Vec<Id>>(popup.with("choices")))
        .unwrap();
    assert_eq!(rows.len(), 4);
    for row in rows {
        let response = ctx.read_response(row).unwrap();
        assert_eq!(response.interact_rect, response.rect);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn subtask_titles_edit_in_the_draft_and_preserve_completion_and_issue_identity() {
    let (mut app, ctx, dir) = fixture("edit_subtask");
    let original = app.state.issues[0].clone();
    let id = original.id;
    let mut draft = original.clone();
    draft.description.clear();
    draft.subtasks = vec![
        tackle::model::Subtask {
            text: "Old completed task".into(),
            done: true,
        },
        tackle::model::Subtask {
            text: "Keep this task".into(),
            done: false,
        },
    ];
    app.show_dialog(Dialog::Issue {
        draft,
        is_new: false,
        confirm_delete: false,
    });
    click_control(
        &mut app,
        &ctx,
        Id::new(("subtask_edit_button", id, 0_usize)),
    );
    let edit_id = Id::new(("subtask_edit", id, 0_usize));
    assert!(ctx.memory(|m| m.has_focus(edit_id)));
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::Text("Review café ☕".into())],
    );
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert!(!ctx.memory(|m| m.has_focus(edit_id)));
    assert!(
        matches!(&app.dialog, Some(Dialog::Issue { draft, .. }) if draft.subtasks[0].text == "Review café ☕" && draft.subtasks[0].done && draft.subtasks[1].text == "Keep this task" && !draft.subtasks[1].done)
    );
    assert_eq!(
        serde_json::to_value(&app.state.issues[0]).unwrap(),
        serde_json::to_value(&original).unwrap()
    );
    assert_eq!(
        serde_json::to_value(&app.repo.load().unwrap().unwrap().issues[0]).unwrap(),
        serde_json::to_value(&original).unwrap()
    );
    save_dialog(&mut app, &ctx);
    assert!(app.dialog.is_none(), "{}", app.dialog_error);
    let saved = app.repo.load().unwrap().unwrap();
    let issue = saved.issues.iter().find(|issue| issue.id == id).unwrap();
    assert_eq!(issue.number, original.number);
    assert_eq!(issue.project_id, original.project_id);
    assert_eq!(issue.subtasks[0].text, "Review café ☕");
    assert!(issue.subtasks[0].done);
    assert_eq!(issue.subtasks[1].text, "Keep this task");
    let before = std::fs::read(&app.repo.path).unwrap();
    app.show_dialog(Dialog::Issue {
        draft: issue.clone(),
        is_new: false,
        confirm_delete: false,
    });
    click_control(
        &mut app,
        &ctx,
        Id::new(("subtask_edit_button", id, 0_usize)),
    );
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::Text("Discard this edit".into())],
    );
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert!(app.dialog.is_none());
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), before);
    assert_eq!(
        app.state
            .issues
            .iter()
            .find(|i| i.id == id)
            .unwrap()
            .subtasks[0]
            .text,
        "Review café ☕"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn projects_page_edits_the_clicked_project_with_keyboard_fields_and_persists_details() {
    let (mut app, ctx, dir) = fixture("edit_project_details");
    app.view = View::Projects;
    let project = app.state.projects[1].clone();
    let selected = app.project;
    let mut expected = serde_json::to_value(&*app.state).unwrap();
    for _ in 0..4 {
        frame(&mut app, &ctx, vec![]);
    }
    let pos = ctx
        .read_response(Id::new(("edit_project", project.id)))
        .unwrap()
        .rect
        .center();
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(pos), pointer(pos, true)],
    );
    frame(&mut app, &ctx, vec![pointer(pos, false)]);
    frame(&mut app, &ctx, vec![]);
    assert!(app.view == View::Projects);
    assert_eq!(app.project, selected);
    assert!(
        matches!(&app.dialog, Some(Dialog::EditProject { id, name, key, description, color })
        if *id == project.id && name == &project.name && key == &project.key
            && description == &project.description && *color == project.color)
    );
    assert!(ctx.memory(|memory| memory.has_focus(Id::new("project_name"))));
    press(&mut app, &ctx, egui::Key::A, egui::Modifiers::COMMAND);
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::Text("  Website launch  ".into())],
    );
    press(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
    assert!(ctx.memory(|memory| memory.has_focus(Id::new("project_description"))));
    press(&mut app, &ctx, egui::Key::A, egui::Modifiers::COMMAND);
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::Text(
            "  Launch plan\n\nUpdated goals.  ".into(),
        )],
    );
    press(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
    assert!(ctx.memory(|memory| memory.has_focus(Id::new("project_key"))));
    press(&mut app, &ctx, egui::Key::A, egui::Modifiers::COMMAND);
    frame(&mut app, &ctx, vec![egui::Event::Text("ship".into())]);
    let swatch = ctx
        .read_response(Id::new(("project_color", 4_usize)))
        .unwrap()
        .rect
        .center();
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(swatch), pointer(swatch, true)],
    );
    frame(&mut app, &ctx, vec![pointer(swatch, false)]);
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::COMMAND);
    assert!(app.dialog.is_none(), "{}", app.dialog_error);
    assert!(app.view == View::Projects);
    expected["projects"][1]["name"] = "Website launch".into();
    expected["projects"][1]["description"] = "Launch plan\n\nUpdated goals.".into();
    expected["projects"][1]["key"] = "SHIP".into();
    expected["projects"][1]["color"] = 4.into();
    assert_eq!(serde_json::to_value(&*app.state).unwrap(), expected);
    assert_eq!(
        serde_json::to_value(app.repo.load().unwrap().unwrap()).unwrap(),
        expected
    );
    app.edit_project(project.id);
    assert!(
        matches!(&app.dialog, Some(Dialog::EditProject { name, key, description, color, .. })
        if name == "Website launch" && key == "SHIP" && description == "Launch plan\n\nUpdated goals." && *color == 4)
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn cancelling_invalid_or_failed_project_edits_preserves_workspace_and_disk() {
    let (mut app, ctx, dir) = fixture("edit_project_failure");
    app.view = View::Projects;
    let id = app.state.projects[0].id;
    let before = serde_json::to_value(&*app.state).unwrap();
    let disk = std::fs::read(&app.repo.path).unwrap();
    app.edit_project(id);
    if let Some(Dialog::EditProject {
        name,
        key,
        description,
        color,
        ..
    }) = &mut app.dialog
    {
        *name = "Unsaved name".into();
        *key = "UNSAVED".into();
        *description = "Unsaved description".into();
        *color = 5;
    }
    frame(&mut app, &ctx, vec![]);
    press(&mut app, &ctx, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(app.dialog.is_none());
    assert_eq!(serde_json::to_value(&*app.state).unwrap(), before);
    app.edit_project(id);
    if let Some(Dialog::EditProject { name, .. }) = &mut app.dialog {
        *name = "  ".into();
    }
    save_dialog(&mut app, &ctx);
    assert!(app.dialog.is_some());
    assert_eq!(app.dialog_error, "Give your project a name.");
    if let Some(Dialog::EditProject {
        name,
        key,
        description,
        color,
        ..
    }) = &mut app.dialog
    {
        *name = "Keep this draft".into();
        *key = "WEB".into();
        *description = "Recoverable details".into();
        *color = 3;
    }
    save_dialog(&mut app, &ctx);
    assert_eq!(
        app.dialog_error,
        "This project key is already used in this teamspace."
    );
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), disk);
    if let Some(Dialog::EditProject { key, .. }) = &mut app.dialog {
        *key = "DRAFT".into();
    }
    std::fs::write(dir.join("blocked"), b"occupied").unwrap();
    app.repo = Repository::new(dir.join("blocked/workspace.json"));
    save_dialog(&mut app, &ctx);
    assert!(
        matches!(&app.dialog, Some(Dialog::EditProject { id: draft_id, name, key, description, color })
        if *draft_id == id && name == "Keep this draft" && key == "DRAFT"
            && description == "Recoverable details" && *color == 3)
    );
    assert!(!app.dialog_error.is_empty());
    assert_eq!(serde_json::to_value(&*app.state).unwrap(), before);
    assert_eq!(std::fs::read(dir.join("workspace.json")).unwrap(), disk);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn project_edit_is_keyboard_reachable_and_long_details_fit_minimum_window() {
    let (mut app, ctx, dir) = fixture("project_edit_layout");
    Arc::make_mut(&mut app.state).projects[0].name =
        "Platform infrastructure and developer experience ".repeat(3);
    Arc::make_mut(&mut app.state).projects[0].description =
        "Detailed project goals and milestones.\n".repeat(20);
    app.view = View::Projects;
    let id = app.state.projects[0].id;
    for _ in 0..4 {
        frame(&mut app, &ctx, vec![]);
    }
    let edit_rect = ctx
        .read_response(Id::new(("edit_project", id)))
        .unwrap()
        .rect;
    ctx.memory_mut(|memory| memory.request_focus(Id::new(("project", id))));
    let mut found = false;
    for _ in 0..20 {
        press(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
        if ctx
            .memory(|memory| memory.focused())
            .and_then(|focused| ctx.read_response(focused))
            .is_some_and(|response| response.rect == edit_rect)
        {
            found = true;
            break;
        }
    }
    assert!(found, "Tab must reach the project's Edit button");
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(
        matches!(&app.dialog, Some(Dialog::EditProject { id: draft_id, .. }) if *draft_id == id)
    );
    for size in [
        Vec2::new(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT),
        Vec2::new(1480.0, 940.0),
    ] {
        app.edit_project(id);
        if let Some(Dialog::EditProject {
            name, description, ..
        }) = &mut app.dialog
        {
            *name = "Platform infrastructure and developer experience ".repeat(3);
            *description = "Long project notes\n\nMilestones and plans\n".repeat(20);
        }
        app.dialog_error =
            "The project could not be saved. Check the folder permissions and try again.".into();
        for _ in 0..4 {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    ..Default::default()
                },
                |ctx| app.render(ctx),
            );
        }
        let card = ctx.read_response(Id::new(("project", id))).unwrap().rect;
        let edit = ctx
            .read_response(Id::new(("edit_project", id)))
            .unwrap()
            .rect;
        assert!(
            card.right() <= size.x && edit.bottom() < size.y,
            "{card:?}, {edit:?} in {size:?}"
        );
        let modal = ctx
            .memory(|memory| memory.area_rect(Id::new("editor")))
            .unwrap();
        assert!(
            modal.top() >= 0.0 && modal.bottom() <= size.y,
            "{modal:?} in {size:?}"
        );
        let name = ctx.read_response(Id::new("project_name")).unwrap().rect;
        let save = ctx
            .read_response(Id::new("save_project_details"))
            .unwrap()
            .rect;
        let cancel = ctx
            .read_response(Id::new("cancel_project_details"))
            .unwrap()
            .rect;
        assert!(name.bottom() < save.top());
        assert!(cancel.right() < save.left() && save.bottom() < modal.bottom());
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn sidebar_project_drag_persists_and_cancel_or_failed_save_preserves_order() {
    let (mut app, ctx, dir) = fixture("sidebar_project_order");
    let ids: Vec<_> = app
        .state
        .projects
        .iter()
        .map(|project| project.id)
        .collect();
    let original = std::fs::read(&app.repo.path).unwrap();
    let order = |state: &Workspace| state.projects.iter().map(|p| p.id).collect::<Vec<_>>();
    for _ in 0..4 {
        frame(&mut app, &ctx, vec![]);
    }
    let drag = |app: &mut Tackle, id, target, after| {
        let center = |id| {
            ctx.read_response(Id::new(("sidebar_project", id)))
                .unwrap()
                .rect
                .center()
        };
        let from = center(id);
        let to = center(target) + Vec2::new(0.0, if after { 8.0 } else { -8.0 });
        frame(
            app,
            &ctx,
            vec![egui::Event::PointerMoved(from), pointer(from, true)],
        );
        frame(app, &ctx, vec![egui::Event::PointerMoved(to)]);
        frame(app, &ctx, vec![]);
        to
    };
    let target = drag(&mut app, ids[1], ids[0], false);
    press(&mut app, &ctx, egui::Key::Escape, egui::Modifiers::NONE);
    frame(&mut app, &ctx, vec![pointer(target, false)]);
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), original);

    let target = drag(&mut app, ids[1], ids[0], false) + Vec2::new(400.0, 0.0);
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(target), pointer(target, false)],
    );
    assert_eq!(order(&app.state), ids);

    let target = drag(&mut app, ids[1], ids[0], true);
    frame(&mut app, &ctx, vec![pointer(target, false)]);
    assert!(!dir.join("workspace-links.json").exists());
    assert_eq!(order(&app.state), ids);
    let target = drag(&mut app, ids[1], ids[0], false);
    let repo = std::mem::replace(
        &mut app.repo,
        Repository::new(dir.join("workspace.json/blocked.json")),
    );
    frame(&mut app, &ctx, vec![pointer(target, false)]);
    assert!(!app.error.is_empty());
    assert_eq!(order(&app.state), ids);
    assert_eq!(std::fs::read(&repo.path).unwrap(), original);
    app.repo = repo;
    app.view = View::Projects;
    frame(&mut app, &ctx, vec![]);
    let target = drag(&mut app, ids[1], ids[0], false);
    frame(&mut app, &ctx, vec![pointer(target, false)]);
    let expected = [ids[1], ids[0], ids[2]];
    assert_eq!(order(&app.state), expected);
    assert_eq!(order(&app.repo.load().unwrap().unwrap()), expected);
    assert_eq!(app.project, Some(ids[0]));
    for _ in 0..3 {
        frame(&mut app, &ctx, vec![]);
    }
    let row = ctx
        .read_response(Id::new(("sidebar_project", ids[1])))
        .unwrap()
        .rect
        .center();
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(row), pointer(row, true)],
    );
    frame(&mut app, &ctx, vec![pointer(row, false)]);
    assert_eq!(app.project, Some(ids[1]));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn sidebar_project_drag_reflows_rows_and_animates_back_on_escape() {
    let (mut app, ctx, dir) = fixture("sidebar_project_motion");
    let first = app.state.projects[0].id;
    let last = app.state.projects[2].id;
    let source = app.state.projects[0].name.clone();
    let neighbor = app.state.projects[1].name.clone();
    let render = |app: &mut Tackle, time, events| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(1480.0, 940.0),
                )),
                time: Some(time),
                events,
                ..Default::default()
            },
            |ctx| app.render(ctx),
        )
    };
    render(&mut app, 0.0, vec![]);
    let before = render(&mut app, 0.02, vec![]);
    let original = text_center(&before, &source).y;
    let neighbor_original = text_center(&before, &neighbor).y;
    let row = |id| {
        ctx.read_response(Id::new(("sidebar_project", id)))
            .unwrap()
            .rect
    };
    let from = row(first).center();
    let to = row(last).center() + Vec2::new(0.0, 8.0);
    render(
        &mut app,
        0.04,
        vec![egui::Event::PointerMoved(from), pointer(from, true)],
    );
    render(&mut app, 0.06, vec![egui::Event::PointerMoved(to)]);
    let moving = render(&mut app, 0.10, vec![]);
    assert!(text_center(&moving, &source).y > neighbor_original);
    let neighbor_moving = text_center(&moving, &neighbor).y;
    assert!(original < neighbor_moving && neighbor_moving < neighbor_original);
    assert_eq!(row(first).center(), from);
    let hovered = render(&mut app, 0.25, vec![]);
    assert!((text_center(&hovered, &neighbor).y - original).abs() < 0.1);
    let cancel = render(
        &mut app,
        0.26,
        vec![key(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    assert!((text_center(&cancel, &source).y - text_center(&hovered, &source).y).abs() < 0.1);
    let settled = render(&mut app, 0.50, vec![pointer(to, false)]);
    assert!((text_center(&settled, &source).y - original).abs() < 0.1);
    assert!((text_center(&settled, &neighbor).y - neighbor_original).abs() < 0.1);
    assert_eq!(app.repo.load().unwrap().unwrap().projects[0].id, first);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn project_copy_chooses_a_destination_and_only_navigates_after_save() {
    let (mut app, ctx, dir) = fixture("copy_project");
    let source = app.teamspace;
    let project = app.state.projects[1].clone();
    let destination = Arc::make_mut(&mut app.state)
        .add_teamspace("Destination")
        .unwrap();
    app.repo.save(&app.state).unwrap();
    let before = std::fs::read(&app.repo.path).unwrap();
    app.view = View::Projects;
    for _ in 0..4 {
        frame(&mut app, &ctx, vec![]);
    }
    let click = |app: &mut Tackle, id| {
        let pos = ctx
            .read_response(id)
            .unwrap_or_else(|| panic!("Missing {id:?}"))
            .rect
            .center();
        frame(
            app,
            &ctx,
            vec![egui::Event::PointerMoved(pos), pointer(pos, true)],
        );
        frame(app, &ctx, vec![pointer(pos, false)]);
        frame(app, &ctx, vec![]);
    };
    click(&mut app, Id::new(("copy_project", project.id)));
    assert!(
        matches!(&app.dialog, Some(Dialog::CopyProject { id, key, .. }) if *id == project.id && key == &project.key)
    );
    for _ in 0..3 {
        frame(&mut app, &ctx, vec![]);
    }
    click(&mut app, Id::new("copy_destination_picker"));
    assert!(
        ctx.read_response(Id::new(("copy_destination_choice", source)))
            .is_none()
    );
    click(&mut app, Id::new(("copy_destination_choice", destination)));
    let repo = std::mem::replace(
        &mut app.repo,
        Repository::new(dir.join("workspace.json/blocked.json")),
    );
    save_dialog(&mut app, &ctx);
    assert!(app.dialog.is_some());
    assert!(!app.dialog_error.is_empty());
    assert_eq!(app.teamspace, source);
    assert_eq!(app.state.projects.len(), 3);
    assert_eq!(std::fs::read(&repo.path).unwrap(), before);
    app.repo = repo;
    save_dialog(&mut app, &ctx);
    assert!(app.dialog.is_none(), "{}", app.dialog_error);
    assert_eq!(app.teamspace, destination);
    let saved = app.repo.load().unwrap().unwrap();
    let copied = saved.projects.last().unwrap();
    assert_eq!(app.project, Some(copied.id));
    assert_eq!(copied.name, project.name);
    assert_eq!(copied.teamspace_id, destination);
    assert_eq!(saved.projects[1], project);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn project_overview_opens_selected_project_without_changing_saved_data() {
    let (mut app, ctx, dir) = fixture("project_overview");
    app.view = View::Projects;
    let selected = app.state.projects[1].id;
    let before = std::fs::read(&app.repo.path).unwrap();
    for _ in 0..4 {
        frame(&mut app, &ctx, vec![]);
    }
    let pos = ctx
        .read_response(Id::new(("project", selected)))
        .unwrap()
        .rect
        .center();
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(pos), pointer(pos, true)],
    );
    frame(&mut app, &ctx, vec![pointer(pos, false)]);
    assert_eq!(app.project, Some(selected));
    assert!(app.view == View::Board);
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), before);
    std::fs::remove_dir_all(dir).unwrap();
}

fn click_filter_text(app: &mut Tackle, ctx: &egui::Context, text: &str) {
    for _ in 0..3 {
        frame(app, ctx, vec![]);
    }
    let pos = rendered_text_center(app, ctx, text);
    frame(
        app,
        ctx,
        vec![egui::Event::PointerMoved(pos), pointer(pos, true)],
    );
    frame(app, ctx, vec![pointer(pos, false)]);
    frame(app, ctx, vec![]);
}

#[test]
fn column_history_is_recoverable_from_board_and_list_and_remembered_without_writing_issues() {
    for list in [false, true] {
        let (mut app, ctx, dir) = fixture(if list {
            "history_list"
        } else {
            "history_board"
        });
        if list {
            app.view = View::List;
        }
        let done_ids: Vec<_> = Arc::make_mut(&mut app.state)
            .issues
            .iter_mut()
            .filter(|i| i.status == Status::Done)
            .enumerate()
            .map(|(index, i)| {
                i.completed_at = if index == 0 {
                    None
                } else {
                    Some(chrono::Utc::now().timestamp() - 40 * 86400)
                };
                i.id
            })
            .collect();
        app.repo.save(&app.state).unwrap();
        let saved = std::fs::read(&app.repo.path).unwrap();
        assert!(
            app.filtered_issues()
                .iter()
                .all(|i| i.status != Status::Done)
        );
        let scope = filter_preferences::scope(app.teamspace, app.project);
        let control = Id::new(("column_filter", scope.as_str(), Status::Done.label()));
        click_control(&mut app, &ctx, control);
        click_filter_text(&mut app, &ctx, "Show all");
        assert!(
            app.filtered_issues()
                .iter()
                .all(|i| i.status != Status::Done),
            "draft only"
        );
        click_control(&mut app, &ctx, control.with("apply"));
        assert!(
            done_ids
                .iter()
                .all(|id| app.filtered_issues().iter().any(|i| i.id == *id))
        );
        let preferences: filter_preferences::Preferences =
            app.repo.load_view_preferences().unwrap().unwrap();
        preferences.validate().unwrap();
        assert_eq!(preferences.columns(&scope)[3], IssueFilter::default());
        let project = app.project;
        app.select_project(None);
        assert_eq!(
            app.column_preferences
                .columns(&filter_preferences::scope(app.teamspace, None))[3],
            IssueFilter::for_column(Status::Done)
        );
        app.select_project(project);
        app.column_preferences = preferences;
        assert!(
            done_ids
                .iter()
                .all(|id| app.filtered_issues().iter().any(|i| i.id == *id))
        );
        assert_eq!(std::fs::read(&app.repo.path).unwrap(), saved);
        // Opening recovered history must edit the original issue, including unknown dates.
        app.view = View::Board;
        for _ in 0..4 {
            frame(&mut app, &ctx, vec![]);
        }
        let pos = card(&ctx, done_ids[0]).center();
        frame(
            &mut app,
            &ctx,
            vec![egui::Event::PointerMoved(pos), pointer(pos, true)],
        );
        frame(&mut app, &ctx, vec![pointer(pos, false)]);
        assert!(
            matches!(&app.dialog, Some(Dialog::Issue { draft, .. }) if draft.id == done_ids[0] && draft.completed_at.is_none())
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn page_filter_drafts_apply_combine_and_escape_discards() {
    let (mut app, ctx, dir) = fixture("advanced_filter_ui");
    click_control(&mut app, &ctx, Id::new("issue_filter"));
    click_filter_text(&mut app, &ctx, "Priority");
    click_filter_text(&mut app, &ctx, "High");
    assert!(app.filters.priorities.is_empty());
    click_control(&mut app, &ctx, Id::new("issue_filter").with("apply"));
    assert_eq!(app.filters.priorities, vec![Priority::High]);
    assert!(
        app.filtered_issues()
            .iter()
            .all(|issue| issue.priority == Priority::High)
    );
    click_control(&mut app, &ctx, Id::new("issue_filter"));
    click_filter_text(&mut app, &ctx, "Clear");
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert_eq!(app.filters.priorities, vec![Priority::High]);
    click_control(&mut app, &ctx, Id::new("issue_filter"));
    click_control(&mut app, &ctx, Id::new("issue_filter").with("apply"));
    assert_eq!(
        app.filters.priorities,
        vec![Priority::High],
        "reopening discards cancelled draft"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn failed_column_preference_save_preserves_live_filters_and_both_files() {
    let (mut app, _ctx, dir) = fixture("filter_save_failure");
    app.set_column_filter(Status::Done, IssueFilter::default())
        .unwrap();
    let path = app.repo.path.with_file_name("view-filters.json");
    let saved_preferences = std::fs::read(&path).unwrap();
    let saved_workspace = std::fs::read(&app.repo.path).unwrap();
    std::fs::create_dir(path.with_extension("json.tmp")).unwrap();
    let scope = filter_preferences::scope(app.teamspace, app.project);
    assert!(
        app.set_column_filter(Status::Done, IssueFilter::for_column(Status::Done))
            .is_err()
    );
    assert_eq!(
        app.column_preferences.columns(&scope)[3],
        IssueFilter::default()
    );
    assert_eq!(std::fs::read(path).unwrap(), saved_preferences);
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), saved_workspace);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn malformed_or_unsupported_preferences_are_preserved() {
    let (mut app, _ctx, dir) = fixture("filter_load_failure");
    let path = app.repo.path.with_file_name("view-filters.json");
    for bytes in [
        b"invalid".as_slice(),
        br#"{"version":99,"scopes":{}}"#.as_slice(),
    ] {
        std::fs::write(&path, bytes).unwrap();
        let loaded = app
            .repo
            .load_view_preferences::<filter_preferences::Preferences>()
            .and_then(|value| value.unwrap().validate());
        assert!(loaded.is_err());
        app.preferences_blocked = true;
        assert!(
            app.set_column_filter(Status::Done, IssueFilter::default())
                .is_err()
        );
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn nested_filter_choices_keep_the_draft_open_and_apply_together() {
    let (mut app, ctx, dir) = fixture("nested_filter_ui");
    click_control(&mut app, &ctx, Id::new("issue_filter"));
    let click_picker = |app: &mut Tackle, label: &str| {
        click_control(app, &ctx, Id::new(("filter_choice", label)));
    };
    click_picker(&mut app, "Assignee");
    click_filter_text(&mut app, &ctx, "You");
    assert_eq!(app.filters.assignee, None);
    click_picker(&mut app, "Completed");
    click_filter_text(&mut app, &ctx, "Unknown date");
    click_control(&mut app, &ctx, Id::new("issue_filter").with("apply"));
    assert_eq!(app.filters.assignee.as_deref(), Some("You"));
    assert_eq!(
        app.filters.completed.window,
        tackle::model::DateWindow::Unknown
    );
    assert!(
        app.filtered_issues()
            .iter()
            .all(|i| i.assignee == "You" && i.completed_at.is_none())
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn page_and_column_assignee_filters_include_members_without_issues() {
    let (mut app, ctx, dir) = fixture("workspace_assignee_filters");
    app.create_workspace("Shared workspace", Storage::Mongo)
        .unwrap();
    let workspace = app.teamspace;
    app.commit(move |state| {
        state.add_project(workspace, "Shared project", "SHR", "", 0)?;
        Ok(())
    })
    .unwrap();
    app.select_project(Some(app.state.projects.last().unwrap().id));
    app.collaborators.test_members = Some(workspace_members::Members {
        owner: "workspace-owner".into(),
        collaborators: vec!["AI".into(), "shared-teammate".into(), "test-user".into()],
    });
    let scope = filter_preferences::scope(app.teamspace, app.project);
    let column = Id::new(("column_filter", scope.as_str(), Status::Backlog.label()));
    for (panel, label) in [
        (Id::new("issue_filter"), "shared-teammate"),
        (column, "AI (workspace member)"),
    ] {
        click_control(&mut app, &ctx, panel);
        click_control(&mut app, &ctx, Id::new(("filter_choice", "Assignee")));
        rendered_text_center(&mut app, &ctx, "workspace-owner");
        rendered_text_center(&mut app, &ctx, "AI");
        click_filter_text(&mut app, &ctx, label);
        click_control(&mut app, &ctx, panel.with("apply"));
    }
    assert_eq!(app.filters.assignee.as_deref(), Some("shared-teammate"));
    assert_eq!(
        app.column_preferences.columns(&scope)[0]
            .assignee
            .as_deref(),
        Some(tackle::model::member_assignee("AI"))
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn filter_fields_and_actions_fit_minimum_window_with_long_selected_values() {
    let (mut app, ctx, dir) = fixture("filter_minimum_ui");
    app.filters.priorities = Priority::ALL.to_vec();
    app.filters.statuses = Status::ALL.to_vec();
    app.filters.label = Some("A long custom label".repeat(20));
    app.filters.cycle = Some("A long custom cycle".repeat(20));
    app.filters.starred = Some(true);
    app.filters.pictures = Some(true);
    app.filters.assignee =
        Some("A very long assignee name with enough text to exceed a dropdown".repeat(4));
    let render = |app: &mut Tackle, events: Vec<egui::Event>| {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT),
                )),
                events,
                ..Default::default()
            },
            |ctx| app.render(ctx),
        );
    };
    for _ in 0..4 {
        render(&mut app, vec![]);
    }
    let row = ctx.read_response(Id::new("filter_badge_row")).unwrap().rect;
    assert!(
        row.right() <= MIN_WINDOW_WIDTH && row.height() <= 50.0,
        "overflowing badges changed layout: {row:?}"
    );
    let pos = ctx
        .read_response(Id::new("issue_filter"))
        .unwrap()
        .rect
        .center();
    render(
        &mut app,
        vec![egui::Event::PointerMoved(pos), pointer(pos, true)],
    );
    render(&mut app, vec![pointer(pos, false)]);
    for _ in 0..5 {
        render(&mut app, vec![]);
    }
    let popup = ctx
        .read_response(Id::new("issue_filter").with("bounds"))
        .unwrap()
        .rect;
    let apply = ctx
        .read_response(Id::new("issue_filter").with("apply"))
        .unwrap()
        .rect;
    assert!(
        popup.left() >= 0.0
            && popup.right() <= MIN_WINDOW_WIDTH
            && popup.bottom() <= MIN_WINDOW_HEIGHT,
        "{popup:?}"
    );
    assert!(
        popup.width() <= 524.0,
        "long values expanded the menu: {popup:?}"
    );
    assert!(popup.contains_rect(apply));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn active_filter_badges_edit_and_remove_their_own_page_or_column_rule() {
    let (mut app, ctx, dir) = fixture("filter_badge_actions");
    app.filters.priorities = vec![Priority::High];
    app.filters.assignee = Some("You".into());
    let saved = std::fs::read(&app.repo.path).unwrap();
    for _ in 0..4 {
        frame(&mut app, &ctx, vec![]);
    }
    let toolbar = ctx.read_response(Id::new("toolbar_bounds")).unwrap().rect;
    let row = ctx.read_response(Id::new("filter_badge_row")).unwrap().rect;
    assert!((row.top() - toolbar.bottom()).abs() < 1.0);
    assert!(row.height() <= 50.0);
    click_control(
        &mut app,
        &ctx,
        Id::new(("filter_badge", "Page", "Priority")),
    );
    click_control(
        &mut app,
        &ctx,
        Id::new(("filter_option", "Priority", "Urgent")),
    );
    assert_eq!(
        app.filters.priorities,
        vec![Priority::High],
        "badge editor is draft-only"
    );
    click_control(&mut app, &ctx, Id::new("issue_filter").with("apply"));
    assert_eq!(
        app.filters.priorities,
        vec![Priority::High, Priority::Urgent]
    );
    click_control(
        &mut app,
        &ctx,
        Id::new(("filter_badge_remove", "Page", "Priority")),
    );
    assert!(app.filters.priorities.is_empty());
    assert_eq!(app.filters.assignee.as_deref(), Some("You"));
    let scope = filter_preferences::scope(app.teamspace, app.project);
    assert_eq!(
        app.column_preferences.columns(&scope)[3],
        IssueFilter::for_column(Status::Done)
    );
    click_control(
        &mut app,
        &ctx,
        Id::new(("filter_badge", "Done", "Completed")),
    );
    let column = Id::new(("column_filter", scope.as_str(), Status::Done.label()));
    assert!(ctx.read_response(column.with("bounds")).is_some());
    click_control(&mut app, &ctx, column.with("cancel"));
    click_control(
        &mut app,
        &ctx,
        Id::new(("filter_badge_remove", "Done", "Completed")),
    );
    assert_eq!(
        app.column_preferences.columns(&scope)[3],
        IssueFilter::default()
    );
    let preferences: filter_preferences::Preferences =
        app.repo.load_view_preferences().unwrap().unwrap();
    assert_eq!(preferences.columns(&scope)[3], IssueFilter::default());
    assert_eq!(app.filters.assignee.as_deref(), Some("You"));
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), saved);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn invalid_estimate_input_cannot_be_applied_and_cancel_discards_it() {
    let (mut app, ctx, dir) = fixture("filter_estimate_draft");
    click_control(&mut app, &ctx, Id::new("issue_filter"));
    let bounds = ctx
        .read_response(Id::new("issue_filter").with("bounds"))
        .unwrap()
        .rect;
    let pos = bounds.center();
    frame(
        &mut app,
        &ctx,
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0.0, -1000.0),
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    click_control(&mut app, &ctx, Id::new(("filter_estimate", "Min")));
    frame(&mut app, &ctx, vec![egui::Event::Text("oops".into())]);
    click_control(&mut app, &ctx, Id::new("issue_filter").with("apply"));
    assert!(
        ctx.read_response(Id::new("issue_filter").with("bounds"))
            .is_some(),
        "invalid input keeps the draft open"
    );
    assert_eq!(app.filters.estimate_min, None);
    click_control(&mut app, &ctx, Id::new("issue_filter").with("cancel"));
    click_control(&mut app, &ctx, Id::new("issue_filter"));
    click_control(&mut app, &ctx, Id::new("issue_filter").with("apply"));
    assert_eq!(app.filters, IssueFilter::default());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn filter_selection_chips_support_keyboard_selection_before_apply() {
    let (mut app, ctx, dir) = fixture("filter_chip_keyboard");
    click_control(&mut app, &ctx, Id::new("issue_filter"));
    let id = Id::new(("filter_option", "Status", "Done"));
    ctx.memory_mut(|memory| memory.request_focus(id));
    for pressed in [true, false] {
        frame(
            &mut app,
            &ctx,
            vec![egui::Event::Key {
                key: egui::Key::Space,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
    }
    assert!(app.filters.statuses.is_empty());
    click_control(&mut app, &ctx, Id::new("issue_filter").with("apply"));
    assert_eq!(app.filters.statuses, vec![Status::Done]);
    assert!(!app.filtered_issues().is_empty());
    assert!(
        app.filtered_issues()
            .iter()
            .all(|issue| issue.status == Status::Done)
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn column_badge_opens_a_visible_editor_when_its_list_group_is_below_the_viewport() {
    let (mut app, ctx, dir) = fixture("filter_badge_offscreen_group");
    app.view = View::List;
    for _ in 0..40 {
        let draft = app.state.issues[0].clone();
        Arc::make_mut(&mut app.state).add_issue(draft).unwrap();
    }
    click_control(
        &mut app,
        &ctx,
        Id::new(("filter_badge", "Done", "Completed")),
    );
    let scope = filter_preferences::scope(app.teamspace, app.project);
    let id = Id::new(("column_filter", scope.as_str(), Status::Done.label()));
    let bounds = ctx.read_response(id.with("bounds")).unwrap().rect;
    assert!(
        bounds.top() >= 0.0 && bounds.bottom() <= 940.0 && bounds.right() <= 1480.0,
        "offscreen editor: {bounds:?}"
    );
    click_control(&mut app, &ctx, id.with("cancel"));
    assert_eq!(
        app.column_preferences.columns(&scope)[3],
        IssueFilter::for_column(Status::Done)
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn workspace_creation_saves_unique_account_links_and_preserves_state_on_failure() {
    let (mut app, ctx, dir) = fixture("workspace_account_creation");
    let before_disk = std::fs::read(&app.repo.path).unwrap();
    let before_state = serde_json::to_value(&*app.state).unwrap();
    let links = dir.join("workspace-links.json");
    std::fs::create_dir(&links).unwrap();
    assert!(
        app.create_workspace("Cannot save links", Storage::Mongo)
            .is_err()
    );
    assert_eq!(serde_json::to_value(&*app.state).unwrap(), before_state);
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), before_disk);
    std::fs::remove_dir(&links).unwrap();
    let original = dir.join("original.json");
    std::fs::rename(&app.repo.path, &original).unwrap();
    std::fs::create_dir(&app.repo.path).unwrap();
    assert!(
        app.create_workspace("Cannot save workspace", Storage::Mongo)
            .is_err()
    );
    assert_eq!(serde_json::to_value(&*app.state).unwrap(), before_state);
    assert_eq!(std::fs::read(&original).unwrap(), before_disk);
    std::fs::remove_dir(&app.repo.path).unwrap();
    std::fs::rename(original, &app.repo.path).unwrap();
    app.create_workspace("First linked workspace", Storage::Mongo)
        .unwrap();
    app.create_workspace("Second linked workspace", Storage::Mongo)
        .unwrap();
    frame(&mut app, &ctx, vec![]);
    frame(&mut app, &ctx, vec![]);
    frame(&mut app, &ctx, vec![]);
    let saved: serde_json::Value = serde_json::from_slice(&std::fs::read(links).unwrap()).unwrap();
    let links = saved.as_array().unwrap();
    assert_eq!(links.len(), 2);
    assert_ne!(links[0]["workspace_id"], links[1]["workspace_id"]);
    assert!(
        links
            .iter()
            .all(|link| link["username"] == "test-user" && link["synced"] == true)
    );
    app.auth.username = None;
    assert!(
        app.create_workspace("Not signed in", Storage::Mongo)
            .is_err()
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn sidebar_shows_current_username_and_keeps_settings_reachable() {
    let (mut app, ctx, dir) = fixture("sidebar_username");
    for username in ["alice", "bob"] {
        app.auth.username = Some(username.into());
        let center = rendered_text_center(&mut app, &ctx, username);
        assert!(center.x < 244.0, "Username should appear in the sidebar");
        let settings = ctx.read_response(Id::new("open_settings")).unwrap().rect;
        assert!((center.y - settings.center().y).abs() < 0.5);
    }
    app.auth.username = Some("a_very_long_username_that_should_not_cover_settings".into());
    for size in [
        Vec2::new(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT),
        Vec2::new(1480.0, 940.0),
    ] {
        for _ in 0..3 {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    ..Default::default()
                },
                |ctx| app.render(ctx),
            );
        }
        let settings = ctx.read_response(Id::new("open_settings")).unwrap().rect;
        assert!(settings.left() >= 0.0 && settings.right() <= 244.0);
        assert!(settings.bottom() <= size.y);
    }
    click_control(&mut app, &ctx, Id::new("open_settings"));
    assert!(app.view == View::Settings);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn switching_accounts_clears_all_visible_data_and_keeps_separate_local_files() {
    let (mut app, ctx, dir) = fixture("account_isolation");
    let legacy = std::fs::read(&app.repo.path).unwrap();
    let mut alice = Workspace::demo();
    alice.teamspaces[0].name = "Alice workspace".into();
    let loaded = account_loading::Loaded::for_test(&app.base_repo, "alice", alice).unwrap();
    let alice_path = loaded.repo.path.clone();
    app.activate_account(loaded);
    app.search = "private search".into();
    app.new_issue(Status::Backlog);
    app.log_out(&ctx);
    assert!(
        app.state.teamspaces.is_empty()
            && app.state.projects.is_empty()
            && app.state.issues.is_empty()
    );
    assert!(app.dialog.is_none() && app.search.is_empty());
    let loaded =
        account_loading::Loaded::for_test(&app.base_repo, "bob", Workspace::empty()).unwrap();
    let bob_path = loaded.repo.path.clone();
    app.activate_account(loaded);
    assert!(app.view == View::Settings);
    assert_ne!(alice_path, bob_path);
    assert!(app.state.teamspaces.is_empty());
    app.create_workspace("Bob workspace", Storage::Mongo)
        .unwrap();
    assert_eq!(app.state.teamspaces.len(), 1);
    assert_eq!(app.state.teamspaces[0].name, "Bob workspace");
    assert_eq!(
        Repository::new(alice_path)
            .load()
            .unwrap()
            .unwrap()
            .teamspaces[0]
            .name,
        "Alice workspace"
    );
    assert_eq!(std::fs::read(&app.base_repo.path).unwrap(), legacy);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn failed_workspace_loading_never_exposes_previous_account_records() {
    let (mut app, ctx, dir) = fixture("failed_account_load");
    let original = std::fs::read(&app.repo.path).unwrap();
    app.log_out(&ctx);
    app.auth.test_result = Some(Err(
        "Could not load your workspace list. Please retry.".into()
    ));
    click_control(&mut app, &ctx, Id::new("sign_in_username"));
    frame(&mut app, &ctx, vec![egui::Event::Text("bob".into())]);
    press(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
    frame(&mut app, &ctx, vec![egui::Event::Text("password".into())]);
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(app.view == View::SignIn);
    assert!(app.auth.username.is_none());
    assert!(
        app.state.teamspaces.is_empty()
            && app.state.projects.is_empty()
            && app.state.issues.is_empty()
    );
    assert_eq!(std::fs::read(&app.base_repo.path).unwrap(), original);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn remembered_account_restores_without_sign_in_and_logout_survives_restart() {
    let (mut app, ctx, dir) = fixture("remembered_session");
    let loaded =
        account_loading::Loaded::for_test(&app.base_repo, "alice", Workspace::empty()).unwrap();
    app.finish_sign_in(loaded).unwrap();
    app.create_workspace("Alice cached workspace", Storage::Mongo)
        .unwrap();
    let saved_path = app.repo.path.clone();
    app.clear_account(&ctx); // Simulate process exit without logging out.
    app.restore_session(&ctx);
    assert!(app.view != View::SignIn);
    assert_eq!(app.auth.username.as_deref(), Some("alice"));
    assert_eq!(app.state.teamspaces[0].name, "Alice cached workspace");
    assert_eq!(app.repo.path, saved_path);
    assert!(app.account_refresh.requested());
    app.log_out(&ctx);
    assert!(app.view == View::SignIn);
    assert!(session::username(&app.base_repo).unwrap().is_none());
    app.restore_session(&ctx);
    assert!(app.view == View::SignIn && app.state.teamspaces.is_empty());
    assert!(
        saved_path.is_file(),
        "Logout must preserve the account's cached workspace"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn reopen_refreshes_complete_account_data_and_manual_reload_preserves_the_page() {
    let (mut app, ctx, dir) = fixture("reload_account");
    let loaded =
        account_loading::Loaded::for_test(&app.base_repo, "alice", (*app.state).clone()).unwrap();
    app.finish_sign_in(loaded).unwrap();
    for team in &app.state.teamspaces {
        app.workspace_accounts
            .prepare(&app.repo, team.id, "alice", Storage::Local)
            .unwrap();
    }
    app.clear_account(&ctx);
    app.restore_session(&ctx);
    let mut fresh = (*app.state).clone();
    fresh.issues[0].title = "Changed on another device".into();
    fresh.issues[0]
        .pictures
        .push(tackle::pictures::Picture::from_rgba(1, 1, &[1, 2, 3, 255]).unwrap());
    fresh.add_teamspace("New shared workspace").unwrap();
    app.account_refresh.test_result = Some(Ok(fresh.clone()));
    frame(&mut app, &ctx, vec![]);
    assert!(app.account_refresh.busy());
    assert!(
        app.commit(move |state| {
            state.issues.clear();
            Ok(())
        })
        .is_err()
    );
    frame(&mut app, &ctx, vec![]);
    assert_eq!(
        serde_json::to_value(&*app.state).unwrap(),
        serde_json::to_value(&fresh).unwrap()
    );
    assert_eq!(
        serde_json::to_value(app.repo.load().unwrap().unwrap()).unwrap(),
        serde_json::to_value(&fresh).unwrap()
    );
    let selected = app.project;
    app.view = View::List;
    app.search = "Changed".into();
    app.filters.starred = Some(true);
    fresh.issues[0].title = "Changed again".into();
    app.account_refresh.test_result = Some(Ok(fresh));
    click_control(&mut app, &ctx, Id::new("reload_data"));
    frame(&mut app, &ctx, vec![]);
    frame(&mut app, &ctx, vec![]);
    assert_eq!(app.state.issues[0].title, "Changed again");
    assert_eq!(app.project, selected);
    assert!(app.view == View::List);
    assert_eq!(app.search, "Changed");
    assert_eq!(app.filters.starred, Some(true));
    // The same shared icon action supports keyboard activation.
    frame(&mut app, &ctx, vec![]);
    let mut fresh = (*app.state).clone();
    fresh.issues[0].title = "Reloaded by keyboard".into();
    app.account_refresh.test_result = Some(Ok(fresh));
    ctx.memory_mut(|memory| memory.request_focus(Id::new("reload_data")));
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    frame(&mut app, &ctx, vec![]);
    assert_eq!(app.state.issues[0].title, "Reloaded by keyboard");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn focus_refresh_waits_for_drafts_and_failure_preserves_memory_and_disk() {
    let (mut app, ctx, dir) = fixture("focus_reload");
    let loaded =
        account_loading::Loaded::for_test(&app.base_repo, "alice", (*app.state).clone()).unwrap();
    app.finish_sign_in(loaded).unwrap();
    frame(&mut app, &ctx, vec![]);
    app.show_dialog(Dialog::Issue {
        draft: app.state.issues[0].clone(),
        is_new: false,
        confirm_delete: false,
    });
    let Dialog::Issue { draft, .. } = app.dialog.as_mut().unwrap() else {
        panic!()
    };
    draft.title = "Unsaved draft".into();
    for (focused, time) in [(false, 61.0), (true, 62.0)] {
        let input = egui::RawInput {
            focused,
            time: Some(time),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.render(ctx));
    }
    assert!(app.account_refresh.requested());
    assert!(!app.account_refresh.busy());
    let Dialog::Issue { draft, .. } = app.dialog.as_ref().unwrap() else {
        panic!()
    };
    assert_eq!(draft.title, "Unsaved draft");
    let before = serde_json::to_value(&*app.state).unwrap();
    let disk = std::fs::read(&app.repo.path).unwrap();
    app.account_refresh.test_result = Some(Err("Offline".into()));
    press(&mut app, &ctx, egui::Key::Escape, egui::Modifiers::NONE);
    frame(&mut app, &ctx, vec![]);
    frame(&mut app, &ctx, vec![]);
    assert!(app.dialog.is_none());
    assert!(app.error.contains("Offline"));
    assert!(!app.account_refresh.busy());
    assert_eq!(serde_json::to_value(&*app.state).unwrap(), before);
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), disk);
    assert!(!app.storage_blocked, "Offline data remains editable");
    app.commit(move |state| {
        state.issues[0].title = "Offline edit".into();
        Ok(())
    })
    .unwrap();
    let offline_disk = std::fs::read(&app.repo.path).unwrap();
    app.account_refresh.test_result = Some(Err("Still offline".into()));
    click_control(&mut app, &ctx, Id::new("retry_workspace_sync"));
    assert!(app.error.contains("Still offline"));
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), offline_disk);

    let mut fresh = (*app.state).clone();
    fresh.issues[0].description = "New remote description".into();
    app.account_refresh.test_result = Some(Ok(fresh.clone()));
    click_control(&mut app, &ctx, Id::new("retry_workspace_sync"));
    assert!(app.error.is_empty());
    assert_eq!(*app.state, fresh);
    assert_eq!(app.repo.load().unwrap(), Some(fresh));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rapid_focus_changes_skip_reload_and_an_unchanged_check_stays_interactive() {
    let (mut app, ctx, dir) = fixture("unchanged_focus_refresh");
    let loaded =
        account_loading::Loaded::for_test(&app.base_repo, "alice", (*app.state).clone()).unwrap();
    app.finish_sign_in(loaded).unwrap();
    // The cached state and local link match the account's durable data.
    app.workspace_accounts
        .prepare(&app.repo, app.teamspace, "alice", Storage::Local)
        .unwrap();
    let at = |app: &mut Tackle, focused, time| {
        let input = egui::RawInput {
            focused,
            time: Some(time),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.render(ctx));
    };
    at(&mut app, true, 1.0);
    for (focused, time) in [(false, 2.0), (true, 3.0), (false, 20.0), (true, 21.0)] {
        at(&mut app, focused, time);
        assert!(!app.account_refresh.requested() && !app.account_refresh.busy());
    }
    let selected = app.project;
    app.error = "An unrelated action needs attention.".into();
    at(&mut app, false, 63.0);
    at(&mut app, true, 64.0);
    assert!(app.account_refresh.busy());
    assert!(!app.account_refresh.writing() && !app.account_refresh.reloading());
    assert!(ctx.read_response(Id::new("reload_data")).unwrap().enabled());
    app.commit(move |state| {
        state.issues[0].title = "Saved while checking for updates".into();
        Ok(())
    })
    .unwrap();
    at(&mut app, true, 65.0);
    assert!(!app.account_refresh.busy());
    assert_eq!(app.project, selected);
    assert_eq!(app.error, "An unrelated action needs attention.");
    assert_eq!(app.repo.load().unwrap(), Some((*app.state).clone()));
    assert_eq!(
        app.state.issues[0].title,
        "Saved while checking for updates"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn reload_rejects_malformed_cache_and_keeps_it_read_only() {
    let (mut app, ctx, dir) = fixture("reload_corrupt_cache");
    let loaded =
        account_loading::Loaded::for_test(&app.base_repo, "alice", (*app.state).clone()).unwrap();
    app.finish_sign_in(loaded).unwrap();
    let original = serde_json::to_value(&*app.state).unwrap();
    std::fs::write(&app.repo.path, "malformed workspace").unwrap();
    app.account_refresh.request();
    frame(&mut app, &ctx, vec![]);
    frame(&mut app, &ctx, vec![]);
    assert!(app.storage_blocked);
    assert!(!app.error.is_empty());
    assert_eq!(serde_json::to_value(&*app.state).unwrap(), original);
    assert!(
        app.commit(move |state| {
            state.issues.clear();
            Ok(())
        })
        .is_err()
    );
    assert_eq!(
        std::fs::read_to_string(&app.repo.path).unwrap(),
        "malformed workspace"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn reload_handles_removed_selection_and_header_button_fits_minimum_window() {
    let (mut app, ctx, dir) = fixture("reload_removed_selection");
    let loaded =
        account_loading::Loaded::for_test(&app.base_repo, "alice", (*app.state).clone()).unwrap();
    app.finish_sign_in(loaded).unwrap();
    for view in [View::Board, View::List, View::Today, View::Projects] {
        app.view = view;
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT),
                )),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| app.render(ctx));
        }
        let header = ctx
            .read_response(Id::new("main_header_bounds"))
            .unwrap()
            .rect;
        let reload = ctx.read_response(Id::new("reload_data")).unwrap().rect;
        assert!(header.contains_rect(reload));
        assert!(
            ctx.content_rect().contains_rect(reload),
            "Reload outside viewport: {reload:?}"
        );
        assert!((header.right() - reload.right() - 20.0).abs() < 0.5);
        if view == View::Projects {
            let create = ctx.read_response(Id::new("header_action")).unwrap().rect;
            assert!(create.right() < reload.left());
        }
    }
    app.account_refresh.test_result = Some(Ok(Workspace::empty()));
    app.account_refresh.request();
    frame(&mut app, &ctx, vec![]);
    frame(&mut app, &ctx, vec![]);
    assert_eq!(app.teamspace, 0);
    assert!(app.project.is_none());
    assert!(app.view == View::Settings);
    assert!(app.state.issues.is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn failed_session_save_keeps_sign_in_open_and_preserves_saved_data() {
    let (mut app, ctx, dir) = fixture("failed_sign_in_session");
    let original = std::fs::read(&app.base_repo.path).unwrap();
    app.log_out(&ctx);
    let session = dir.join("session.json");
    let malformed = "malformed saved session";
    std::fs::write(&session, malformed).unwrap();

    click_control(&mut app, &ctx, Id::new("sign_in_username"));
    frame(&mut app, &ctx, vec![egui::Event::Text("alice".into())]);
    press(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
    frame(&mut app, &ctx, vec![egui::Event::Text("password".into())]);
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);

    assert!(app.view == View::SignIn);
    assert!(app.auth.username.is_none() && !app.auth.busy());
    assert!(app.state.teamspaces.is_empty());
    assert!(app.state.projects.is_empty());
    assert!(app.state.issues.is_empty());
    assert_eq!(app.repo.path, app.base_repo.path);
    assert_eq!(std::fs::read(&app.base_repo.path).unwrap(), original);
    assert_eq!(std::fs::read_to_string(&session).unwrap(), malformed);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn invalid_cached_session_does_not_open_data_and_failed_logout_keeps_session_consistent() {
    let (mut app, ctx, dir) = fixture("invalid_session_cache");
    let loaded =
        account_loading::Loaded::for_test(&app.base_repo, "alice", Workspace::empty()).unwrap();
    app.finish_sign_in(loaded).unwrap();
    app.create_workspace("Alice workspace", Storage::Mongo)
        .unwrap();
    let account_path = app.repo.path.clone();
    let marker = dir.join("session.json");
    std::fs::remove_file(&marker).unwrap();
    std::fs::create_dir(&marker).unwrap();
    app.log_out(&ctx);
    assert!(
        app.view != View::SignIn,
        "Failed durable logout must not report success"
    );
    assert_eq!(app.auth.username.as_deref(), Some("alice"));
    assert!(app.error.contains("Could not log out"));
    std::fs::remove_dir(&marker).unwrap();
    session::remember(&app.base_repo, "alice").unwrap();
    app.clear_account(&ctx);
    std::fs::write(&account_path, "malformed saved workspace").unwrap();
    app.restore_session(&ctx);
    assert!(app.view == View::SignIn);
    assert!(app.auth.username.is_none() && app.state.teamspaces.is_empty());
    assert_eq!(
        std::fs::read_to_string(&account_path).unwrap(),
        "malformed saved workspace"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn settings_adds_collaborators_and_typing_n_does_not_open_an_issue() {
    let (mut app, ctx, dir) = fixture("collaborators_settings");
    app.create_workspace("Shared workspace", Storage::Mongo)
        .unwrap();
    frame(&mut app, &ctx, vec![]);
    frame(&mut app, &ctx, vec![]);
    app.view = View::Settings;
    app.collaborators.test_result = Some(Err("No Tackle user named nobody was found.".into()));
    click_control(&mut app, &ctx, Id::new("collaborator_username"));
    let owner = Id::new(("settings_workspace_member", "test-user"));
    assert!(ctx.read_response(owner).is_none());
    frame(
        &mut app,
        &ctx,
        vec![
            key(egui::Key::N, egui::Modifiers::NONE),
            egui::Event::Text("n".into()),
        ],
    );
    assert!(app.dialog.is_none());
    frame(&mut app, &ctx, vec![egui::Event::Text("obody".into())]);
    click_control(&mut app, &ctx, Id::new("settings_add_collaborator"));
    rendered_text_center(&mut app, &ctx, "No Tackle user named nobody was found.");
    app.collaborators.test_result = Some(Ok("Added collaborator.".into()));
    click_control(&mut app, &ctx, Id::new("collaborator_username"));
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    rendered_text_center(&mut app, &ctx, "Added collaborator.");
    rendered_text_center(&mut app, &ctx, "Workspace access");
    assert!(ctx.read_response(owner).is_some());
    assert!(app.dialog.is_none() && app.view == View::Settings);
    app.collaborators.test_result = Some(Ok("Removed collaborator.".into()));
    click_control(
        &mut app,
        &ctx,
        Id::new(("settings_remove_collaborator", "nobody")),
    );
    rendered_text_center(&mut app, &ctx, "Removed collaborator.");
    assert!(ctx.read_response(owner).is_none());
    assert!(
        ctx.read_response(Id::new("collaborator_username"))
            .is_some()
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn workspace_owner_removes_the_selected_collaborator_and_failed_removal_keeps_the_list() {
    let (mut app, ctx, dir) = fixture("collaborator_removal");
    app.create_workspace("Shared workspace", Storage::Mongo)
        .unwrap();
    app.view = View::Settings;
    app.collaborators.test_members = Some(workspace_members::Members {
        owner: "test-user".into(),
        collaborators: vec!["teammate".into(), "another-person".into()],
    });
    for _ in 0..4 {
        frame(&mut app, &ctx, vec![]);
    }
    rendered_text_center(&mut app, &ctx, "Owner");
    for size in [
        Vec2::new(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT),
        Vec2::new(1480.0, 940.0),
    ] {
        for _ in 0..3 {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    ..Default::default()
                },
                |ctx| app.render(ctx),
            );
        }
        let add = ctx
            .read_response(Id::new("settings_add_collaborator"))
            .unwrap();
        let remove = ctx
            .read_response(Id::new(("settings_remove_collaborator", "teammate")))
            .unwrap();
        assert!((remove.rect.right() - add.rect.right()).abs() < 1.0);
    }
    assert!(
        ctx.read_response(Id::new(("settings_remove_collaborator", "test-user")))
            .is_none()
    );
    let before = std::fs::read(&app.repo.path).unwrap();
    let state_before = serde_json::to_value(&*app.state).unwrap();
    app.collaborators.test_result = Some(Err("Could not remove collaborator. Retry.".into()));
    let remove = Id::new(("settings_remove_collaborator", "teammate"));
    click_control(&mut app, &ctx, remove);
    rendered_text_center(&mut app, &ctx, "Could not remove collaborator. Retry.");
    assert!(ctx.read_response(remove).is_some());
    app.collaborators.test_result = Some(Ok("Removed teammate from this workspace.".into()));
    let target = ctx.read_response(remove).unwrap().rect;
    let mut focused = false;
    for _ in 0..32 {
        press(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
        if ctx
            .memory(|memory| memory.focused())
            .and_then(|id| ctx.read_response(id))
            .is_some_and(|response| response.rect.center().distance(target.center()) < 1.0)
        {
            focused = true;
            break;
        }
    }
    assert!(focused, "Collaborator removal must be keyboard reachable");
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    rendered_text_center(&mut app, &ctx, "Removed teammate from this workspace.");
    assert!(ctx.read_response(remove).is_none());
    rendered_text_center(&mut app, &ctx, "another-person");
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), before);
    assert_eq!(serde_json::to_value(&*app.state).unwrap(), state_before);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn collaborator_list_hides_removal_for_non_owners_and_fits_small_windows() {
    let (mut app, ctx, dir) = fixture("collaborator_permissions");
    app.create_workspace("Shared workspace", Storage::Mongo)
        .unwrap();
    app.view = View::Settings;
    app.collaborators.test_members = Some(workspace_members::Members {
        owner: "workspace-owner".into(),
        collaborators: vec![
            "test-user".into(),
            "A very long collaborator username ".repeat(6),
        ],
    });
    for size in [
        Vec2::new(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT),
        Vec2::new(1480.0, 940.0),
    ] {
        for _ in 0..4 {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    ..Default::default()
                },
                |ctx| app.render(ctx),
            );
        }
        assert!(
            ctx.read_response(Id::new(("settings_remove_collaborator", "test-user")))
                .is_none()
        );
        let input = ctx.read_response(Id::new("collaborator_username")).unwrap();
        assert!(input.rect.right() <= size.x);
        let owner = ctx
            .read_response(Id::new(("settings_workspace_member", "workspace-owner")))
            .unwrap();
        assert!((owner.rect.left() - input.rect.left()).abs() < 1.0);
    }
    rendered_text_center(&mut app, &ctx, "workspace-owner");
    rendered_text_center(&mut app, &ctx, "Collaborator");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn appearance_themes_persist_and_keep_workspace_actions_on_the_original_issue() {
    for (selected, label, id) in [
        (theme::Theme::Dark, "Dark", "Dark"),
        (theme::Theme::Light, "Bluelight", "Sejal"),
    ] {
        let (mut app, ctx, dir) = fixture(&format!("appearance_switch_{label}"));
        let workspace_before = std::fs::read(&app.repo.path).unwrap();
        let preferences_before = serde_json::to_value(&app.column_preferences).unwrap();
        let original = app.state.issues[0].clone();
        app.view = View::Settings;
        frame(&mut app, &ctx, vec![]);
        let button = ctx
            .read_response(Id::new(("appearance_theme", id)))
            .unwrap()
            .rect;
        frame(&mut app, &ctx, vec![pointer(button.center(), true)]);
        frame(&mut app, &ctx, vec![pointer(button.center(), false)]);
        frame(&mut app, &ctx, vec![]);
        assert!(app.appearance.selected == selected);
        assert!(ctx.style().visuals.dark_mode);
        assert_eq!(ctx.style().visuals.panel_fill, selected.palette().bg);
        let (restored, error) = theme::Appearance::load(&app.base_repo);
        assert!(error.is_none());
        assert!(restored.selected == selected);
        assert_eq!(std::fs::read(&app.repo.path).unwrap(), workspace_before);
        assert_eq!(
            serde_json::to_value(&app.column_preferences).unwrap(),
            preferences_before
        );

        // App appearance survives account changes; editing still targets the saved issue.
        app.clear_account(&ctx);
        frame(&mut app, &ctx, vec![]);
        assert!(ctx.style().visuals.dark_mode);
        assert!(app.appearance.selected == selected);
        app.state = app.repo.load().unwrap().unwrap().into();
        app.teamspace = app.state.teamspaces[0].id;
        app.project = Some(original.project_id);
        app.view = View::Board;
        app.show_dialog(Dialog::Issue {
            draft: original.clone(),
            is_new: false,
            confirm_delete: false,
        });
        frame(&mut app, &ctx, vec![]);
        let Dialog::Issue { draft, .. } = app.dialog.as_mut().unwrap() else {
            panic!()
        };
        draft.title = format!("Edited in {label} mode");
        press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::COMMAND);
        assert!(app.dialog.is_none());
        let saved = app.repo.load().unwrap().unwrap();
        let issue = saved
            .issues
            .iter()
            .find(|issue| issue.id == original.id)
            .unwrap();
        assert_eq!(issue.title, format!("Edited in {label} mode"));
        assert_eq!(issue.number, original.number);
        assert_eq!(issue.project_id, original.project_id);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn failed_theme_save_preserves_memory_disk_and_visible_theme() {
    let (mut app, ctx, dir) = fixture("appearance_save_failure_light");
    app.appearance
        .set(&app.base_repo, theme::Theme::Light)
        .unwrap();
    frame(&mut app, &ctx, vec![]);
    let path = dir.join("appearance.json");
    let saved = std::fs::read(&path).unwrap();
    let workspace = std::fs::read(&app.repo.path).unwrap();
    std::fs::create_dir(dir.join("appearance.json.tmp")).unwrap();
    app.view = View::Settings;
    frame(&mut app, &ctx, vec![]);
    let button = ctx
        .read_response(Id::new(("appearance_theme", "Dark")))
        .unwrap()
        .rect;
    frame(&mut app, &ctx, vec![pointer(button.center(), true)]);
    frame(&mut app, &ctx, vec![pointer(button.center(), false)]);
    assert!(app.error.contains("Could not save changes"));
    assert!(app.appearance.selected == theme::Theme::Light);
    assert!(ctx.style().visuals.dark_mode);
    assert_eq!(std::fs::read(path).unwrap(), saved);
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), workspace);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn appearance_picker_is_keyboard_reachable_and_fits_the_minimum_window() {
    let (mut app, ctx, dir) = fixture("appearance_keyboard_layout");
    app.view = View::Settings;
    let input = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            Vec2::new(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT),
        )),
        ..Default::default()
    };
    let _ = ctx.run(input(), |ctx| app.render(ctx));
    let _ = ctx.run(input(), |ctx| app.render(ctx));
    let dark = ctx
        .read_response(Id::new(("appearance_theme", "Dark")))
        .unwrap()
        .rect;
    let sejal = ctx
        .read_response(Id::new(("appearance_theme", "Sejal")))
        .unwrap()
        .rect;
    assert!(dark.right() <= sejal.left());
    assert!(sejal.right() <= MIN_WINDOW_WIDTH && sejal.bottom() <= MIN_WINDOW_HEIGHT);
    for removed in ["Light", "Violet"] {
        assert!(
            ctx.read_response(Id::new(("appearance_theme", removed)))
                .is_none()
        );
    }
    ctx.memory_mut(|memory| memory.surrender_focus(memory.focused().unwrap_or(Id::NULL)));
    let small_press = |app: &mut Tackle, key_code| {
        let mut raw = input();
        raw.events = vec![key(key_code, egui::Modifiers::NONE)];
        let _ = ctx.run(raw, |ctx| app.render(ctx));
        let _ = ctx.run(input(), |ctx| app.render(ctx));
    };
    let mut activated = false;
    for _ in 0..40 {
        small_press(&mut app, egui::Key::Tab);
        let focused = ctx.memory(|memory| memory.focused());
        if let Some(response) = focused.and_then(|id| ctx.read_response(id))
            && ctx
                .read_response(Id::new(("appearance_theme", "Sejal")))
                .is_some_and(|sejal| response.rect == sejal.rect)
        {
            small_press(&mut app, egui::Key::Enter);
            activated = true;
            break;
        }
    }
    assert!(activated, "Bluelight must be reachable with Tab and Return");
    assert!(app.appearance.selected == theme::Theme::Light);
    assert!(ctx.style().visuals.dark_mode);
    let (restored, error) = theme::Appearance::load(&app.base_repo);
    assert!(error.is_none());
    assert!(restored.selected == theme::Theme::Light);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn local_workspace_storage_is_a_draft_choice_and_mongo_upload_is_explicit() {
    let (mut app, ctx, dir) = fixture("local_storage_choice");
    app.show_dialog(Dialog::Teamspace {
        name: "Private workspace".into(),
        focus_name: true,
        storage: Storage::Local,
    });
    frame(&mut app, &ctx, vec![]);
    press(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
    press(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(matches!(
        app.dialog,
        Some(Dialog::Teamspace {
            storage: Storage::Mongo,
            ..
        })
    ));
    assert!(app.workspace_accounts.remote_ids().is_empty());
    click_control(&mut app, &ctx, Id::new(("new_workspace_storage", "local")));
    save_dialog(&mut app, &ctx);
    let id = app.teamspace;
    for _ in 0..4 {
        frame(&mut app, &ctx, vec![]);
    }
    assert_eq!(app.workspace_accounts.storage(id), Storage::Local);
    assert!(!app.workspace_accounts.busy());
    assert!(app.workspace_accounts.remote_ids().is_empty());
    let project = app.state.projects[0].clone();
    let issue = app.state.issues[0].clone();
    app.view = View::Settings;
    click_control(&mut app, &ctx, Id::new(("workspace_storage", "mongo")));
    assert_eq!(app.workspace_accounts.storage(id), Storage::Mongo);
    for _ in 0..4 {
        frame(&mut app, &ctx, vec![]);
    }
    assert!(
        app.workspace_accounts
            .shareable_id(id, "test-user")
            .is_some()
    );
    assert_eq!(app.state.projects[0], project);
    assert_eq!(app.state.issues[0], issue);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn confirmed_cloud_to_local_move_preserves_current_data_and_resumes_cleanup() {
    let (mut app, ctx, dir) = fixture("cloud_to_local");
    let id = app.teamspace;
    let name = app.state.teamspaces[0].name.clone();
    app.workspace_accounts
        .prepare(&app.repo, id, "test-user", Storage::Mongo)
        .unwrap();
    Arc::make_mut(&mut app.state).issues[0]
        .pictures
        .push(tackle::pictures::Picture::from_rgba(1, 1, &[3, 4, 5, 255]).unwrap());
    app.repo.save(&app.state).unwrap();
    let backup = app.repo.save_with_backup(&app.state).unwrap();
    let original = std::fs::read(&app.repo.path).unwrap();
    for _ in 0..4 {
        frame(&mut app, &ctx, vec![]);
    }
    app.view = View::Settings;
    app.collaborators.test_members = Some(workspace_members::Members {
        owner: "test-user".into(),
        collaborators: vec!["bob".into()],
    });
    for _ in 0..4 {
        frame(&mut app, &ctx, vec![]);
    }
    assert_eq!(app.collaborators.is_owner(), Some(true));
    assert!(app.move_workspace_local(id, "wrong name", &ctx).is_err());
    assert_eq!(app.workspace_accounts.storage(id), Storage::Mongo);
    app.workspace_deletion.test_result = Some(Err("Database unavailable".into()));
    app.move_workspace_local(id, &name, &ctx).unwrap();
    frame(&mut app, &ctx, vec![]);
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), original);
    assert!(backup.exists());
    assert_eq!(app.workspace_accounts.storage(id), Storage::MovingToLocal);
    assert!(app.dialog_error.contains("Database unavailable"));
    // An interrupted operation can resume from the persisted intent and deletion
    // receipt, without relying on the old app's draft or service state.
    let remote = app.workspace_accounts.remote_id(id).unwrap().to_owned();
    app.base_repo
        .save_deleted_workspace_ids(std::slice::from_ref(&remote))
        .unwrap();
    workspace_deletion::purge_recorded(&app.base_repo).unwrap();
    app.reload_after_workspace_deletion(&ctx).unwrap();
    assert_eq!(app.workspace_accounts.storage(id), Storage::Local);
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), original);
    assert!(!backup.exists());
    assert!(app.workspace_accounts.remote_ids().is_empty());
    for _ in 0..4 {
        frame(&mut app, &ctx, vec![]);
    }
    assert!(!app.workspace_accounts.busy());
    app.enable_workspace_sync().unwrap();
    assert_ne!(app.workspace_accounts.remote_id(id).unwrap(), remote);
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), original);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn cloud_to_local_requires_owner_and_confirmation_and_cancel_keeps_mongo() {
    let (mut app, ctx, dir) = fixture("cloud_local_owner_confirmation");
    let id = app.teamspace;
    let name = app.state.teamspaces[0].name.clone();
    app.workspace_accounts
        .prepare(&app.repo, id, "test-user", Storage::Mongo)
        .unwrap();
    for _ in 0..4 {
        frame(&mut app, &ctx, vec![]);
    }
    let original = std::fs::read(&app.repo.path).unwrap();
    app.view = View::Settings;
    app.collaborators.test_members = Some(workspace_members::Members {
        owner: "alice".into(),
        collaborators: vec!["test-user".into()],
    });
    for _ in 0..4 {
        frame(&mut app, &ctx, vec![]);
    }
    click_control(&mut app, &ctx, Id::new(("workspace_storage", "local")));
    assert!(app.dialog.is_none());
    assert!(
        app.move_workspace_local(id, &name, &ctx)
            .unwrap_err()
            .contains("owner")
    );
    assert_eq!(app.workspace_accounts.storage(id), Storage::Mongo);
    app.collaborators = collaborators::Form::default();
    app.collaborators.test_members = Some(workspace_members::Members {
        owner: "test-user".into(),
        collaborators: vec!["bob".into()],
    });
    for _ in 0..4 {
        frame(&mut app, &ctx, vec![]);
    }
    click_control(&mut app, &ctx, Id::new(("workspace_storage", "local")));
    assert!(matches!(app.dialog, Some(Dialog::LocalizeWorkspace { .. })));
    press(&mut app, &ctx, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(app.dialog.is_none());
    assert_eq!(app.workspace_accounts.storage(id), Storage::Mongo);
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), original);
    click_control(&mut app, &ctx, Id::new(("workspace_storage", "local")));
    if let Some(Dialog::LocalizeWorkspace { confirmation, .. }) = &mut app.dialog {
        *confirmation = name;
    }
    save_dialog(&mut app, &ctx);
    frame(&mut app, &ctx, vec![]);
    assert_eq!(app.workspace_accounts.storage(id), Storage::Local);
    assert!(app.dialog.is_none());
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), original);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn agent_sync_during_active_issue_draft_merges_fields_without_clobbering_unsaved_text() {
    let (mut app, ctx, dir) = fixture("agent_during_draft");
    app.workspace_accounts
        .prepare(&app.repo, app.teamspace, "alice", Storage::Mongo)
        .unwrap();
    for _ in 0..2 {
        app.workspace_accounts.update(
            &app.repo,
            Arc::make_mut(&mut app.state),
            Some("alice"),
            &ctx,
        );
    }
    let original = app.state.issues[0].clone();
    app.show_dialog(Dialog::Issue {
        draft: original.clone(),
        is_new: false,
        confirm_delete: false,
    });
    if let Some(Dialog::Issue { draft, .. }) = &mut app.dialog {
        draft.title = "Unsaved local title".into();
    }
    let mut remote = (*app.state).clone();
    remote.issues[0].description = "Agent changed description".into();
    app.workspace_accounts.receive_remote(&app.state, remote);
    frame(&mut app, &ctx, vec![]);
    assert!(
        matches!(&app.dialog, Some(Dialog::Issue { draft, .. }) if draft.title == "Unsaved local title" && draft.description == original.description)
    );
    assert_eq!(app.state.issues[0].description, "Agent changed description");
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::COMMAND);
    assert!(app.dialog.is_none(), "{}", app.dialog_error);
    assert_eq!(app.state.issues[0].id, original.id);
    assert_eq!(app.state.issues[0].title, "Unsaved local title");
    assert_eq!(app.state.issues[0].description, "Agent changed description");
    assert_eq!(
        app.repo.load().unwrap().unwrap().issues[0],
        app.state.issues[0]
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn concurrent_same_field_issue_draft_reports_conflict_and_keeps_draft_and_saved_data() {
    let (mut app, ctx, dir) = fixture("issue_draft_conflict");
    app.show_dialog(Dialog::Issue {
        draft: app.state.issues[0].clone(),
        is_new: false,
        confirm_delete: false,
    });
    if let Some(Dialog::Issue { draft, .. }) = &mut app.dialog {
        draft.title = "My title".into();
    }
    app.commit(move |state| {
        state.issues[0].title = "Agent title".into();
        Ok(())
    })
    .unwrap();
    let disk = std::fs::read(&app.repo.path).unwrap();
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::COMMAND);
    assert!(app.dialog_error.contains("409 Conflict"));
    assert!(app.dialog_error.contains("Agent title"));
    assert!(matches!(&app.dialog, Some(Dialog::Issue { draft, .. }) if draft.title == "My title"));
    assert_eq!(app.state.issues[0].title, "Agent title");
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), disk);
    // A fresh edit after the review must conflict again, rather than treating the
    // second Save as unconditional last-write-wins.
    app.commit(move |state| {
        state.issues[0].title = "Second agent title".into();
        state.issues[0].description = "Independent remote change".into();
        Ok(())
    })
    .unwrap();
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::COMMAND);
    assert!(app.dialog_error.contains("Second agent title"));
    assert_eq!(app.state.issues[0].title, "Second agent title");
    if let Some(Dialog::Issue { draft, .. }) = &mut app.dialog {
        draft.title = "Reviewed merged title".into();
    }
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::COMMAND);
    assert!(app.dialog.is_none(), "{}", app.dialog_error);
    assert_eq!(app.state.issues[0].title, "Reviewed merged title");
    assert_eq!(app.state.issues[0].description, "Independent remote change");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn project_drafts_merge_independent_fields_and_reject_conflicting_fields() {
    let (mut app, ctx, dir) = fixture("project_draft_conflict");
    let id = app.state.projects[0].id;
    app.edit_project(id);
    if let Some(Dialog::EditProject { name, .. }) = &mut app.dialog {
        *name = "Local project name".into();
    }
    app.commit(move |state| {
        state.projects[0].description = "Remote project description".into();
        Ok(())
    })
    .unwrap();
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::COMMAND);
    assert!(app.dialog.is_none(), "{}", app.dialog_error);
    assert_eq!(app.state.projects[0].name, "Local project name");
    assert_eq!(
        app.state.projects[0].description,
        "Remote project description"
    );
    app.edit_project(id);
    if let Some(Dialog::EditProject { description, .. }) = &mut app.dialog {
        *description = "Local description".into();
    }
    app.commit(move |state| {
        state.projects[0].description = "New remote description".into();
        Ok(())
    })
    .unwrap();
    let disk = std::fs::read(&app.repo.path).unwrap();
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::COMMAND);
    assert!(app.dialog_error.contains("409 Conflict"));
    assert!(app.dialog_error.contains("New remote description"));
    assert!(
        matches!(&app.dialog, Some(Dialog::EditProject { description, .. }) if description == "Local description")
    );
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), disk);
    if let Some(Dialog::EditProject { description, .. }) = &mut app.dialog {
        *description = "Reviewed merged description".into();
    }
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::COMMAND);
    assert!(app.dialog.is_none(), "{}", app.dialog_error);
    assert_eq!(
        app.state.projects[0].description,
        "Reviewed merged description"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn conflict_toast_requires_explicit_retry_and_preserves_local_choices() {
    let (mut app, ctx, dir) = fixture("conflict_banner_retry");
    app.auth.username = Some("alice".into());
    app.workspace_accounts
        .prepare(&app.repo, app.teamspace, "alice", Storage::Mongo)
        .unwrap();
    for _ in 0..2 {
        app.workspace_accounts.update(
            &app.repo,
            Arc::make_mut(&mut app.state),
            Some("alice"),
            &ctx,
        );
    }
    let mut remote = (*app.state).clone();
    app.commit(move |state| {
        state.issues[0].title = "My local choice".into();
        Ok(())
    })
    .unwrap();
    remote.issues[0].title = "Agent's choice".into();
    remote.issues[0].description = "Independent agent change".into();
    app.workspace_accounts.receive_remote(&app.state, remote);
    frame(&mut app, &ctx, vec![]);
    frame(&mut app, &ctx, vec![]);
    assert!(
        app.workspace_accounts
            .conflict_message()
            .unwrap()
            .contains("Agent's choice")
    );
    assert_eq!(app.state.issues[0].title, "My local choice");
    click_control(&mut app, &ctx, Id::new("retry_workspace_sync"));
    frame(&mut app, &ctx, vec![]);
    assert!(app.workspace_accounts.conflict_message().is_none());
    assert_eq!(app.state.issues[0].title, "My local choice");
    assert_eq!(app.state.issues[0].description, "Independent agent change");
    assert_eq!(
        app.repo.load().unwrap().unwrap().issues[0],
        app.state.issues[0]
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn global_toasts_leave_the_toolbar_in_place_and_only_confirmations_expire() {
    let (mut app, ctx, dir) = fixture("global_toasts");
    let render_at = |app: &mut Tackle, time| {
        for _ in 0..4 {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT),
                    )),
                    time: Some(time),
                    ..Default::default()
                },
                |ctx| app.render(ctx),
            );
        }
    };
    render_at(&mut app, 0.0);
    let toolbar = ctx.read_response(Id::new("toolbar_bounds")).unwrap().rect;
    app.confirm("Project deleted. A local backup was saved.");
    app.error = "Could not save the appearance preference.".into();
    render_at(&mut app, 1.0);
    let error = ctx.read_response(Id::new("workspace_error")).unwrap().rect;
    let confirmation = ctx
        .read_response(Id::new("workspace_confirmation"))
        .unwrap()
        .rect;
    assert!((ctx.content_rect().right() - error.right() - 20.0).abs() < 1.0);
    assert!((ctx.content_rect().bottom() - error.bottom() - 20.0).abs() < 1.0);
    assert!(confirmation.bottom() < error.top());
    assert_eq!(
        ctx.read_response(Id::new("toolbar_bounds")).unwrap().rect,
        toolbar
    );

    render_at(&mut app, 10.0);
    assert!(app.confirmation.is_none());
    assert!(
        ctx.read_response(Id::new("workspace_confirmation"))
            .is_none()
    );
    assert!(ctx.read_response(Id::new("workspace_error")).is_some());
    click_control(&mut app, &ctx, Id::new("dismiss_workspace_error"));
    assert!(app.error.is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn error_details_preserve_the_draft_fit_small_windows_and_support_keyboard_copy() {
    fn render(app: &mut Tackle, ctx: &egui::Context, events: Vec<egui::Event>) -> egui::FullOutput {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT),
                )),
                events,
                ..Default::default()
            },
            |ctx| app.render(ctx),
        )
    }
    let (mut app, ctx, dir) = fixture("error_details_keyboard");
    let disk = std::fs::read(&app.repo.path).unwrap();
    app.show_dialog(Dialog::Issue {
        draft: app.state.issues[0].clone(),
        is_new: false,
        confirm_delete: false,
    });
    if let Some(Dialog::Issue { draft, .. }) = &mut app.dialog {
        draft.title = "My unsaved draft".into();
    }
    let diagnostic = format!(
        "409 Conflict: Issue PLT-1 · description: remote value “{}”",
        "Complete remote notes café ☕\n".repeat(80)
    );
    app.dialog_error = diagnostic.clone();
    for selected in [theme::Theme::Dark, theme::Theme::Light] {
        app.appearance.selected = selected;
        for _ in 0..4 {
            render(&mut app, &ctx, vec![]);
        }
        let notice = ctx.read_response(Id::new("issue_error")).unwrap().rect;
        assert!(
            ctx.content_rect().contains_rect(notice),
            "Error notice outside the viewport: {notice:?}"
        );
        assert!(
            notice.height() < 145.0,
            "Long diagnostics expanded the form: {notice:?}"
        );
        let modal = ctx
            .memory(|memory| memory.area_rect(Id::new("editor")))
            .unwrap();
        assert!(
            ctx.content_rect().contains_rect(modal),
            "Modal outside viewport: {modal:?}"
        );
    }
    let details = Id::new("issue_error").with("details");
    let pos = ctx.read_response(details).unwrap().rect.center();
    render(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(pos), pointer(pos, true)],
    );
    render(&mut app, &ctx, vec![pointer(pos, false)]);
    render(&mut app, &ctx, vec![]);
    assert!(egui::Popup::is_any_open(&ctx));
    for _ in 0..4 {
        render(&mut app, &ctx, vec![]);
    }
    let copy = ctx
        .read_response(Id::new("issue_error").with("copy_details"))
        .unwrap()
        .rect;
    assert!(
        ctx.content_rect().contains_rect(copy),
        "Copy details outside viewport: {copy:?}"
    );
    render(
        &mut app,
        &ctx,
        vec![key(egui::Key::Tab, egui::Modifiers::NONE)],
    );
    let focused = ctx.memory(|memory| memory.focused()).unwrap();
    let focused_rect = ctx.read_response(focused).unwrap().rect;
    assert!(
        focused_rect.center().distance(copy.center()) < 0.5
            && (focused_rect.height() - copy.height()).abs() < 0.5,
        "Focus left Copy details: {focused_rect:?} vs {copy:?}"
    );
    let output = render(
        &mut app,
        &ctx,
        vec![key(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    assert!(output.platform_output.commands.iter().any(|command| matches!(command, egui::OutputCommand::CopyText(text) if text == diagnostic.strip_prefix("409 Conflict: ").unwrap())));
    assert!(!egui::Popup::is_any_open(&ctx));
    assert!(
        matches!(&app.dialog, Some(Dialog::Issue { draft, .. }) if draft.title == "My unsaved draft")
    );
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), disk);
    assert_eq!(app.dialog_error, diagnostic);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn long_sign_in_errors_and_protected_storage_notices_keep_recovery_controls_visible() {
    let (mut app, ctx, dir) = fixture("error_recovery_layout");
    let disk = std::fs::read(&app.repo.path).unwrap();
    let error = format!(
        "The request couldn’t finish. {}",
        "Detailed diagnostic context.\n".repeat(80)
    );
    app.view = View::SignIn;
    app.sign_in.set_error(error.clone());
    for _ in 0..4 {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT),
                )),
                ..Default::default()
            },
            |ctx| app.render(ctx),
        );
    }
    for id in [
        "sign_in_username",
        "sign_in_password",
        "sign_in_submit",
        "sign_in_error",
    ] {
        let rect = ctx.read_response(Id::new(id)).unwrap().rect;
        assert!(
            ctx.content_rect().contains_rect(rect),
            "{id} outside viewport: {rect:?}"
        );
    }
    app.view = View::Board;
    app.error = error;
    app.storage_blocked = true;
    for _ in 0..4 {
        frame(&mut app, &ctx, vec![]);
    }
    assert!(
        ctx.read_response(Id::new("workspace_error").with("details"))
            .is_some()
    );
    assert!(
        ctx.read_response(Id::new("dismiss_workspace_error"))
            .is_none()
    );
    assert!(app.storage_blocked);
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), disk);
    std::fs::remove_dir_all(dir).unwrap();
}

fn cycle_day(text: &str) -> chrono::NaiveDate {
    chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap()
}

/// Define cycles for the fixture's teamspace in memory and on disk.
fn seed_cycles(app: &mut Tackle, cycles: &[(&str, &str, &str)]) {
    let drafts = cycles
        .iter()
        .map(|(name, start, end)| tackle::model::CycleDraft {
            id: None,
            name: (*name).into(),
            start: cycle_day(start),
            end: cycle_day(end),
        })
        .collect();
    Arc::make_mut(&mut app.state)
        .set_cycles(app.teamspace, drafts)
        .unwrap();
    app.repo.save(&app.state).unwrap();
}

fn cycles_draft(app: &mut Tackle) -> &mut cycle_editor::Draft {
    match &mut app.dialog {
        Some(Dialog::Cycles(draft)) => draft,
        _ => panic!("cycle editor is not open"),
    }
}

#[test]
fn cycle_editor_adds_renames_and_deletes_cycles_with_their_issues() {
    let (mut app, ctx, dir) = fixture("cycle_editor");
    app.view = View::Settings;
    click_control(&mut app, &ctx, Id::new("settings_cycles"));
    assert!(matches!(app.dialog, Some(Dialog::Cycles(_))));
    click_control(&mut app, &ctx, Id::new("cycle_add"));
    click_control(&mut app, &ctx, Id::new("cycle_add"));
    assert_eq!(cycles_draft(&mut app).rows.len(), 2);
    // Invalid rows show inline errors and keep Save from writing anything.
    let before = std::fs::read(&app.repo.path).unwrap();
    cycles_draft(&mut app).rows[1].name = "cycle 1".into();
    save_dialog(&mut app, &ctx);
    assert!(app.dialog.is_some());
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), before);
    cycles_draft(&mut app).rows[1].name = "Cycle 2".into();
    cycles_draft(&mut app).rows[1].end = "2020-01-01".into();
    save_dialog(&mut app, &ctx);
    assert_eq!(std::fs::read(&app.repo.path).unwrap(), before);
    let draft = cycles_draft(&mut app);
    draft.rows[0].start = "2026-11-02".into();
    draft.rows[0].end = "2026-11-15".into();
    draft.rows[1].start = "2026-11-16".into();
    draft.rows[1].end = "2026-11-29".into();
    save_dialog(&mut app, &ctx);
    assert!(app.dialog.is_none(), "{}", app.dialog_error);
    let saved = app.repo.load().unwrap().unwrap();
    assert_eq!(saved.version, 6);
    let names: Vec<_> = saved.teamspaces[0]
        .cycles
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(names, ["Cycle 1", "Cycle 2"]);

    // Issues follow a rename; deleting a used cycle asks first, then clears it.
    let mut state = (*app.state).clone();
    state.issues[0].cycle = "Cycle 1".into();
    state.issues[1].cycle = "Cycle 2".into();
    state.issues[2].cycle = "Cycle 14 · Active".into();
    app.repo.save(&state).unwrap();
    app.state = state.into();
    app.view = View::Settings;
    click_control(&mut app, &ctx, Id::new("settings_cycles"));
    cycles_draft(&mut app).rows[0].name = "Sprint 1".into();
    click_control(&mut app, &ctx, Id::new(("cycle_delete", 1_usize)));
    assert_eq!(cycles_draft(&mut app).confirm_delete, Some(1));
    assert_eq!(cycles_draft(&mut app).rows.len(), 2);
    click_control(&mut app, &ctx, Id::new(("cycle_delete_confirm", 1_usize)));
    assert_eq!(cycles_draft(&mut app).rows.len(), 1);
    // Nothing is written until Save.
    assert_eq!(app.repo.load().unwrap().unwrap().issues[1].cycle, "Cycle 2");
    save_dialog(&mut app, &ctx);
    assert!(app.dialog.is_none(), "{}", app.dialog_error);
    let saved = app.repo.load().unwrap().unwrap();
    assert_eq!(saved.teamspaces[0].cycles.len(), 1);
    assert_eq!(saved.issues[0].cycle, "Sprint 1");
    assert_eq!(saved.issues[1].cycle, "");
    assert_eq!(saved.issues[2].cycle, "Cycle 14 · Active");
    assert_eq!(*app.state, saved);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn issue_cycle_picker_lists_cycles_and_keeps_unmatched_saved_text() {
    let (mut app, ctx, dir) = fixture("cycle_picker");
    seed_cycles(
        &mut app,
        &[
            ("Later", "2026-12-07", "2026-12-20"),
            ("Earlier", "2026-11-23", "2026-12-06"),
        ],
    );
    let issue = app.state.issues[1].clone();
    assert_eq!(issue.cycle, "Cycle 14 · Active");
    app.show_dialog(Dialog::Issue {
        draft: issue.clone(),
        is_new: false,
        confirm_delete: false,
    });
    click_control(&mut app, &ctx, Id::new("issue_cycle"));
    assert!(egui::Popup::is_any_open(&ctx));
    press(&mut app, &ctx, egui::Key::Escape, egui::Modifiers::NONE);
    // Saving another edit keeps the unmatched value byte-for-byte.
    if let Some(Dialog::Issue { draft, .. }) = &mut app.dialog {
        draft.title = "Retitled".into();
    }
    save_dialog(&mut app, &ctx);
    assert!(app.dialog.is_none(), "{}", app.dialog_error);
    let saved = app.repo.load().unwrap().unwrap();
    let kept = saved.issues.iter().find(|i| i.id == issue.id).unwrap();
    assert_eq!(
        (kept.title.as_str(), kept.cycle.as_str()),
        ("Retitled", "Cycle 14 · Active")
    );

    // Keyboard: ⌘8 focuses the picker; choices are No cycle, then by start date.
    app.show_dialog(Dialog::Issue {
        draft: kept.clone(),
        is_new: false,
        confirm_delete: false,
    });
    for _ in 0..3 {
        frame(&mut app, &ctx, vec![]);
    }
    press(&mut app, &ctx, egui::Key::Num8, egui::Modifiers::COMMAND);
    assert!(ctx.memory(|memory| memory.has_focus(Id::new("issue_cycle"))));
    press(&mut app, &ctx, egui::Key::Space, egui::Modifiers::NONE);
    press(&mut app, &ctx, egui::Key::ArrowDown, egui::Modifiers::NONE);
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(!egui::Popup::is_any_open(&ctx));
    let Some(Dialog::Issue { draft, .. }) = &app.dialog else {
        panic!("issue editor closed");
    };
    assert_eq!(draft.cycle, "Earlier");
    // Choosing No cycle clears it.
    press(&mut app, &ctx, egui::Key::Num8, egui::Modifiers::COMMAND);
    press(&mut app, &ctx, egui::Key::Space, egui::Modifiers::NONE);
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    let Some(Dialog::Issue { draft, .. }) = &app.dialog else {
        panic!("issue editor closed");
    };
    assert_eq!(draft.cycle, "");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn board_cards_stay_inside_minimum_width_lanes() {
    let (mut app, ctx, dir) = fixture("minimum_board_lanes");
    app.view = View::Board;
    // Subtask progress and a long label once forced cards wider than a 180-point lane.
    for issue in &mut Arc::make_mut(&mut app.state).issues {
        issue.label = "Improvement".into();
        issue.subtasks = vec![
            tackle::model::Subtask {
                text: "First".into(),
                done: true,
            },
            tackle::model::Subtask {
                text: "Second".into(),
                done: false,
            },
        ];
    }
    let size = Vec2::new(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT);
    for _ in 0..3 {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            },
            |ctx| app.render(ctx),
        );
    }
    let mut checked = 0;
    for issue in &app.state.issues {
        if let Some(response) = ctx.read_response(Id::new(("issue_click", issue.id))) {
            assert!(
                response.rect.max.x <= size.x - 20.0,
                "card {} ends at {} beyond the board inset",
                issue.id,
                response.rect.max.x
            );
            checked += 1;
        }
    }
    assert!(checked > 0, "the board rendered no cards");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn toolbar_quick_filters_set_the_page_priority_and_assignee() {
    let (mut app, ctx, dir) = fixture("quick_filters");
    app.view = View::Board;
    let click = |app: &mut Tackle, pos: egui::Pos2| {
        frame(
            app,
            &ctx,
            vec![egui::Event::PointerMoved(pos), pointer(pos, true)],
        );
        frame(app, &ctx, vec![pointer(pos, false)]);
        frame(app, &ctx, vec![]);
    };
    click_control(
        &mut app,
        &ctx,
        Id::new(("toolbar_filter", "quick_priority")),
    );
    let high = rendered_text_center(&mut app, &ctx, "High");
    click(&mut app, high);
    assert_eq!(app.filters.priorities, vec![Priority::High]);
    click_control(
        &mut app,
        &ctx,
        Id::new(("toolbar_filter", "quick_assignee")),
    );
    let unassigned = rendered_text_center(&mut app, &ctx, "Unassigned");
    click(&mut app, unassigned);
    assert_eq!(app.filters.assignee.as_deref(), Some(""));
    // The advanced button still opens the full panel over the same page filter.
    click_control(&mut app, &ctx, Id::new("issue_filter"));
    assert!(
        ctx.read_response(Id::new("issue_filter").with("apply"))
            .is_some(),
        "advanced filter panel did not open"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn estimates_use_the_web_singular_and_plural_wording() {
    assert_eq!(estimate_label(1), "1 pt");
    assert_eq!(estimate_label(5), "5 pts");
    assert_eq!(estimate_label(0), "0 pts");
}

#[test]
fn lane_add_row_opens_a_new_issue_in_that_lane() {
    let (mut app, ctx, dir) = fixture("lane_add_row");
    app.view = View::Board;
    click_control(
        &mut app,
        &ctx,
        Id::new(("lane_add", Status::InReview.label())),
    );
    let Some(Dialog::Issue { draft, is_new, .. }) = app.dialog.as_ref() else {
        panic!("the add row did not open an issue draft")
    };
    assert!(is_new);
    assert_eq!(draft.status, Status::InReview);
    std::fs::remove_dir_all(dir).unwrap();
}
