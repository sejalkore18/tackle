#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Id, Layout, Margin, RichText, Stroke, Vec2,
};
use std::sync::Arc;
mod account_configuration;
mod account_loading;
mod account_refresh;
mod auth;
mod board;
mod collaborators;
mod cycle_editor;
mod description_images;
mod description_toolbar;
mod design;
mod draft_merge;
mod feedback;
mod filter_preferences;
mod issue_editor;
mod issue_filters;
mod issue_list;
mod issue_prompt;
mod keyboard;
mod markdown_preview;
mod motion;
mod project_editor;
mod project_overview;
mod session;
mod settings;
mod sidebar_projects;
mod sign_in;
mod startup;
mod teamspace_editor;
mod theme;
#[cfg(target_os = "macos")]
mod window_chrome;
mod workspace_access;
mod workspace_accounts;
mod workspace_database;
mod workspace_deletion;
mod workspace_edits;
mod workspace_identity;
mod workspace_lifecycle;
mod workspace_members;
mod workspace_merge;
mod workspace_storage;
mod workspace_switcher;
use design::{Icon, icon, icon_button, mix};
use workspace_accounts::Storage;

use tackle::{
    model::{Issue, IssueFilter, Priority, Status, Workspace},
    storage::Repository,
};

const HEADER_HEIGHT: f32 = 48.0;
const NATIVE_CONTROL_CENTER_Y: f32 = 23.0;
/// The UI renders at 1:1 like the web app; this minimum keeps four board
/// lanes at their 180-point minimum beside the 244-point sidebar.
const MIN_WINDOW_WIDTH: f32 = 1060.0;
const MIN_WINDOW_HEIGHT: f32 = 660.0;

#[derive(Clone, Copy, PartialEq)]
enum View {
    SignIn,
    Board,
    Today,
    List,
    Projects,
    Settings,
}
enum IssueAction {
    Open(Box<Issue>),
    New(Status),
    ColumnFilter {
        status: Status,
        filter: Box<IssueFilter>,
    },
    Move {
        id: u64,
        status: Status,
        before: Option<u64>,
    },
}

#[derive(Clone)]
enum Dialog {
    Shortcuts,
    DeleteProject {
        id: u64,
        confirmation: String,
        focus_name: bool,
    },
    DeleteWorkspace {
        id: u64,
        confirmation: String,
        focus_name: bool,
    },
    LocalizeWorkspace {
        id: u64,
        confirmation: String,
        focus_name: bool,
    },
    Teamspace {
        storage: Storage,
        name: String,
        focus_name: bool,
    },
    Project {
        name: String,
        key: String,
        description: String,
        color: usize,
    },
    EditProject {
        id: u64,
        name: String,
        key: String,
        description: String,
        color: usize,
    },
    CopyProject {
        id: u64,
        source: u64,
        destination: Option<u64>,
        key: String,
    },
    Issue {
        draft: Issue,
        is_new: bool,
        confirm_delete: bool,
    },
    Cycles(cycle_editor::Draft),
}

struct Tackle {
    state: Arc<Workspace>,
    repo: Repository,
    base_repo: Repository,
    base_storage_error: Option<String>,
    storage_blocked: bool,
    teamspace: u64,
    project: Option<u64>,
    view: View,
    sign_in: sign_in::Draft,
    auth: auth::Service,
    account_refresh: account_refresh::Service,
    workspace_accounts: workspace_accounts::Registry,
    search: String,
    filters: IssueFilter,
    appearance: theme::Appearance,
    column_preferences: filter_preferences::Preferences,
    preferences_blocked: bool,
    sidebar_open: bool,
    dialog: Option<Dialog>,
    dialog_error: String,
    error: String,
    focus_search: bool,
    focus_dialog: bool,
    dialog_base: Option<draft_merge::Base>,
    dialog_return_focus: Option<Id>,
    board_state: board::State,
    picture_editor: description_images::Editor,
    issue_editor: issue_editor::State,
    confirmation: Option<feedback::Confirmation>,
    collaborators: collaborators::Form,
    workspace_deletion: workspace_deletion::Service,
    edits: workspace_edits::Queue,
    startup: Option<std::sync::mpsc::Receiver<startup::Opened>>,
    #[cfg(feature = "snapshots")]
    snapshot_frames: usize,
}

