#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Frame, Id, Layout, Margin, RichText,
    Stroke, Vec2,
};
mod board;
mod description_images;
mod design;
mod issue_editor;
mod markdown_preview;
mod motion;
mod project_editor;
mod settings;
mod teamspace_editor;
#[cfg(target_os = "macos")]
mod window_chrome;
mod workspace_switcher;
use design::{Icon, icon, icon_button, mix, pill};

use tackle::{
    model::{Issue, Priority, Status, Workspace},
    storage::Repository,
};

const BG: Color32 = Color32::from_rgb(10, 12, 18);
const SIDEBAR: Color32 = Color32::from_rgb(8, 9, 14);
const CARD: Color32 = Color32::from_rgb(18, 21, 32);
const BORDER: Color32 = Color32::from_rgb(27, 29, 38);
const TEXT: Color32 = Color32::from_rgb(241, 245, 249);
const MUTED: Color32 = Color32::from_rgb(148, 163, 184);
const ACCENT: Color32 = Color32::from_rgb(129, 140, 248);
const PRIMARY: Color32 = Color32::from_rgb(106, 102, 232);
const HEADER_HEIGHT: f32 = 48.0;
const NATIVE_CONTROL_CENTER_Y: f32 = 23.0;
const SUBTLE: Color32 = Color32::from_rgb(100, 116, 139);
const COLORS: [Color32; 6] = [
    ACCENT,
    Color32::from_rgb(45, 212, 155),
    Color32::from_rgb(251, 191, 36),
    Color32::from_rgb(34, 211, 238),
    Color32::from_rgb(251, 113, 133),
    Color32::from_rgb(196, 197, 207),
];

#[derive(Clone, Copy, PartialEq)]
enum View {
    Board,
    Today,
    List,
    Projects,
    Settings,
}
enum Dialog {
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
    Teamspace {
        name: String,
        focus_name: bool,
    },
    Project {
        name: String,
        key: String,
        description: String,
        color: usize,
    },
    Issue {
        draft: Issue,
        is_new: bool,
        confirm_delete: bool,
    },
}

struct Tackle {
    state: Workspace,
    repo: Repository,
    storage_blocked: bool,
    teamspace: u64,
    project: Option<u64>,
    view: View,
    search: String,
    priority: Option<Priority>,
    only_mine: bool,
    label_filter: Option<String>,
    sidebar_open: bool,
    dialog: Option<Dialog>,
    dialog_error: String,
    error: String,
    focus_search: bool,
    board_state: board::State,
    picture_editor: description_images::Editor,
    settings_message: String,
    splash_until: Option<std::time::Instant>,
    #[cfg(feature = "snapshots")]
    snapshot_frames: usize,
}

