use super::{
    Issue, Priority, Status, Workspace, avatar,
    design::{self, Icon, icon, icon_button},
    issue_date, keyboard, mix, primary, status_dot,
};
use eframe::egui::{self, Align, FontId, Frame, Id, Layout, Margin, RichText, Stroke, Vec2};
use tackle::model::{AI_ASSIGNEE, assignee_label};

#[derive(Default)]
pub struct Actions {
    pub close: bool,
    pub save: bool,
    pub delete: bool,
    pub navigate: Option<i32>,
}

pub struct IssueEditor<'a> {
    pub workspace: &'a Workspace,
    pub teamspace: u64,
    pub username: &'a str,
    pub collaborators: &'a super::collaborators::Form,
    pub draft: &'a mut Issue,
    pub is_new: bool,
    pub confirm_delete: &'a mut bool,
    pub error: &'a str,
    pub images: &'a mut super::description_images::Editor,
}

impl IssueEditor<'_> {
    pub fn show(self, ui: &mut egui::Ui) -> Actions {
        let colors = crate::theme::palette(ui.ctx());
        let mut actions = Actions::default();
        let width = ui.available_width();
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let project = self
            .workspace
            .projects
            .iter()
            .find(|p| p.id == self.draft.project_id);
        let key = if self.is_new {
            "New issue".into()
        } else {
            format!(
                "{}-{}",
                project.map_or("", |p| p.key.as_str()),
                self.draft.number
            )
        };
        Frame::new()
            .fill(colors.header)
            .inner_margin(Margin::symmetric(20, 10))
            .show(ui, |ui| {
                ui.set_width(width - 40.0);
                ui.spacing_mut().interact_size.y = 14.0;
                ui.horizontal(|ui| {
                    let project_name = project.map_or("Project", |p| p.name.as_str());
                    let project_color =
                        project.map_or(colors.accent, |p| colors.categories[p.color % 6]);
                    let project_badge = project_badge(
                        ui,
                        "issue_header_project",
                        project_name,
                        project_color,
                        220.0,
                        self.is_new,
                    );
                    if self.is_new {
                        keyboard::property_menu(ui, &project_badge, 240.0, |ui| {
                            design::dropdown_heading(ui, "PROJECT");
                            for project in self
                                .workspace
                                .projects
                                .iter()
                                .filter(|project| project.teamspace_id == self.teamspace)
                            {
                                if keyboard::menu_value(
                                    ui,
                                    &mut self.draft.project_id,
                                    project.id,
                                    &project.name,
                                )
                                .clicked()
                                {
                                    ui.close();
                                }
                            }
                        });
                    }
                    ui.add_space(9.0);
                    ui.label(RichText::new("/").color(colors.subtle));
                    ui.add_space(9.0);
                    let copy = identifier_badge(ui, &key);
                    if copy.on_hover_text("Copy issue identifier").clicked() {
                        ui.ctx().copy_text(key);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, Icon::Close, "Close · Escape").clicked() {
                            actions.close = true;
                        }
                        design::mono_pill(ui, "Esc", colors.muted);
                        ui.add_space(10.0);
                        let (r, _) =
                            ui.allocate_exact_size(Vec2::splat(25.0), egui::Sense::hover());
                        design::star(
                            ui.painter(),
                            r.shrink(5.0),
                            if self.draft.starred {
                                colors.categories[2]
                            } else {
                                colors.subtle
                            },
                            self.draft.starred,
                        );
                        let response = ui.interact(r, Id::new("issue_star"), egui::Sense::click());
                        keyboard::focus(ui, &response);
                        if response.on_hover_text("Star issue").clicked() {
                            self.draft.starred = !self.draft.starred;
                        }
                        if !self.is_new {
                            if icon_button(ui, Icon::ChevronDown, "Save and open next issue")
                                .clicked()
                            {
                                actions.navigate = Some(1);
                            }
                            if icon_button(ui, Icon::ChevronUp, "Save and open previous issue")
                                .clicked()
                            {
                                actions.navigate = Some(-1);
                            }
                        }
                    });
                });
            });
        rule(ui);
        let error_height = if self.error.is_empty() { 0.0 } else { 134.0 };
        let body_height =
            (ui.ctx().content_rect().height() - 160.0 - error_height).clamp(280.0, 576.0);
        let left = width - (width / 3.0).min(300.0);
        ui.horizontal_top(|ui| {
            Frame::new().inner_margin(24).show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width(left - 49.0);
                    egui::ScrollArea::vertical()
                        .id_salt("issue_main_scroll")
                        .max_height(body_height - 48.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(7.0, 6.0);
                            let response = ui.add(
                                egui::TextEdit::singleline(&mut self.draft.title)
                                    .id(Id::new("issue_title"))
                                    .font(design::semibold(20.0))
                                    .desired_width(ui.available_width())
                                    .hint_text(
                                        RichText::new("Give your issue a clear title...")
                                            .color(colors.subtle),
                                    )
                                    .frame(false)
                                    .margin(Vec2::new(0.0, 2.0)),
                            );
                            if response.has_focus() {
                                design::hairline(
                                    ui.painter(),
                                    response.rect.left_bottom(),
                                    response.rect.right_bottom(),
                                );
                            }
                            ui.add_space(22.0);
                            ui.horizontal(|ui| {
                                icon(ui, Icon::List, colors.subtle, 13.0);
                                ui.label(
                                    RichText::new("Description").size(11.5).color(colors.muted),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(96.0, 23.0),
                                        Layout::left_to_right(Align::Center),
                                        |ui| {
                                            self.images.mode_switch(ui);
                                        },
                                    );
                                });
                            });
                            ui.add_space(6.0);
                            ui.spacing_mut().item_spacing.y = 0.0;
                            let formatted = super::description_toolbar::show(
                                ui,
                                &mut self.draft.description,
                                self.images,
                            );
                            self.images.description(ui, self.draft);
                            if formatted {
                                ui.memory_mut(|memory| {
                                    memory.request_focus(Id::new("issue_description"))
                                });
                            }
                            Frame::new()
                                .fill(mix(colors.bg, colors.text, 0.01))
                                .stroke(Stroke::new(1.0_f32, colors.border))
                                .corner_radius(egui::CornerRadius {
                                    nw: 0,
                                    ne: 0,
                                    sw: 12,
                                    se: 12,
                                })
                                .inner_margin(Margin::symmetric(13, 7))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.spacing_mut().interact_size.y = 12.0;
                                    ui.horizontal(|ui| {
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                ui.label(
                                                    RichText::new("Markdown supported")
                                                        .monospace()
                                                        .size(9.5)
                                                        .color(colors.subtle),
                                                );
                                            },
                                        );
                                    });
                                });
                            ui.spacing_mut().item_spacing.y = 6.0;
                            ui.add_space(17.0);
                            subtask_section(ui, self.draft);
                            ui.add_space(14.0);
                            ui.separator();
                            ui.add_space(12.0);
                            ui.horizontal(|ui| {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(
                                        RichText::new(if self.is_new {
                                            chrono::Local::now().format("%d %b %Y").to_string()
                                        } else {
                                            issue_date(self.draft)
                                        })
                                        .monospace()
                                        .size(10.5)
                                        .color(colors.subtle),
                                    );
                                });
                            });
                        });
                });
            });
            Frame::new()
                .fill(colors.header)
                .inner_margin(24)
                .show(ui, |ui| {
                    let has_error = !self.error.is_empty();
                    let mut contents = |ui: &mut egui::Ui| {
                        ui.vertical(|ui| {
                            ui.set_width(width - left - 49.0);
                            ui.set_min_height(body_height - 48.0);
                            ui.spacing_mut().item_spacing = Vec2::new(7.0, 0.0);
                            let inspector_start = ui.cursor().min.y;
                            ui.label(
                                RichText::new("PROPERTIES")
                                    .extra_letter_spacing(1.0)
                                    .monospace()
                                    .size(10.0)
                                    .color(colors.subtle),
                            );
                            ui.add_space(18.0);
                            let status = self.draft.status;
                            property(ui, "Status", |ui| {
                                picker(
                                    ui,
                                    "status",
                                    92.0,
                                    |ui| {
                                        status_dot(ui, status);
                                        ui.add(egui::Label::new(status.label()).truncate());
                                    },
                                    |ui| {
                                        for status in Status::ALL {
                                            if keyboard::menu_value(
                                                ui,
                                                &mut self.draft.status,
                                                status,
                                                status.label(),
                                            )
                                            .clicked()
                                            {
                                                ui.close();
                                            }
                                        }
                                    },
                                );
                            });
                            ui.add_space(12.0);
                            let priority = self.draft.priority;
                            property(ui, "Priority", |ui| {
                                picker(
                                    ui,
                                    "priority",
                                    92.0,
                                    |ui| {
                                        design::priority(ui, priority);
                                        ui.add(egui::Label::new(priority.label()).truncate());
                                    },
                                    |ui| {
                                        for priority in Priority::ALL {
                                            if keyboard::menu_value(
                                                ui,
                                                &mut self.draft.priority,
                                                priority,
                                                priority.label(),
                                            )
                                            .clicked()
                                            {
                                                ui.close();
                                            }
                                        }
                                    },
                                );
                            });
                            ui.add_space(12.0);
                            let assignee = self.draft.assignee.clone();
                            property(ui, "Assignee", |ui| {
                                let label = assignee_label(&assignee);
                                let width = if assignee.is_empty() {
                                    128.0
                                } else {
                                    ui.painter()
                                        .layout_no_wrap(
                                            label.into(),
                                            FontId::proportional(13.0),
                                            colors.text,
                                        )
                                        .size()
                                        .x
                                        + 44.0
                                };
                                picker(
                                    ui,
                                    "issue_assignee_picker",
                                    width,
                                    |ui| {
                                        avatar(ui, &assignee, 19.0);
                                        ui.add(egui::Label::new(label).truncate());
                                    },
                                    |ui| {
                                        assignee_menu(
                                            ui,
                                            &mut self.draft.assignee,
                                            self.username,
                                            self.collaborators,
                                        );
                                    },
                                );
                            });
                            ui.add_space(12.0);
                            let label = self.draft.label.clone();
                            property(ui, "Label", |ui| {
                                let response = label_badge(ui, &label);
                                keyboard::property_menu(ui, &response, 200.0, |ui| {
                                    ui.set_min_width(188.0);
                                    design::dropdown_heading(ui, "LABEL");
                                    for label in
                                        ["Design", "Feature", "Improvement", "Docs", "Bug", ""]
                                    {
                                        if keyboard::menu_value(
                                            ui,
                                            &mut self.draft.label,
                                            label.into(),
                                            if label.is_empty() { "No label" } else { label },
                                        )
                                        .clicked()
                                        {
                                            ui.close();
                                        }
                                    }
                                });
                            });
                            ui.add_space(12.0);
                            property(ui, "Project", |ui| {
                                let name = project.map_or("Project", |p| p.name.as_str());
                                let color = project
                                    .map_or(colors.accent, |p| colors.categories[p.color % 6]);
                                let response = project_badge(
                                    ui,
                                    "issue_project",
                                    name,
                                    color,
                                    ui.available_width(),
                                    self.is_new,
                                );
                                if self.is_new {
                                    keyboard::property_menu(ui, &response, 240.0, |ui| {
                                        design::dropdown_heading(ui, "PROJECT");
                                        for project in
                                            self.workspace.projects.iter().filter(|project| {
                                                project.teamspace_id == self.teamspace
                                            })
                                        {
                                            if keyboard::menu_value(
                                                ui,
                                                &mut self.draft.project_id,
                                                project.id,
                                                &project.name,
                                            )
                                            .clicked()
                                            {
                                                ui.close();
                                            }
                                        }
                                    });
                                }
                            });
                            ui.add_space(
                                (body_height
                                    - 48.0
                                    - (ui.cursor().min.y - inspector_start)
                                    - 124.0)
                                    .max(8.0),
                            );
                            ui.separator();
                            ui.add_space(8.0);
                            let cycle = self.draft.cycle.clone();
                            property(ui, "Cycle", |ui| {
                                value_picker(
                                    ui,
                                    "issue_cycle",
                                    if cycle.is_empty() { "No cycle" } else { &cycle },
                                    cycle.is_empty(),
                                    |ui| {
                                        let no_cycle =
                                            keyboard::menu_label(ui, cycle.is_empty(), "No cycle");
                                        ui.interact(
                                            no_cycle.rect,
                                            Id::new("issue_no_cycle"),
                                            egui::Sense::hover(),
                                        );
                                        if no_cycle.clicked() {
                                            self.draft.cycle.clear();
                                            ui.close();
                                        }
                                        let mut cycles: std::collections::BTreeSet<&str> = self
                                            .workspace
                                            .issues
                                            .iter()
                                            .filter(|issue| {
                                                self.workspace.projects.iter().any(|project| {
                                                    project.id == issue.project_id
                                                        && project.teamspace_id == self.teamspace
                                                })
                                            })
                                            .map(|issue| issue.cycle.as_str())
                                            .filter(|cycle| !cycle.trim().is_empty())
                                            .collect();
                                        if !cycle.is_empty() {
                                            cycles.insert(&cycle);
                                        }
                                        egui::ScrollArea::vertical()
                                            .id_salt("cycle_choices")
                                            .max_height(180.0)
                                            .show(ui, |ui| {
                                                for name in cycles {
                                                    let row = keyboard::menu_label(
                                                        ui,
                                                        cycle == name,
                                                        name,
                                                    );
                                                    ui.interact(
                                                        row.rect,
                                                        Id::new(("issue_cycle_choice", name)),
                                                        egui::Sense::hover(),
                                                    );
                                                    if row.clicked() {
                                                        self.draft.cycle = name.into();
                                                        ui.close();
                                                    }
                                                }
                                            });
                                    },
                                );
                            });
                            ui.add_space(6.0);
                            let estimate = self.draft.estimate;
                            let estimate_text = if estimate == 0 {
                                "No estimate".into()
                            } else {
                                format!("{estimate} {}", if estimate == 1 { "pt" } else { "pts" })
                            };
                            property(ui, "Estimate", |ui| {
                                value_picker(
                                    ui,
                                    "issue_estimate",
                                    &estimate_text,
                                    estimate == 0,
                                    |ui| {
                                        let values = [0_u32, 1, 2, 3, 5, 8, 13];
                                        egui::ScrollArea::vertical()
                                            .id_salt("estimate_choices")
                                            .max_height(240.0)
                                            .show(ui, |ui| {
                                                for value in values {
                                                    let label = if value == 0 {
                                                        "No estimate".into()
                                                    } else {
                                                        format!(
                                                            "{value} {}",
                                                            if value == 1 { "pt" } else { "pts" }
                                                        )
                                                    };
                                                    let row = keyboard::menu_label(
                                                        ui,
                                                        estimate == value,
                                                        label,
                                                    );
                                                    ui.interact(
                                                        row.rect,
                                                        Id::new(("issue_estimate_choice", value)),
                                                        egui::Sense::hover(),
                                                    );
                                                    if row.clicked() {
                                                        self.draft.estimate = value;
                                                        ui.close();
                                                    }
                                                }
                                            });
                                    },
                                );
                            });
                            ui.add_space(6.0);
                            property(ui, "Created at", |ui| {
                                let label = if self.is_new {
                                    "On creation".into()
                                } else {
                                    issue_date(self.draft)
                                };
                                let response = ui.add(
                                    egui::Label::new(
                                        RichText::new(label).monospace().size(10.5).color(
                                            if self.is_new {
                                                colors.subtle
                                            } else {
                                                colors.text
                                            },
                                        ),
                                    )
                                    .selectable(false),
                                );
                                ui.interact(
                                    response.rect,
                                    Id::new("issue_created_at"),
                                    egui::Sense::hover(),
                                )
                                .on_hover_text(if self.is_new {
                                    "Recorded automatically when you create this issue"
                                } else {
                                    "Creation date in your Mac's local timezone"
                                });
                            });
                        });
                    };
                    if has_error {
                        ui.set_width(width - left - 49.0);
                        egui::ScrollArea::vertical()
                            .id_salt("issue_properties_scroll")
                            .max_height(body_height - 48.0)
                            .auto_shrink([false, false])
                            .show(ui, contents);
                    } else {
                        contents(ui);
                    }
                });
        });
        if !self.error.is_empty() {
            Frame::new()
                .inner_margin(Margin::symmetric(20, 10))
                .show(ui, |ui| {
                    ui.set_width(width - 40.0);
                    super::feedback::error(ui, "issue_error", "Couldn’t save issue", self.error);
                });
        }
        rule(ui);
        Frame::new()
            .fill(colors.header)
            .inner_margin(Margin::symmetric(24, 16))
            .show(ui, |ui| {
                ui.set_width(width - 48.0);
                ui.spacing_mut().item_spacing = Vec2::new(9.0, 5.0);
                ui.horizontal(|ui| {
                    if *self.confirm_delete {
                        ui.label(
                            RichText::new("Permanently delete this issue?")
                                .size(11.0)
                                .color(ui.visuals().error_fg_color),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new("Delete issue")
                                        .fill(egui::Color32::from_rgb(170, 65, 77)),
                                )
                                .clicked()
                            {
                                actions.delete = true;
                            }
                            if ui.button("Keep issue").clicked() {
                                *self.confirm_delete = false;
                            }
                        });
                    } else {
                        if self.is_new {
                            design::color_dot(ui, colors.accent, 6.0);
                            ui.label(
                                RichText::new("Local-first • Saved on this Mac")
                                    .size(11.5)
                                    .color(colors.muted),
                            );
                        } else {
                            ui.allocate_ui_with_layout(
                                Vec2::new(105.0, 32.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    icon(ui, Icon::Trash, colors.muted, 13.0);
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("Delete issue")
                                                    .size(11.5)
                                                    .color(colors.muted),
                                            )
                                            .frame(false),
                                        )
                                        .clicked()
                                    {
                                        *self.confirm_delete = true;
                                    }
                                },
                            );
                        }
                        super::issue_prompt::show(ui, self.draft, self.workspace, self.is_new);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if primary(
                                ui,
                                if self.is_new {
                                    "Create issue"
                                } else {
                                    "Save changes"
                                },
                            )
                            .clicked()
                            {
                                actions.save = true;
                            }
                            if ui
                                .add_sized(
                                    [70.0, 32.0],
                                    egui::Button::new(RichText::new("Cancel").size(12.5)),
                                )
                                .clicked()
                            {
                                actions.close = true;
                            }
                            design::mono_pill(ui, "↵", colors.muted);
                            design::mono_pill(ui, "⌘", colors.muted);
                        });
                    }
                });
            });
        actions
    }
}
fn rule(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover());
    design::hairline(ui.painter(), r.left_top(), r.right_top());
}
fn property(ui: &mut egui::Ui, label: &str, contents: impl FnOnce(&mut egui::Ui)) {
    let colors = crate::theme::palette(ui.ctx());
    let (row, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), egui::Sense::hover());
    let caption = egui::Rect::from_min_max(row.min, egui::pos2(row.left() + 70.0, row.bottom()));
    ui.painter().with_clip_rect(caption).text(
        caption.left_center(),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(11.5),
        colors.muted,
    );
    ui.interact(
        caption,
        Id::new(("issue_property_caption", label)),
        egui::Sense::hover(),
    );
    let value = egui::Rect::from_min_max(egui::pos2(caption.right() + 2.0, row.top()), row.max);
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(value)
            .layout(Layout::right_to_left(Align::Center)),
        |ui| {
            ui.set_clip_rect(value.intersect(ui.clip_rect()));
            contents(ui);
        },
    );
    if label == "Label" {
        let mut control = value;
        control.min.x = (control.max.x - 128.0).max(control.min.x);
        ui.interact(
            control,
            Id::new("issue_label_control"),
            egui::Sense::hover(),
        );
    }
}