impl Tackle {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure(&cc.egui_ctx);
        let path = Repository::default_path();
        let base_storage_error = path.as_ref().err().cloned();
        let repo = Repository::new(
            path.as_ref()
                .cloned()
                .unwrap_or_else(|_| "workspace.json".into()),
        );
        let (state, error, storage_blocked) = match path {
            Err(e) => (Workspace::empty(), e, true),
            Ok(_) if !cfg!(feature = "snapshots") => (Workspace::empty(), String::new(), false),
            Ok(_) => match repo.load() {
                Ok(Some(s)) => (s, String::new(), false),
                Ok(None) => {
                    let s = Workspace::demo();
                    match repo.save(&s) {
                        Ok(()) => (s, String::new(), false),
                        Err(e) => (s, e, true),
                    }
                }
                Err(e) => (Workspace::empty(), e, true),
            },
        };
        #[cfg(feature = "snapshots")]
        let mut error = error;
        #[cfg(feature = "snapshots")]
        let (column_preferences, preferences_blocked) = match repo
            .load_view_preferences::<filter_preferences::Preferences>()
            .and_then(|preferences| {
                let preferences = preferences.unwrap_or_default();
                preferences.validate()?;
                Ok(preferences)
            }) {
            Ok(preferences) => (preferences, false),
            Err(message) => {
                if !error.is_empty() {
                    error.push('\n');
                }
                error.push_str(&message);
                (filter_preferences::Preferences::default(), true)
            }
        };
        #[cfg(feature = "snapshots")]
        let (appearance, appearance_error) = theme::Appearance::load(&repo);
        #[cfg(feature = "snapshots")]
        if let Some(message) = appearance_error {
            if !error.is_empty() {
                error.push('\n');
            }
            error.push_str(&message);
        }
        #[cfg(not(feature = "snapshots"))]
        let (appearance, column_preferences, preferences_blocked) = (
            theme::Appearance::default(),
            filter_preferences::Preferences::default(),
            false,
        );
        theme::apply(&cc.egui_ctx, appearance.selected);
        let teamspace = state.teamspaces.first().map_or(0, |t| t.id);
        let project = state
            .projects
            .iter()
            .find(|p| p.teamspace_id == teamspace)
            .map(|p| p.id);
        let workspace_accounts = if cfg!(feature = "snapshots") {
            workspace_accounts::Registry::load(&repo)
        } else {
            workspace_accounts::Registry::default()
        };
        let app = Self {
            state: state.into(),
            base_repo: Repository::new(repo.path.clone()),
            base_storage_error,
            repo,
            storage_blocked,
            teamspace,
            project,
            view: if cfg!(feature = "snapshots") {
                View::Board
            } else {
                View::SignIn
            },
            sign_in: sign_in::Draft::default(),
            auth: auth::Service::default(),
            account_refresh: account_refresh::Service::default(),
            workspace_accounts,
            search: String::new(),
            filters: IssueFilter::default(),
            appearance,
            column_preferences,
            preferences_blocked,
            sidebar_open: true,
            dialog: None,
            dialog_error: String::new(),
            error,
            focus_search: false,
            focus_dialog: false,
            dialog_base: None,
            dialog_return_focus: None,
            board_state: board::State::default(),
            picture_editor: description_images::Editor::new(&cc.egui_ctx),
            issue_editor: issue_editor::State::default(),
            confirmation: None,
            collaborators: collaborators::Form::default(),
            workspace_deletion: workspace_deletion::Service::default(),
            edits: workspace_edits::Queue::default(),
            startup: None,
            #[cfg(feature = "snapshots")]
            snapshot_frames: 0,
        };
        #[cfg(not(feature = "snapshots"))]
        let app = {
            let mut app = app;
            if app.base_storage_error.is_none() {
                match startup::open(&app.base_repo, &cc.egui_ctx) {
                    Ok(receiver) => app.startup = Some(receiver),
                    Err(error) => app.sign_in.set_error(error),
                }
            }
            app
        };
        #[cfg(feature = "snapshots")]
        let app = {
            let mut app = app;
            match std::env::var("TACKLE_SNAPSHOT_SCENE").as_deref() {
                Ok("conflict" | "conflict-details") => {
                    app.workspace_accounts =
                        workspace_accounts::Registry::preview_conflict(app.teamspace);
                }
                Ok("storage-error") => {
                    app.storage_blocked = true;
                    app.error = "Saved workspace data could not be loaded. The file has been preserved. Resolve the unsupported file format or restore a valid workspace before restarting Tackle.".into();
                }
                Ok("sync-error") => {
                    app.workspace_accounts =
                        workspace_accounts::Registry::preview_failure(app.teamspace);
                    app.error = "Workspace saved locally, but its database sync is pending. Could not reach MongoDB. Check your connection and retry sync.".into();
                }
                Ok("reload-error") => {
                    app.error = format!(
                        "{} Cached data remains available. Could not reach MongoDB.",
                        account_refresh::ERROR_PREFIX
                    );
                }
                Ok("unexpected-error") => {
                    app.error = "The requested action couldn’t finish. An unexpected filesystem response was received while saving workspace.json. Check the folder permissions and try again. Diagnostic context: the saved workspace remains available for review.".into();
                }
                Ok("sign-in-error") => {
                    app.view = View::SignIn;
                    app.sign_in.set_error(
                        "The username or password is incorrect. Check your details and try again."
                            .into(),
                    );
                }
                Ok("project-error") => {
                    app.show_dialog(Dialog::Project {
                        name: String::new(),
                        key: String::new(),
                        description: String::new(),
                        color: 0,
                    });
                    app.dialog_error = "Give your project a name.".into();
                }
                Ok("workspace-error") => {
                    app.show_dialog(Dialog::Teamspace {
                        storage: Storage::Local,
                        name: String::new(),
                        focus_name: true,
                    });
                    app.dialog_error = "Give your workspace a name.".into();
                }
                Ok("issue-conflict") => {
                    let mut draft = app.state.issues[0].clone();
                    app.show_dialog(Dialog::Issue {
                        draft: draft.clone(),
                        is_new: false,
                        confirm_delete: false,
                    });
                    draft.title = "My unsaved title".into();
                    Arc::make_mut(&mut app.state).issues[0].title =
                        "Agent updated the title".into();
                    if let Err(error) = app.save_issue_draft(&mut draft) {
                        app.dialog_error = error;
                    }
                    if let Some(Dialog::Issue { draft: local, .. }) = &mut app.dialog {
                        *local = draft;
                    }
                }
                Ok("project-conflict") => {
                    app.edit_project(app.state.projects[0].id);
                    Arc::make_mut(&mut app.state).projects[0].name = "Remote project name".into();
                    if let Some(Dialog::EditProject { name, .. }) = &mut app.dialog {
                        *name = "My project name".into();
                    }
                    if let Some(mut dialog) = app.dialog.take() {
                        if let Err(error) = app.save_project_draft(&mut dialog) {
                            app.dialog_error = error;
                        }
                        app.dialog = Some(dialog);
                    }
                }
                Ok(
                    scene @ ("issue" | "issue-focus" | "issue-delete" | "keyboard"
                    | "label-dropdown" | "assignee-dropdown" | "status-dropdown"
                    | "priority-dropdown"),
                ) => {
                    let mut draft = app.state.issues[1].clone();
                    if scene == "assignee-dropdown" {
                        app.auth.username = Some("preview".into());
                        app.collaborators = collaborators::Form::preview(app.teamspace, false);
                        draft.assignee = "preview".into();
                    }
                    app.show_dialog(Dialog::Issue {
                        draft,
                        is_new: false,
                        confirm_delete: false,
                    });
                }
                Ok("subtasks") => {
                    let mut draft = app.state.issues[0].clone();
                    draft.subtasks = vec![
                        tackle::model::Subtask {text: "Review the navigation patterns".into(), done: true},
                        tackle::model::Subtask {text: "Check keyboard shortcuts and focus states across the board, list, and issue details".into(), done: false},
                        tackle::model::Subtask {text: "Verify the final design".into(), done: false},
                    ];
                    app.show_dialog(Dialog::Issue {
                        draft,
                        is_new: false,
                        confirm_delete: false,
                    });
                }
                Ok("markdown") => {
                    let mut draft = app.state.issues[1].clone();
                    draft.description = "## Activity feed\nStream **local events** in a *clear timeline*.\n\n- [x] Capture status changes\n- [ ] Include `commit` references\n\n> Keep the workspace in flow.\n\n```rust\nfeed.refresh();\n```\n\n| Event | State |\n| --- | --- |\n| Issue updated | Ready |\n\n[Project notes](https://example.com)".into();
                    app.show_dialog(Dialog::Issue {
                        draft,
                        is_new: false,
                        confirm_delete: false,
                    });
                }
                Ok("markdown-table") => {
                    let mut draft = app.state.issues[1].clone();
                    draft.description = "Backtest, 13 May – 6 Dec 2026, $1,000 start.\n\n| | Optimal profile |\n| --- | --- |\n| Realised | +$834–1,088 |\n| Realised under stress (fees ×2, stricter fills, maintenance ×1.5) | +$713–934 |\n| Realised by month (May–Nov) | +$32–45 / +$97–101 / +$52–86 / +$96–144 / +$106–139 / +$169–172 / +$283–401 |\n| Max drawdown | 30–33% |\n| Liquidations | 0 |\n\n| Metric | Value |\n| :-- | --: |\n| [Peak exposure](https://example.com) | 255–315% |\n| Planning return | 4–6%/month |".into();
                    app.show_dialog(Dialog::Issue {
                        draft,
                        is_new: false,
                        confirm_delete: false,
                    });
                }
                Ok("modal-long") => {
                    Arc::make_mut(&mut app.state).projects[0].name =
                        "Platform infrastructure and developer experience".into();
                    let mut draft = app.state.issues[1].clone();
                    draft.label = "Developer experience improvements".into();
                    app.show_dialog(Dialog::Issue {
                        draft,
                        is_new: false,
                        confirm_delete: false,
                    });
                }
                Ok(scene @ ("image" | "image-error")) => {
                    let mut draft = app.state.issues[0].clone();
                    let image = image::load_from_memory(include_bytes!("../assets/Tackle.png"))
                        .unwrap()
                        .into_rgba8();
                    draft.pictures.push(
                        tackle::pictures::Picture::from_rgba(
                            image.width() as usize,
                            image.height() as usize,
                            image.as_raw(),
                        )
                        .unwrap(),
                    );
                    for (width, height) in [(300, 180), (120, 200), (200, 120), (240, 160)] {
                        let resized = image::imageops::resize(
                            &image,
                            width,
                            height,
                            image::imageops::FilterType::Triangle,
                        );
                        draft.pictures.push(
                            tackle::pictures::Picture::from_rgba(
                                width as usize,
                                height as usize,
                                resized.as_raw(),
                            )
                            .unwrap(),
                        );
                    }
                    draft.description = "A reference image for this issue.".into();
                    app.show_dialog(Dialog::Issue {
                        draft,
                        is_new: false,
                        confirm_delete: false,
                    });
                    if scene == "image-error" {
                        app.picture_editor.preview_error();
                    }
                }
                Ok("new-issue") | Ok("project-dropdown") | Ok("estimate-field") => {
                    app.new_issue(Status::Backlog)
                }
                Ok("cycle-field") => {
                    preview_cycles(&mut app);
                    app.new_issue(Status::Backlog);
                }
                Ok("cycles") => {
                    preview_cycles(&mut app);
                    let mut draft = cycle_editor::Draft::new(&app.state, app.teamspace);
                    draft.rows[1].name = "Cycle 15 · Launch".into();
                    draft.add(chrono::Local::now().date_naive());
                    draft.rows[3].end = "2026-01-01".into();
                    app.show_dialog(Dialog::Cycles(draft));
                }
                Ok("teamspace") => app.show_dialog(Dialog::Teamspace {
                    storage: Storage::Local,
                    name: String::new(),
                    focus_name: true,
                }),
                Ok("project") => app.show_dialog(Dialog::Project {
                    name: String::new(),
                    key: String::new(),
                    description: String::new(),
                    color: 0,
                }),
                Ok("today") => {
                    if let Some(project) = app.state.projects.get(1)
                        && let Some(id) = app
                            .state
                            .issues
                            .iter()
                            .find(|i| i.project_id == project.id)
                            .map(|i| i.id)
                    {
                        Arc::make_mut(&mut app.state)
                            .move_issue(id, Status::InProgress, None)
                            .unwrap();
                    }
                    app.open_today();
                }
                Ok("filter-dropdown-checked") | Ok("filter-badges") => {
                    app.filters.assignee = Some("You".into());
                    app.filters.priorities = vec![Priority::High];
                    app.filters.statuses = vec![Status::InProgress, Status::InReview];
                }
                Ok("filter-assignee") => {
                    app.auth.username = Some("preview".into());
                    app.collaborators = collaborators::Form::preview(app.teamspace, false);
                }
                Ok("filtered-history") | Ok("column-filter") => {
                    for issue in Arc::make_mut(&mut app.state)
                        .issues
                        .iter_mut()
                        .filter(|issue| issue.status == Status::Done)
                    {
                        issue.completed_at = Some(chrono::Utc::now().timestamp() - 40 * 86400);
                    }
                }
                Ok("empty-account") => {
                    app.state = Workspace::empty().into();
                    app.teamspace = 0;
                    app.project = None;
                    app.view = View::Settings;
                }
                Ok("sign-in") | Ok("create-user") => app.log_out(&cc.egui_ctx),
                Ok(scene @ ("storage-mongo" | "storage-local-confirm")) => {
                    app.view = View::Settings;
                    app.auth.username = Some("preview".into());
                    app.workspace_accounts =
                        workspace_accounts::Registry::preview(app.teamspace, "preview");
                    app.collaborators = collaborators::Form::preview(app.teamspace, false);
                    if scene == "storage-local-confirm" {
                        app.show_dialog(Dialog::LocalizeWorkspace {
                            id: app.teamspace,
                            confirmation: String::new(),
                            focus_name: true,
                        });
                    }
                }
                Ok(scene @ ("collaborators" | "collaborators-error" | "collaborators-empty")) => {
                    app.view = View::Settings;
                    app.auth.username = Some("preview".into());
                    app.workspace_accounts =
                        workspace_accounts::Registry::preview(app.teamspace, "preview");
                    app.collaborators = if scene == "collaborators-empty" {
                        collaborators::Form::preview_empty(app.teamspace)
                    } else {
                        collaborators::Form::preview(app.teamspace, scene == "collaborators-error")
                    };
                }
                Ok("settings") => app.view = View::Settings,
                Ok("delete-project-after-issue") | Ok("delete-workspace-after-issue") => {
                    app.view = View::Settings;
                    app.show_dialog(Dialog::Issue {
                        draft: app.state.issues[0].clone(),
                        is_new: false,
                        confirm_delete: false,
                    });
                }
                Ok(scene @ ("shortcuts" | "shortcuts-editor" | "shortcuts-controls")) => {
                    app.show_dialog(Dialog::Shortcuts);
                    let tab = match scene {
                        "shortcuts-editor" => 1_usize,
                        "shortcuts-controls" => 2,
                        _ => 0,
                    };
                    cc.egui_ctx
                        .data_mut(|data| data.insert_temp(Id::new("keyboard_reference_tab"), tab));
                }
                Ok("delete-project") => {
                    app.view = View::Settings;
                    if let Some(id) = app.project {
                        app.show_dialog(Dialog::DeleteProject {
                            id,
                            confirmation: String::new(),
                            focus_name: true,
                        });
                    }
                }

                Ok("delete-workspace") => {
                    app.view = View::Settings;
                    app.show_dialog(Dialog::DeleteWorkspace {
                        id: app.teamspace,
                        confirmation: String::new(),
                        focus_name: true,
                    });
                }
                Ok("projects") => app.view = View::Projects,
                Ok("project-order" | "project-order-return") => app.view = View::Projects,
                Ok("project-copy") => {
                    app.view = View::Projects;
                    if let Some(id) = app.project
                        && Arc::make_mut(&mut app.state)
                            .add_teamspace("Design Studio")
                            .is_ok()
                    {
                        app.copy_project_dialog(id);
                    }
                }
                Ok(scene @ ("project-edit" | "project-edit-long")) => {
                    app.view = View::Projects;
                    if let Some(project) = Arc::make_mut(&mut app.state).projects.first_mut() {
                        if scene == "project-edit-long" {
                            project.name =
                                "Platform infrastructure and developer experience".repeat(3);
                            project.description = "Project goals and milestones.\n\nDetailed notes for the next release.\n".repeat(12);
                        }
                        let id = project.id;
                        app.edit_project(id);
                    }
                }
                Ok("list") => {
                    app.project = None;
                    app.view = View::List;
                }
                _ => {}
            }
            app
        };
        app
    }
    fn commit(
        &mut self,
        change: impl FnOnce(&mut Workspace) -> Result<(), String> + Send + 'static,
    ) -> Result<(), String> {
        self.commit_if_changed(move |state| {
            change(state)?;
            Ok(true)
        })
    }
    fn commit_if_changed(
        &mut self,
        change: impl FnOnce(&mut Workspace) -> Result<bool, String> + Send + 'static,
    ) -> Result<(), String> {
        self.submit_workspace_change(false, false, move |_, _, state| {
            Ok(change(state)?.then_some(workspace_edits::Effect::Saved))
        })
    }
    fn reject_deleted_workspace_edits(&self) -> Result<(), String> {
        workspace_edits::reject_deleted(&self.base_repo, &self.workspace_accounts)
    }
    fn create_workspace(&mut self, name: &str, storage: Storage) -> Result<(), String> {
        let username = self
            .auth
            .username
            .clone()
            .ok_or("Sign in before creating a workspace.")?;
        let name = name.to_owned();
        self.submit_workspace_change(false, false, move |repo, registry, state| {
            let id = state.add_teamspace(&name)?;
            registry.prepare(repo, id, &username, storage)?;
            Ok(Some(workspace_edits::Effect::SelectWorkspace(id)))
        })
    }
    fn show_dialog(&mut self, dialog: Dialog) {
        self.dialog_error.clear();
        self.picture_editor.reset();
        if matches!(&dialog, Dialog::Issue { is_new: true, .. }) {
            self.picture_editor.markdown_preview = false;
        }
        self.issue_editor = issue_editor::State::default();
        self.dialog_base = match &dialog {
            Dialog::Issue {
                draft,
                is_new: false,
                ..
            } => self
                .state
                .issues
                .iter()
                .find(|issue| issue.id == draft.id)
                .cloned()
                .map(draft_merge::Base::Issue),
            Dialog::EditProject { id, .. } => self
                .state
                .projects
                .iter()
                .find(|project| project.id == *id)
                .cloned()
                .map(draft_merge::Base::Project),
            _ => None,
        };
        self.dialog = Some(dialog);
        self.focus_dialog = true;
    }
    fn new_issue(&mut self, status: Status) {
        if self.teamspace == 0 {
            self.show_dialog(Dialog::Teamspace {
                storage: Storage::Local,
                name: String::new(),
                focus_name: true,
            });
            return;
        }
        let project_id = self.project.or_else(|| {
            self.state
                .projects
                .iter()
                .find(|p| p.teamspace_id == self.teamspace)
                .map(|p| p.id)
        });
        if let Some(project_id) = project_id {
            self.show_dialog(Dialog::Issue {
                draft: Issue {
                    id: 0,
                    project_id,
                    number: 0,
                    title: String::new(),
                    created_at: None,
                    completed_at: None,
                    description: String::new(),
                    pictures: vec![],
                    status,
                    priority: Priority::Medium,
                    assignee: tackle::model::AI_ASSIGNEE.into(),
                    label: String::new(),
                    starred: false,
                    estimate: 0,
                    cycle: String::new(),
                    subtasks: vec![],
                },
                is_new: true,
                confirm_delete: false,
            });
        } else {
            self.show_dialog(Dialog::Project {
                name: String::new(),
                key: String::new(),
                description: String::new(),
                color: 0,
            });
        }
    }
    fn filtered_issues(&self) -> Vec<&Issue> {
        self.filtered_issue_indices()
            .into_iter()
            .map(|index| &self.state.issues[index])
            .collect()
    }
    // Keep only indices across toolbar interactions; picture data stays in the workspace.
    fn filtered_issue_indices(&self) -> Vec<usize> {
        self.issue_indices(true)
    }
    fn issue_indices(&self, apply_columns: bool) -> Vec<usize> {
        let query = self.search.to_lowercase();
        let scope = filter_preferences::scope(self.teamspace, self.project);
        let columns = self.column_preferences.columns(&scope);
        let now = chrono::Local::now();
        let projects: std::collections::HashMap<_, _> = self
            .state
            .projects
            .iter()
            .filter(|p| {
                p.teamspace_id == self.teamspace
                    && (self.view == View::Today || self.project.is_none_or(|id| p.id == id))
            })
            .map(|p| (p.id, p))
            .collect();
        self.state
            .issues
            .iter()
            .enumerate()
            .filter(|(_, i)| {
                let Some(p) = projects.get(&i.project_id) else {
                    return false;
                };
                (self.view != View::Today || i.is_in_today(&now))
                    && self.filters.matches(i, &now)
                    && (!apply_columns
                        || self.view == View::Today
                        || columns[filter_preferences::status_index(i.status)].matches(i, &now))
                    && (query.is_empty()
                        || format!(
                            "{}-{} {} {} {} {}",
                            p.key, i.number, i.title, i.description, i.label, i.assignee
                        )
                        .to_lowercase()
                        .contains(&query))
            })
            .map(|(index, _)| index)
            .collect()
    }
    fn select_project(&mut self, id: Option<u64>) {
        self.board_state = board::State::default();
        self.project = id;
        self.search.clear();
        self.filters = IssueFilter::default();
        if matches!(self.view, View::Projects | View::Settings | View::Today) {
            self.view = View::Board;
        }
    }
    fn open_today(&mut self) {
        self.select_project(None);
        self.view = View::Today;
    }
    fn new_issue_status(&self) -> Status {
        if self.view == View::Today {
            Status::InProgress
        } else {
            Status::Backlog
        }
    }
    fn delete_workspace(
        &mut self,
        id: u64,
        confirmation: &str,
        ctx: &egui::Context,
    ) -> Result<(), String> {
        if self.storage_blocked {
            return Err("Storage is unavailable. The workspace has not been deleted.".into());
        }
        let name = self
            .state
            .teamspaces
            .iter()
            .find(|team| team.id == id)
            .ok_or("This workspace no longer exists.")?
            .name
            .clone();
        if confirmation.trim() != name {
            return Err("Type the workspace name exactly to confirm deletion.".into());
        }
        if self.workspace_accounts.busy() || self.edits.busy() || self.account_refresh.writing() {
            return Err("Wait for saved changes to finish, then retry deletion.".into());
        }
        if let Some(request) = self.workspace_deletion.retry_for(id) {
            return self.workspace_deletion.start(request, None, ctx);
        }
        self.workspace_deletion.start(
            workspace_deletion::Request {
                local_id: id,
                name,
                remote: self.workspace_accounts.remote_id(id).map(str::to_owned),
                actor: self
                    .auth
                    .username
                    .clone()
                    .ok_or("Sign in before deleting a workspace.")?,
                base: self.base_repo.path.clone(),
                current: self.repo.path.clone(),
            },
            Some(self.state.clone()),
            ctx,
        )
    }
    #[cfg(test)]
    fn reload_after_workspace_deletion(&mut self, ctx: &egui::Context) -> Result<(), String> {
        let cache = workspace_deletion::Cache::read(&self.repo)?;
        self.install_deleted_cache(cache, true);
        ctx.request_repaint();
        Ok(())
    }
    fn install_deleted_cache(&mut self, cache: workspace_deletion::Cache, explicit: bool) {
        self.state = cache.state;
        self.workspace_accounts.install_links(cache.registry);
        self.install_deleted_preferences(cache.preferences, explicit);
    }
    fn install_deleted_preferences(
        &mut self,
        preferences: filter_preferences::Preferences,
        explicit: bool,
    ) {
        self.column_preferences = preferences;
        self.preferences_blocked = false;
        self.storage_blocked = self.base_storage_error.is_some();
        if !self
            .state
            .teamspaces
            .iter()
            .any(|team| team.id == self.teamspace)
        {
            self.teamspace = self.state.teamspaces.first().map_or(0, |team| team.id);
            self.select_project(
                self.state
                    .projects
                    .iter()
                    .find(|project| project.teamspace_id == self.teamspace)
                    .map(|project| project.id),
            );
        }
        self.collaborators = collaborators::Form::default();
        if explicit {
            self.dialog = None;
            self.dialog_base = None;
            self.dialog_error.clear();
            self.picture_editor.reset();
            self.board_state = board::State::default();
            self.view = View::Settings;
        }
    }
    #[cfg(test)]
    fn commit_with_backup(
        &mut self,
        change: impl FnOnce(&mut Workspace) -> Result<(), String> + Send + 'static,
    ) -> Result<(), String> {
        self.submit_workspace_change(true, false, move |_, _, state| {
            change(state)?;
            Ok(Some(workspace_edits::Effect::Saved))
        })
    }
    fn delete_project(&mut self, id: u64, confirmation: &str) -> Result<(), String> {
        let teamspace = self.teamspace;
        let confirmation = confirmation.trim().to_owned();
        self.submit_workspace_change(true, false, move |_, _, state| {
            let project = state
                .projects
                .iter()
                .find(|p| p.id == id && p.teamspace_id == teamspace)
                .ok_or("This project no longer exists in the selected workspace.")?;
            if confirmation != project.name {
                return Err("Type the project name exactly to confirm deletion.".into());
            }
            let name = project.name.clone();
            state.delete_project(id)?;
            Ok(Some(workspace_edits::Effect::ProjectDeleted { id, name }))
        })
    }
    #[cfg(test)]
    fn finish_sign_in(&mut self, loaded: account_loading::Loaded) -> Result<(), String> {
        session::remember(&self.base_repo, &loaded.username)?;
        self.activate_account(loaded);
        Ok(())
    }
    fn activate_account(&mut self, loaded: account_loading::Loaded) {
        self.state = loaded.state.into();
        self.repo = loaded.repo;
        self.auth.username = Some(loaded.username);
        self.workspace_accounts = loaded.registry;
        self.column_preferences = loaded.preferences;
        self.storage_blocked = false;
        self.preferences_blocked = false;
        self.teamspace = self.state.teamspaces.first().map_or(0, |team| team.id);
        self.project = self
            .state
            .projects
            .iter()
            .find(|project| project.teamspace_id == self.teamspace)
            .map(|project| project.id);
        self.search.clear();
        self.filters = IssueFilter::default();
        self.focus_search = false;
        self.board_state = board::State::default();
        self.picture_editor.reset();
        self.error.clear();
        self.confirmation = None;
        self.collaborators = collaborators::Form::default();
        self.sign_in = sign_in::Draft::default();
        self.view = if self.teamspace == 0 {
            View::Settings
        } else {
            View::Board
        };
    }
    fn log_out(&mut self, ctx: &egui::Context) {
        if self.edits.busy() || self.account_refresh.writing() || self.workspace_deletion.busy() {
            self.error = "Wait for local changes to finish saving before signing out.".into();
            return;
        }
        if self.edits.has_failed_draft() {
            self.error = "Reopen your unsaved draft before signing out.".into();
            return;
        }
        if let Err(error) = session::clear(&self.base_repo) {
            self.error = format!(
                "Could not log out because the saved sign-in could not be cleared: {error}"
            );
            ctx.request_repaint();
            return;
        }
        self.clear_account(ctx);
    }
    fn clear_account(&mut self, ctx: &egui::Context) {
        self.view = View::SignIn;
        self.account_refresh = account_refresh::Service::default();
        #[cfg(test)]
        let test_result = self.auth.test_result.clone();
        #[cfg(test)]
        let test_state = self.auth.test_state.clone();
        self.auth = auth::Service::default();
        #[cfg(test)]
        {
            self.auth.test_result = test_result;
            self.auth.test_state = test_state;
        }
        self.state = Workspace::empty().into();
        self.teamspace = 0;
        self.project = None;
        self.repo = Repository::new(self.base_repo.path.clone());
        self.workspace_accounts = workspace_accounts::Registry::default();
        self.workspace_deletion = workspace_deletion::Service::default();
        self.search.clear();
        self.filters = IssueFilter::default();
        self.column_preferences = filter_preferences::Preferences::default();
        self.storage_blocked = false;
        self.preferences_blocked = false;
        self.error.clear();
        self.sign_in = sign_in::Draft::default();
        self.dialog = None;
        self.dialog_base = None;
        self.dialog_error.clear();
        self.dialog_return_focus = None;
        self.focus_dialog = false;
        self.focus_search = false;
        self.confirmation = None;
        self.collaborators = collaborators::Form::default();
        self.picture_editor.reset();
        self.board_state.cancel();
        egui::DragAndDrop::clear_payload(ctx);
        egui::Popup::close_all(ctx);
        ctx.memory_mut(|memory| {
            if let Some(id) = memory.focused() {
                memory.surrender_focus(id);
            }
        });
        ctx.request_repaint();
    }
    fn prepare_collaborators(&mut self, workspace: u64, ctx: &egui::Context) {
        let actor = self.auth.username.as_deref().unwrap_or_default();
        self.collaborators.prepare(
            workspace,
            actor,
            self.workspace_accounts.shareable_id(workspace, actor),
            ctx,
        );
    }
    fn settings(&mut self, ui: &mut egui::Ui) {
        let header_action = settings::header(ui);
        self.prepare_collaborators(self.teamspace, ui.ctx());
        let workspace_id = self
            .auth
            .username
            .as_deref()
            .and_then(|username| {
                self.workspace_accounts
                    .shareable_id(self.teamspace, username)
            })
            .map(str::to_owned);
        let storage_control = settings::StorageControl {
            mode: self.workspace_accounts.storage(self.teamspace),
            shareable: workspace_id.is_some(),
            busy: self.workspace_accounts.busy() || self.collaborators.busy(),
        };
        match settings::show(
            ui,
            &self.state,
            self.teamspace,
            !self.storage_blocked,
            &mut self.collaborators,
            storage_control,
        )
        .or(header_action)
        {
            Some(settings::Action::Storage(Storage::Local)) => {
                self.show_dialog(Dialog::LocalizeWorkspace {
                    id: self.teamspace,
                    confirmation: String::new(),
                    focus_name: true,
                })
            }
            Some(settings::Action::Storage(Storage::Mongo)) => {
                if let Err(error) = self.enable_workspace_sync() {
                    self.error = error;
                }
            }
            Some(settings::Action::Storage(Storage::MovingToLocal)) => {}
            Some(settings::Action::Collaborators(action)) => {
                if let (Some(username), Some(workspace_id)) =
                    (self.auth.username.clone(), workspace_id)
                {
                    self.collaborators
                        .start(action, username, workspace_id, ui.ctx());
                }
            }
            Some(settings::Action::Theme(selected)) => {
                match self.appearance.set(&self.base_repo, selected) {
                    Ok(()) => theme::apply(ui.ctx(), self.appearance.selected),
                    Err(error) => self.error = error,
                }
            }
            Some(settings::Action::LogOut) => self.log_out(ui.ctx()),
            Some(settings::Action::Delete(id)) => self.show_dialog(Dialog::DeleteWorkspace {
                id,
                confirmation: String::new(),
                focus_name: true,
            }),
            Some(settings::Action::DeleteProject(id)) => self.show_dialog(Dialog::DeleteProject {
                id,
                confirmation: String::new(),
                focus_name: true,
            }),
            Some(settings::Action::Shortcuts) => self.show_dialog(Dialog::Shortcuts),
            Some(settings::Action::Cycles) => self.show_dialog(Dialog::Cycles(
                cycle_editor::Draft::new(&self.state, self.teamspace),
            )),
            Some(settings::Action::Create) => self.show_dialog(Dialog::Teamspace {
                storage: Storage::Local,
                name: String::new(),
                focus_name: true,
            }),
            None => {}
        }
    }
    fn sidebar(&mut self, ctx: &egui::Context) {
        let colors = crate::theme::palette(ctx);
        egui::SidePanel::left("sidebar")
            .exact_width(244.0)
            .resizable(false)
            .frame(Frame::new().fill(colors.sidebar).inner_margin(0))
            .show(ctx, |ui| {
                if self.workspace_deletion.busy() {
                    ui.disable();
                }
                ui.spacing_mut().item_spacing.y = 0.0;
                let (title, _) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), HEADER_HEIGHT),
                    egui::Sense::hover(),
                );
                let inset = window_controls_inset(ctx);
                let drag = ui.interact(
                    title,
                    Id::new("sidebar_title_drag"),
                    egui::Sense::CLICK | egui::Sense::DRAG,
                );
                titlebar_drag(ctx, &drag);
                ui.interact(
                    title,
                    Id::new("sidebar_header_bounds"),
                    egui::Sense::hover(),
                );
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(header_content_rect(
                            ctx,
                            egui::Rect::from_min_max(
                                title.min + Vec2::new(14.0 + inset, 0.0),
                                title.max - Vec2::new(14.0, 0.0),
                            ),
                        ))
                        .layout(Layout::left_to_right(Align::Center)),
                    |ui| {
                        let logo = logo(ui, 24.0);
                        ui.interact(logo.rect, Id::new("sidebar_logo"), egui::Sense::hover());
                        ui.label(RichText::new("Tackle").font(design::semibold(14.5)));
                    },
                );
                ui.advance_cursor_after_rect(title);
                design::hairline(ui.painter(), title.left_bottom(), title.right_bottom());
                Frame::new()
                    .inner_margin(Margin::symmetric(12, 12))
                    .show(ui, |ui| {
                        match workspace_switcher::show(ui, &self.state, self.teamspace) {
                            Some(workspace_switcher::Action::Select(id)) => {
                                let settings_open = self.view == View::Settings;
                                let today_open = self.view == View::Today;
                                self.teamspace = id;
                                self.select_project(
                                    self.state
                                        .projects
                                        .iter()
                                        .find(|p| p.teamspace_id == id)
                                        .map(|p| p.id),
                                );
                                if settings_open {
                                    self.view = View::Settings;
                                } else if today_open {
                                    self.open_today();
                                }
                            }
                            Some(workspace_switcher::Action::Create) => {
                                self.show_dialog(Dialog::Teamspace {
                                    storage: Storage::Local,
                                    name: String::new(),
                                    focus_name: true,
                                })
                            }
                            None => {}
                        }

                        ui.add_space(16.0);
                        ui.horizontal(|ui| {
                            if design::action_button(ui, Icon::Compose, "New issue", "N", 180.0)
                                .clicked()
                            {
                                self.new_issue(self.new_issue_status());
                            }
                            if design::action_button(ui, Icon::Search, "", "", 32.0)
                                .on_hover_text("Search · ⌘F")
                                .clicked()
                            {
                                self.focus_search = true;
                                if matches!(self.view, View::Projects | View::Settings) {
                                    self.view = View::Board;
                                }
                            }
                        });
                        ui.add_space(18.0);
                        let current: Vec<_> = self
                            .state
                            .issues
                            .iter()
                            .filter(|i| {
                                self.state.projects.iter().any(|p| {
                                    p.id == i.project_id && p.teamspace_id == self.teamspace
                                })
                            })
                            .collect();
                        let today_count = current
                            .iter()
                            .filter(|i| i.is_in_today(&chrono::Local::now()))
                            .count();
                        let all_count = current.len();
                        if nav(
                            ui,
                            "today",
                            "Today",
                            self.view == View::Today,
                            Some((Color32::TRANSPARENT, today_count)),
                        )
                        .clicked()
                        {
                            self.open_today();
                        }
                        if nav(
                            ui,
                            "issues",
                            "All issues",
                            self.project.is_none() && matches!(self.view, View::Board | View::List),
                            Some((Color32::TRANSPARENT, all_count)),
                        )
                        .clicked()
                        {
                            self.select_project(None);
                        }
                        if nav(
                            ui,
                            "projects",
                            "Projects",
                            self.view == View::Projects,
                            None,
                        )
                        .clicked()
                        {
                            self.view = View::Projects;
                        }
                        ui.add_space(22.0);
                        ui.horizontal(|ui| {
                            ui.add_space(8.0);
                            design::section_label(ui, "Projects");
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if icon_button(ui, Icon::Plus, "Create project").clicked() {
                                    if self.teamspace == 0 {
                                        self.show_dialog(Dialog::Teamspace {
                                            storage: Storage::Local,
                                            name: String::new(),
                                            focus_name: true,
                                        });
                                    } else {
                                        self.show_dialog(Dialog::Project {
                                            name: String::new(),
                                            key: String::new(),
                                            description: String::new(),
                                            color: 0,
                                        });
                                    }
                                }
                            });
                        });
                        let selected = self
                            .project
                            .filter(|_| matches!(self.view, View::Board | View::List));
                        match sidebar_projects::show(ui, &self.state, self.teamspace, selected) {
                            Some(sidebar_projects::Action::Open(id)) => {
                                self.select_project(Some(id))
                            }
                            Some(sidebar_projects::Action::Move { id, target, after }) => {
                                if self.workspace_accounts.storage(self.teamspace) == Storage::MovingToLocal {
                                    self.error = "Finish moving this workspace to Local before reordering projects.".into();
                                } else if let Err(error) = self.commit_if_changed(move |state| {
                                    state.move_project(id, target, after)
                                }) {
                                    self.error = error;
                                }
                                ctx.request_repaint();
                            }
                            None => {}
                        }
                    });
                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    Frame::new()
                        .inner_margin(Margin {
                            left: 14,
                            right: 14,
                            top: 14,
                            bottom: 22,
                        })
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let username = self.auth.username.as_deref().unwrap_or("You");
                                personal_avatar(ui, username);
                                let text_width =
                                    (ui.available_width() - 25.0 - ui.spacing().item_spacing.x)
                                        .max(0.0);
                                ui.allocate_ui_with_layout(
                                    Vec2::new(text_width, 28.0),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        ui.add(
                                            egui::Label::new(RichText::new(username).size(12.0))
                                                .truncate(),
                                        )
                                        .on_hover_text(username);
                                    },
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if settings::button(ui, self.view == View::Settings) {
                                        self.view = View::Settings;
                                    }
                                });
                            });
                        });
                    ui.separator();
                    Frame::new()
                        .inner_margin(Margin::symmetric(16, 10))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                design::mono_pill(ui, "N", colors.muted);
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("New issue")
                                                .size(11.0)
                                                .color(colors.muted),
                                        )
                                        .frame(false),
                                    )
                                    .clicked()
                                {
                                    self.new_issue(self.new_issue_status());
                                }
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("Search")
                                                    .size(11.0)
                                                    .color(colors.muted),
                                            )
                                            .frame(false),
                                        )
                                        .clicked()
                                    {
                                        self.focus_search = true;
                                    }
                                    design::mono_pill(ui, "⌘F", colors.muted);
                                });
                            });
                        });
                    ui.separator();
                });
            });
    }
    fn header(&mut self, ui: &mut egui::Ui) {
        let colors = crate::theme::palette(ui.ctx());
        let team = self
            .state
            .teamspaces
            .iter()
            .find(|t| t.id == self.teamspace)
            .map_or("Workspace", |t| t.name.as_str())
            .to_owned();
        let project = self
            .state
            .projects
            .iter()
            .find(|p| Some(p.id) == self.project)
            .cloned();
        let title = match self.view {
            View::Projects => "Projects",
            View::Today => "Today",
            _ => project.as_ref().map_or("All issues", |p| p.name.as_str()),
        };
        // Other page content can exceed the viewport at the minimum size. Keep
        // trailing header actions anchored to the visible window edge.
        let header_width = ui
            .available_rect_before_wrap()
            .intersect(ui.ctx().content_rect())
            .width();
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(header_width, HEADER_HEIGHT), egui::Sense::hover());
        ui.painter()
            .rect_filled(rect, 0, mix(colors.bg, colors.sidebar, 0.5));
        let drag = ui.interact(
            rect,
            Id::new("main_title_drag"),
            egui::Sense::CLICK | egui::Sense::DRAG,
        );
        titlebar_drag(ui.ctx(), &drag);
        ui.interact(rect, Id::new("main_header_bounds"), egui::Sense::hover());
        let inset = if self.sidebar_open {
            0.0
        } else {
            window_controls_inset(ui.ctx())
        };
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(header_content_rect(
                    ui.ctx(),
                    egui::Rect::from_min_max(
                        rect.min + Vec2::new(20.0 + inset, 0.0),
                        rect.max - Vec2::new(20.0, 0.0),
                    ),
                ))
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                if icon_button(ui, Icon::Sidebar, "Toggle sidebar").clicked() {
                    self.sidebar_open = !self.sidebar_open;
                }
                ui.label(RichText::new("/").color(colors.subtle));
                icon(ui, Icon::Projects, colors.subtle, 14.0);
                if ui
                    .add(
                        egui::Button::new(RichText::new(team).size(13.0).color(colors.muted))
                            .frame(false),
                    )
                    .clicked()
                {
                    self.view = View::Projects;
                }
                ui.label(RichText::new("/").color(colors.subtle));
                design::color_dot(
                    ui,
                    project
                        .as_ref()
                        .map_or(colors.accent, |p| colors.categories[p.color % 6]),
                    10.0,
                );
                let project_title = ui.label(RichText::new(title).font(design::semibold(13.0)));
                ui.interact(
                    project_title.rect,
                    Id::new("header_project_title"),
                    egui::Sense::hover(),
                );
                if let Some(project) = project
                    .as_ref()
                    .filter(|_| matches!(self.view, View::Board | View::List))
                {
                    ui.add_space(2.0);
                    design::id_tag(
                        ui,
                        &project.key,
                        colors.categories[project.color % colors.categories.len()],
                        10.5,
                    );
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if self.account_refresh.reloading() {
                        ui.add(egui::Spinner::new().size(15.0))
                            .on_hover_text("Reloading data…");
                    } else {
                        let response = ui
                            .add_enabled_ui(!self.account_refresh.manual(), |ui| {
                                design::icon_button_with_id(
                                    ui,
                                    Id::new("reload_data"),
                                    Icon::Reload,
                                    "Reload data",
                                )
                            })
                            .inner;
                        if response.clicked() {
                            self.account_refresh.request_full();
                            ui.ctx().request_repaint();
                        }
                    }
                    if self.view == View::Projects {
                        let action = primary(ui, "+  New project");
                        ui.interact(action.rect, Id::new("header_action"), egui::Sense::hover());
                        if action.clicked() {
                            if self.teamspace == 0 {
                                self.show_dialog(Dialog::Teamspace {
                                    storage: Storage::Local,
                                    name: String::new(),
                                    focus_name: true,
                                });
                            } else {
                                self.show_dialog(Dialog::Project {
                                    name: String::new(),
                                    key: String::new(),
                                    description: String::new(),
                                    color: 0,
                                });
                            }
                        }
                    }
                    if self.edits.busy() {
                        ui.add(egui::Spinner::new().size(12.0))
                            .on_hover_text("Saving changes to this Mac…");
                    } else if self.workspace_accounts.busy() {
                        ui.add(egui::Spinner::new().size(12.0))
                            .on_hover_text("Syncing saved changes…");
                    }
                });
            },
        );
        ui.advance_cursor_after_rect(rect);
        design::hairline(ui.painter(), rect.left_bottom(), rect.right_bottom());
    }
    fn toolbar(
        &mut self,
        ui: &mut egui::Ui,
        count: usize,
        request_members: &std::cell::Cell<bool>,
    ) {
        let colors = crate::theme::palette(ui.ctx());
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 56.0), egui::Sense::hover());
        ui.interact(rect, Id::new("toolbar_bounds"), egui::Sense::hover());
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(rect.shrink2(Vec2::new(20.0, 0.0)))
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                Frame::new()
                    .fill(colors.recessed)
                    .stroke(Stroke::new(1.0_f32, colors.border))
                    .corner_radius(8)
                    .inner_margin(3)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            if self.view == View::Today {
                                design::tab(ui, Icon::Calendar, "Today", true);
                            } else {
                                if design::tab(ui, Icon::Board, "Board", self.view == View::Board) {
                                    self.view = View::Board;
                                }
                                if design::tab(ui, Icon::List, "List", self.view == View::List) {
                                    self.view = View::List;
                                }
                            }
                        });
                    });
                ui.add_space(6.0);
                ui.add_space(4.0);
                ui.label(
                    RichText::new(if count == 1 {
                        "1 issue".to_owned()
                    } else {
                        format!("{count} issues")
                    })
                    .size(12.0)
                    .color(colors.subtle),
                );
                ui.add_space(4.0);
                if rect.width() > 1000.0 {
                    ui.add_space(6.0);
                    if design::filter_tab(ui, "All", None, self.filters.label.is_none()) {
                        self.filters.label = None;
                    }
                    for label in ["Design", "Feature", "Improvement", "Docs"] {
                        if design::filter_tab(
                            ui,
                            label,
                            Some(label_color(label, colors)),
                            self.filters.label.as_deref() == Some(label),
                        ) {
                            self.filters.label = Some(label.into());
                        }
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let width = if rect.width() > 1000.0 { 255.0 } else { 190.0 };
                    let (search_rect, _) =
                        ui.allocate_exact_size(Vec2::new(width, 28.0), egui::Sense::hover());
                    ui.painter().rect_filled(search_rect, 6, colors.recessed);
                    ui.painter().rect_stroke(
                        search_rect,
                        6,
                        Stroke::new(1.0_f32, colors.border),
                        egui::StrokeKind::Inside,
                    );
                    ui.scope_builder(
                        egui::UiBuilder::new()
                            .max_rect(search_rect.shrink2(Vec2::new(10.0, 3.0)))
                            .layout(Layout::left_to_right(Align::Center)),
                        |ui| {
                            icon(ui, Icon::Search, colors.subtle, 14.0);
                            let response = ui.add(crate::design::text_field(
                                egui::TextEdit::singleline(&mut self.search)
                                    .id(Id::new("search"))
                                    .font(FontId::proportional(12.0))
                                    .hint_text(
                                        RichText::new("Search issues...").color(colors.subtle),
                                    )
                                    .desired_width(width - 40.0)
                                    .frame(false)
                                    .margin(Vec2::ZERO),
                            ));
                            if self.focus_search {
                                response.request_focus();
                                self.focus_search = false;
                            }
                        },
                    );
                    ui.add_space(8.0);
                    let active = self.filters.active_count();
                    let label = if active == 0 {
                        "Filters".into()
                    } else {
                        format!("Filters · {active}")
                    };
                    let username = self.auth.username.as_deref().unwrap_or_default();
                    if let Some(filters) = issue_filters::popup(
                        ui,
                        Id::new("issue_filter"),
                        &label,
                        &self.filters,
                        &issue_filters::Options {
                            workspace: &self.state,
                            teamspace: self.teamspace,
                            username,
                            members: self.collaborators.members_for(self.teamspace, username),
                            request_members,
                        },
                        None,
                    ) {
                        self.filters = filters;
                        self.board_state.cancel();
                    }
                });
            },
        );
        design::hairline(ui.painter(), rect.left_bottom(), rect.right_bottom());
    }
    fn filter_badges(&mut self, ui: &mut egui::Ui) {
        let scope = filter_preferences::scope(self.teamspace, self.project);
        let columns = self.column_preferences.columns(&scope);
        let action = issue_filters::badge_row(
            ui,
            &self.filters,
            (self.view != View::Today).then_some(&columns),
            &self.state,
        );
        match action {
            Some(issue_filters::BadgeAction::Edit(target, anchor)) => {
                let id = match target {
                    issue_filters::Scope::Page => Id::new("issue_filter"),
                    issue_filters::Scope::Column(status) => {
                        Id::new(("column_filter", scope.as_str(), status.label()))
                    }
                };
                ui.ctx().data_mut(|data| {
                    data.insert_temp(id.with("request_open"), true);
                    data.insert_temp(id.with("request_anchor"), Some(anchor));
                });
                ui.ctx().request_repaint();
            }
            Some(issue_filters::BadgeAction::Remove(target, field)) => match target {
                issue_filters::Scope::Page => {
                    field.clear(&mut self.filters);
                    self.board_state.cancel();
                }
                issue_filters::Scope::Column(status) => {
                    let mut filter = columns[filter_preferences::status_index(status)].clone();
                    field.clear(&mut filter);
                    if let Err(error) = self.set_column_filter(status, filter) {
                        self.error = error;
                    }
                }
            },
            None => {}
        }
    }
    fn set_column_filter(&mut self, status: Status, filter: IssueFilter) -> Result<(), String> {
        if self.storage_blocked || self.preferences_blocked {
            return Err("View filters could not be saved because storage is unavailable. Existing files have been preserved.".into());
        }
        filter.validate()?;
        let scope = filter_preferences::scope(self.teamspace, self.project);
        self.queue_write(
            move |_, repo, _, _| {
                let mut next = repo
                    .load_view_preferences::<filter_preferences::Preferences>()?
                    .unwrap_or_default();
                next.validate()?;
                next.set(scope, status, filter);
                next.validate()?;
                repo.save_view_preferences(&next)?;
                Ok(workspace_edits::Effect::ViewPreferences(next))
            },
            workspace_edits::WriteKind::Edit,
        )
    }
    fn apply_issue_actions(&mut self, actions: Vec<IssueAction>) {
        for action in actions {
            match action {
                IssueAction::ColumnFilter { status, filter } => {
                    if let Err(error) = self.set_column_filter(status, *filter) {
                        self.error = error;
                    }
                }
                IssueAction::Open(draft) => self.show_dialog(Dialog::Issue {
                    draft: *draft,
                    is_new: false,
                    confirm_delete: false,
                }),
                IssueAction::New(status) => self.new_issue(status),
                IssueAction::Move { id, status, before } => {
                    let queued = self.edits.queued();
                    let result = self.move_card(id, status, before);
                    if self.edits.queued() == queued {
                        self.board_state.finish_drop(result.is_ok());
                    }
                    if let Err(error) = result {
                        self.error = error;
                    }
                }
            }
        }
    }
    fn move_card(&mut self, id: u64, status: Status, before: Option<u64>) -> Result<(), String> {
        self.submit_workspace_change(false, true, move |_, _, state| {
            Ok(state
                .move_issue(id, status, before)?
                .then_some(workspace_edits::Effect::Saved))
        })
    }
    fn projects(&mut self, ui: &mut egui::Ui) {
        match project_overview::show(ui, &self.state, self.teamspace) {
            Some(project_overview::Action::Open(id)) => self.select_project(Some(id)),
            Some(project_overview::Action::Edit(id)) => self.edit_project(id),
            Some(project_overview::Action::Copy(id)) => self.copy_project_dialog(id),
            None => {}
        }
    }
    fn edit_project(&mut self, id: u64) {
        if let Some(project) = self
            .state
            .projects
            .iter()
            .find(|project| project.id == id && project.teamspace_id == self.teamspace)
        {
            self.show_dialog(Dialog::EditProject {
                id,
                name: project.name.clone(),
                key: project.key.clone(),
                description: project.description.clone(),
                color: project.color,
            });
        }
    }
    fn copy_project_dialog(&mut self, id: u64) {
        if let Some(project) = self
            .state
            .projects
            .iter()
            .find(|project| project.id == id && project.teamspace_id == self.teamspace)
        {
            self.show_dialog(Dialog::CopyProject {
                id,
                source: project.teamspace_id,
                destination: None,
                key: project.key.clone(),
            });
        }
    }
    fn copy_project(&mut self, id: u64, destination: Option<u64>, key: &str) -> Result<(), String> {
        let destination = destination.ok_or("Choose a destination workspace.")?;
        let key = key.to_owned();
        self.submit_workspace_change(false, false, move |_, registry, state| {
            if registry.storage(destination) == Storage::MovingToLocal {
                return Err(
                    "Finish moving the destination workspace to Local before copying.".into(),
                );
            }
            let project = state.copy_project(id, destination, &key)?;
            Ok(Some(workspace_edits::Effect::SelectProject {
                workspace: destination,
                project,
            }))
        })
    }
    fn dialogs(&mut self, ctx: &egui::Context) {
        let colors = crate::theme::palette(ctx);
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let mut close = false;
        let queued = self.edits.queued();
        // Consume dialog commands before painting: egui treats every Return as
        // activation of the focused button, even when Command is held.
        let picture_open = self.picture_editor.preview_is_open();
        let mut save = !self.workspace_deletion.busy()
            && !picture_open
            && !egui::Popup::is_any_open(ctx)
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter));
        let mut delete = false;
        let mut navigate = None;
        if self.focus_dialog {
            self.dialog_return_focus = ctx.memory(|memory| memory.focused());
            if let Dialog::Issue { draft, .. } = &dialog {
                issue_editor::State::reset_fields(ctx, draft);
                if let Some(id) = self.dialog_return_focus {
                    ctx.memory_mut(|memory| memory.surrender_focus(id));
                }
            }
        }
        let initial_focus = self
            .focus_dialog
            .then(|| match &dialog {
                Dialog::Project { .. } | Dialog::EditProject { .. } => {
                    Some(Id::new("project_name"))
                }
                _ => None,
            })
            .flatten();
        self.focus_dialog = false;
        if !picture_open
            && !egui::Popup::is_any_open(ctx)
            && let Dialog::Issue { is_new, .. } = &dialog
        {
            for (key, id, _) in keyboard::ISSUE_FIELDS {
                if (*id != "issue_project" || *is_new)
                    && ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, *key))
                {
                    if *id == "issue_description" {
                        self.picture_editor.markdown_preview = false;
                    }
                    ctx.memory_mut(|memory| memory.request_focus(Id::new(id)));
                }
            }
            if !is_new {
                for (key, direction) in [(egui::Key::ArrowUp, -1), (egui::Key::ArrowDown, 1)] {
                    if ctx.input_mut(|input| {
                        input.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, key)
                    }) {
                        navigate = Some(direction);
                        ctx.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
                    }
                }
            }
        }
        let is_issue = matches!(&dialog, Dialog::Issue { .. });
        let now = ctx.input(|input| input.time);
        let issue_size = self.issue_editor.size(ctx.content_rect().size(), now);
        if is_issue && self.issue_editor.resizing(now) {
            ctx.request_repaint();
        }
        let modal_width = match &dialog {
            Dialog::Issue { .. } => issue_size.x,
            Dialog::Project { .. } => 660.0,
            Dialog::EditProject { .. } | Dialog::Cycles(_) => 560.0,
            Dialog::Shortcuts => 680.0,
            Dialog::Teamspace { .. }
            | Dialog::LocalizeWorkspace { .. }
            | Dialog::DeleteWorkspace { .. }
            | Dialog::CopyProject { .. }
            | Dialog::DeleteProject { .. } => 480.0,
        };
        let mut modal = egui::Modal::new(Id::new("editor"));
        if is_issue {
            // egui centers an anchored Area with the previous frame's size, so a
            // resizing editor would lag one frame off-center. Its outer size
            // (content plus the 1-point stroke) is known, so center it directly.
            let outer = issue_size + Vec2::splat(2.0);
            // Modal::default_area minus its anchor, which would override fixed_pos.
            modal = modal.area(
                egui::Area::new(Id::new("editor"))
                    .kind(egui::UiKind::Modal)
                    .sense(egui::Sense::hover())
                    .order(egui::Order::Foreground)
                    .interactable(true)
                    .fixed_pos(ctx.content_rect().center() - outer / 2.0),
            );
        }
        let response = modal
            .backdrop_color(Color32::from_rgba_unmultiplied(3, 4, 8, 180))
            .frame(
                Frame::new()
                    .fill(colors.modal)
                    .stroke(Stroke::new(
                        1.0_f32,
                        if is_issue {
                            mix(colors.border, colors.text, 0.10)
                        } else {
                            colors.border
                        },
                    ))
                    .corner_radius(if is_issue { 16 } else { 14 })
                    .inner_margin(if is_issue { 0 } else { 1 })
                    .shadow(egui::epaint::Shadow {
                        offset: [0, if is_issue { 24 } else { 12 }],
                        blur: if is_issue { 64 } else { 36 },
                        spread: 0,
                        color: Color32::from_black_alpha(if is_issue {
                            153
                        } else {
                            colors.modal_shadow
                        }),
                    }),
            )
            .show(ctx, |ui| {
                if self.workspace_deletion.busy() {
                    ui.disable();
                }
                ui.set_width(modal_width);
                ui.spacing_mut().button_padding = Vec2::new(11.0, 7.0);
                // Static captions are not extra Tab stops in forms.
                ui.style_mut().interaction.selectable_labels = false;
                if let Some(id) = initial_focus {
                    ui.memory_mut(|memory| memory.request_focus(id));
                }
                match &mut dialog {
                    Dialog::CopyProject {
                        source,
                        destination,
                        key,
                        ..
                    } => {
                        let actions = project_editor::copy(
                            ui,
                            &self.state.teamspaces,
                            *source,
                            destination,
                            key,
                            &self.dialog_error,
                        );
                        close |= actions.close;
                        save |= actions.save;
                    }
                    Dialog::EditProject {
                        name,
                        key,
                        description,
                        color,
                        ..
                    } => {
                        let actions = project_editor::edit_details(
                            ui,
                            name,
                            key,
                            description,
                            color,
                            &self.dialog_error,
                        );
                        close |= actions.close;
                        save |= actions.save;
                    }
                    Dialog::Shortcuts => {
                        close |= Frame::new().inner_margin(24).show(ui, keyboard::help).inner;
                    }
                    Dialog::Cycles(draft) => {
                        let workspace_name = self
                            .state
                            .teamspaces
                            .iter()
                            .find(|t| t.id == draft.teamspace)
                            .map_or("this workspace", |t| t.name.as_str());
                        let actions = cycle_editor::show(
                            ui,
                            draft,
                            workspace_name,
                            chrono::Local::now().date_naive(),
                            &self.dialog_error,
                            self.storage_blocked,
                        );
                        close |= actions.close;
                        save |= actions.save;
                    }
                    Dialog::DeleteProject {
                        id,
                        confirmation,
                        focus_name,
                    } => {
                        let actions = settings::project_confirmation(
                            ui,
                            &self.state,
                            *id,
                            confirmation,
                            focus_name,
                            &self.dialog_error,
                        );
                        close |= actions.close;
                        save |= actions.delete;
                    }
                    Dialog::LocalizeWorkspace {
                        id,
                        confirmation,
                        focus_name,
                    } => {
                        let actions = settings::local_storage_confirmation(
                            ui,
                            &self.state,
                            *id,
                            confirmation,
                            focus_name,
                            &self.dialog_error,
                            self.workspace_deletion.busy(),
                        );
                        close |= actions.close;
                        save |= actions.delete;
                    }
                    Dialog::DeleteWorkspace {
                        id,
                        confirmation,
                        focus_name,
                    } => {
                        let actions = settings::confirmation(
                            ui,
                            &self.state,
                            *id,
                            confirmation,
                            focus_name,
                            &self.dialog_error,
                            self.workspace_deletion.busy(),
                        );
                        close |= actions.close;
                        save |= actions.delete;
                    }
                    Dialog::Teamspace {
                        name,
                        focus_name,
                        storage,
                    } => {
                        let actions = teamspace_editor::show(
                            ui,
                            name,
                            focus_name,
                            storage,
                            &self.dialog_error,
                        );
                        close |= actions.close;
                        save |= actions.save;
                    }
                    Dialog::Project {
                        name,
                        key,
                        description,
                        color,
                    } => {
                        let workspace_name = self
                            .state
                            .teamspaces
                            .iter()
                            .find(|t| t.id == self.teamspace)
                            .map_or("your workspace", |t| t.name.as_str());
                        let actions = project_editor::ProjectEditor {
                            workspace_name,
                            name,
                            key,
                            description,
                            color,
                            error: &self.dialog_error,
                        }
                        .show(ui);
                        close |= actions.close;
                        save |= actions.save;
                    }
                    Dialog::Issue {
                        draft,
                        is_new,
                        confirm_delete,
                    } => {
                        let workspace = self
                            .state
                            .projects
                            .iter()
                            .find(|project| project.id == draft.project_id)
                            .map_or(0, |project| project.teamspace_id);
                        self.prepare_collaborators(workspace, ctx);
                        let actions = issue_editor::IssueEditor {
                            workspace: &self.state,
                            teamspace: self.teamspace,
                            username: self.auth.username.as_deref().unwrap_or("You"),
                            collaborators: &self.collaborators,
                            draft,
                            is_new: *is_new,
                            confirm_delete,
                            error: &self.dialog_error,
                            images: &mut self.picture_editor,
                            state: &mut self.issue_editor,
                            height: issue_size.y,
                            read_only: self.storage_blocked,
                        }
                        .show(ui);
                        close |= actions.close;
                        save |= actions.save;
                        delete |= actions.delete;
                        if !self.issue_editor.has_valid_estimate() {
                            save = false;
                            navigate = None;
                        }
                    }
                }
            });
        // A newly opened egui Area has a non-interactive sizing pass. Request
        // again after painting so initial focus survives that first pass.
        if let Some(id) = initial_focus {
            ctx.memory_mut(|memory| memory.request_focus(id));
        }
        let picture_open = self.picture_editor.show_preview(ctx);
        if !picture_open && response.should_close() {
            close = true;
        }
        if let Some(direction) = navigate {
            if let Dialog::Issue { draft, .. } = &mut dialog {
                match self.save_issue_draft(draft) {
                    Ok(()) => {
                        if self.edits.queued() != queued {
                            self.edits.retain_draft(
                                Dialog::Issue {
                                    draft: draft.clone(),
                                    is_new: false,
                                    confirm_delete: false,
                                },
                                self.dialog_base.clone(),
                            );
                        }
                        let issues = self.filtered_issues();
                        if let Some(index) = issues.iter().position(|issue| issue.id == draft.id) {
                            let next =
                                (index as i32 + direction).rem_euclid(issues.len() as i32) as usize;
                            let draft = (*issues[next]).clone();
                            issue_editor::State::reset_fields(ctx, &draft);
                            self.dialog_base = Some(draft_merge::Base::Issue(draft.clone()));
                            dialog = Dialog::Issue {
                                draft,
                                is_new: false,
                                confirm_delete: false,
                            };
                            self.picture_editor.reset();
                            self.issue_editor = issue_editor::State::default();
                            ctx.memory_mut(|memory| {
                                if let Some(id) = memory.focused() {
                                    memory.surrender_focus(id);
                                }
                            });
                        }
                    }
                    Err(error) => self.dialog_error = error,
                }
            }
        } else if delete {
            if let Dialog::Issue { draft, .. } = &dialog {
                match self.delete_issue_draft(draft.id) {
                    Ok(()) => close = true,
                    Err(e) => self.dialog_error = e,
                }
            }
        } else if save {
            let result = match &mut dialog {
                Dialog::CopyProject {
                    id,
                    destination,
                    key,
                    ..
                } => self.copy_project(*id, *destination, key),
                Dialog::EditProject { .. } => self.save_project_draft(&mut dialog),
                Dialog::Shortcuts => Ok(()),
                Dialog::Cycles(draft) => draft.changes().and_then(|changes| {
                    let teamspace = draft.teamspace;
                    self.commit(move |state| state.set_cycles(teamspace, changes))
                }),
                Dialog::DeleteProject {
                    id, confirmation, ..
                } => self.delete_project(*id, confirmation),
                Dialog::DeleteWorkspace {
                    id, confirmation, ..
                } => self.delete_workspace(*id, confirmation, ctx),
                Dialog::LocalizeWorkspace {
                    id, confirmation, ..
                } => self.move_workspace_local(*id, confirmation, ctx),
                Dialog::Teamspace { name, storage, .. } => self.create_workspace(name, *storage),
                Dialog::Project {
                    name,
                    key,
                    description,
                    color,
                } => {
                    let workspace = self.teamspace;
                    let (name, key, description, color) =
                        (name.clone(), key.clone(), description.clone(), *color);
                    self.submit_workspace_change(false, false, move |_, _, state| {
                        let project =
                            state.add_project(workspace, &name, &key, &description, color)?;
                        Ok(Some(workspace_edits::Effect::SelectProject {
                            workspace,
                            project,
                        }))
                    })
                }
                Dialog::Issue { draft, is_new, .. } => {
                    if *is_new {
                        {
                            let draft = draft.clone();
                            self.commit(move |state| state.add_issue(draft).map(|_| ()))
                        }
                    } else {
                        self.save_issue_draft(draft)
                    }
                }
            };
            match result {
                Ok(()) => close = !self.workspace_deletion.busy(),
                Err(e) => self.dialog_error = e,
            }
        }
        if self.workspace_deletion.busy() {
            close = false;
        }
        if !close {
            self.dialog = Some(dialog);
        } else {
            if self.edits.queued() != queued {
                self.edits.retain_draft(dialog, self.dialog_base.take());
            }
            self.dialog_base = None;
            self.picture_editor.reset();
            if let Some(id) = self.dialog_return_focus {
                ctx.memory_mut(|memory| memory.request_focus(id));
            }
        }
    }
}

