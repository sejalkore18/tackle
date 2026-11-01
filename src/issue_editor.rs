use super::{
    ACCENT, BG, BORDER, COLORS, Issue, MUTED, Priority, SUBTLE, Status, TEXT, Workspace, avatar,
    design::{self, Icon, icon, icon_button},
    issue_date, mix, primary, status_dot,
};
use eframe::egui::{self, Align, FontId, Frame, Id, Layout, Margin, RichText, Stroke, Vec2};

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
    pub draft: &'a mut Issue,
    pub is_new: bool,
    pub confirm_delete: &'a mut bool,
    pub error: &'a str,
    pub images: &'a mut super::description_images::Editor,
}

impl IssueEditor<'_> {
    pub fn show(self, ui: &mut egui::Ui) -> Actions {
        let mut actions = Actions::default();
        let width = ui.available_width();
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let project = self
            .workspace
            .projects
            .iter()
            .find(|p| p.id == self.draft.project_id);
        let team = self
            .workspace
            .teamspaces
            .iter()
            .find(|t| t.id == self.teamspace)
            .map_or("Workspace", |t| t.name.as_str());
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
            .fill(Color::header())
            .inner_margin(Margin::symmetric(20, 10))
            .show(ui, |ui| {
                ui.set_width(width - 40.0);
                ui.spacing_mut().interact_size.y = 14.0;
                ui.horizontal(|ui| {
                    let project_name = project.map_or("Project", |p| p.name.as_str());
                    let project_color = project.map_or(ACCENT, |p| COLORS[p.color % 6]);
                    let project_badge = project_badge(
                        ui,
                        "issue_header_project",
                        project_name,
                        project_color,
                        220.0,
                        self.is_new,
                    );
                    if self.is_new {
                        egui::Popup::menu(&project_badge)
                            .frame(design::dropdown_frame())
                            .style(design::dropdown_style)
                            .width(240.0)
                            .show(|ui| {
                                design::dropdown_heading(ui, "PROJECT");
                                for project in self
                                    .workspace
                                    .projects
                                    .iter()
                                    .filter(|project| project.teamspace_id == self.teamspace)
                                {
                                    if ui
                                        .selectable_value(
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
                    ui.label(RichText::new("/").color(SUBTLE));
                    ui.add_space(9.0);
                    let copy = identifier_badge(ui, &key);
                    if copy.on_hover_text("Copy issue identifier").clicked() {
                        ui.ctx().copy_text(key);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, Icon::Close, "Close · Escape").clicked() {
                            actions.close = true;
                        }
                        design::mono_pill(ui, "Esc", MUTED);
                        ui.add_space(10.0);
                        let (r, response) =
                            ui.allocate_exact_size(Vec2::splat(25.0), egui::Sense::click());
                        design::star(
                            ui.painter(),
                            r.shrink(5.0),
                            if self.draft.starred {
                                COLORS[2]
                            } else {
                                SUBTLE
                            },
                            self.draft.starred,
                        );
                        ui.interact(r, Id::new("issue_star"), egui::Sense::hover());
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
        let body_height = (ui.ctx().content_rect().height() - 160.0).clamp(330.0, 491.0);
        let left = width * 2.0 / 3.0;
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
                                            .color(SUBTLE),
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
                                icon(ui, Icon::List, SUBTLE, 13.0);
                                ui.label(RichText::new("Description").size(11.5).color(MUTED));
                                self.images.mode_switch(ui);
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    Frame::new()
                                        .fill(BG)
                                        .stroke(Stroke::new(1.0_f32, BORDER))
                                        .corner_radius(8)
                                        .inner_margin(2)
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                self.images.paste_button(ui);
                                                for (label, marker) in [
                                                    ("☑", "- [ ] "),
                                                    ("`", "`"),
                                                    ("I", "*"),
                                                    ("B", "**"),
                                                ] {
                                                    if ui
                                                        .add_sized(
                                                            [22.0, 24.0],
                                                            egui::Button::new(
                                                                RichText::new(label)
                                                                    .size(11.0)
                                                                    .color(MUTED),
                                                            )
                                                            .frame(false),
                                                        )
                                                        .clicked()
                                                    {
                                                        self.images.markdown_preview = false;
                                                        format_description(
                                                            ui,
                                                            &mut self.draft.description,
                                                            marker,
                                                        );
                                                    }
                                                }
                                            });
                                        });
                                });
                            });
                            ui.spacing_mut().item_spacing.y = 0.0;
                            self.images.description(ui, self.draft);
                            Frame::new()
                                .fill(mix(BG, TEXT, 0.01))
                                .stroke(Stroke::new(1.0_f32, BORDER))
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
                                        design::color_dot(ui, COLORS[1], 5.0);
                                        ui.label(
                                            RichText::new("Local draft • Saved with issue")
                                                .size(10.5)
                                                .color(SUBTLE),
                                        );
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                ui.label(
                                                    RichText::new("Markdown supported")
                                                        .monospace()
                                                        .size(9.5)
                                                        .color(SUBTLE),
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
                                avatar(ui, "You", 16.0);
                                ui.label(
                                    RichText::new(format!("Created in {team} local vault"))
                                        .size(11.0)
                                        .color(SUBTLE),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(
                                        RichText::new(if self.is_new {
                                            chrono::Local::now().format("%d %b %Y").to_string()
                                        } else {
                                            issue_date(self.draft)
                                        })
                                        .monospace()
                                        .size(10.5)
                                        .color(SUBTLE),
                                    );
                                });
                            });
                        });
                });
            });
            Frame::new()
                .fill(Color::header())
                .inner_margin(24)
                .show(ui, |ui| {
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
                                .color(SUBTLE),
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
                                        if ui
                                            .selectable_value(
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
                        ui.add_space(16.0);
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
                                        if ui
                                            .selectable_value(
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
                        ui.add_space(16.0);
                        let assignee = self.draft.assignee.clone();
                        property(ui, "Assignee", |ui| {
                            picker(
                                ui,
                                "issue_assignee_picker",
                                128.0,
                                |ui| {
                                    avatar(ui, &assignee, 19.0);
                                    ui.add(
                                        egui::Label::new(if assignee.is_empty() {
                                            "Unassigned"
                                        } else {
                                            &assignee
                                        })
                                        .truncate(),
                                    );
                                },
                                |ui| {
                                    for name in ["", "You", "Alex", "Sam"] {
                                        if ui
                                            .selectable_value(
                                                &mut self.draft.assignee,
                                                name.into(),
                                                if name.is_empty() { "Unassigned" } else { name },
                                            )
                                            .clicked()
                                        {
                                            ui.close();
                                        }
                                    }
                                },
                            );
                        });
                        ui.add_space(16.0);
                        let label = self.draft.label.clone();
                        property(ui, "Label", |ui| {
                            let response = label_badge(ui, &label);
                            egui::Popup::menu(&response)
                                .frame(design::dropdown_frame())
                                .style(design::dropdown_style)
                                .width(200.0)
                                .show(|ui| {
                                    ui.set_min_width(188.0);
                                    design::dropdown_heading(ui, "LABEL");
                                    for label in
                                        ["Design", "Feature", "Improvement", "Docs", "Bug", ""]
                                    {
                                        if ui
                                            .selectable_value(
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
                        ui.add_space(16.0);
                        property(ui, "Project", |ui| {
                            let name = project.map_or("Project", |p| p.name.as_str());
                            let color = project.map_or(ACCENT, |p| COLORS[p.color % 6]);
                            let response = project_badge(
                                ui,
                                "issue_project",
                                name,
                                color,
                                ui.available_width(),
                                self.is_new,
                            );
                            if self.is_new {
                                egui::Popup::menu(&response)
                                    .frame(design::dropdown_frame())
                                    .style(design::dropdown_style)
                                    .width(240.0)
                                    .show(|ui| {
                                        design::dropdown_heading(ui, "PROJECT");
                                        for project in
                                            self.workspace.projects.iter().filter(|project| {
                                                project.teamspace_id == self.teamspace
                                            })
                                        {
                                            if ui
                                                .selectable_value(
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
                            (body_height - 48.0 - (ui.cursor().min.y - inspector_start) - 124.0)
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
                                        ui.selectable_label(cycle.is_empty(), "No cycle");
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
                                                let row = ui.selectable_label(cycle == name, name);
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
                                                let row =
                                                    ui.selectable_label(estimate == value, label);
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
                                    RichText::new(label)
                                        .monospace()
                                        .size(10.5)
                                        .color(if self.is_new { SUBTLE } else { TEXT }),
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
                });
        });
        if !self.error.is_empty() {
            ui.colored_label(egui::Color32::LIGHT_RED, self.error);
        }
        rule(ui);
        Frame::new()
            .fill(Color::header())
            .inner_margin(Margin::symmetric(24, 16))
            .show(ui, |ui| {
                ui.set_width(width - 48.0);
                ui.spacing_mut().item_spacing = Vec2::new(9.0, 5.0);
                ui.horizontal(|ui| {
                    if *self.confirm_delete {
                        ui.label(
                            RichText::new("Permanently delete this issue?")
                                .size(11.0)
                                .color(egui::Color32::LIGHT_RED),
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
                            design::color_dot(ui, ACCENT, 6.0);
                            ui.label(
                                RichText::new("Local-first • Saved on this Mac")
                                    .size(11.5)
                                    .color(MUTED),
                            );
                        } else {
                            ui.allocate_ui_with_layout(
                                Vec2::new(105.0, 32.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    icon(ui, Icon::Trash, MUTED, 13.0);
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("Delete issue")
                                                    .size(11.5)
                                                    .color(MUTED),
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
                            design::mono_pill(ui, "↵", MUTED);
                            design::mono_pill(ui, "⌘", MUTED);
                        });
                    }
                });
            });
        actions
    }
}
struct Color;
impl Color {
    fn header() -> egui::Color32 {
        egui::Color32::from_rgb(11, 13, 20)
    }
}
fn rule(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover());
    design::hairline(ui.painter(), r.left_top(), r.right_top());
}
fn property(ui: &mut egui::Ui, label: &str, contents: impl FnOnce(&mut egui::Ui)) {
    let (row, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), egui::Sense::hover());
    let caption = egui::Rect::from_min_max(row.min, egui::pos2(row.left() + 70.0, row.bottom()));
    ui.painter().with_clip_rect(caption).text(
        caption.left_center(),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(11.5),
        MUTED,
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
    if let Some(id) = match label {
        "Assignee" => Some("issue_assignee_control"),
        "Label" => Some("issue_label_control"),
        _ => None,
    } {
        let mut control = value;
        control.min.x = (control.max.x - 128.0).max(control.min.x);
        ui.interact(control, Id::new(id), egui::Sense::hover());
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
    let font = FontId::proportional(12.0);
    let natural = ui
        .painter()
        .layout_no_wrap(name.replace('\n', " "), font.clone(), TEXT)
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
            BG,
            TEXT,
            if response.hovered() && clickable {
                0.07
            } else {
                0.04
            },
        ),
    );
    ui.painter()
        .rect_stroke(r, 6, Stroke::new(1.0_f32, BORDER), egui::StrokeKind::Inside);
    let clip = r.shrink2(Vec2::new(8.0, 2.0));
    let painter = ui.painter().with_clip_rect(clip.intersect(ui.clip_rect()));
    painter.rect_filled(
        egui::Rect::from_center_size(r.left_center() + Vec2::new(12.0, 0.0), Vec2::splat(8.0)),
        2,
        color,
    );
    let text = chip_text(ui, name, font, TEXT, r.width() - 32.0);
    painter.galley(
        r.left_center() + Vec2::new(23.0, -text.size().y / 2.0),
        text,
        TEXT,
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
    let response = response.on_hover_text(name);
    if clickable {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}
fn identifier_badge(ui: &mut egui::Ui, key: &str) -> egui::Response {
    let font = FontId::monospace(11.5);
    let natural = ui
        .painter()
        .layout_no_wrap(key.into(), font.clone(), MUTED)
        .size()
        .x
        + 36.0;
    let (r, response) =
        ui.allocate_exact_size(Vec2::new(natural.min(180.0), 26.0), egui::Sense::click());
    ui.painter().rect_filled(r, 6, mix(BG, TEXT, 0.03));
    ui.painter()
        .rect_stroke(r, 6, Stroke::new(1.0_f32, BORDER), egui::StrokeKind::Inside);
    let text = chip_text(ui, key, font, MUTED, r.width() - 34.0);
    ui.painter().with_clip_rect(r.shrink(4.0)).galley(
        r.left_center() + Vec2::new(8.0, -text.size().y / 2.0),
        text,
        MUTED,
    );
    design::draw(
        ui.painter(),
        egui::Rect::from_center_size(r.right_center() - Vec2::new(12.0, 0.0), Vec2::splat(12.0)),
        Icon::Copy,
        SUBTLE,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
fn label_badge(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let text = if label.is_empty() { "Add label" } else { label };
    let color = if label.is_empty() {
        MUTED
    } else {
        mix(super::label_color(label), TEXT, 0.2)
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
        super::CARD,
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
    response
        .on_hover_text(format!("Change label: {text}"))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}
fn format_description(ui: &mut egui::Ui, text: &mut String, marker: &str) {
    let id = Id::new("issue_description");
    let selected = egui::TextEdit::load_state(ui.ctx(), id)
        .and_then(|state| state.cursor.char_range())
        .map(|range| range.as_sorted_char_range());
    let range = selected.unwrap_or_else(|| text.chars().count()..text.chars().count());
    let byte = |n: usize| text.char_indices().nth(n).map_or(text.len(), |(i, _)| i);
    let start = byte(range.start);
    let end = byte(range.end);
    let content = if start == end {
        "text"
    } else {
        &text[start..end]
    };
    let replacement = if marker == "- [ ] " {
        format!("- [ ] {content}")
    } else {
        format!("{marker}{content}{marker}")
    };
    text.replace_range(start..end, &replacement);
    ui.memory_mut(|m| m.request_focus(id));
}

fn picker(
    ui: &mut egui::Ui,
    id: &str,
    width: f32,
    render: impl FnOnce(&mut egui::Ui),
    menu: impl FnOnce(&mut egui::Ui),
) {
    let width = width.min(ui.available_width()).max(28.0);
    let (_, r) = ui.allocate_space(Vec2::new(width, 28.0));
    let response = ui.interact(r, Id::new(id), egui::Sense::click());
    ui.painter().rect_filled(
        r,
        8,
        mix(BG, TEXT, if response.hovered() { 0.07 } else { 0.04 }),
    );
    ui.painter().rect_stroke(
        r,
        8,
        Stroke::new(1.0_f32, mix(BORDER, TEXT, 0.025)),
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
    egui::Popup::menu(&response)
        .frame(design::dropdown_frame())
        .style(design::dropdown_style)
        .width(200.0)
        .show(|ui| {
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
    response.on_hover_cursor(egui::CursorIcon::PointingHand);
}

fn value_picker(
    ui: &mut egui::Ui,
    id: &str,
    text: &str,
    empty: bool,
    menu: impl FnOnce(&mut egui::Ui),
) {
    picker(
        ui,
        id,
        128.0,
        |ui| {
            let (rect, response) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 18.0), egui::Sense::hover());
            let color = if empty { SUBTLE } else { TEXT };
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
                MUTED,
            );
            response.on_hover_text(text);
        },
        menu,
    );
}

fn subtask_section(ui: &mut egui::Ui, draft: &mut Issue) {
    let input_id = Id::new(("subtask_input", draft.id));
    let total = draft.subtasks.len();
    let done = draft.subtasks.iter().filter(|task| task.done).count();
    let width = ui.available_width();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 7.0;
        icon(ui, Icon::List, MUTED, 13.0);
        ui.label(
            RichText::new("Subtasks")
                .font(design::semibold(12.0))
                .color(TEXT),
        );
        design::mono_pill(
            ui,
            &format!("{done}/{total}"),
            if total > 0 && done == total {
                COLORS[1]
            } else {
                MUTED
            },
        );
        if total > 0 {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (track, _) = ui.allocate_exact_size(Vec2::new(64.0, 4.0), egui::Sense::hover());
                ui.painter().rect_filled(track, 2, BORDER);
                if done > 0 {
                    let mut fill = track;
                    fill.max.x = fill.left() + fill.width() * done as f32 / total as f32;
                    ui.painter().rect_filled(
                        fill,
                        2,
                        if done == total { COLORS[1] } else { ACCENT },
                    );
                }
            });
        }
    });
    ui.add_space(4.0);
    Frame::new()
        .fill(BG)
        .stroke(Stroke::new(1.0_f32, BORDER))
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
                                .color(SUBTLE),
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
                                    state.bg_fill = if checked { ACCENT } else { BG };
                                    state.bg_stroke =
                                        Stroke::new(1.0_f32, if checked { ACCENT } else { SUBTLE });
                                    state.fg_stroke = Stroke::new(1.4_f32, TEXT);
                                    state.expansion = 0.0;
                                }
                                ui.checkbox(&mut task.done, "");
                            });
                            let text_width = (ui.available_width() - 33.0).max(1.0);
                            ui.allocate_ui_with_layout(
                                Vec2::new(text_width, 20.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.set_min_width(text_width);
                                    let text = RichText::new(&task.text)
                                        .size(12.0)
                                        .color(if task.done { SUBTLE } else { TEXT });
                                    if ui
                                        .add(
                                            egui::Label::new(if task.done {
                                                text.strikethrough()
                                            } else {
                                                text
                                            })
                                            .wrap()
                                            .selectable(false)
                                            .sense(egui::Sense::click()),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        task.done = !task.done;
                                    }
                                },
                            );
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
                .fill(mix(BG, TEXT, 0.015))
                .inner_margin(Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let input = ui.add_sized(
                            [(ui.available_width() - 52.0).max(1.0), 30.0],
                            egui::TextEdit::singleline(&mut value)
                                .id(input_id)
                                .font(FontId::proportional(12.0))
                                .hint_text(RichText::new("Add a subtask…").color(SUBTLE))
                                .frame(false)
                                .margin(Vec2::new(3.0, 6.0)),
                        );
                        let enabled = !value.trim().is_empty();
                        let button = ui.add_enabled(
                            enabled,
                            egui::Button::new(RichText::new("Add").size(11.5).color(if enabled {
                                TEXT
                            } else {
                                SUBTLE
                            }))
                            .fill(if enabled {
                                super::PRIMARY
                            } else {
                                mix(BG, TEXT, 0.04)
                            })
                            .stroke(Stroke::new(
                                1.0_f32,
                                if enabled { super::PRIMARY } else { BORDER },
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