fn chip_text(
    ui: &egui::Ui,
    text: &str,
    font: FontId,
    color: egui::Color32,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job =
        egui::text::LayoutJob::simple(text.replace('\n', " "), font, color, width.max(1.0));
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    ui.painter().layout_job(job)
}
fn project_badge(
    ui: &mut egui::Ui,
    id: &str,
    name: &str,
    color: egui::Color32,
    max_width: f32,
    clickable: bool,
) -> egui::Response {
    let colors = crate::theme::palette(ui.ctx());
    let font = FontId::proportional(12.0);
    let natural = ui
        .painter()
        .layout_no_wrap(name.replace('\n', " "), font.clone(), colors.text)
        .size()
        .x
        + 34.0;
    let width = natural.min(max_width).min(ui.available_width()).max(24.0);
    let (_, r) = ui.allocate_space(Vec2::new(width, 26.0));
    let response = ui.interact(
        r,
        Id::new(id),
        if clickable {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    ui.painter().rect_filled(
        r,
        6,
        mix(
            colors.bg,
            colors.text,
            if response.hovered() && clickable {
                0.07
            } else {
                0.04
            },
        ),
    );
    ui.painter().rect_stroke(
        r,
        6,
        Stroke::new(1.0_f32, colors.border),
        egui::StrokeKind::Inside,
    );
    let clip = r.shrink2(Vec2::new(8.0, 2.0));
    let painter = ui.painter().with_clip_rect(clip.intersect(ui.clip_rect()));
    painter.rect_filled(
        egui::Rect::from_center_size(r.left_center() + Vec2::new(12.0, 0.0), Vec2::splat(8.0)),
        2,
        color,
    );
    let text = chip_text(ui, name, font, colors.text, r.width() - 32.0);
    painter.galley(
        r.left_center() + Vec2::new(23.0, -text.size().y / 2.0),
        text,
        colors.text,
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            if clickable {
                egui::WidgetType::Button
            } else {
                egui::WidgetType::Label
            },
            true,
            name,
        )
    });
    keyboard::focus(ui, &response);
    let response = response.on_hover_text(name);
    if clickable {
        keyboard::focus(ui, &response);
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}
fn identifier_badge(ui: &mut egui::Ui, key: &str) -> egui::Response {
    let colors = crate::theme::palette(ui.ctx());
    let font = FontId::monospace(11.5);
    let natural = ui
        .painter()
        .layout_no_wrap(key.into(), font.clone(), colors.muted)
        .size()
        .x
        + 36.0;
    let (r, response) =
        ui.allocate_exact_size(Vec2::new(natural.min(180.0), 26.0), egui::Sense::click());
    ui.painter()
        .rect_filled(r, 6, mix(colors.bg, colors.text, 0.03));
    ui.painter().rect_stroke(
        r,
        6,
        Stroke::new(1.0_f32, colors.border),
        egui::StrokeKind::Inside,
    );
    let text = chip_text(ui, key, font, colors.muted, r.width() - 34.0);
    ui.painter().with_clip_rect(r.shrink(4.0)).galley(
        r.left_center() + Vec2::new(8.0, -text.size().y / 2.0),
        text,
        colors.muted,
    );
    design::draw(
        ui.painter(),
        egui::Rect::from_center_size(r.right_center() - Vec2::new(12.0, 0.0), Vec2::splat(12.0)),
        Icon::Copy,
        colors.subtle,
    );
    keyboard::focus(ui, &response);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
fn label_badge(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let colors = crate::theme::palette(ui.ctx());
    let text = if label.is_empty() { "Add label" } else { label };
    let color = if label.is_empty() {
        colors.muted
    } else {
        mix(super::label_color(label, colors), colors.text, 0.2)
    };
    let font = FontId::proportional(11.5);
    let natural = ui
        .painter()
        .layout_no_wrap(text.into(), font.clone(), color)
        .size()
        .x
        + 28.0;
    let (_, r) = ui.allocate_space(Vec2::new(natural.min(ui.available_width()).max(28.0), 23.0));
    let response = ui.interact(r, Id::new("issue_label_picker"), egui::Sense::click());
    let background = mix(
        colors.card,
        color,
        if response.hovered() { 0.15 } else { 0.10 },
    );
    ui.painter().rect_filled(r, 5, background);
    ui.painter().rect_stroke(
        r,
        5,
        Stroke::new(0.7_f32, mix(background, color, 0.24)),
        egui::StrokeKind::Inside,
    );
    let painter = ui
        .painter()
        .with_clip_rect(r.shrink(3.0).intersect(ui.clip_rect()));
    painter.circle_filled(r.left_center() + Vec2::new(10.0, 0.0), 3.0, color);
    let galley = chip_text(ui, text, font, color, r.width() - 26.0);
    painter.galley(
        r.left_center() + Vec2::new(19.0, -galley.size().y / 2.0),
        galley,
        color,
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("Label: {text}"))
    });
    keyboard::focus(ui, &response);
    response
        .on_hover_text(format!("Change label: {text}"))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn assignee_menu(
    ui: &mut egui::Ui,
    current: &mut String,
    username: &str,
    collaborators: &super::collaborators::Form,
) {
    let choices = [""]
        .into_iter()
        .chain(super::collaborators::member_assignees(
            username,
            collaborators.members(),
        ))
        .chain([AI_ASSIGNEE]);
    // The popup starts layout with its previous size. Give the list room to
    // grow when workspace members arrive while the menu is open.
    ui.scope(|ui| {
        ui.set_max_height(260.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            for value in choices {
                let label = assignee_label(value);
                ui.push_id(value, |ui| {
                    let response =
                        ui.add(egui::Button::selectable(current == value, label).truncate());
                    if keyboard::menu_choice(ui, response)
                        .on_hover_text(label)
                        .clicked()
                    {
                        *current = value.into();
                        ui.close();
                    }
                });
            }
        });
    });
    if let Some(status) = collaborators.loading_status() {
        ui.label(
            RichText::new(status)
                .size(11.0)
                .color(crate::theme::palette(ui.ctx()).muted),
        );
    }
}