impl Tackle {
    fn render(&mut self, ctx: &egui::Context) {
        self.poll_startup(ctx);
        self.poll_local_edits();
        theme::apply(ctx, self.appearance.selected);
        let colors = crate::theme::palette(ctx);
        if !self.edits.writing()
            && let Some(result) = self.workspace_deletion.poll()
        {
            match result {
                Ok(workspace_deletion::Event::Deleted(request, cache)) => match cache {
                    Ok(cache) => {
                        self.install_deleted_cache(*cache, true);
                        let message = if self
                            .state
                            .teamspaces
                            .iter()
                            .any(|team| team.id == request.local_id)
                        {
                            format!(
                                "“{}” is now stored only on this computer. Its MongoDB database was permanently deleted and shared access revoked.",
                                request.name
                            )
                        } else {
                            format!(
                                "Permanently deleted “{}”. No backup was created.",
                                request.name
                            )
                        };
                        self.confirm(message);
                    }
                    Err(error) => {
                        self.storage_blocked = true;
                        self.error = error;
                    }
                },
                #[cfg(not(any(test, feature = "snapshots")))]
                Ok(workspace_deletion::Event::Observed(ids)) => self.queue_observed_deletions(ids),
                Err(error) => {
                    self.dialog_error = error.clone();
                    if self.dialog.is_none() {
                        self.error = error;
                    }
                }
            }
        }
        self.update_refresh(ctx);
        let data_busy = self.workspace_deletion.busy();
        let restore_focus = self.dialog.is_none();
        if !data_busy
            && self.view != View::SignIn
            && self.dialog.is_none()
            && !self.board_state.is_dragging()
            && !sidebar_projects::is_dragging(ctx)
            && !egui::Popup::is_any_open(ctx)
        {
            if ctx.input_mut(|i| {
                i.consume_key(
                    egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                    egui::Key::N,
                )
            }) {
                self.show_dialog(Dialog::Project {
                    name: String::new(),
                    key: String::new(),
                    description: String::new(),
                    color: 0,
                });
            } else if ctx.input_mut(|i| {
                i.consume_key(
                    egui::Modifiers::COMMAND | egui::Modifiers::ALT,
                    egui::Key::N,
                )
            }) {
                self.show_dialog(Dialog::Teamspace {
                    storage: Storage::Local,
                    name: String::new(),
                    focus_name: true,
                });
            } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::N)) {
                self.new_issue(self.new_issue_status());
            } else if !ctx.memory(|memory| memory.has_focus(Id::new("search")))
                && !ctx.memory(|memory| memory.has_focus(Id::new("collaborator_username")))
                && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::N))
            {
                // A plain-key shortcut can also carry a text event. Do not type
                // the shortcut itself into the newly focused title field.
                ctx.input_mut(|input| {
                    input.events.retain(|event| {
                    !matches!(event, egui::Event::Text(text) if text == "n" || text == "N")
                })
                });
                self.new_issue(self.new_issue_status());
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Comma)) {
                self.view = View::Settings;
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F)) {
                if matches!(self.view, View::Settings | View::Projects) {
                    self.view = View::Board;
                }
                self.focus_search = true;
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Num1)) {
                self.view = View::Board;
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Num2)) {
                self.view = View::List;
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Num3)) {
                self.open_today();
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Num4)) {
                self.view = View::Projects;
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Slash)) {
                self.show_dialog(Dialog::Shortcuts);
            }
            // Text fields keep ⌘B, leaving it free for a future Bold shortcut.
            if !ctx.wants_keyboard_input()
                && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::B))
            {
                self.sidebar_open = !self.sidebar_open;
            }
            if self.dialog.is_none() && matches!(self.view, View::Board | View::List | View::Today)
            {
                let issues = self.filtered_issues();
                let action = keyboard::issue_move(ctx, &issues, self.view == View::List);
                if let Some(action) = action {
                    self.apply_issue_actions(vec![action]);
                }
                if ctx.memory(|memory| memory.has_focus(Id::new("search"))) {
                    let open = ctx.input_mut(|input| {
                        input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                    });
                    let focus = ctx.input_mut(|input| {
                        input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)
                    });
                    if (open || focus)
                        && let Some(issue) = self
                            .filtered_issues()
                            .into_iter()
                            .min_by_key(|issue| filter_preferences::status_index(issue.status))
                    {
                        if open {
                            self.show_dialog(Dialog::Issue {
                                draft: issue.clone(),
                                is_new: false,
                                confirm_delete: false,
                            });
                        } else {
                            let id = Id::new((
                                if self.view == View::List {
                                    "issue_list"
                                } else {
                                    "issue_click"
                                },
                                issue.id,
                            ));
                            ctx.memory_mut(|memory| {
                                memory.request_focus(id);
                                memory.move_focus(egui::FocusDirection::None);
                            });
                        }
                    }
                }
            }
        }
        if self.sidebar_open && self.view != View::SignIn {
            self.sidebar(ctx);
        }
        if self.dialog.is_some() || !matches!(self.view, View::Board | View::Today) {
            self.board_state.cancel();
            if self.dialog.is_some() || egui::DragAndDrop::has_payload_of_type::<u64>(ctx) {
                egui::DragAndDrop::clear_payload(ctx);
            }
        }
        egui::CentralPanel::default()
            .frame(Frame::new().fill(colors.bg).inner_margin(0))
            .show(ctx, |ui| {
                if data_busy {
                    ui.disable();
                }
                ui.spacing_mut().item_spacing.y = 0.0;
                if self.view == View::SignIn {
                    sign_in::header(ui);
                    if self.startup.is_some() {
                        ui.centered_and_justified(|ui| {
                            let colors = theme::palette(ui.ctx());
                            ui.label(
                                RichText::new("Opening saved workspaces…").color(colors.muted),
                            );
                        });
                        return;
                    }
                    if let Some(result) = self.auth.poll() {
                        match result {
                            Ok(loaded) => {
                                self.activate_account(loaded);
                                ctx.request_repaint();
                                return;
                            }
                            Err(message) => self.sign_in.set_error(message),
                        }
                    }
                    if let Some(request) = sign_in::show(ui, &mut self.sign_in, self.auth.busy()) {
                        if let Some(error) = &self.base_storage_error {
                            self.sign_in.set_error(error.clone());
                        } else {
                            self.auth.start(request, &self.base_repo, ctx);
                        }
                    }
                    return;
                }
                if self.view == View::Settings {
                    self.settings(ui);
                    return;
                }
                self.header(ui);
                if self.view == View::Projects {
                    Frame::new()
                        .inner_margin(Margin::symmetric(24, 28))
                        .show(ui, |ui| self.projects(ui));
                } else {
                    let request_members = std::cell::Cell::new(false);
                    self.toolbar(ui, self.filtered_issue_indices().len(), &request_members);
                    self.filter_badges(ui);
                    // Toolbar changes take effect in this frame, before borrowing issue records.
                    let indices = self.filtered_issue_indices();
                    let scope = filter_preferences::scope(self.teamspace, self.project);
                    let filters = self.column_preferences.columns(&scope);
                    let mut totals = [0; 4];
                    for index in self.issue_indices(false) {
                        totals
                            [filter_preferences::status_index(self.state.issues[index].status)] +=
                            1;
                    }
                    let username = self.auth.username.as_deref().unwrap_or_default();
                    let columns = issue_filters::Columns {
                        filters: &filters,
                        totals,
                        options: issue_filters::Options {
                            workspace: &self.state,
                            teamspace: self.teamspace,
                            username,
                            members: self.collaborators.members_for(self.teamspace, username),
                            request_members: &request_members,
                        },
                        scope: &scope,
                    };
                    let issues: Vec<_> = indices
                        .into_iter()
                        .map(|index| &self.state.issues[index])
                        .collect();
                    let actions = if matches!(self.view, View::Board | View::Today) {
                        let statuses = if self.view == View::Today {
                            &Status::TODAY[..]
                        } else {
                            &Status::ALL[..]
                        };
                        Frame::new()
                            .inner_margin(Margin::symmetric(20, 20))
                            .show(ui, |ui| {
                                board::show(
                                    ui,
                                    &mut self.board_state,
                                    &issues,
                                    &self.state.projects,
                                    statuses,
                                    (self.view != View::Today).then_some(&columns),
                                )
                            })
                            .inner
                    } else {
                        Frame::new()
                            .inner_margin(Margin::symmetric(24, 16))
                            .show(ui, |ui| {
                                issue_list::show(ui, &issues, &self.state.projects, &columns)
                            })
                            .inner
                    };
                    self.apply_issue_actions(actions);
                    if request_members.get() && !data_busy && self.dialog.is_none() {
                        self.prepare_collaborators(self.teamspace, ctx);
                    }
                }
            });
        self.show_toasts(ctx, !data_busy);
        self.dialogs(ctx);
        self.update_background_sync(ctx);
        self.start_local_edit(ctx);
        self.start_refresh_if_ready(ctx);
        if !self.edits.busy()
            && !self.account_refresh.busy()
            && !self.account_refresh.requested()
            && let Some(actor) = self.auth.username.clone()
        {
            self.workspace_deletion.check(
                actor,
                self.workspace_accounts.remote_ids(),
                &self.base_repo,
                ctx,
            );
        }
        // egui retains the previous modal layer for one pass after closing.
        // Restore once more after the underlying controls become interactive.
        if restore_focus
            && self.dialog.is_none()
            && let Some(id) = self.dialog_return_focus.take()
        {
            ctx.memory_mut(|memory| memory.request_focus(id));
        }
        #[cfg(feature = "snapshots")]
        if std::env::var("TACKLE_SNAPSHOT_SCENE").as_deref() == Ok("splash") {
            egui::Area::new(Id::new("launch_splash"))
                .order(egui::Order::Tooltip)
                .fixed_pos(ctx.content_rect().min)
                .show(ctx, |ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(ctx.content_rect().size(), egui::Sense::click());
                    ui.painter().rect_filled(rect, 0, colors.bg);
                    let texture = brand_texture(ctx);
                    let mark = egui::Rect::from_center_size(
                        rect.center() - Vec2::new(0.0, 24.0),
                        Vec2::splat(96.0),
                    );
                    ui.painter().image(
                        texture.id(),
                        mark,
                        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                    ui.painter().text(
                        rect.center() + Vec2::new(0.0, 52.0),
                        Align2::CENTER_CENTER,
                        "Tackle",
                        design::semibold(26.0),
                        colors.text,
                    );
                });
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
        #[cfg(feature = "snapshots")]
        if std::env::var("TACKLE_SNAPSHOT_SCENE").as_deref() == Ok("icons") {
            egui::Window::new("Vector icons · 12 / 16 / 20 / 28 pt")
                .fixed_pos(egui::pos2(260.0, 90.0))
                .resizable(false)
                .collapsible(false)
                .frame(
                    Frame::new()
                        .fill(colors.bg)
                        .inner_margin(24)
                        .corner_radius(10),
                )
                .show(ctx, |ui| {
                    let icons = [
                        ("Search", Icon::Search),
                        ("Compose", Icon::Compose),
                        ("Image", Icon::Image),
                        ("Sidebar", Icon::Sidebar),
                        ("Star", Icon::Star),
                        ("Up", Icon::ChevronUp),
                        ("Down", Icon::ChevronDown),
                        ("Board", Icon::Board),
                        ("List", Icon::List),
                        ("Projects", Icon::Projects),
                        ("Plus", Icon::Plus),
                        ("Arrow", Icon::Arrow),
                        ("Person", Icon::Person),
                        ("Close", Icon::Close),
                        ("Trash", Icon::Trash),
                        ("Calendar", Icon::Calendar),
                        ("Settings", Icon::Settings),
                        ("Copy", Icon::Copy),
                        ("Check", Icon::Check),
                        ("Document", Icon::Document),
                        ("Expand", Icon::Expand),
                        ("Link", Icon::Link),
                        ("Filter", Icon::Filter),
                        ("Reload", Icon::Reload),
                        ("Alert", Icon::Alert),
                        ("Lock", Icon::Lock),
                        ("Eye", Icon::Eye),
                        ("Eye off", Icon::EyeOff),
                        ("Command", Icon::Command),
                        ("Option", Icon::Option),
                        ("Shift", Icon::Shift),
                        ("Return", Icon::Return),
                        ("Key up", Icon::KeyUp),
                        ("Key left", Icon::KeyLeft),
                    ];
                    egui::Grid::new("icon_review")
                        .spacing(Vec2::new(20.0, 24.0))
                        .show(ui, |ui| {
                            for (index, (name, glyph)) in icons.iter().enumerate() {
                                ui.vertical(|ui| {
                                    ui.label(*name);
                                    ui.horizontal(|ui| {
                                        for size in [12.0, 16.0, 20.0, 28.0] {
                                            icon(ui, *glyph, colors.text, size);
                                        }
                                    });
                                });
                                if index % 6 == 5 {
                                    ui.end_row();
                                }
                            }
                        });
                });
        }
        if matches!(self.view, View::Today | View::Board | View::List) {
            let now = chrono::Local::now();
            let refresh = now
                .date_naive()
                .succ_opt()
                .and_then(|day| day.and_hms_opt(0, 0, 0))
                .and_then(|midnight| {
                    chrono::TimeZone::from_local_datetime(&chrono::Local, &midnight).earliest()
                })
                .and_then(|next| (next - now).to_std().ok())
                .unwrap_or(std::time::Duration::from_secs(60));
            ctx.request_repaint_after(refresh);
        }
        #[cfg(feature = "snapshots")]
        if let Some(path) = std::env::var_os("TACKLE_SNAPSHOT_TO") {
            self.snapshot_frames += 1;
            let sequence = std::env::var_os("TACKLE_SNAPSHOT_SEQUENCE").is_some();
            // The Focus resize is timed, so its still waits until the motion settles.
            let still_frame =
                if std::env::var("TACKLE_SNAPSHOT_SCENE").as_deref() == Ok("issue-focus") {
                    30
                } else {
                    12
                };
            if (sequence && self.snapshot_frames <= 75)
                || (!sequence && self.snapshot_frames == still_frame)
            {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new(
                    self.snapshot_frames,
                )));
            }
            for event in ctx.input(|i| i.events.clone()) {
                if let egui::Event::Screenshot {
                    image, user_data, ..
                } = event
                {
                    let frame = user_data
                        .data
                        .as_ref()
                        .and_then(|data| data.downcast_ref::<usize>())
                        .copied()
                        .unwrap_or(self.snapshot_frames);
                    let output = if sequence {
                        let directory = std::path::PathBuf::from(&path);
                        std::fs::create_dir_all(&directory).expect("create sequence directory");
                        directory.join(format!("{frame:03}.png"))
                    } else {
                        std::path::PathBuf::from(&path)
                    };
                    let pixels: Vec<u8> = image
                        .pixels
                        .iter()
                        .flat_map(|pixel| pixel.to_array())
                        .collect();
                    image::save_buffer(
                        output,
                        &pixels,
                        image.size[0] as u32,
                        image.size[1] as u32,
                        image::ColorType::Rgba8,
                    )
                    .expect("save renderer snapshot");
                    if !sequence || frame >= 75 {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
    }
}

impl eframe::App for Tackle {
    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        self.picture_editor.capture_input(
            ctx,
            input,
            matches!(self.dialog, Some(Dialog::Issue { .. }))
                && !self.picture_editor.preview_is_open(),
        );
        #[cfg(feature = "snapshots")]
        {
            let dropdown_scene = std::env::var("TACKLE_SNAPSHOT_SCENE").unwrap_or_default();
            if matches!(
                dropdown_scene.as_str(),
                "project-order" | "project-order-return"
            ) {
                sidebar_projects::snapshot_input(
                    ctx,
                    input,
                    &self.state,
                    self.teamspace,
                    self.snapshot_frames,
                    dropdown_scene == "project-order-return",
                );
                return;
            }
            if dropdown_scene == "create-user"
                && matches!(self.snapshot_frames, 3 | 4)
                && let Some(response) = ctx.read_response(Id::new("sign_in_create_user"))
            {
                let pos = response.rect.center();
                input.events.push(egui::Event::PointerMoved(pos));
                input.events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: self.snapshot_frames == 3,
                    modifiers: egui::Modifiers::NONE,
                });
            }

            if dropdown_scene == "conflict-details"
                && matches!(self.snapshot_frames, 5 | 6)
                && let Some(button) = ctx.read_response(Id::new("workspace_error").with("details"))
            {
                let pos = button.rect.center();
                input.events.push(egui::Event::PointerMoved(pos));
                input.events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: self.snapshot_frames == 5,
                    modifiers: egui::Modifiers::NONE,
                });
            }

            if self.snapshot_frames == 5 {
                match dropdown_scene.as_str() {
                    "delete-project-after-issue" => {
                        if let Some(id) = self.project {
                            self.show_dialog(Dialog::DeleteProject {
                                id,
                                confirmation: String::new(),
                                focus_name: true,
                            });
                        }
                    }
                    "delete-workspace-after-issue" => self.show_dialog(Dialog::DeleteWorkspace {
                        id: self.teamspace,
                        confirmation: String::new(),
                        focus_name: true,
                    }),
                    _ => {}
                }
            }
            if dropdown_scene == "keyboard" {
                input.focused = true;
                let key = match self.snapshot_frames {
                    3 => Some((egui::Key::Num3, egui::Modifiers::COMMAND)),
                    5 => Some((egui::Key::Space, egui::Modifiers::NONE)),
                    8 => Some((egui::Key::ArrowDown, egui::Modifiers::NONE)),
                    _ => None,
                };
                if let Some((key, modifiers)) = key {
                    input.events.push(egui::Event::Key {
                        key,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers,
                    });
                }
                return;
            }
            if dropdown_scene == "subtasks" && self.snapshot_frames == 7 {
                input
                    .events
                    .push(egui::Event::PointerMoved(egui::pos2(600.0, 550.0)));
                input.events.push(egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(0.0, -110.0),
                    modifiers: egui::Modifiers::NONE,
                });
            }
            if [
                "filter-dropdown",
                "filter-dropdown-checked",
                "filter-assignee",
                "column-filter",
            ]
            .contains(&dropdown_scene.as_str())
            {
                if self.snapshot_frames == 3 {
                    let id = if dropdown_scene == "column-filter" {
                        Id::new((
                            "column_filter",
                            filter_preferences::scope(self.teamspace, self.project).as_str(),
                            Status::Done.label(),
                        ))
                    } else {
                        Id::new("issue_filter")
                    };
                    ctx.data_mut(|data| data.insert_temp(id.with("request_open"), true));
                }
                if dropdown_scene == "filter-assignee"
                    && matches!(self.snapshot_frames, 8 | 9)
                    && let Some(row) = ctx.read_response(Id::new(("filter_choice", "Assignee")))
                {
                    let pos = row.rect.center();
                    input.events.push(egui::Event::PointerMoved(pos));
                    input.events.push(egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: self.snapshot_frames == 8,
                        modifiers: egui::Modifiers::NONE,
                    });
                }
                return;
            }
            if [
                "workspace",
                "label-dropdown",
                "assignee-dropdown",
                "status-dropdown",
                "priority-dropdown",
                "project-dropdown",
                "cycle-field",
                "estimate-field",
                "issue-focus",
                "issue-delete",
                "filter-dropdown",
                "filter-dropdown-checked",
                "column-filter",
            ]
            .contains(&dropdown_scene.as_str())
            {
                let control = match dropdown_scene.as_str() {
                    "workspace" => "workspace_switch",
                    "label-dropdown" => "issue_label_suggestions",
                    "assignee-dropdown" => "issue_assignee_picker",
                    "status-dropdown" => "status",
                    "priority-dropdown" => "priority",
                    "project-dropdown" => "issue_project",
                    "cycle-field" => "issue_cycle",
                    "estimate-field" => "issue_estimate",
                    "issue-focus" => "issue_focus_mode",
                    "issue-delete" => "issue_delete",
                    _ => "issue_filter",
                };
                let control_id = if dropdown_scene == "column-filter" {
                    Id::new((
                        "column_filter",
                        filter_preferences::scope(self.teamspace, self.project).as_str(),
                        Status::Done.label(),
                    ))
                } else {
                    Id::new(control)
                };
                if dropdown_scene == "issue-focus" {
                    // Simulated 60 fps time keeps the timed resize deterministic
                    // even when capturing every frame slows rendering down.
                    input.time = Some(self.snapshot_frames as f64 / 60.0);
                }
                if let Some(row) = ctx.read_response(control_id) {
                    let pos = if dropdown_scene == "status-dropdown" {
                        row.rect.left_center() + Vec2::new(8.0, 0.0)
                    } else {
                        row.rect.center()
                    };
                    if self.snapshot_frames == 8 || self.snapshot_frames == 9 {
                        input.events.push(egui::Event::PointerMoved(pos));
                        input.events.push(egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed: self.snapshot_frames == 8,
                            modifiers: egui::Modifiers::NONE,
                        });
                    }
                }
                return;
            }
            let scene = std::env::var("TACKLE_SNAPSHOT_SCENE").unwrap_or_default();
            if !["drag", "drop", "drag-return"].contains(&scene.as_str()) {
                return;
            }
            let sequence = std::env::var_os("TACKLE_SNAPSHOT_SEQUENCE").is_some();
            if sequence {
                input.time = Some(self.snapshot_frames as f64 / 60.0);
            }
            let id = self.state.issues[0].id;
            let Some(card) = ctx.read_response(Id::new(("issue_click", id))) else {
                return;
            };
            let Some(column) =
                ctx.read_response(Id::new(("column_drop", Status::InProgress.label())))
            else {
                return;
            };
            let start = card.rect.center();
            input.focused = true;
            if sequence {
                let destination = column.rect.min + Vec2::new(column.rect.width() * 0.55, 180.0);
                let destination = if scene == "drag-return" {
                    egui::pos2(100.0, destination.y)
                } else {
                    destination
                };
                match self.snapshot_frames {
                    3..=9 => input.events.push(egui::Event::PointerMoved(start)),
                    10 => {
                        input.events.push(egui::Event::PointerMoved(start));
                        input.events.push(egui::Event::PointerButton {
                            pos: start,
                            button: egui::PointerButton::Primary,
                            pressed: true,
                            modifiers: egui::Modifiers::NONE,
                        });
                    }
                    11 => input
                        .events
                        .push(egui::Event::PointerMoved(start + Vec2::new(18.0, 0.0))),
                    12..=30 => input.events.push(egui::Event::PointerMoved(
                        start.lerp(destination, (self.snapshot_frames - 11) as f32 / 19.0),
                    )),
                    37 if scene != "drag" => input.events.push(egui::Event::PointerButton {
                        pos: destination,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    }),
                    _ => {}
                }
                return;
            }
            match self.snapshot_frames {
                3 => {
                    input.events.push(egui::Event::PointerMoved(start));
                    input.events.push(egui::Event::PointerButton {
                        pos: start,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    });
                }
                4 => input
                    .events
                    .push(egui::Event::PointerMoved(start + Vec2::new(18.0, 0.0))),
                5 => input.events.push(egui::Event::PointerMoved(
                    column.rect.min + Vec2::new(column.rect.width() * 0.55, 180.0),
                )),
                _ => {}
            }
        }
    }
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        #[cfg(target_os = "macos")]
        window_chrome::layout(_frame, ctx);
        self.render(ctx);
        self.finish_before_close(ctx);
    }
}