impl Tackle {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure(&cc.egui_ctx);
        let path = Repository::default_path();
        let repo = Repository::new(
            path.as_ref()
                .cloned()
                .unwrap_or_else(|_| "workspace.json".into()),
        );
        let (state, error, storage_blocked) = match path {
            Err(e) => (Workspace::empty(), e, true),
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
        let teamspace = state.teamspaces.first().map_or(0, |t| t.id);
        let project = state
            .projects
            .iter()
            .find(|p| p.teamspace_id == teamspace)
            .map(|p| p.id);
        let app = Self {
            state,
            repo,
            storage_blocked,
            teamspace,
            project,
            view: View::Board,
            search: String::new(),
            priority: None,
            only_mine: false,
            label_filter: None,
            sidebar_open: true,
            dialog: None,
            dialog_error: String::new(),
            error,
            focus_search: false,
            board_state: board::State::default(),
            picture_editor: description_images::Editor::new(&cc.egui_ctx),
            settings_message: String::new(),
            splash_until: if cfg!(feature = "snapshots") {
                None
            } else {
                Some(std::time::Instant::now() + std::time::Duration::from_millis(250))
            },
            #[cfg(feature = "snapshots")]
            snapshot_frames: 0,
        };
        #[cfg(feature = "snapshots")]
        let app = {
            let mut app = app;
            match std::env::var("TACKLE_SNAPSHOT_SCENE").as_deref() {
                Ok("issue")
                | Ok("label-dropdown")
                | Ok("assignee-dropdown")
                | Ok("status-dropdown")
                | Ok("priority-dropdown") => app.show_dialog(Dialog::Issue {
                    draft: app.state.issues[1].clone(),
                    is_new: false,
                    confirm_delete: false,
                }),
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
                    app.picture_editor.markdown_preview = true;
                }
                Ok("modal-long") => {
                    app.state.projects[0].name =
                        "Platform infrastructure and developer experience".into();
                    let mut draft = app.state.issues[1].clone();
                    draft.label = "Developer experience improvements".into();
                    app.show_dialog(Dialog::Issue {
                        draft,
                        is_new: false,
                        confirm_delete: false,
                    });
                }
                Ok("image") => {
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
                }
                Ok("new-issue")
                | Ok("project-dropdown")
                | Ok("cycle-dropdown")
                | Ok("estimate-dropdown") => app.new_issue(Status::Backlog),
                Ok("teamspace") => app.show_dialog(Dialog::Teamspace {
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
                        app.state.move_issue(id, Status::InProgress, None).unwrap();
                    }
                    app.open_today();
                }
                Ok("filter-dropdown-checked") => app.only_mine = true,
                Ok("settings") => app.view = View::Settings,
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
        change: impl FnOnce(&mut Workspace) -> Result<(), String>,
    ) -> Result<(), String> {
        if self.storage_blocked {
            return Err("Storage is unavailable. Your existing file has been preserved. Fix the data file or folder permissions and restart Tackle.".into());
        }
        let mut next = self.state.clone();
        change(&mut next)?;
        self.repo.save(&next)?;
        self.state = next;
        Ok(())
    }
    fn show_dialog(&mut self, dialog: Dialog) {
        self.dialog_error.clear();
        self.picture_editor.reset();
        self.dialog = Some(dialog);
    }
    fn new_issue(&mut self, status: Status) {
        if self.teamspace == 0 {
            self.show_dialog(Dialog::Teamspace {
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
                    assignee: String::new(),
                    label: "Feature".into(),
                    starred: false,
                    estimate: 3,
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
    fn filtered_issues(&self) -> Vec<Issue> {
        let query = self.search.to_lowercase();
        let now = chrono::Local::now();
        self.state
            .issues
            .iter()
            .filter(|i| {
                let Some(p) = self.state.projects.iter().find(|p| p.id == i.project_id) else {
                    return false;
                };
                p.teamspace_id == self.teamspace
                    && (self.view == View::Today || self.project.is_none_or(|id| p.id == id))
                    && (self.view != View::Today || i.is_in_today(&now))
                    && self.priority.is_none_or(|priority| i.priority == priority)
                    && self
                        .label_filter
                        .as_ref()
                        .is_none_or(|label| &i.label == label)
                    && (!self.only_mine || i.assignee == "You")
                    && (query.is_empty()
                        || format!(
                            "{}-{} {} {} {} {}",
                            p.key, i.number, i.title, i.description, i.label, i.assignee
                        )
                        .to_lowercase()
                        .contains(&query))
            })
            .cloned()
            .collect()
    }
    fn select_project(&mut self, id: Option<u64>) {
        self.board_state = board::State::default();
        self.project = id;
        self.search.clear();
        self.priority = None;
        self.only_mine = false;
        self.label_filter = None;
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
    fn delete_workspace(&mut self, id: u64, confirmation: &str) -> Result<(), String> {
        if self.storage_blocked {
            return Err("Storage is unavailable. The workspace has not been deleted.".into());
        }
        let name = self
            .state
            .teamspaces
            .iter()
            .find(|t| t.id == id)
            .ok_or("This workspace no longer exists.")?
            .name
            .clone();
        if confirmation.trim() != name {
            return Err("Type the workspace name exactly to confirm deletion.".into());
        }
        self.commit_with_backup(|state| state.delete_teamspace(id))?;
        self.teamspace = self.state.teamspaces.first().map_or(0, |t| t.id);
        self.select_project(
            self.state
                .projects
                .iter()
                .find(|p| p.teamspace_id == self.teamspace)
                .map(|p| p.id),
        );
        self.view = View::Settings;
        self.settings_message = format!("Deleted “{name}”. A local backup was saved.");
        Ok(())
    }
    fn commit_with_backup(
        &mut self,
        change: impl FnOnce(&mut Workspace) -> Result<(), String>,
    ) -> Result<(), String> {
        if self.storage_blocked {
            return Err("Storage is unavailable. Nothing has been deleted.".into());
        }
        if let Some(saved) = self.repo.load()?
            && serde_json::to_value(&saved).map_err(|e| e.to_string())?
                != serde_json::to_value(&self.state).map_err(|e| e.to_string())?
        {
            return Err("The saved workspace changed in another app instance. Reopen Tackle before deleting it.".into());
        }
        let mut next = self.state.clone();
        change(&mut next)?;
        self.repo.save_with_backup(&next)?;
        self.state = next;
        Ok(())
    }
    fn delete_project(&mut self, id: u64, confirmation: &str) -> Result<(), String> {
        let project = self
            .state
            .projects
            .iter()
            .find(|p| p.id == id && p.teamspace_id == self.teamspace)
            .ok_or("This project no longer exists in the selected workspace.")?;
        let name = project.name.clone();
        if confirmation.trim() != name {
            return Err("Type the project name exactly to confirm deletion.".into());
        }
        self.commit_with_backup(|state| state.delete_project(id))?;
        if self.project == Some(id) {
            let view = self.view;
            self.select_project(
                self.state
                    .projects
                    .iter()
                    .find(|p| p.teamspace_id == self.teamspace)
                    .map(|p| p.id),
            );
            self.view = view;
        }
        self.settings_message = format!("Deleted project “{name}”. A local backup was saved.");
        Ok(())
    }
    fn settings(&mut self, ui: &mut egui::Ui) {
        match settings::show(
            ui,
            &self.state,
            self.teamspace,
            !self.storage_blocked,
            &self.settings_message,
        ) {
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
            Some(settings::Action::Create) => self.show_dialog(Dialog::Teamspace {
                name: String::new(),
                focus_name: true,
            }),
            None => {}
        }
    }
    fn sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("sidebar")
            .exact_width(244.0)
            .resizable(false)
            .frame(Frame::new().fill(SIDEBAR).inner_margin(0))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let (title, _) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), HEADER_HEIGHT),
                    egui::Sense::hover(),
                );
                let inset = window_controls_inset(ctx);
                let drag = ui.interact(
                    title,
                    Id::new("sidebar_title_drag"),
                    egui::Sense::click_and_drag(),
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
                        ui.label(RichText::new("Tackle").font(design::semibold(14.0)));
                        design::mono_pill(ui, "v2.4", MUTED);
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
                                    name: String::new(),
                                    focus_name: true,
                                })
                            }
                            None => {}
                        }

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if design::action_button(ui, Icon::Compose, "New issue", "N", 146.0)
                                .clicked()
                            {
                                self.new_issue(self.new_issue_status());
                            }
                            if design::action_button(ui, Icon::Search, "", "⌘K", 66.0).clicked() {
                                self.focus_search = true;
                                if matches!(self.view, View::Projects | View::Settings) {
                                    self.view = View::Board;
                                }
                            }
                        });
                        ui.add_space(20.0);
                        ui.label(RichText::new("  WORKSPACE").size(10.5).color(SUBTLE));
                        ui.add_space(10.0);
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
                        ) {
                            self.open_today();
                        }
                        if nav(
                            ui,
                            "issues",
                            "All issues",
                            self.project.is_none() && matches!(self.view, View::Board | View::List),
                            Some((Color32::TRANSPARENT, all_count)),
                        ) {
                            self.select_project(None);
                        }
                        if nav(
                            ui,
                            "projects",
                            "Projects",
                            self.view == View::Projects,
                            None,
                        ) {
                            self.view = View::Projects;
                        }
                        ui.add_space(23.0);
                        ui.horizontal(|ui| {
                            ui.add_space(5.0);
                            ui.label(RichText::new("PROJECTS").size(10.5).color(SUBTLE));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if icon_button(ui, Icon::Plus, "Create project").clicked() {
                                    if self.teamspace == 0 {
                                        self.show_dialog(Dialog::Teamspace {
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
                        let teamspace = self.teamspace;
                        egui::ScrollArea::vertical()
                            .id_salt("sidebar_projects")
                            .max_height((ui.available_height() - 136.0).max(40.0))
                            .show(ui, |ui| {
                                for p in self
                                    .state
                                    .projects
                                    .clone()
                                    .iter()
                                    .filter(|p| p.teamspace_id == teamspace)
                                {
                                    let count = self
                                        .state
                                        .issues
                                        .iter()
                                        .filter(|i| {
                                            i.project_id == p.id && i.status != Status::Done
                                        })
                                        .count();
                                    if nav(
                                        ui,
                                        "project",
                                        &p.name,
                                        self.project == Some(p.id)
                                            && matches!(self.view, View::Board | View::List),
                                        Some((COLORS[p.color % 6], count)),
                                    ) {
                                        self.select_project(Some(p.id));
                                    }
                                }
                            });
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
                                personal_avatar(ui);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 0.0;
                                    ui.label(RichText::new("Personal workspace").size(12.0));
                                    ui.label(
                                        RichText::new("Saved on this Mac").size(10.5).color(SUBTLE),
                                    );
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if settings::button(ui, self.view == View::Settings) {
                                        self.view = View::Settings;
                                        self.settings_message.clear();
                                    }
                                });
                            });
                        });
                    ui.separator();
                    Frame::new()
                        .inner_margin(Margin::symmetric(16, 10))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                design::mono_pill(ui, "N", MUTED);
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("New issue").size(11.0).color(MUTED),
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
                                                RichText::new("Search").size(11.0).color(MUTED),
                                            )
                                            .frame(false),
                                        )
                                        .clicked()
                                    {
                                        self.focus_search = true;
                                    }
                                    design::mono_pill(ui, "⌘K", MUTED);
                                });
                            });
                        });
                    ui.separator();
                });
            });
    }
    fn header(&mut self, ui: &mut egui::Ui) {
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
        let (rect, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), HEADER_HEIGHT),
            egui::Sense::hover(),
        );
        ui.painter().rect_filled(rect, 0, mix(BG, SIDEBAR, 0.5));
        let drag = ui.interact(
            rect,
            Id::new("main_title_drag"),
            egui::Sense::click_and_drag(),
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
                ui.label(RichText::new("/").color(SUBTLE));
                icon(ui, Icon::Projects, SUBTLE, 14.0);
                if ui
                    .add(
                        egui::Button::new(RichText::new(team).size(13.0).color(MUTED)).frame(false),
                    )
                    .clicked()
                {
                    self.view = View::Projects;
                }
                ui.label(RichText::new("/").color(SUBTLE));
                design::color_dot(
                    ui,
                    project.as_ref().map_or(ACCENT, |p| COLORS[p.color % 6]),
                    10.0,
                );
                let project_title = ui.label(RichText::new(title).font(design::semibold(13.0)));
                ui.interact(
                    project_title.rect,
                    Id::new("header_project_title"),
                    egui::Sense::hover(),
                );
                if self.view != View::Projects {
                    design::mono_pill(
                        ui,
                        if self.view == View::Today {
                            "DAY"
                        } else {
                            project.as_ref().map_or("ALL", |p| p.key.as_str())
                        },
                        MUTED,
                    );
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let action = primary(
                        ui,
                        if self.view == View::Projects {
                            "+  New project"
                        } else {
                            "+  New issue"
                        },
                    );
                    ui.interact(action.rect, Id::new("header_action"), egui::Sense::hover());
                    if action.clicked() {
                        if self.view == View::Projects {
                            if self.teamspace == 0 {
                                self.show_dialog(Dialog::Teamspace {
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
                        } else {
                            self.new_issue(self.new_issue_status());
                        }
                    }
                    if rect.width() > 820.0 {
                        let engine = Frame::new()
                            .fill(mix(BG, TEXT, 0.025))
                            .stroke(Stroke::new(1.0_f32, BORDER))
                            .corner_radius(6)
                            .inner_margin(Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                if window_controls_inset(ui.ctx()) > 0.0 {
                                    ui.spacing_mut().interact_size.y = 18.0;
                                }
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("0ms latency")
                                            .monospace()
                                            .size(10.5)
                                            .color(MUTED),
                                    );
                                    ui.label(RichText::new("·").color(SUBTLE));
                                    ui.label(
                                        RichText::new("Local-first Engine").size(11.5).color(MUTED),
                                    );
                                    design::color_dot(ui, COLORS[1], 6.0);
                                });
                            });
                        ui.interact(
                            engine.response.rect,
                            Id::new("header_engine"),
                            egui::Sense::hover(),
                        );
                    }
                });
            },
        );
        ui.advance_cursor_after_rect(rect);
        design::hairline(ui.painter(), rect.left_bottom(), rect.right_bottom());
    }
    fn toolbar(&mut self, ui: &mut egui::Ui, count: usize) {
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), egui::Sense::hover());
        ui.interact(rect, Id::new("toolbar_bounds"), egui::Sense::hover());
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(rect.shrink2(Vec2::new(20.0, 0.0)))
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                Frame::new()
                    .fill(Color32::from_rgb(6, 7, 10))
                    .stroke(Stroke::new(1.0_f32, BORDER))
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
                design::mono_pill(
                    ui,
                    &format!("{count} issues"),
                    Color32::from_rgb(203, 213, 225),
                );
                if rect.width() > 1000.0 {
                    ui.add_space(6.0);
                    if design::filter_tab(ui, "All", None, self.label_filter.is_none()) {
                        self.label_filter = None;
                    }
                    for label in ["Design", "Feature", "Improvement", "Docs"] {
                        if design::filter_tab(
                            ui,
                            label,
                            Some(label_color(label)),
                            self.label_filter.as_deref() == Some(label),
                        ) {
                            self.label_filter = Some(label.into());
                        }
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let width = if rect.width() > 1000.0 { 255.0 } else { 190.0 };
                    let (search_rect, _) =
                        ui.allocate_exact_size(Vec2::new(width, 28.0), egui::Sense::hover());
                    ui.painter()
                        .rect_filled(search_rect, 6, Color32::from_rgb(6, 8, 11));
                    ui.painter().rect_stroke(
                        search_rect,
                        6,
                        Stroke::new(1.0_f32, BORDER),
                        egui::StrokeKind::Inside,
                    );
                    ui.scope_builder(
                        egui::UiBuilder::new()
                            .max_rect(search_rect.shrink2(Vec2::new(10.0, 3.0)))
                            .layout(Layout::left_to_right(Align::Center)),
                        |ui| {
                            icon(ui, Icon::Search, SUBTLE, 14.0);
                            let response = ui.add(
                                egui::TextEdit::singleline(&mut self.search)
                                    .id(Id::new("search"))
                                    .font(FontId::proportional(12.0))
                                    .hint_text(RichText::new("Search issues...").color(SUBTLE))
                                    .desired_width(width - 40.0)
                                    .frame(false)
                                    .margin(Vec2::ZERO),
                            );
                            if self.focus_search {
                                response.request_focus();
                                self.focus_search = false;
                            }
                        },
                    );
                    ui.add_space(8.0);
                    let filter = if self.only_mine {
                        "Assigned to me".into()
                    } else {
                        format!(
                            "Filter: {}",
                            self.priority.map_or("All Priorities", |p| p.label())
                        )
                    };
                    let filter_button = ui
                        .scope(|ui| {
                            ui.spacing_mut().button_padding = Vec2::new(10.0, 6.0);
                            ui.add(egui::Button::new(
                                RichText::new(format!("{filter}    "))
                                    .size(11.5)
                                    .color(TEXT),
                            ))
                        })
                        .inner;
                    design::draw(
                        ui.painter(),
                        egui::Rect::from_center_size(
                            filter_button.rect.right_center() - Vec2::new(11.0, 0.0),
                            Vec2::splat(11.0),
                        ),
                        Icon::ChevronDown,
                        MUTED,
                    );
                    ui.interact(
                        filter_button.rect,
                        Id::new("issue_filter"),
                        egui::Sense::hover(),
                    );
                    egui::Popup::menu(&filter_button)
                        .frame(design::dropdown_frame())
                        .style(design::dropdown_style)
                        .show(|ui| {
                            ui.set_min_width(170.0);
                            ui.label(
                                RichText::new("PRIORITY")
                                    .monospace()
                                    .size(10.0)
                                    .color(SUBTLE),
                            );
                            ui.selectable_value(&mut self.priority, None, "All priorities");
                            for p in Priority::ALL {
                                ui.selectable_value(&mut self.priority, Some(p), p.label());
                            }
                            ui.separator();
                            ui.scope(|ui| {
                                // Menu styling hides inactive borders; retain the checkbox outline.
                                ui.spacing_mut().icon_width = 14.0;
                                ui.spacing_mut().icon_width_inner = 8.0;
                                ui.spacing_mut().icon_spacing = 8.0;
                                let checked = self.only_mine;
                                let widgets = &mut ui.visuals_mut().widgets;
                                for state in [
                                    &mut widgets.inactive,
                                    &mut widgets.hovered,
                                    &mut widgets.active,
                                ] {
                                    state.corner_radius = CornerRadius::same(3);
                                    state.bg_fill = if checked { ACCENT } else { BG };
                                    state.bg_stroke =
                                        Stroke::new(1.0_f32, if checked { ACCENT } else { MUTED });
                                    state.fg_stroke = Stroke::new(1.4_f32, TEXT);
                                    state.expansion = 0.0;
                                }
                                ui.horizontal(|ui| {
                                    ui.add_space(9.0);
                                    ui.checkbox(
                                        &mut self.only_mine,
                                        RichText::new("Assigned to me").size(12.0),
                                    );
                                });
                            });
                            if rect.width() <= 1000.0 {
                                ui.separator();
                                ui.selectable_value(&mut self.label_filter, None, "All labels");
                                for label in ["Design", "Feature", "Improvement", "Docs"] {
                                    ui.selectable_value(
                                        &mut self.label_filter,
                                        Some(label.into()),
                                        label,
                                    );
                                }
                            }
                            if ui.button("Clear filters").clicked() {
                                self.priority = None;
                                self.only_mine = false;
                                self.label_filter = None;
                                self.search.clear();
                                ui.close();
                            }
                        });
                });
            },
        );
        design::hairline(ui.painter(), rect.left_bottom(), rect.right_bottom());
    }
    fn board(&mut self, ui: &mut egui::Ui, issues: &[Issue]) {
        let statuses = if self.view == View::Today {
            &Status::TODAY[..]
        } else {
            &Status::ALL[..]
        };
        let actions = board::show(
            ui,
            &mut self.board_state,
            issues,
            &self.state.projects,
            statuses,
        );
        for action in actions {
            match action {
                board::Action::Open(draft) => self.show_dialog(Dialog::Issue {
                    draft: *draft,
                    is_new: false,
                    confirm_delete: false,
                }),
                board::Action::New(status) => self.new_issue(status),
                board::Action::Move { id, status, before } => {
                    let result = self.move_card(id, status, before);
                    self.board_state.finish_drop(result.is_ok());
                    if let Err(error) = result {
                        self.error = error;
                    }
                }
            }
        }
    }
    fn move_card(&mut self, id: u64, status: Status, before: Option<u64>) -> Result<(), String> {
        if self.storage_blocked {
            return Err("Storage is unavailable. Your existing file has been preserved.".into());
        }
        let mut next = self.state.clone();
        if next.move_issue(id, status, before)? {
            self.repo.save(&next)?;
            self.state = next;
        }
        Ok(())
    }
    fn list(&mut self, ui: &mut egui::Ui, issues: &[Issue]) {
        if issues.is_empty() {
            self.empty_state(ui);
            return;
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            for status in Status::ALL {
                let group: Vec<_> = issues.iter().filter(|i| i.status == status).collect();
                if group.is_empty() {
                    continue;
                }
                Frame::new()
                    .fill(mix(BG, SIDEBAR, 0.4))
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .corner_radius(12)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let (heading, _) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 40.0),
                            egui::Sense::hover(),
                        );
                        ui.scope_builder(
                            egui::UiBuilder::new()
                                .max_rect(heading.shrink2(Vec2::new(18.0, 0.0)))
                                .layout(Layout::left_to_right(Align::Center)),
                            |ui| {
                                icon(ui, Icon::ChevronDown, SUBTLE, 12.0);
                                ui.add_space(4.0);
                                status_dot(ui, status);
                                ui.label(
                                    RichText::new(status.label()).font(design::semibold(13.0)),
                                );
                                ui.label(
                                    RichText::new(group.len().to_string())
                                        .monospace()
                                        .size(11.0)
                                        .color(SUBTLE),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if icon_button(ui, Icon::Plus, "Add issue").clicked() {
                                        self.new_issue(status);
                                    }
                                });
                            },
                        );
                        for i in group {
                            let (rect, response) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 44.0),
                                egui::Sense::click(),
                            );
                            design::hairline(ui.painter(), rect.left_top(), rect.right_top());
                            if response.hovered() {
                                ui.painter().rect_filled(rect, 0, CARD);
                            }
                            ui.scope_builder(
                                egui::UiBuilder::new()
                                    .max_rect(rect.shrink2(Vec2::new(20.0, 0.0)))
                                    .layout(Layout::left_to_right(Align::Center)),
                                |ui| {
                                    design::priority(ui, i.priority);
                                    ui.add_space(12.0);
                                    let key = self
                                        .state
                                        .projects
                                        .iter()
                                        .find(|p| p.id == i.project_id)
                                        .map_or("", |p| p.key.as_str());
                                    let (identifier, _) = ui.allocate_exact_size(
                                        Vec2::new(64.0, 20.0),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().text(
                                        identifier.left_center(),
                                        Align2::LEFT_CENTER,
                                        format!("{key}-{}", i.number),
                                        FontId::monospace(12.0),
                                        MUTED,
                                    );
                                    let trailing = if rect.width() > 800.0 { 240.0 } else { 130.0 };
                                    let (title, _) = ui.allocate_exact_size(
                                        Vec2::new(
                                            (ui.available_width() - trailing).max(120.0),
                                            28.0,
                                        ),
                                        egui::Sense::hover(),
                                    );
                                    let mut job = egui::text::LayoutJob::simple(
                                        i.title.clone(),
                                        FontId::proportional(13.5),
                                        TEXT,
                                        title.width(),
                                    );
                                    job.wrap.max_rows = 1;
                                    let galley = ui.painter().layout_job(job);
                                    ui.painter()
                                        .with_clip_rect(title.intersect(ui.clip_rect()))
                                        .galley(
                                            title.left_center()
                                                - Vec2::new(0.0, galley.size().y / 2.0),
                                            galley,
                                            TEXT,
                                        );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        avatar(ui, &i.assignee, 20.0);
                                        if rect.width() > 800.0 {
                                            ui.label(
                                                RichText::new(issue_date(i))
                                                    .monospace()
                                                    .size(10.5)
                                                    .color(SUBTLE),
                                            );
                                        }
                                        if !i.label.is_empty() {
                                            badge(ui, &i.label);
                                        }
                                    });
                                },
                            );
                            if response.clicked() {
                                self.show_dialog(Dialog::Issue {
                                    draft: i.clone(),
                                    is_new: false,
                                    confirm_delete: false,
                                });
                            }
                        }
                    });
                ui.add_space(24.0);
            }
        });
    }
    fn empty_state(&mut self, ui: &mut egui::Ui) {
        ui.add_space(65.0);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("+").size(38.0).color(ACCENT));
            ui.add_space(12.0);
            ui.label(
                RichText::new("A little space for your next big idea")
                    .size(18.0)
                    .strong(),
            );
            ui.add_space(7.0);
            ui.label(
                RichText::new("Create an issue, or adjust your search and filters.").color(MUTED),
            );
            ui.add_space(18.0);
            if primary(ui, "+  Create issue").clicked() {
                self.new_issue(self.new_issue_status());
            }
        });
    }
    fn projects(&mut self, ui: &mut egui::Ui) {
        let projects: Vec<_> = self
            .state
            .projects
            .iter()
            .filter(|p| p.teamspace_id == self.teamspace)
            .cloned()
            .collect();
        let total = self
            .state
            .issues
            .iter()
            .filter(|i| projects.iter().any(|p| p.id == i.project_id))
            .count();
        let done = self
            .state
            .issues
            .iter()
            .filter(|i| i.status == Status::Done && projects.iter().any(|p| p.id == i.project_id))
            .count();
        let (heading, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 50.0), egui::Sense::hover());
        ui.painter().text(
            heading.min,
            Align2::LEFT_TOP,
            "WORKSPACE ROADMAP",
            FontId::monospace(10.5),
            ACCENT,
        );
        ui.painter().text(
            heading.min + Vec2::new(0.0, 21.0),
            Align2::LEFT_TOP,
            "Projects",
            design::semibold(24.0),
            TEXT,
        );
        for (index, (label, value)) in [
            ("Active Projects", projects.len().to_string()),
            ("Total Issues", total.to_string()),
            (
                "Completion Velocity",
                format!("{}%", (done * 100).checked_div(total).unwrap_or(0)),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let position = egui::pos2(
                heading.right() - 356.0 + index as f32 * 122.0,
                heading.top() + 14.0,
            );
            ui.painter().text(
                position,
                Align2::LEFT_TOP,
                label,
                FontId::proportional(11.5),
                SUBTLE,
            );
            ui.painter().text(
                position + Vec2::new(0.0, 19.0),
                Align2::LEFT_TOP,
                value,
                design::semibold(14.0),
                if index == 2 { COLORS[1] } else { TEXT },
            );
            if index > 0 {
                let x = position.x - 24.0;
                design::hairline(
                    ui.painter(),
                    egui::pos2(x, position.y + 5.0),
                    egui::pos2(x, position.y + 29.0),
                );
            }
        }
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(24.0);
        if projects.is_empty() {
            ui.label(
                RichText::new("Create a project to start organizing your issues.").color(MUTED),
            );
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            for p in projects {
                let all = self
                    .state
                    .issues
                    .iter()
                    .filter(|i| i.project_id == p.id)
                    .count();
                let done = self
                    .state
                    .issues
                    .iter()
                    .filter(|i| i.project_id == p.id && i.status == Status::Done)
                    .count();
                let active = self
                    .state
                    .issues
                    .iter()
                    .filter(|i| {
                        i.project_id == p.id
                            && matches!(i.status, Status::InProgress | Status::InReview)
                    })
                    .count();
                let color = COLORS[p.color % 6];
                let frame = Frame::new()
                    .fill(Color32::from_rgb(13, 15, 23))
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .corner_radius(12)
                    .inner_margin(24)
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 3],
                        blur: 10,
                        spread: 0,
                        color: Color32::from_black_alpha(45),
                    })
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().interact_size.y = 16.0;
                        ui.horizontal(|ui| {
                            project_mark(ui, color, 40.0);
                            ui.add_space(10.0);
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(&p.name).font(design::semibold(17.0)));
                                    design::mono_pill(
                                        ui,
                                        &format!("{}%", (done * 100).checked_div(all).unwrap_or(0)),
                                        MUTED,
                                    );
                                });
                                ui.add_space(3.0);
                                ui.label(RichText::new(&p.description).size(13.0).color(MUTED));
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                icon(ui, Icon::Arrow, MUTED, 16.0);
                                ui.label(RichText::new(&p.key).monospace().size(12.0).color(MUTED));
                            });
                        });
                        ui.add_space(22.0);
                        let (bar, _) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 5.0),
                            egui::Sense::hover(),
                        );
                        ui.painter().rect_filled(bar, 3, Color32::from_rgb(5, 6, 8));
                        let progress = if all == 0 {
                            0.0
                        } else {
                            done as f32 / all as f32
                        };
                        if progress > 0.0 {
                            let mut fill = bar;
                            fill.max.x = fill.min.x + bar.width() * progress;
                            ui.painter().rect_filled(fill, 3, color);
                        }
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("{done} of {all} issues completed"))
                                    .size(12.0)
                                    .color(MUTED),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(format!("{done} done"))
                                        .size(12.0)
                                        .color(MUTED),
                                );
                                design::color_dot(ui, COLORS[1], 6.0);
                                ui.add_space(7.0);
                                ui.label(
                                    RichText::new(format!("{active} active"))
                                        .size(12.0)
                                        .color(MUTED),
                                );
                                design::color_dot(ui, COLORS[2], 6.0);
                            });
                        });
                    });
                if ui
                    .interact(
                        frame.response.rect,
                        Id::new(("project", p.id)),
                        egui::Sense::click(),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    self.select_project(Some(p.id));
                }
                ui.add_space(14.0);
            }
        });
    }
    fn dialogs(&mut self, ctx: &egui::Context) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let mut close = false;
        let mut save = false;
        let mut delete = false;
        let mut navigate = None;
        let modal_width = match &dialog {
            Dialog::Issue { .. } => 856.0_f32.min(ctx.content_rect().width() - 32.0),
            Dialog::Project { .. } => 660.0,
            Dialog::Teamspace { .. }
            | Dialog::DeleteWorkspace { .. }
            | Dialog::DeleteProject { .. } => 480.0,
        };
        let response = egui::Modal::new(Id::new("editor"))
            .backdrop_color(Color32::from_rgba_unmultiplied(3, 4, 8, 242))
            .frame(
                Frame::new()
                    .fill(Color32::from_rgb(14, 16, 24))
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .corner_radius(14)
                    .inner_margin(1)
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 12],
                        blur: 36,
                        spread: 0,
                        color: Color32::from_black_alpha(120),
                    }),
            )
            .show(ctx, |ui| {
                ui.set_width(modal_width);
                ui.spacing_mut().button_padding = Vec2::new(11.0, 7.0);
                match &mut dialog {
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
                        );
                        close |= actions.close;
                        save |= actions.delete;
                    }
                    Dialog::Teamspace { name, focus_name } => {
                        let actions =
                            teamspace_editor::show(ui, name, focus_name, &self.dialog_error);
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
                        let actions = issue_editor::IssueEditor {
                            workspace: &self.state,
                            teamspace: self.teamspace,
                            draft,
                            is_new: *is_new,
                            confirm_delete,
                            error: &self.dialog_error,
                            images: &mut self.picture_editor,
                        }
                        .show(ui);
                        close |= actions.close;
                        save |= actions.save;
                        delete |= actions.delete;
                        navigate = actions.navigate;
                    }
                }
            });
        let picture_open = self.picture_editor.show_preview(ctx);
        if !picture_open && response.should_close() {
            close = true;
        }
        if !picture_open
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter))
        {
            save = true;
        }
        if let Some(direction) = navigate {
            if let Dialog::Issue { draft, .. } = &dialog {
                match self.commit(|s| s.update_issue(draft.clone())) {
                    Ok(()) => {
                        let issues = self.filtered_issues();
                        if let Some(index) = issues.iter().position(|issue| issue.id == draft.id) {
                            let next =
                                (index as i32 + direction).rem_euclid(issues.len() as i32) as usize;
                            dialog = Dialog::Issue {
                                draft: issues[next].clone(),
                                is_new: false,
                                confirm_delete: false,
                            };
                            self.picture_editor.reset();
                        }
                    }
                    Err(error) => self.dialog_error = error,
                }
            }
        } else if delete {
            if let Dialog::Issue { draft, .. } = &dialog {
                match self.commit(|s| {
                    s.issues.retain(|i| i.id != draft.id);
                    Ok(())
                }) {
                    Ok(()) => close = true,
                    Err(e) => self.dialog_error = e,
                }
            }
        } else if save {
            let result = match &dialog {
                Dialog::DeleteProject {
                    id, confirmation, ..
                } => self.delete_project(*id, confirmation),
                Dialog::DeleteWorkspace {
                    id, confirmation, ..
                } => self.delete_workspace(*id, confirmation),
                Dialog::Teamspace { name, .. } => {
                    let mut id = 0;
                    let result = self.commit(|s| {
                        id = s.add_teamspace(name)?;
                        Ok(())
                    });
                    if result.is_ok() {
                        self.teamspace = id;
                        self.select_project(None);
                        self.view = View::Projects;
                    }
                    result
                }
                Dialog::Project {
                    name,
                    key,
                    description,
                    color,
                } => {
                    let mut id = 0;
                    let teamspace = self.teamspace;
                    let result = self.commit(|s| {
                        id = s.add_project(teamspace, name, key, description, *color)?;
                        Ok(())
                    });
                    if result.is_ok() {
                        self.select_project(Some(id));
                    }
                    result
                }
                Dialog::Issue { draft, is_new, .. } => self.commit(|s| {
                    if *is_new {
                        s.add_issue(draft.clone())?;
                    } else {
                        s.update_issue(draft.clone())?;
                    }
                    Ok(())
                }),
            };
            match result {
                Ok(()) => close = true,
                Err(e) => self.dialog_error = e,
            }
        }
        if !close {
            self.dialog = Some(dialog);
        } else {
            self.picture_editor.reset();
        }
    }
}