fn picker(
    ui: &mut egui::Ui,
    id: &str,
    width: f32,
    render: impl FnOnce(&mut egui::Ui),
    menu: impl FnOnce(&mut egui::Ui),
) {
    let colors = crate::theme::palette(ui.ctx());
    let width = width.min(ui.available_width()).max(28.0);
    let (_, r) = ui.allocate_space(Vec2::new(width, 28.0));
    let response = ui.interact(r, Id::new(id), egui::Sense::click());
    if id == "issue_assignee_picker" {
        ui.interact(r, Id::new("issue_assignee_control"), egui::Sense::hover());
    }
    ui.painter().rect_filled(
        r,
        8,
        mix(
            colors.bg,
            colors.text,
            if response.hovered() { 0.07 } else { 0.04 },
        ),
    );
    ui.painter().rect_stroke(
        r,
        8,
        Stroke::new(1.0_f32, mix(colors.border, colors.text, 0.025)),
        egui::StrokeKind::Inside,
    );
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(r.shrink2(Vec2::new(9.0, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
        |ui| {
            ui.set_clip_rect(r.shrink2(Vec2::new(8.0, 1.0)).intersect(ui.clip_rect()));
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.spacing_mut().interact_size.y = 14.0;
            ui.style_mut().interaction.selectable_labels = false;
            render(ui);
        },
    );
    keyboard::property_menu(ui, &response, 200.0, |ui| {
        ui.set_min_width(188.0);
        design::dropdown_heading(
            ui,
            match id {
                "status" => "STATUS",
                "priority" => "PRIORITY",
                "issue_cycle" => "CYCLE",
                "issue_estimate" => "ESTIMATE",
                _ => "ASSIGNEE",
            },
        );
        menu(ui);
    });
    keyboard::focus(ui, &response);
    response.on_hover_cursor(egui::CursorIcon::PointingHand);
}

fn value_picker(
    ui: &mut egui::Ui,
    id: &str,
    text: &str,
    empty: bool,
    menu: impl FnOnce(&mut egui::Ui),
) {
    let colors = crate::theme::palette(ui.ctx());
    picker(
        ui,
        id,
        128.0,
        |ui| {
            let (rect, response) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 18.0), egui::Sense::hover());
            let color = if empty { colors.subtle } else { colors.text };
            let galley = chip_text(
                ui,
                text,
                FontId::proportional(11.5),
                color,
                rect.width() - 20.0,
            );
            ui.painter().galley(
                rect.left_center() - Vec2::new(0.0, galley.size().y / 2.0),
                galley,
                color,
            );
            design::draw(
                ui.painter(),
                egui::Rect::from_center_size(
                    rect.right_center() - Vec2::new(5.0, 0.0),
                    Vec2::splat(10.0),
                ),
                Icon::ChevronDown,
                colors.muted,
            );
            response.on_hover_text(text);
        },
        menu,
    );
}