fn configure(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    for (name, data) in [
        (
            "PlexSans",
            include_bytes!("../assets/fonts/IBMPlexSans-Regular.ttf").as_slice(),
        ),
        (
            "PlexSansMedium",
            include_bytes!("../assets/fonts/IBMPlexSans-Medium.ttf").as_slice(),
        ),
        (
            "PlexSansSemibold",
            include_bytes!("../assets/fonts/IBMPlexSans-SemiBold.ttf").as_slice(),
        ),
        (
            "PlexMono",
            include_bytes!("../assets/fonts/IBMPlexMono-Regular.ttf").as_slice(),
        ),
        // Plex lacks some keyboard symbols (for example ⌥); JetBrains Mono covers them.
        (
            "JetBrains",
            include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf").as_slice(),
        ),
    ] {
        fonts
            .font_data
            .insert(name.into(), egui::FontData::from_static(data).into());
    }
    for (family, primary) in [
        (egui::FontFamily::Proportional, "PlexSans"),
        (egui::FontFamily::Monospace, "PlexMono"),
    ] {
        let chain = fonts.families.get_mut(&family).unwrap();
        chain.insert(0, primary.into());
        chain.insert(1, "JetBrains".into());
    }
    for (family, font, fallback) in [
        ("medium", "PlexSansMedium", "PlexSans"),
        ("semibold", "PlexSansSemibold", "PlexSans"),
    ] {
        fonts.families.insert(
            egui::FontFamily::Name(family.into()),
            vec![font.into(), fallback.into(), "JetBrains".into()],
        );
    }
    ctx.set_fonts(fonts);
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::dark();
    #[cfg(feature = "snapshots")]
    {
        style.animation_time = 0.0;
    }
    style.spacing.item_spacing = Vec2::new(7.0, 5.0);
    style.spacing.button_padding = Vec2::new(10.0, 6.0);
    style.spacing.interact_size.y = 25.0;
    style.spacing.text_edit_width = 220.0;
    style.spacing.scroll = egui::style::ScrollStyle {
        bar_width: 5.0,
        floating_width: 5.0,
        floating_allocated_width: 5.0,
        dormant_handle_opacity: 0.35,
        dormant_background_opacity: 0.0,
        ..egui::style::ScrollStyle::thin()
    };
    style
        .text_styles
        .insert(egui::TextStyle::Body, FontId::proportional(13.0));
    style
        .text_styles
        .insert(egui::TextStyle::Button, FontId::proportional(12.0));
    ctx.set_style(style);
    theme::apply(ctx, theme::Theme::Dark);
}
fn primary(ui: &mut egui::Ui, text: &str) -> egui::Response {
    primary_scaled(ui, text, 1.0)
}
/// The primary action drawn at `scale`, for surfaces that mirror the web's
/// scaled filter panel.
fn primary_scaled(ui: &mut egui::Ui, text: &str, scale: f32) -> egui::Response {
    let colors = crate::theme::palette(ui.ctx());
    let galley =
        ui.painter()
            .layout_no_wrap(text.into(), design::medium(12.5 * scale), Color32::WHITE);
    let (rect, response) = ui.allocate_exact_size(
        galley.size() + Vec2::new(30.0, 16.0) * scale,
        egui::Sense::click(),
    );
    let radius = (8.0 * scale).round() as u8;
    let pressed = response.is_pointer_button_down_on();
    let fill = if pressed {
        colors.primary_pressed
    } else if response.hovered() || response.has_focus() {
        colors.primary_hover
    } else {
        colors.primary
    };
    // Ultraviolet lights the button from beneath; the top lip stays crisp.
    if !pressed {
        ui.painter().rect_filled(
            rect.translate(Vec2::new(0.0, 2.0))
                .expand2(Vec2::new(-2.0, 0.0)),
            radius,
            mix(colors.bg, colors.primary, 0.35),
        );
    }
    ui.painter().rect_filled(rect, radius, fill);
    ui.painter().line_segment(
        [
            rect.left_top() + Vec2::new(7.0, 0.5),
            rect.right_top() + Vec2::new(-7.0, 0.5),
        ],
        Stroke::new(1.0_f32, mix(fill, Color32::WHITE, 0.28)),
    );
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, Color32::WHITE);
    keyboard::focus(ui, &response);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