impl Tackle {
    fn render(&mut self, ctx: &egui::Context) {
        if self.dialog.is_none() && !self.board_state.is_dragging() {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::N))
                || (!ctx.wants_keyboard_input()
                    && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::N)))
            {
                self.new_issue(self.new_issue_status());
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Comma)) {
                self.view = View::Settings;
                self.settings_message.clear();
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::K)) {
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
        }
        if self.sidebar_open {
            self.sidebar(ctx);
        }
        if self.dialog.is_some() || !matches!(self.view, View::Board | View::Today) {
            self.board_state.cancel();
            egui::DragAndDrop::clear_payload(ctx);
        }
        egui::CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(0))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                if !self.error.is_empty() {
                    Frame::new()
                        .fill(Color32::from_rgb(68, 37, 42))
                        .corner_radius(6)
                        .inner_margin(12)
                        .show(ui, |ui| {
                            ui.label(RichText::new(&self.error).color(Color32::LIGHT_RED));
                            if !self.storage_blocked && ui.small_button("Dismiss").clicked() {
                                self.error.clear();
                            }
                        });
                    ui.add_space(10.0);
                }
                if self.view == View::Settings {
                    self.settings(ui);
                    return;
                }
                self.header(ui);
                if self.view == View::Projects {
                    Frame::new()
                        .inner_margin(Margin::symmetric(70, 28))
                        .show(ui, |ui| self.projects(ui));
                } else {
                    let issues = self.filtered_issues();
                    self.toolbar(ui, issues.len());
                    if matches!(self.view, View::Board | View::Today) {
                        Frame::new()
                            .inner_margin(Margin::symmetric(20, 20))
                            .show(ui, |ui| self.board(ui, &issues));
                    } else {
                        Frame::new()
                            .inner_margin(Margin::symmetric(24, 16))
                            .show(ui, |ui| self.list(ui, &issues));
                    }
                }
            });
        self.dialogs(ctx);
        let show_splash = self
            .splash_until
            .is_some_and(|until| std::time::Instant::now() < until);
        if !show_splash {
            self.splash_until = None;
        }
        #[cfg(feature = "snapshots")]
        let show_splash =
            show_splash || std::env::var("TACKLE_SNAPSHOT_SCENE").as_deref() == Ok("splash");
        if show_splash {
            egui::Area::new(Id::new("launch_splash"))
                .order(egui::Order::Tooltip)
                .fixed_pos(ctx.content_rect().min)
                .show(ctx, |ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(ctx.content_rect().size(), egui::Sense::click());
                    ui.painter().rect_filled(rect, 0, BG);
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
                        TEXT,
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
                .frame(Frame::new().fill(BG).inner_margin(24).corner_radius(10))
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
                    ];
                    egui::Grid::new("icon_review")
                        .spacing(Vec2::new(20.0, 24.0))
                        .show(ui, |ui| {
                            for (index, (name, glyph)) in icons.iter().enumerate() {
                                ui.vertical(|ui| {
                                    ui.label(*name);
                                    ui.horizontal(|ui| {
                                        for size in [12.0, 16.0, 20.0, 28.0] {
                                            icon(ui, *glyph, TEXT, size);
                                        }
                                    });
                                });
                                if index % 4 == 3 {
                                    ui.end_row();
                                }
                            }
                        });
                });
        }
        if self.view == View::Today {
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
            if (sequence && self.snapshot_frames <= 75) || (!sequence && self.snapshot_frames == 12)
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
                "workspace",
                "label-dropdown",
                "assignee-dropdown",
                "status-dropdown",
                "priority-dropdown",
                "project-dropdown",
                "cycle-dropdown",
                "estimate-dropdown",
                "filter-dropdown",
                "filter-dropdown-checked",
            ]
            .contains(&dropdown_scene.as_str())
            {
                let control = match dropdown_scene.as_str() {
                    "workspace" => "workspace_switch",
                    "label-dropdown" => "issue_label_picker",
                    "assignee-dropdown" => "issue_assignee_picker",
                    "status-dropdown" => "status",
                    "priority-dropdown" => "priority",
                    "project-dropdown" => "issue_project",
                    "cycle-dropdown" => "issue_cycle",
                    "estimate-dropdown" => "issue_estimate",
                    _ => "issue_filter",
                };
                if let Some(row) = ctx.read_response(Id::new(control)) {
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
    }
}