fn subtask_section(ui: &mut egui::Ui, draft: &mut Issue) {
    let colors = crate::theme::palette(ui.ctx());
    let input_id = Id::new(("subtask_input", draft.id));
    let total = draft.subtasks.len();
    let done = draft.subtasks.iter().filter(|task| task.done).count();
    let width = ui.available_width();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 7.0;
        icon(ui, Icon::List, colors.muted, 13.0);
        ui.label(
            RichText::new("Subtasks")
                .font(design::semibold(12.0))
                .color(colors.text),
        );
        design::mono_pill(
            ui,
            &format!("{done}/{total}"),
            if total > 0 && done == total {
                colors.categories[1]
            } else {
                colors.muted
            },
        );
        if total > 0 {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (track, _) = ui.allocate_exact_size(Vec2::new(64.0, 4.0), egui::Sense::hover());
                ui.painter().rect_filled(track, 2, colors.border);
                if done > 0 {
                    let mut fill = track;
                    fill.max.x = fill.left() + fill.width() * done as f32 / total as f32;
                    ui.painter().rect_filled(
                        fill,
                        2,
                        if done == total {
                            colors.categories[1]
                        } else {
                            colors.accent
                        },
                    );
                }
            });
        }
    });
    ui.add_space(4.0);
    Frame::new()
        .fill(colors.bg)
        .stroke(Stroke::new(1.0_f32, colors.border))
        .corner_radius(10)
        .inner_margin(1)
        .show(ui, |ui| {
            ui.set_width(width - 2.0);
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);
            if draft.subtasks.is_empty() {
                Frame::new()
                    .inner_margin(Margin::symmetric(12, 12))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("No subtasks yet. Add your first step below.")
                                .size(11.5)
                                .color(colors.subtle),
                        );
                    });
            }
            let mut remove = None;
            for (index, task) in draft.subtasks.iter_mut().enumerate() {
                if index > 0 {
                    subtask_divider(ui);
                }
                Frame::new()
                    .inner_margin(Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.spacing_mut().interact_size.y = 20.0;
                            ui.spacing_mut().icon_width = 14.0;
                            ui.spacing_mut().icon_width_inner = 8.0;
                            ui.scope(|ui| {
                                let checked = task.done;
                                let widgets = &mut ui.visuals_mut().widgets;
                                for state in [
                                    &mut widgets.inactive,
                                    &mut widgets.hovered,
                                    &mut widgets.active,
                                ] {
                                    state.corner_radius = egui::CornerRadius::same(3);
                                    state.bg_fill = if checked { colors.accent } else { colors.bg };
                                    state.bg_stroke =
                                        Stroke::new(1.0_f32, if checked { colors.accent } else { colors.subtle });
                                    state.fg_stroke = Stroke::new(1.4_f32, if checked { colors.on_accent } else { colors.text });
                                    state.expansion = 0.0;
                                }
                                ui.checkbox(&mut task.done, "");
                            });
                            let edit_id = Id::new(("subtask_edit", draft.id, index));
                            ui.memory_mut(|memory| memory.interested_in_focus(edit_id, ui.layer_id()));
                            let editing = ui.memory(|memory| memory.has_focus(edit_id));
                            let text_width = (ui.available_width() - 66.0).max(1.0);
                            ui.allocate_ui_with_layout(
                                Vec2::new(text_width, 20.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.set_min_width(text_width);
                                    if editing {
                                        ui.add_sized(
                                            [text_width, 24.0],
                                            egui::TextEdit::singleline(&mut task.text)
                                                .id(edit_id)
                                                .font(FontId::proportional(12.0))
                                                .hint_text(RichText::new("Subtask title").color(colors.subtle))
                                                .margin(Vec2::new(4.0, 3.0)),
                                        );
                                    } else {
                                        let text = RichText::new(if task.text.is_empty() { "Subtask title" } else { &task.text })
                                            .size(12.0)
                                            .color(if task.done || task.text.is_empty() { colors.subtle } else { colors.text });
                                        if ui.add(
                                            egui::Label::new(if task.done { text.strikethrough() } else { text })
                                                .wrap().selectable(false).sense(egui::Sense::click()),
                                        ).on_hover_text("Click to toggle completion · Use the pencil to edit")
                                            .on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
                                        {
                                            task.done = !task.done;
                                        }
                                    }
                                },
                            );
                            let edit = icon_button(ui, Icon::Compose, "Edit subtask · Enter or click elsewhere to finish");
                            ui.interact(edit.rect, Id::new(("subtask_edit_button", draft.id, index)), egui::Sense::hover());
                            if edit.clicked() {
                                use egui::text::{CCursor, CCursorRange};
                                let mut state = egui::TextEdit::load_state(ui.ctx(), edit_id).unwrap_or_default();
                                state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(0), CCursor::new(task.text.chars().count()))));
                                state.store(ui.ctx(), edit_id);
                                ui.memory_mut(|memory| memory.request_focus(edit_id));
                            }
                            if icon_button(ui, Icon::Trash, "Remove subtask").clicked() {
                                remove = Some(index);
                            }
                        });
                    });
            }
            if let Some(index) = remove {
                draft.subtasks.remove(index);
            }
            subtask_divider(ui);
            let mut value = ui
                .ctx()
                .data_mut(|data| data.get_temp::<String>(input_id))
                .unwrap_or_default();
            let mut add = false;
            Frame::new()
                .fill(mix(colors.bg, colors.text, 0.015))
                .inner_margin(Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let input = ui.add_sized(
                            [(ui.available_width() - 52.0).max(1.0), 30.0],
                            egui::TextEdit::singleline(&mut value)
                                .id(input_id)
                                .font(FontId::proportional(12.0))
                                .hint_text(RichText::new("Add a subtask…").color(colors.subtle))
                                .frame(false)
                                .margin(Vec2::new(3.0, 6.0)),
                        );
                        let enabled = !value.trim().is_empty();
                        let button = ui.add_enabled(
                            enabled,
                            egui::Button::new(RichText::new("Add").size(11.5).color(if enabled {
                                egui::Color32::from_rgb(241, 245, 249)
                            } else {
                                colors.subtle
                            }))
                            .fill(if enabled {
                                colors.primary
                            } else {
                                mix(colors.bg, colors.text, 0.04)
                            })
                            .stroke(Stroke::new(
                                1.0_f32,
                                if enabled { colors.primary } else { colors.border },
                            ))
                            .corner_radius(6)
                            .min_size(Vec2::new(44.0, 30.0)),
                        );
                        add = (input.lost_focus()
                            && ui.input(|input| input.key_pressed(egui::Key::Enter)))
                            || button.clicked();
                    });
                });
            if add && !value.trim().is_empty() {
                draft.subtasks.push(tackle::model::Subtask {
                    text: value.trim().into(),
                    done: false,
                });
                value.clear();
                ui.memory_mut(|memory| memory.request_focus(input_id));
            }
            ui.ctx().data_mut(|data| data.insert_temp(input_id, value));
        });
}

fn subtask_divider(ui: &mut egui::Ui) {
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover());
    design::hairline(ui.painter(), rect.left_center(), rect.right_center());
}