fn nav(
    ui: &mut egui::Ui,
    kind: &str,
    text: &str,
    selected: bool,
    count: Option<(Color32, usize)>,
) -> egui::Response {
    let size = Vec2::new(ui.available_width(), 32.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    if kind == "today" {
        ui.interact(rect, Id::new("today_nav"), egui::Sense::hover());
    }
    paint_nav(ui, kind, text, selected, count, rect, response.hovered());
    keyboard::focus(ui, &response);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
fn paint_nav(
    ui: &egui::Ui,
    kind: &str,
    text: &str,
    selected: bool,
    project: Option<(Color32, usize)>,
    rect: egui::Rect,
    hovered: bool,
) {
    let colors = crate::theme::palette(ui.ctx());
    if selected || hovered {
        ui.painter().rect_filled(
            rect,
            7,
            if selected {
                mix(colors.sidebar, colors.accent, 0.10)
            } else {
                mix(colors.sidebar, colors.text, 0.04)
            },
        );
    }
    if selected {
        ui.painter().rect_filled(
            egui::Rect::from_min_size(rect.left_top() + Vec2::new(0.0, 9.0), Vec2::new(3.0, 14.0)),
            2,
            colors.accent,
        );
    }
    let icon_rect =
        egui::Rect::from_center_size(rect.left_center() + Vec2::new(15.0, 0.0), Vec2::splat(13.0));
    if let Some((color, _)) = project.filter(|_| kind == "project") {
        ui.painter().rect_filled(icon_rect.shrink(1.5), 3, color);
    } else {
        design::draw(
            ui.painter(),
            icon_rect,
            if kind == "today" {
                Icon::Calendar
            } else if kind == "issues" {
                Icon::List
            } else {
                Icon::Projects
            },
            if selected {
                colors.accent
            } else {
                colors.muted
            },
        );
    }
    let text_rect = egui::Rect::from_min_max(
        rect.left_top() + Vec2::new(30.0, 0.0),
        rect.right_bottom() - Vec2::new(30.0, 0.0),
    );
    let galley = ui.painter().layout(
        text.into(),
        if selected {
            design::medium(13.0)
        } else {
            FontId::proportional(13.0)
        },
        if selected { colors.text } else { colors.muted },
        text_rect.width(),
    );
    ui.painter().with_clip_rect(text_rect).galley(
        text_rect.left_center() - Vec2::new(0.0, galley.size().y / 2.0),
        galley,
        if selected { colors.text } else { colors.muted },
    );
    if let Some((_, count)) = project {
        ui.painter().text(
            rect.right_center() - Vec2::new(10.0, 0.0),
            Align2::RIGHT_CENTER,
            count,
            FontId::monospace(10.5),
            if selected {
                colors.muted
            } else {
                colors.subtle
            },
        );
    }
}
/// Completed, active, and upcoming cycles around today for snapshot scenes.
#[cfg(feature = "snapshots")]
fn preview_cycles(app: &mut Tackle) {
    let today = chrono::Local::now().date_naive();
    let drafts = [(-21_i64, "Cycle 14"), (-7, "Cycle 15"), (7, "Cycle 16")]
        .into_iter()
        .map(|(offset, name)| {
            let start = today + chrono::Duration::days(offset);
            tackle::model::CycleDraft {
                id: None,
                name: name.into(),
                start,
                end: start + chrono::Duration::days(13),
            }
        })
        .collect();
    let teamspace = app.teamspace;
    if let Err(error) = Arc::make_mut(&mut app.state).set_cycles(teamspace, drafts) {
        app.error = error;
    }
    let state = Arc::make_mut(&mut app.state);
    for issue in &mut state.issues {
        issue.cycle = "Cycle 15".into();
    }
}

fn project_mark(ui: &mut egui::Ui, color: Color32, size: f32) {
    let colors = crate::theme::palette(ui.ctx());
    let (r, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let r = r.shrink(2.0);
    ui.painter().rect_filled(r, 8, mix(colors.bg, color, 0.10));
    ui.painter().rect_stroke(
        r,
        8,
        Stroke::new(0.7_f32, mix(colors.bg, color, 0.35)),
        egui::StrokeKind::Inside,
    );
    ui.painter().rect_filled(
        egui::Rect::from_center_size(r.center(), Vec2::splat(size * 0.36)),
        4,
        color,
    );
}
fn window_controls_inset(ctx: &egui::Context) -> f32 {
    if cfg!(target_os = "macos") && !ctx.input(|input| input.viewport().fullscreen.unwrap_or(false))
    {
        84.0
    } else {
        0.0
    }
}

fn header_content_rect(ctx: &egui::Context, rect: egui::Rect) -> egui::Rect {
    if window_controls_inset(ctx) > 0.0 {
        // Match the inset native traffic lights, independently of UI zoom.
        let center_y = rect.top() + NATIVE_CONTROL_CENTER_Y / ctx.zoom_factor();
        egui::Rect::from_center_size(egui::pos2(rect.center().x, center_y), rect.size())
    } else {
        rect
    }
}

fn titlebar_drag(ctx: &egui::Context, response: &egui::Response) {
    if response.double_clicked() {
        let maximized = ctx.input(|input| input.viewport().maximized.unwrap_or(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    } else if response.drag_started() {
        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
}

fn brand_texture(ctx: &egui::Context) -> egui::TextureHandle {
    let id = Id::new("tackle_brand_mark");
    if let Some(texture) = ctx.data_mut(|data| data.get_temp::<egui::TextureHandle>(id)) {
        return texture;
    }
    let image = image::load_from_memory(include_bytes!("../assets/Tackle-mark.png"))
        .expect("bundled lightweight mark must be a valid PNG")
        .into_rgba8();
    let texture = ctx.load_texture(
        "Tackle lightweight mark",
        egui::ColorImage::from_rgba_unmultiplied(
            [image.width() as usize, image.height() as usize],
            image.as_raw(),
        ),
        egui::TextureOptions::LINEAR,
    );
    ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
    texture
}
fn logo(ui: &mut egui::Ui, size: f32) -> egui::Response {
    let texture = brand_texture(ui.ctx());
    ui.image((texture.id(), Vec2::splat(size)))
}

fn avatar(ui: &mut egui::Ui, name: &str, size: f32) {
    let colors = crate::theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    if name.is_empty() {
        ui.painter().circle_stroke(
            rect.center(),
            size / 2.0 - 1.0,
            Stroke::new(1.0_f32, mix(colors.border, colors.muted, 0.3)),
        );
        design::draw(
            ui.painter(),
            rect.shrink(size * 0.22),
            Icon::Person,
            colors.muted,
        );
    } else {
        let index = match name {
            "You" => 0,
            "Sam" => 1,
            "Alex" => 4,
            _ => {
                name.bytes()
                    .fold(0usize, |sum, b| sum.wrapping_add(b as usize))
                    % 6
            }
        };
        let color = colors.categories[index];
        ui.painter()
            .circle_filled(rect.center(), size / 2.0, mix(colors.card, color, 0.2));
        ui.painter().circle_stroke(
            rect.center(),
            size / 2.0 - 0.35,
            Stroke::new(0.7_f32, mix(colors.card, color, 0.45)),
        );
        ui.painter().text(
            rect.center() + Vec2::new(0.0, 0.5),
            Align2::CENTER_CENTER,
            name.chars().next().unwrap().to_uppercase(),
            design::semibold(size * 0.48),
            mix(color, colors.text, 0.3),
        );
    }
    response.on_hover_text(tackle::model::assignee_label(name));
}
fn personal_avatar(ui: &mut egui::Ui, username: &str) {
    let colors = crate::theme::palette(ui.ctx());
    let (r, _) = ui.allocate_exact_size(Vec2::splat(28.0), egui::Sense::hover());
    design::gradient(
        ui.painter(),
        r,
        14.0,
        mix(colors.card, colors.accent, 0.42),
        mix(colors.card, colors.primary, 0.3),
    );
    ui.painter().text(
        r.center() + Vec2::new(0.0, 0.5),
        Align2::CENTER_CENTER,
        username.chars().next().unwrap_or('Y').to_uppercase(),
        design::semibold(12.0),
        colors.text,
    );
    let c = r.right_bottom() - Vec2::splat(3.0);
    ui.painter().circle_filled(c, 4.8, colors.sidebar);
    ui.painter().circle_filled(c, 3.4, colors.categories[1]);
}
fn status_color(status: Status, colors: theme::Palette) -> Color32 {
    match status {
        Status::Backlog => colors.muted,
        Status::InProgress => colors.categories[2],
        Status::InReview => colors.accent,
        Status::Done => colors.categories[1],
    }
}
fn status_dot(ui: &mut egui::Ui, status: Status) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(15.0), egui::Sense::hover());
    draw_status(ui.painter(), r, status);
}
fn draw_status(p: &egui::Painter, r: egui::Rect, status: Status) {
    let colors = crate::theme::palette(p.ctx());
    let c = r.center();
    let radius = r.width().min(r.height()) * 0.36;
    let scale = radius / 5.4;
    let color = status_color(status, colors);
    let stroke = Stroke::new(1.3_f32 * scale, color);
    if status == Status::Backlog {
        // Backlog is a ring of beads: present, but not yet started.
        for n in 0..10 {
            let a = n as f32 * std::f32::consts::TAU / 10.0;
            p.circle_filled(
                c + Vec2::new(a.cos(), a.sin()) * radius,
                0.85 * scale,
                color,
            );
        }
    } else {
        if status == Status::Done {
            // Done is solid: the ring closes into a disc with an ink check.
            p.circle_filled(c, radius + 0.65 * scale, color);
            p.add(egui::Shape::line(
                vec![
                    c + Vec2::new(-2.5, 0.1) * scale,
                    c + Vec2::new(-0.7, 1.9) * scale,
                    c + Vec2::new(2.7, -1.7) * scale,
                ],
                Stroke::new(1.5_f32 * scale, colors.on_accent),
            ));
        } else {
            p.circle_stroke(c, radius, stroke);
            let end = if status == Status::InProgress {
                std::f32::consts::FRAC_PI_2
            } else {
                std::f32::consts::PI
            };
            let mut points = vec![c];
            for n in 0..=20 {
                let a = -std::f32::consts::FRAC_PI_2
                    + (end + std::f32::consts::FRAC_PI_2) * n as f32 / 20.0;
                points.push(c + Vec2::new(a.cos(), a.sin()) * (radius - 2.0 * scale));
            }
            // The review sector spans 270 degrees and is concave; triangulate as a fan.
            let mut mesh = egui::Mesh::default();
            for point in &points {
                mesh.colored_vertex(*point, color);
            }
            for n in 1..points.len() - 1 {
                mesh.add_triangle(0, n as u32, n as u32 + 1);
            }
            p.add(egui::Shape::mesh(mesh));
        }
    }
}
fn priority_color(p: Priority, colors: theme::Palette) -> Color32 {
    match p {
        Priority::Urgent => colors.urgent,
        Priority::High => colors.high,
        _ => colors.muted,
    }
}
fn label_color(text: &str, colors: theme::Palette) -> Color32 {
    match text {
        "Design" => colors.categories[4],
        "Feature" => colors.accent,
        "Improvement" => colors.categories[3],
        "Docs" => colors.categories[2],
        "Bug" => colors.categories[4],
        _ => colors.muted,
    }
}
fn badge(ui: &mut egui::Ui, text: &str) {
    let colors = crate::theme::palette(ui.ctx());
    let color = label_color(text, colors);
    design::chip(
        ui,
        text,
        FontId::proportional(11.0),
        mix(color, colors.text, 0.2),
        mix(colors.card, color, 0.11),
        true,
    );
}
fn issue_date(issue: &Issue) -> String {
    issue
        .created_at
        .and_then(|seconds| chrono::DateTime::from_timestamp(seconds, 0))
        .map_or_else(
            || "Not recorded".into(),
            |date| {
                date.with_timezone(&chrono::Local)
                    .format("%d %b %Y")
                    .to_string()
            },
        )
}
fn issue_card(
    ui: &mut egui::Ui,
    issue: &Issue,
    project: Option<&tackle::model::Project>,
    width: f32,
) -> egui::Response {
    issue_card_with_id(
        ui,
        issue,
        project,
        width,
        Id::new(("issue_click", issue.id)),
        None,
    )
}
fn issue_card_with_id(
    ui: &mut egui::Ui,
    issue: &Issue,
    project: Option<&tackle::model::Project>,
    width: f32,
    id: Id,
    lifted: Option<f32>,
) -> egui::Response {
    let colors = crate::theme::palette(ui.ctx());
    let key = project.map_or("", |project| project.key.as_str());
    let project_color = project.map_or(colors.subtle, |project| {
        colors.categories[project.color % colors.categories.len()]
    });
    let dragging = egui::DragAndDrop::payload::<u64>(ui.ctx());
    let is_source = dragging.as_deref() == Some(&issue.id);
    let hovered = dragging.is_none()
        && ui
            .ctx()
            .read_response(id)
            .is_some_and(|response| response.hovered());
    let hover = lifted.unwrap_or_else(|| motion::hover(ui.ctx(), id, hovered));
    let inner = Frame::new()
        .fill(mix(colors.card, colors.card_hover, hover))
        .stroke(Stroke::new(
            1.0_f32,
            if is_source {
                colors.accent
            } else {
                let border = mix(
                    mix(colors.border, colors.text, 0.03),
                    colors.hover_border,
                    hover * 0.8,
                );
                lifted.map_or(border, |lift| mix(border, colors.accent, lift))
            },
        ))
        .corner_radius(10)
        .inner_margin(Margin {
            left: 14,
            right: 14,
            top: 12,
            bottom: 12,
        })
        .shadow(egui::epaint::Shadow {
            offset: [0, (3.0 + 9.0 * hover).round() as i8],
            blur: (10.0 + 16.0 * hover).round() as u8,
            spread: 0,
            color: Color32::from_black_alpha(
                (f32::from(colors.card_shadow[0])
                    + f32::from(colors.card_shadow[1] - colors.card_shadow[0]) * hover)
                    as u8,
            ),
        })
        .show(ui, |ui| {
            ui.set_width(width - 30.0);
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
            ui.spacing_mut().interact_size.y = 14.0;
            ui.horizontal(|ui| {
                design::id_tag(ui, &format!("{key}-{}", issue.number), project_color, 10.5);
                if issue.starred {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
                    design::star(ui.painter(), r, colors.categories[2], true);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    design::priority(ui, issue.priority);
                });
            });
            ui.add_space(11.0);
            ui.add(
                egui::Label::new(
                    RichText::new(&issue.title)
                        .font(design::medium(13.5))
                        .color(colors.text),
                )
                .wrap(),
            );
            if !issue.subtasks.is_empty() {
                ui.add_space(8.0);
                let done = issue.subtasks.iter().filter(|s| s.done).count();
                ui.horizontal(|ui| {
                    design::check(
                        ui,
                        if done == issue.subtasks.len() {
                            colors.categories[1]
                        } else {
                            colors.muted
                        },
                        12.0,
                    );
                    ui.label(
                        RichText::new(format!("{done}/{} subtasks", issue.subtasks.len()))
                            .monospace()
                            .size(10.5)
                            .color(colors.muted),
                    );
                    // The track shrinks in minimum-width lanes rather than widening the card.
                    let track =
                        (ui.available_width() - 2.0 - ui.spacing().item_spacing.x).min(36.0);
                    if track >= 12.0 {
                        ui.add_space(2.0);
                        let (r, _) =
                            ui.allocate_exact_size(Vec2::new(track, 3.0), egui::Sense::hover());
                        ui.painter()
                            .rect_filled(r, 2, mix(colors.card, colors.text, 0.08));
                        let mut f = r;
                        f.max.x = f.min.x + r.width() * done as f32 / issue.subtasks.len() as f32;
                        ui.painter().rect_filled(f, 2, colors.accent);
                    }
                });
            } else if !issue.description.is_empty() {
                ui.add_space(5.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(issue.description.lines().next().unwrap_or(""))
                            .size(12.0)
                            .color(colors.subtle),
                    )
                    .truncate(),
                );
            }
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if !issue.label.is_empty() {
                    // Leave the assignee avatar its slot; a long label truncates instead.
                    let room = (ui.available_width() - 20.0 - ui.spacing().item_spacing.x).max(0.0);
                    ui.scope(|ui| {
                        ui.set_max_width(room);
                        badge(ui, &issue.label);
                    });
                }
                // Narrow cards drop the estimate before it can collide with the assignee.
                let estimate = format!("{} pts", issue.estimate);
                let estimate_width = ui
                    .painter()
                    .layout_no_wrap(estimate.clone(), FontId::monospace(10.5), colors.subtle)
                    .size()
                    .x;
                if issue.estimate > 0 && ui.available_width() > estimate_width + 36.0 {
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(estimate)
                            .monospace()
                            .size(10.5)
                            .color(colors.subtle),
                    );
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    avatar(ui, &issue.assignee, 20.0);
                });
            });
        });
    let r = inner.response.rect;
    design::top_light(ui.painter(), r, 10.0, colors);
    let response = ui.interact(r, id, egui::Sense::click_and_drag());
    keyboard::focus(ui, &response);
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &issue.title));
    response.on_hover_cursor(egui::CursorIcon::Grab)
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Tackle")
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/Tackle.png"))
                    .expect("bundled Tackle icon must be a valid PNG"),
            )
            .with_inner_size([1280.0, 800.0])
            .with_decorations(true)
            .with_fullsize_content_view(cfg!(target_os = "macos"))
            .with_title_shown(false)
            .with_titlebar_shown(!cfg!(target_os = "macos"))
            .with_titlebar_buttons_shown(true)
            .with_min_inner_size([MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT])
            .with_app_id("app.tackle.desktop"),
        ..Default::default()
    };
    #[cfg(feature = "snapshots")]
    let options = {
        let mut options = options;
        if std::env::var_os("TACKLE_SNAPSHOT_SMALL").is_some() {
            options.viewport = options
                .viewport
                .with_inner_size([MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT]);
        }
        options
    };
    eframe::run_native(
        "Tackle",
        options,
        Box::new(|cc| Ok(Box::new(Tackle::new(cc)))),
    )
}

#[cfg(test)]
#[path = "app_tests.rs"]
mod ui_tests;