fn configure(ctx: &egui::Context) {
    #[cfg(not(test))]
    ctx.set_zoom_factor(0.9);
    let mut fonts = egui::FontDefinitions::default();
    for (name, data) in [
        (
            "Jakarta",
            include_bytes!("../assets/fonts/PlusJakartaSans-Regular.ttf").as_slice(),
        ),
        (
            "JakartaMedium",
            include_bytes!("../assets/fonts/PlusJakartaSans-Medium.ttf").as_slice(),
        ),
        (
            "JakartaSemibold",
            include_bytes!("../assets/fonts/PlusJakartaSans-SemiBold.ttf").as_slice(),
        ),
        (
            "JetBrains",
            include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf").as_slice(),
        ),
    ] {
        fonts
            .font_data
            .insert(name.into(), egui::FontData::from_static(data).into());
    }
    fonts
        .families
        .get_mut(&egui::FontFamily::Proportional)
        .unwrap()
        .insert(0, "Jakarta".into());
    fonts
        .families
        .get_mut(&egui::FontFamily::Monospace)
        .unwrap()
        .insert(0, "JetBrains".into());
    for (family, font) in [("medium", "JakartaMedium"), ("semibold", "JakartaSemibold")] {
        fonts.families.insert(
            egui::FontFamily::Name(family.into()),
            vec![font.into(), "Jakarta".into()],
        );
    }
    ctx.set_fonts(fonts);
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::dark();
    #[cfg(feature = "snapshots")]
    {
        style.animation_time = 0.0;
    }
    style.visuals.override_text_color = Some(TEXT);
    style.visuals.panel_fill = BG;
    style.visuals.window_fill = SIDEBAR;
    style.visuals.extreme_bg_color = BG;
    style.visuals.faint_bg_color = CARD;
    style.visuals.selection.bg_fill = Color32::from_rgb(59, 54, 88);
    style.visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    style.visuals.widgets.inactive.bg_fill = CARD;
    style.visuals.widgets.inactive.weak_bg_fill = CARD;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(26, 30, 44);
    style.visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(26, 30, 44);
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(86, 80, 122));
    style.visuals.widgets.active.bg_fill = Color32::from_rgb(35, 38, 58);
    style.visuals.widgets.active.weak_bg_fill = Color32::from_rgb(35, 38, 58);
    style.visuals.widgets.inactive.corner_radius = CornerRadius::same(5);
    style.visuals.widgets.hovered.corner_radius = CornerRadius::same(5);
    style.visuals.widgets.active.corner_radius = CornerRadius::same(5);
    style.spacing.item_spacing = Vec2::new(7.0, 5.0);
    style.spacing.button_padding = Vec2::new(10.0, 6.0);
    style.spacing.interact_size.y = 25.0;
    style.visuals.widgets.noninteractive.fg_stroke.color = MUTED;
    style.visuals.widgets.inactive.fg_stroke.color = MUTED;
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
}
fn primary(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let galley =
        ui.painter()
            .layout_no_wrap(text.into(), FontId::proportional(12.5), Color32::WHITE);
    let (rect, response) =
        ui.allocate_exact_size(galley.size() + Vec2::new(30.0, 16.0), egui::Sense::click());
    let fill = if response.is_pointer_button_down_on() {
        Color32::from_rgb(87, 83, 210)
    } else if response.hovered() || response.has_focus() {
        Color32::from_rgb(122, 119, 242)
    } else {
        PRIMARY
    };
    ui.painter().rect_filled(rect, 8, fill);
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, Color32::WHITE);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
fn nav(
    ui: &mut egui::Ui,
    kind: &str,
    text: &str,
    selected: bool,
    project: Option<(Color32, usize)>,
) -> bool {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), egui::Sense::click());
    if kind == "today" {
        ui.interact(rect, Id::new("today_nav"), egui::Sense::hover());
    }
    if selected || response.hovered() {
        ui.painter().rect_filled(
            rect,
            5,
            if selected {
                mix(SIDEBAR, TEXT, 0.07)
            } else {
                CARD
            },
        );
    }
    if selected {
        ui.painter().rect_filled(
            egui::Rect::from_min_size(rect.left_top() + Vec2::new(0.0, 6.0), Vec2::new(3.0, 20.0)),
            1,
            ACCENT,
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
            if selected { TEXT } else { MUTED },
        );
    }
    let text_rect = egui::Rect::from_min_max(
        rect.left_top() + Vec2::new(30.0, 0.0),
        rect.right_bottom() - Vec2::new(30.0, 0.0),
    );
    let galley = ui.painter().layout(
        text.into(),
        FontId::proportional(13.0),
        if selected { TEXT } else { MUTED },
        text_rect.width(),
    );
    ui.painter().with_clip_rect(text_rect).galley(
        text_rect.left_center() - Vec2::new(0.0, galley.size().y / 2.0),
        galley,
        if selected { TEXT } else { MUTED },
    );
    if let Some((_, count)) = project {
        ui.painter().text(
            rect.right_center() - Vec2::new(10.0, 0.0),
            Align2::RIGHT_CENTER,
            count,
            FontId::monospace(10.5),
            SUBTLE,
        );
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}
fn project_mark(ui: &mut egui::Ui, color: Color32, size: f32) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let r = r.shrink(2.0);
    ui.painter().rect_filled(r, 8, mix(BG, color, 0.10));
    ui.painter().rect_stroke(
        r,
        8,
        Stroke::new(0.7_f32, mix(BG, color, 0.35)),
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
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    if name.is_empty() {
        ui.painter().circle_stroke(
            rect.center(),
            size / 2.0 - 1.0,
            Stroke::new(1.0_f32, mix(BORDER, MUTED, 0.3)),
        );
        design::draw(ui.painter(), rect.shrink(size * 0.22), Icon::Person, MUTED);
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
        let color = COLORS[index];
        ui.painter()
            .circle_filled(rect.center(), size / 2.0, mix(CARD, color, 0.22));
        ui.painter().circle_stroke(
            rect.center(),
            size / 2.0,
            Stroke::new(0.7_f32, mix(CARD, color, 0.4)),
        );
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            name.chars().next().unwrap().to_uppercase(),
            FontId::monospace(size * 0.48),
            mix(color, TEXT, 0.25),
        );
    }
    response.on_hover_text(if name.is_empty() { "Unassigned" } else { name });
}
fn personal_avatar(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(28.0), egui::Sense::hover());
    design::gradient(
        ui.painter(),
        r,
        14.0,
        Color32::from_rgb(71, 85, 105),
        Color32::from_rgb(51, 65, 85),
    );
    ui.painter().text(
        r.center(),
        Align2::CENTER_CENTER,
        "Y",
        FontId::proportional(12.0),
        TEXT,
    );
    let c = r.right_bottom() - Vec2::splat(3.0);
    ui.painter().circle_filled(c, 4.8, SIDEBAR);
    ui.painter().circle_filled(c, 3.4, COLORS[1]);
}
fn status_color(status: Status) -> Color32 {
    match status {
        Status::Backlog => MUTED,
        Status::InProgress => Color32::from_rgb(251, 191, 36),
        Status::InReview => ACCENT,
        Status::Done => COLORS[1],
    }
}
fn status_dot(ui: &mut egui::Ui, status: Status) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(15.0), egui::Sense::hover());
    draw_status(ui.painter(), r, status);
}
fn draw_status(p: &egui::Painter, r: egui::Rect, status: Status) {
    let c = r.center();
    let radius = r.width().min(r.height()) * 0.36;
    let scale = radius / 5.4;
    let color = status_color(status);
    let stroke = Stroke::new(1.3_f32 * scale, color);
    if status == Status::Backlog {
        for n in 0..8 {
            let points = (0..=4)
                .map(|step| {
                    let a = (n as f32 + (step as f32 / 4.0) * 0.65) * std::f32::consts::TAU / 8.0;
                    c + Vec2::new(a.cos(), a.sin()) * radius
                })
                .collect();
            p.add(egui::Shape::line(points, stroke));
        }
    } else {
        p.circle_stroke(c, radius, stroke);
        if status == Status::Done {
            p.add(egui::Shape::line(
                vec![
                    c + Vec2::new(-2.6, 0.0) * scale,
                    c + Vec2::new(-0.6, 2.0) * scale,
                    c + Vec2::new(3.0, -2.0) * scale,
                ],
                stroke,
            ));
        } else {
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
fn priority_color(p: Priority) -> Color32 {
    match p {
        Priority::Urgent => Color32::from_rgb(237, 120, 125),
        Priority::High => Color32::from_rgb(245, 158, 11),
        _ => MUTED,
    }
}
fn label_color(text: &str) -> Color32 {
    match text {
        "Design" => COLORS[4],
        "Feature" => ACCENT,
        "Improvement" => COLORS[3],
        "Docs" => COLORS[2],
        "Bug" => COLORS[4],
        _ => MUTED,
    }
}
fn badge(ui: &mut egui::Ui, text: &str) {
    let color = label_color(text);
    design::chip(
        ui,
        text,
        FontId::proportional(11.0),
        mix(color, TEXT, 0.2),
        mix(CARD, color, 0.10),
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
fn issue_card(ui: &mut egui::Ui, issue: &Issue, key: &str, width: f32) -> egui::Response {
    issue_card_with_id(
        ui,
        issue,
        key,
        width,
        Id::new(("issue_click", issue.id)),
        None,
    )
}
fn issue_card_with_id(
    ui: &mut egui::Ui,
    issue: &Issue,
    key: &str,
    width: f32,
    id: Id,
    lifted: Option<f32>,
) -> egui::Response {
    let dragging = egui::DragAndDrop::payload::<u64>(ui.ctx());
    let is_source = dragging.as_deref() == Some(&issue.id);
    let hovered = dragging.is_none()
        && ui
            .ctx()
            .read_response(id)
            .is_some_and(|response| response.hovered());
    let hover = lifted.unwrap_or_else(|| motion::hover(ui.ctx(), id, hovered));
    let inner = Frame::new()
        .fill(mix(CARD, Color32::from_rgb(22, 26, 40), hover))
        .stroke(Stroke::new(
            1.0_f32,
            if is_source {
                ACCENT
            } else {
                let border = mix(BORDER, TEXT, 0.035 + hover * 0.065);
                lifted.map_or(border, |lift| mix(border, ACCENT, lift))
            },
        ))
        .corner_radius(11)
        .inner_margin(14)
        .shadow(egui::epaint::Shadow {
            offset: [0, (4.0 + 10.0 * hover).round() as i8],
            blur: (12.0 + 16.0 * hover).round() as u8,
            spread: 0,
            color: Color32::from_black_alpha((140.0 + 50.0 * hover) as u8),
        })
        .show(ui, |ui| {
            ui.set_width(width - 30.0);
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
            ui.spacing_mut().interact_size.y = 14.0;
            ui.horizontal(|ui| {
                status_dot(ui, issue.status);
                ui.label(
                    RichText::new(format!("{key}-{}", issue.number))
                        .monospace()
                        .size(11.0)
                        .color(MUTED),
                );
                if issue.starred {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
                    design::star(ui.painter(), r, COLORS[2], true);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    design::priority(ui, issue.priority);
                });
            });
            ui.add_space(16.0);
            ui.add(
                egui::Label::new(
                    RichText::new(&issue.title)
                        .font(design::medium(13.0))
                        .color(TEXT),
                )
                .wrap(),
            );
            ui.add_space(7.0);
            if !issue.subtasks.is_empty() {
                let done = issue.subtasks.iter().filter(|s| s.done).count();
                Frame::new()
                    .fill(mix(CARD, TEXT, 0.03))
                    .stroke(Stroke::new(0.5_f32, BORDER))
                    .corner_radius(4)
                    .inner_margin(Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            design::check(ui, ACCENT, 12.0);
                            ui.label(
                                RichText::new(format!("{done}/{} subtasks", issue.subtasks.len()))
                                    .monospace()
                                    .size(10.5)
                                    .color(MUTED),
                            );
                            let (r, _) =
                                ui.allocate_exact_size(Vec2::new(32.0, 4.0), egui::Sense::hover());
                            ui.painter().rect_filled(r, 2, mix(CARD, TEXT, 0.08));
                            let mut f = r;
                            f.max.x =
                                f.min.x + r.width() * done as f32 / issue.subtasks.len() as f32;
                            ui.painter().rect_filled(f, 2, ACCENT);
                        });
                    });
            } else if !issue.description.is_empty() {
                ui.add(
                    egui::Label::new(
                        RichText::new(issue.description.lines().next().unwrap_or(""))
                            .size(12.0)
                            .color(SUBTLE),
                    )
                    .truncate(),
                );
            }
            ui.add_space(11.0);
            ui.separator();
            ui.add_space(5.0);
            ui.horizontal(|ui| {
                if !issue.label.is_empty() {
                    badge(ui, &issue.label);
                }
                if issue.estimate > 0 {
                    design::mono_pill(ui, &format!("{} pts", issue.estimate), SUBTLE);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    avatar(ui, &issue.assignee, 20.0);
                });
            });
        });
    // The top hairline catches the light, matching the prototype's inset card edge.
    let r = inner.response.rect;
    ui.painter().line_segment(
        [
            r.left_top() + Vec2::new(11.0, 1.0),
            r.right_top() + Vec2::new(-11.0, 1.0),
        ],
        Stroke::new(0.5_f32, mix(BORDER, TEXT, 0.06)),
    );
    ui.interact(r, id, egui::Sense::click_and_drag())
        .on_hover_cursor(egui::CursorIcon::Grab)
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
            .with_min_inner_size([1000.0, 600.0])
            .with_app_id("app.tackle.desktop"),
        ..Default::default()
    };
    eframe::run_native(
        "Tackle",
        options,
        Box::new(|cc| Ok(Box::new(Tackle::new(cc)))),
    )
}

