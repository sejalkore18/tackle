#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Frame, Id, Layout, Margin, RichText,
    Stroke, Vec2,
};
mod board;
mod description_images;
mod design;
mod issue_editor;
mod project_editor;
mod settings;
mod teamspace_editor;
mod workspace_switcher;
use design::{Icon, icon, icon_button, mix, pill};

use tackle::{
    model::{Issue, Priority, Status, Workspace},
    storage::Repository,
};

const BG: Color32 = Color32::from_rgb(18, 19, 24);
const SIDEBAR: Color32 = Color32::from_rgb(23, 24, 30);
const CARD: Color32 = Color32::from_rgb(29, 31, 39);
const BORDER: Color32 = Color32::from_rgb(42, 44, 54);
const TEXT: Color32 = Color32::from_rgb(231, 232, 240);
const MUTED: Color32 = Color32::from_rgb(133, 138, 157);
const ACCENT: Color32 = Color32::from_rgb(153, 143, 255);
const COLORS: [Color32; 6] = [
    ACCENT,
    Color32::from_rgb(98, 188, 167),
    Color32::from_rgb(231, 170, 103),
    Color32::from_rgb(113, 167, 230),
    Color32::from_rgb(216, 134, 181),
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
    dialog: Option<Dialog>,
    dialog_error: String,
    error: String,
    focus_search: bool,
    board_state: board::State,
    picture_editor: description_images::Editor,
    settings_message: String,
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
            dialog: None,
            dialog_error: String::new(),
            error,
            focus_search: false,
            board_state: board::State::default(),
            picture_editor: description_images::Editor::new(&cc.egui_ctx),
            settings_message: String::new(),
            #[cfg(feature = "snapshots")]
            snapshot_frames: 0,
        };
        #[cfg(feature = "snapshots")]
        let app = {
            let mut app = app;
            match std::env::var("TACKLE_SNAPSHOT_SCENE").as_deref() {
                Ok("issue") => app.show_dialog(Dialog::Issue {
                    draft: app.state.issues[0].clone(),
                    is_new: false,
                    confirm_delete: false,
                }),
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
                Ok("new-issue") => app.new_issue(Status::Backlog),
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
                Ok("list") => app.view = View::List,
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
                    label: String::new(),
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
            .exact_width(216.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(SIDEBAR)
                    .inner_margin(Margin::symmetric(12, 18))
                    .stroke(Stroke::new(1.0_f32, BORDER)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(5.0);
                    logo(ui, 23.0);
                    ui.add_space(4.0);
                    ui.label(RichText::new("Tackle").size(17.0).strong());
                });
                ui.add_space(21.0);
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
                ui.add_space(20.0);
                ui.label(RichText::new("  Workspace").size(10.0).color(MUTED));
                ui.add_space(5.0);
                if nav(ui, "today", "Today", self.view == View::Today, None) {
                    self.open_today();
                }
                if nav(
                    ui,
                    "issues",
                    "All issues",
                    self.project.is_none() && matches!(self.view, View::Board | View::List),
                    None,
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
                ui.add_space(20.0);
                ui.horizontal(|ui| {
                    ui.add_space(5.0);
                    ui.label(RichText::new("Projects").size(10.0).color(MUTED));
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
                let current_teamspace = self.teamspace;
                egui::ScrollArea::vertical()
                    .id_salt("sidebar_projects")
                    .max_height((ui.available_height() - 138.0).max(45.0))
                    .show(ui, |ui| {
                        for p in self
                            .state
                            .projects
                            .clone()
                            .iter()
                            .filter(|p| p.teamspace_id == current_teamspace)
                        {
                            let count = self
                                .state
                                .issues
                                .iter()
                                .filter(|i| i.project_id == p.id && i.status != Status::Done)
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
                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    ui.horizontal(|ui| {
                        avatar(ui, "You", 28.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 3.0;
                            ui.label(RichText::new("Personal workspace").size(10.5));
                            ui.label(RichText::new("Saved on this Mac").size(9.0).color(MUTED));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if settings::button(ui, self.view == View::Settings) {
                                self.view = View::Settings;
                                self.settings_message.clear();
                            }
                        });
                    });
                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        pill(ui, "N", MUTED, CARD);
                        ui.label(RichText::new("New issue").size(9.0).color(MUTED));
                        ui.add_space(6.0);
                        pill(ui, "⌘ K", MUTED, CARD);
                        ui.label(RichText::new("Search").size(9.0).color(MUTED));
                    });
                    ui.add_space(10.0);
                });
            });
    }
    fn header(&mut self, ui: &mut egui::Ui) {
        let team = self
            .state
            .teamspaces
            .iter()
            .find(|t| t.id == self.teamspace)
            .map_or("Teamspace", |t| t.name.as_str())
            .to_owned();
        let project = self
            .state
            .projects
            .iter()
            .find(|p| Some(p.id) == self.project)
            .cloned();
        ui.horizontal(|ui| {
            icon(ui, Icon::Projects, MUTED, 13.0);
            ui.label(RichText::new(team).size(10.5).color(MUTED));
            ui.label(
                RichText::new(" / ")
                    .size(11.0)
                    .color(mix(BORDER, TEXT, 0.12)),
            );
            ui.label(
                RichText::new(if self.view == View::Projects {
                    "Projects"
                } else if self.view == View::Today {
                    "Today"
                } else {
                    project.as_ref().map_or("All issues", |p| p.name.as_str())
                })
                .size(10.5),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if primary(
                    ui,
                    if self.view == View::Projects {
                        "+  New project"
                    } else {
                        "+  New issue"
                    },
                )
                .clicked()
                {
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
            });
        });
        ui.add_space(6.0);
        ui.separator();
        if self.view == View::Projects {
            ui.add_space(10.0);
            ui.label(RichText::new("Projects").size(23.0).strong());
            ui.add_space(8.0);
        }
    }
    fn toolbar(&mut self, ui: &mut egui::Ui, count: usize) {
        ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width(), 34.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                if self.view == View::Today {
                    design::tab(ui, Icon::Calendar, "Today", true);
                    ui.label(
                        RichText::new(chrono::Local::now().format("%a, %d %b").to_string())
                            .size(10.0)
                            .color(MUTED),
                    )
                    .on_hover_text("Active issues across this workspace, plus items completed today in your Mac's local timezone.");
                } else {
                    if design::tab(ui, Icon::Board, "Board", self.view == View::Board) {
                        self.view = View::Board;
                    }
                    if design::tab(ui, Icon::List, "List", self.view == View::List) {
                        self.view = View::List;
                    }
                }
                ui.add_space(8.0);
                pill(ui, &format!("{count} issues"), MUTED, CARD);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (search_rect, _) =
                        ui.allocate_exact_size(Vec2::new(180.0, 27.0), egui::Sense::hover());
                    ui.painter().rect_filled(search_rect, 5, SIDEBAR);
                    ui.painter().rect_stroke(
                        search_rect,
                        5,
                        Stroke::new(1.0_f32, BORDER),
                        egui::StrokeKind::Inside,
                    );
                    ui.scope_builder(
                        egui::UiBuilder::new()
                            .max_rect(search_rect.shrink2(Vec2::new(8.0, 4.0)))
                            .layout(Layout::left_to_right(Align::Center)),
                        |ui| {
                            icon(ui, Icon::Search, MUTED, 12.0);
                            let response = ui.add(
                                egui::TextEdit::singleline(&mut self.search)
                                    .id(Id::new("search"))
                                    .font(FontId::proportional(10.5))
                                    .hint_text("Search issues…")
                                    .desired_width(142.0)
                                    .frame(false)
                                    .margin(Vec2::ZERO),
                            );
                            if self.focus_search {
                                response.request_focus();
                                self.focus_search = false;
                            }
                        },
                    );
                    ui.add_space(9.0);
                    ui.menu_button(
                        if self.priority.is_some() || self.only_mine {
                            "Filter · Active"
                        } else {
                            "Filter"
                        },
                        |ui| {
                            ui.set_min_width(170.0);
                            ui.label(RichText::new("PRIORITY").size(9.0).color(MUTED));
                            ui.selectable_value(&mut self.priority, None, "All priorities");
                            for p in Priority::ALL {
                                ui.selectable_value(&mut self.priority, Some(p), p.label());
                            }
                            ui.separator();
                            ui.checkbox(&mut self.only_mine, "Assigned to me");
                            if ui.button("Clear filters").clicked() {
                                self.priority = None;
                                self.only_mine = false;
                                self.search.clear();
                                ui.close();
                            }
                        },
                    );
                });
            },
        );
        ui.separator();
        ui.add_space(8.0);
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
                    draft,
                    is_new: false,
                    confirm_delete: false,
                }),
                board::Action::New(status) => self.new_issue(status),
                board::Action::Move { id, status, before } => {
                    if let Err(error) = self.move_card(id, status, before) {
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
            self.board_state.landed = Some((id, std::time::Instant::now()));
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
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    status_dot(ui, status);
                    ui.label(RichText::new(status.label()).strong().size(12.0));
                    ui.label(
                        RichText::new(format!("{}", group.len()))
                            .color(MUTED)
                            .size(11.0),
                    );
                });
                ui.add_space(8.0);
                for i in group {
                    let (rect, response) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 49.0),
                        egui::Sense::click(),
                    );
                    if response.hovered() {
                        ui.painter().rect_filled(rect, 5, CARD);
                    }
                    ui.scope_builder(
                        egui::UiBuilder::new()
                            .max_rect(rect.shrink2(Vec2::new(12.0, 0.0)))
                            .layout(Layout::left_to_right(Align::Center)),
                        |ui| {
                            design::priority(ui, i.priority);
                            ui.add_space(4.0);
                            let key = self
                                .state
                                .projects
                                .iter()
                                .find(|p| p.id == i.project_id)
                                .map_or("", |p| p.key.as_str());
                            ui.add_sized(
                                [68.0, 20.0],
                                egui::Label::new(
                                    RichText::new(format!("{}-{}", key, i.number))
                                        .size(11.0)
                                        .color(MUTED),
                                ),
                            );
                            ui.label(RichText::new(&i.title).size(13.0));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                avatar(ui, &i.assignee, 23.0);
                                if !i.label.is_empty() {
                                    badge(ui, &i.label);
                                }
                            });
                        },
                    );
                    ui.painter().line_segment(
                        [rect.left_bottom(), rect.right_bottom()],
                        Stroke::new(0.5_f32, BORDER),
                    );
                    if response.clicked() {
                        self.show_dialog(Dialog::Issue {
                            draft: i.clone(),
                            is_new: false,
                            confirm_delete: false,
                        });
                    }
                }
                ui.add_space(18.0);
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
        if projects.is_empty() {
            ui.add_space(45.0);
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new("Make room for something great.")
                        .size(22.0)
                        .strong(),
                );
                ui.add_space(10.0);
                ui.label(
                    RichText::new("Create a project to start organizing your issues.").color(MUTED),
                );
            });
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
                let frame = Frame::new()
                    .fill(CARD)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .corner_radius(9)
                    .inner_margin(17);
                let inner = frame.show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        project_mark(ui, COLORS[p.color % 6], 24.0);
                        ui.add_space(10.0);
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&p.name).strong().size(15.0));
                            ui.add_space(5.0);
                            ui.label(RichText::new(&p.description).color(MUTED).size(12.0));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            icon(ui, Icon::Arrow, MUTED, 15.0);
                            ui.label(RichText::new(&p.key).color(MUTED).size(11.0));
                        });
                    });
                    ui.add_space(14.0);
                    ui.add(
                        egui::ProgressBar::new(if all == 0 {
                            0.0
                        } else {
                            done as f32 / all as f32
                        })
                        .fill(COLORS[p.color % 6])
                        .desired_height(4.0),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!("{done} of {all} issues completed"))
                            .color(MUTED)
                            .size(11.0),
                    );
                });
                if ui
                    .interact(
                        inner.response.rect,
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
        let modal_width = match &dialog {
            Dialog::Issue { .. } => 760.0,
            Dialog::Project { .. } => 660.0,
            Dialog::Teamspace { .. }
            | Dialog::DeleteWorkspace { .. }
            | Dialog::DeleteProject { .. } => 480.0,
        };
        let response = egui::Modal::new(Id::new("editor"))
            .backdrop_color(Color32::from_black_alpha(150))
            .frame(
                Frame::new()
                    .fill(CARD)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .corner_radius(12)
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
        if delete {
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
        self.sidebar(ctx);
        if self.dialog.is_some() || !matches!(self.view, View::Board | View::Today) {
            self.board_state.cancel();
            egui::DragAndDrop::clear_payload(ctx);
        }
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(BG)
                    .inner_margin(Margin::symmetric(24, 15)),
            )
            .show(ctx, |ui| {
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
                    self.projects(ui);
                } else {
                    let issues = self.filtered_issues();
                    self.toolbar(ui, issues.len());
                    if matches!(self.view, View::Board | View::Today) {
                        self.board(ui, &issues);
                    } else {
                        self.list(ui, &issues);
                    }
                }
            });
        self.dialogs(ctx);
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
            if self.snapshot_frames == 12 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            }
            for event in ctx.input(|i| i.events.clone()) {
                if let egui::Event::Screenshot { image, .. } = event {
                    let pixels: Vec<u8> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
                    image::save_buffer(
                        &path,
                        &pixels,
                        image.size[0] as u32,
                        image.size[1] as u32,
                        image::ColorType::Rgba8,
                    )
                    .expect("save renderer snapshot");
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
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
            if std::env::var("TACKLE_SNAPSHOT_SCENE").as_deref() == Ok("workspace") {
                if let Some(row) = ctx.read_response(Id::new("workspace_switch")) {
                    let pos = row.rect.center();
                    if self.snapshot_frames == 3 || self.snapshot_frames == 4 {
                        input.events.push(egui::Event::PointerMoved(pos));
                        input.events.push(egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed: self.snapshot_frames == 3,
                            modifiers: egui::Modifiers::NONE,
                        });
                    }
                }
                return;
            }
            if std::env::var("TACKLE_SNAPSHOT_SCENE").as_deref() != Ok("drag") {
                return;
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
        self.render(ctx);
    }
}