#[cfg(test)]
mod ui_tests {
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
        let app = Tackle {
            state,
            repo,
            storage_blocked: false,
            teamspace,
            project,
            view: View::Board,
            search: String::new(),
            priority: None,
            only_mine: false,
            label_filter: None,
            sidebar_open: true,
            dialog: None,
            dialog_error: String::new(),
            error: String::new(),
            focus_search: false,
            board_state: board::State::default(),
            picture_editor: description_images::Editor::default(),
            settings_message: String::new(),
            splash_until: None,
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
            for id in ["header_project_title", "header_action", "header_engine"] {
                let item = ctx.read_response(Id::new(id)).unwrap().rect;
                assert!(
                    (item.center().y - expected_center).abs() < 0.5,
                    "{id}: {item:?} expected {expected_center}"
                );
                assert!(
                    item.top() >= left.top() && item.bottom() <= left.bottom(),
                    "{id} clipped: {item:?}"
                );
            }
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
            let before = serde_json::to_value(&app.state).unwrap();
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
            assert_eq!(serde_json::to_value(&app.state).unwrap(), before);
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
        for issue in &mut app.state.issues {
            if issue.status == Status::InReview {
                issue.status = Status::Done;
            }
        }
        for _ in 0..15 {
            let mut draft = app.state.issues[0].clone();
            draft.id = 0;
            draft.number = 0;
            app.state.add_issue(draft).unwrap();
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
        let before = serde_json::to_value(&app.state).unwrap();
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
        assert_eq!(serde_json::to_value(&app.state).unwrap(), before);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn dragging_at_horizontal_edge_reveals_columns_at_minimum_window_width() {
        let (mut app, ctx, dir) = fixture("horizontal_scroll");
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
        let before = serde_json::to_value(&app.state).unwrap();
        let id = app.state.issues[0].id;
        app.repo = Repository::new(dir.join("not-a-directory/workspace.json"));
        std::fs::write(dir.join("not-a-directory"), b"occupied").unwrap();
        assert!(app.move_card(id, Status::Done, None).is_err());
        assert_eq!(serde_json::to_value(&app.state).unwrap(), before);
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
        for size in [Vec2::new(1000.0, 600.0), Vec2::new(1480.0, 940.0)] {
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
                let description = ctx
                    .read_response(Id::new("issue_description"))
                    .unwrap()
                    .rect;
                let assignee = ctx
                    .read_response(Id::new("issue_assignee_control"))
                    .unwrap()
                    .rect;
                let label = ctx
                    .read_response(Id::new("issue_label_control"))
                    .unwrap()
                    .rect;
                if !is_new {
                    let created = ctx.read_response(Id::new("issue_created_at")).unwrap().rect;
                    assert!(created.top() > label.bottom(), "{created:?} vs {label:?}");
                    assert!(created.bottom() < size.y - 50.0, "{created:?} in {size:?}");
                }

                assert!(title.left() >= 0.0 && title.top() >= 0.0, "{title:?}");
                assert!(
                    description.right() < assignee.left(),
                    "{description:?} vs {assignee:?}"
                );
                assert!((assignee.width() - label.width()).abs() < 1.0);
                assert!((assignee.height() - label.height()).abs() < 1.0);
                assert!(
                    label.right() <= size.x && label.bottom() < size.y - 50.0,
                    "{label:?} in {size:?}"
                );
            }
        }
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
        for control in [
            "issue_description_preview",
            "issue_description_write",
            "issue_description_preview",
        ] {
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
        save_dialog(&mut app, &ctx);
        assert_eq!(
            app.repo.load().unwrap().unwrap().issues[0].description,
            source
        );
        app.new_issue(Status::Backlog);
        assert!(!app.picture_editor.markdown_preview);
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
                "issue_label_picker",
                "issue_cycle",
                "issue_estimate",
                "issue_project",
                "issue_header_project",
            ] {
                if !is_new && ["issue_project", "issue_header_project"].contains(&control) {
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
                for input in [
                    "issue_assignee",
                    "issue_label",
                    "issue_new_cycle",
                    "issue_custom_estimate",
                ] {
                    assert!(
                        ctx.read_response(Id::new(input)).is_none(),
                        "unexpected text entry: {input}"
                    );
                }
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
    fn cycle_and_estimate_dropdowns_save_selected_and_cleared_values() {
        let (mut app, ctx, dir) = fixture("cycle_estimate_dropdowns");
        let count = app.state.issues.len();
        app.new_issue(Status::Backlog);
        if let Some(Dialog::Issue { draft, .. }) = &mut app.dialog {
            draft.title = "Plan the launch".into();
        }
        click_control(&mut app, &ctx, Id::new("issue_cycle"));
        click_control(
            &mut app,
            &ctx,
            Id::new(("issue_cycle_choice", "Cycle 14 · Active")),
        );
        click_control(&mut app, &ctx, Id::new("issue_estimate"));
        for value in [0_u32, 1, 2, 3, 5, 8, 13] {
            assert!(
                ctx.read_response(Id::new(("issue_estimate_choice", value)))
                    .is_some()
            );
        }
        assert!(
            ctx.read_response(Id::new(("issue_estimate_choice", 21_u32)))
                .is_none()
        );
        assert!(
            ctx.read_response(Id::new("issue_custom_estimate"))
                .is_none()
        );
        click_control(&mut app, &ctx, Id::new(("issue_estimate_choice", 8_u32)));
        assert!(
            matches!(&app.dialog, Some(Dialog::Issue { draft, .. }) if draft.cycle == "Cycle 14 · Active" && draft.estimate == 8)
        );
        assert_eq!(app.repo.load().unwrap().unwrap().issues.len(), count);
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
        assert_eq!(saved.cycle, "Cycle 14 · Active");
        assert_eq!(saved.estimate, 8);
        app.show_dialog(Dialog::Issue {
            draft: saved,
            is_new: false,
            confirm_delete: false,
        });
        click_control(&mut app, &ctx, Id::new("issue_cycle"));
        click_control(&mut app, &ctx, Id::new("issue_no_cycle"));
        click_control(&mut app, &ctx, Id::new("issue_estimate"));
        click_control(&mut app, &ctx, Id::new(("issue_estimate_choice", 0_u32)));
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
        assert!(saved.cycle.is_empty());
        assert_eq!(saved.estimate, 0);
        app.new_issue(Status::Backlog);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn standalone_label_badge_opens_its_picker() {
        let (mut app, ctx, dir) = fixture("label_badge");
        app.new_issue(Status::Backlog);
        for _ in 0..8 {
            frame(&mut app, &ctx, vec![]);
        }
        let pos = ctx
            .read_response(Id::new("issue_label_picker"))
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
        assert!(egui::Popup::is_any_open(&ctx));
        assert!(ctx.read_response(Id::new("issue_label")).is_none());
        assert!(matches!(
            app.dialog,
            Some(Dialog::Issue { is_new: true, .. })
        ));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn long_project_and_label_badges_stay_inside_their_modal_columns() {
        let (mut app, ctx, dir) = fixture("long_badges");
        app.state.projects[0].name = "Platform infrastructure and developer experience ".repeat(6);
        for size in [Vec2::new(1000.0, 600.0), Vec2::new(1480.0, 940.0)] {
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
                    header.width() <= 220.0 && header.left() >= title.left() - 8.0,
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
                        badge.right() <= size.x && badge.height() <= 26.0,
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
        assert!(ctx.read_response(Id::new("issue_description")).is_some());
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
        for _ in 0..4 {
            draft.pictures.push(
                tackle::pictures::Picture::from_rgba(2, 1, &[255, 0, 0, 255, 0, 255, 0, 255])
                    .unwrap(),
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
        assert!(rects[3].top() > rects[0].bottom());
        assert!((rects[3].left() - rects[0].left()).abs() < 1.0);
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
            3
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn settings_delete_requires_confirmation_keeps_backup_and_selects_remaining_workspace() {
        let (mut app, ctx, dir) = fixture("settings_delete");
        let deleting = app.teamspace;
        let name = app.state.teamspaces[0].name.clone();
        let keep = app.state.add_teamspace("Keep this workspace").unwrap();
        let project = app.state.add_project(keep, "Keep", "KEEP", "", 0).unwrap();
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
        let backups: Vec<_> = std::fs::read_dir(dir.join("backups"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        assert_eq!(backups.len(), 1);
        assert_eq!(std::fs::read(&backups[0]).unwrap(), before);
        assert_eq!(app.repo.load().unwrap().unwrap().teamspaces.len(), 1);
        assert!(app.delete_workspace(keep, "Keep this workspace").is_ok());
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
        let (mut app, _ctx, dir) = fixture("settings_failure");
        let before = serde_json::to_value(&app.state).unwrap();
        let bytes = std::fs::read(&app.repo.path).unwrap();
        let id = app.teamspace;
        let name = app.state.teamspaces[0].name.clone();
        std::fs::write(dir.join("backups"), b"occupied").unwrap();
        assert!(app.delete_workspace(id, &name).is_err());
        assert_eq!(serde_json::to_value(&app.state).unwrap(), before);
        assert_eq!(std::fs::read(&app.repo.path).unwrap(), bytes);
        std::fs::remove_file(dir.join("backups")).unwrap();
        std::fs::create_dir(app.repo.path.with_extension("json.tmp")).unwrap();
        assert!(app.delete_workspace(id, &name).is_err());
        assert_eq!(serde_json::to_value(&app.state).unwrap(), before);
        assert_eq!(std::fs::read(&app.repo.path).unwrap(), bytes);
        std::fs::remove_dir(app.repo.path.with_extension("json.tmp")).unwrap();
        let mut changed = app.state.clone();
        changed.add_teamspace("Changed elsewhere").unwrap();
        app.repo.save(&changed).unwrap();
        assert!(
            app.delete_workspace(id, &name)
                .unwrap_err()
                .contains("another app instance")
        );
        assert_eq!(serde_json::to_value(&app.state).unwrap(), before);
        assert_eq!(app.repo.load().unwrap().unwrap().teamspaces.len(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn teamspace_editor_focuses_name_and_keeps_validation_in_the_dialog() {
        let (mut app, ctx, dir) = fixture("teamspace_validation");
        let count = app.state.teamspaces.len();
        app.show_dialog(Dialog::Teamspace {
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
        let second = app
            .state
            .add_teamspace("A second workspace with a long name")
            .unwrap();
        let project = app
            .state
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
        app.state.move_issue(id, Status::InReview, None).unwrap();
        let now = chrono::Utc::now().timestamp();
        let old = app
            .state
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
        let other = app.state.add_teamspace("Another workspace").unwrap();
        let other_project = app
            .state
            .add_project(other, "Other", "OTHER", "", 0)
            .unwrap();
        let mut issue = app.state.issues[0].clone();
        issue.project_id = other_project;
        issue.status = Status::InProgress;
        let foreign = app.state.add_issue(issue).unwrap();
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
        app.state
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
        app.state.move_issue(id, Status::InProgress, None).unwrap();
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
        app.only_mine = true;
        app.priority = Some(Priority::High);
        assert_eq!(app.filtered_issues().len(), 1);
        app.select_project(None);
        assert_eq!(app.filtered_issues().len(), 11);
        app.teamspace = app.state.add_teamspace("Another team").unwrap();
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
        let input = Id::new(("subtask_input", id));
        ctx.memory_mut(|m| m.request_focus(input));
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
            let before = serde_json::to_value(&app.state).unwrap();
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
            assert_eq!(serde_json::to_value(&app.state).unwrap(), before);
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
}