fn configure(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "Inter".into(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/Inter.ttf")).into(),
    );
    fonts
        .families
        .get_mut(&egui::FontFamily::Proportional)
        .unwrap()
        .insert(0, "Inter".into());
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
    style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(48, 47, 64);
    style.visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(48, 47, 64);
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(86, 80, 122));
    style.visuals.widgets.active.bg_fill = Color32::from_rgb(64, 57, 99);
    style.visuals.widgets.active.weak_bg_fill = Color32::from_rgb(64, 57, 99);
    style.visuals.widgets.inactive.corner_radius = CornerRadius::same(5);
    style.visuals.widgets.hovered.corner_radius = CornerRadius::same(5);
    style.visuals.widgets.active.corner_radius = CornerRadius::same(5);
    style.spacing.item_spacing = Vec2::new(7.0, 5.0);
    style.spacing.button_padding = Vec2::new(10.0, 6.0);
    style.spacing.interact_size.y = 25.0;
    style.spacing.text_edit_width = 220.0;
    style
        .text_styles
        .insert(egui::TextStyle::Body, FontId::proportional(12.0));
    style
        .text_styles
        .insert(egui::TextStyle::Button, FontId::proportional(11.0));
    ctx.set_style(style);
}
fn primary(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .size(12.0)
                .color(Color32::from_rgb(20, 17, 38))
                .strong(),
        )
        .fill(ACCENT)
        .stroke(Stroke::NONE)
        .corner_radius(6)
        .min_size(Vec2::new(0.0, 30.0)),
    )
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
                mix(SIDEBAR, ACCENT, 0.10)
            } else {
                CARD
            },
        );
    }
    if selected {
        ui.painter().rect_filled(
            egui::Rect::from_min_size(rect.left_top() + Vec2::new(0.0, 9.0), Vec2::new(2.0, 14.0)),
            1,
            ACCENT,
        );
    }
    let icon_rect =
        egui::Rect::from_center_size(rect.left_center() + Vec2::new(15.0, 0.0), Vec2::splat(13.0));
    if let Some((color, _)) = project {
        ui.painter()
            .rect_filled(icon_rect.shrink(2.0), 3, mix(SIDEBAR, color, 0.30));
        ui.painter().rect_stroke(
            icon_rect.shrink(2.0),
            3,
            Stroke::new(1.0_f32, color),
            egui::StrokeKind::Inside,
        );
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
        FontId::proportional(11.0),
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
            FontId::proportional(9.0),
            MUTED,
        );
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}
fn project_mark(ui: &mut egui::Ui, color: Color32, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect.shrink(2.0), 5, color.gamma_multiply(0.18));
    ui.painter().rect_stroke(
        rect.shrink(2.0),
        5,
        Stroke::new(1.0_f32, color),
        egui::StrokeKind::Inside,
    );
    ui.painter().rect_filled(rect.shrink(7.0), 2, color);
}
fn logo(ui: &mut egui::Ui, size: f32) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    ui.painter().rect_filled(r, 7, ACCENT);
    let c = r.center();
    ui.painter().line_segment(
        [c + Vec2::new(-6.0, -3.0), c + Vec2::new(6.0, -3.0)],
        Stroke::new(2.5_f32, BG),
    );
    ui.painter().line_segment(
        [c + Vec2::new(0.0, -3.0), c + Vec2::new(0.0, 7.0)],
        Stroke::new(2.5_f32, BG),
    );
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
        let index = name
            .bytes()
            .fold(0usize, |sum, b| sum.wrapping_add(b as usize))
            % 6;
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
            FontId::proportional(size * 0.4),
            mix(color, TEXT, 0.25),
        );
    }
    response.on_hover_text(if name.is_empty() { "Unassigned" } else { name });
}
fn status_color(status: Status) -> Color32 {
    match status {
        Status::Backlog => MUTED,
        Status::InProgress => Color32::from_rgb(230, 187, 102),
        Status::InReview => ACCENT,
        Status::Done => COLORS[1],
    }
}
fn status_dot(ui: &mut egui::Ui, status: Status) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(15.0), egui::Sense::hover());
    let c = r.center();
    ui.painter()
        .circle_stroke(c, 5.0, Stroke::new(1.5_f32, status_color(status)));
    if status == Status::Done {
        ui.painter().line_segment(
            [c + Vec2::new(-2.5, 0.0), c + Vec2::new(-0.5, 2.0)],
            Stroke::new(1.0_f32, status_color(status)),
        );
        ui.painter().line_segment(
            [c + Vec2::new(-0.5, 2.0), c + Vec2::new(3.0, -2.0)],
            Stroke::new(1.0_f32, status_color(status)),
        );
    } else if matches!(status, Status::InProgress | Status::InReview) {
        ui.painter().circle_filled(c, 2.5, status_color(status));
    }
}
fn priority_color(p: Priority) -> Color32 {
    match p {
        Priority::Urgent => Color32::from_rgb(237, 120, 125),
        Priority::High => Color32::from_rgb(222, 174, 115),
        _ => MUTED,
    }
}
fn badge(ui: &mut egui::Ui, text: &str) {
    let color = match text {
        "Design" => COLORS[4],
        "Bug" => Color32::LIGHT_RED,
        "Feature" => COLORS[0],
        "Improvement" => COLORS[1],
        _ => COLORS[3],
    };
    pill(ui, text, mix(color, TEXT, 0.18), mix(CARD, color, 0.11));
}
fn issue_card(ui: &mut egui::Ui, issue: &Issue, key: &str, width: f32) -> egui::Response {
    issue_card_with_id(
        ui,
        issue,
        key,
        width,
        Id::new(("issue_click", issue.id)),
        false,
    )
}
fn issue_card_with_id(
    ui: &mut egui::Ui,
    issue: &Issue,
    key: &str,
    width: f32,
    id: Id,
    lifted: bool,
) -> egui::Response {
    let hovered = ui.ctx().read_response(id).is_some_and(|r| r.hovered());
    let inner = Frame::new()
        .fill(if hovered {
            mix(CARD, TEXT, 0.025)
        } else {
            CARD
        })
        .stroke(Stroke::new(
            1.0_f32,
            if lifted {
                ACCENT
            } else if hovered {
                mix(BORDER, ACCENT, 0.35)
            } else {
                mix(BORDER, TEXT, 0.025)
            },
        ))
        .corner_radius(8)
        .inner_margin(12)
        .shadow(egui::epaint::Shadow {
            offset: if lifted { [0, 8] } else { [0, 2] },
            blur: if lifted { 24 } else { 6 },
            spread: 0,
            color: Color32::from_black_alpha(if lifted { 95 } else { 20 }),
        })
        .show(ui, |ui| {
            ui.set_width(width - 24.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{key}-{}", issue.number))
                        .size(10.0)
                        .color(MUTED),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    design::priority(ui, issue.priority);
                });
            });
            ui.add_space(3.0);
            ui.allocate_ui_with_layout(
                Vec2::new(width - 24.0, 34.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.add(
                        egui::Label::new(RichText::new(&issue.title).size(12.0).color(
                            if issue.status == Status::Done {
                                mix(TEXT, MUTED, 0.3)
                            } else {
                                TEXT
                            },
                        ))
                        .wrap(),
                    );
                },
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if !issue.label.is_empty() {
                    badge(ui, &issue.label);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    avatar(ui, &issue.assignee, 21.0);
                });
            });
        });
    ui.interact(inner.response.rect, id, egui::Sense::click_and_drag())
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
            .with_inner_size([1240.0, 680.0])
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
            dialog: None,
            dialog_error: String::new(),
            error: String::new(),
            focus_search: false,
            board_state: board::State::default(),
            picture_editor: description_images::Editor::default(),
            settings_message: String::new(),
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
    fn kanban_cards_stack_vertically_in_distinct_columns_and_open_on_click() {
        let (mut app, ctx, dir) = fixture("layout");
        frame(&mut app, &ctx, vec![]);
        frame(&mut app, &ctx, vec![]);
        let search = ctx.read_response(Id::new("search")).unwrap().rect;
        assert!(
            search.width() < 180.0 && search.right() > 1400.0,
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
                let assignee = ctx.read_response(Id::new("issue_assignee")).unwrap().rect;
                let label = ctx.read_response(Id::new("issue_label")).unwrap().rect;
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
}
