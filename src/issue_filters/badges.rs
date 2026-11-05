use super::{date_label, divider};
use crate::design;
use eframe::egui::{self, FontId, Frame, Id, Margin, Rect, RichText, Stroke, Vec2};
use tackle::model::{DateFilter, DateWindow, IssueFilter, Status, SubtaskFilter, Workspace};

#[derive(Clone, Copy)]
pub enum Scope {
    Page,
    Column(Status),
}
impl Scope {
    fn label(self) -> &'static str {
        match self {
            Self::Page => "Page",
            Self::Column(status) => status.label(),
        }
    }
}

#[derive(Clone, Copy)]
pub enum Field {
    Status,
    Priority,
    Assignee,
    Label,
    Cycle,
    Project,
    Starred,
    Pictures,
    Estimate,
    Subtasks,
    Created,
    Completed,
}
impl Field {
    pub fn label(self) -> &'static str {
        match self {
            Self::Status => "Status",
            Self::Priority => "Priority",
            Self::Assignee => "Assignee",
            Self::Label => "Label",
            Self::Cycle => "Cycle",
            Self::Project => "Project",
            Self::Starred => "Starred",
            Self::Pictures => "Pictures",
            Self::Estimate => "Estimate",
            Self::Subtasks => "Subtasks",
            Self::Created => "Created",
            Self::Completed => "Completed",
        }
    }
    pub fn clear(self, filter: &mut IssueFilter) {
        match self {
            Self::Status => filter.statuses.clear(),
            Self::Priority => filter.priorities.clear(),
            Self::Assignee => filter.assignee = None,
            Self::Label => filter.label = None,
            Self::Cycle => filter.cycle = None,
            Self::Project => filter.project = None,
            Self::Starred => filter.starred = None,
            Self::Pictures => filter.pictures = None,
            Self::Estimate => {
                filter.estimate_min = None;
                filter.estimate_max = None;
            }
            Self::Subtasks => filter.subtasks = SubtaskFilter::Any,
            Self::Created => filter.created = DateFilter::default(),
            Self::Completed => filter.completed = DateFilter::default(),
        }
    }
}

pub enum BadgeAction {
    Edit(Scope, Rect),
    Remove(Scope, Field),
}
struct Badge {
    scope: Scope,
    field: Field,
    value: String,
}

pub fn badge_row(
    ui: &mut egui::Ui,
    page: &IssueFilter,
    columns: Option<&[IssueFilter; 4]>,
    workspace: &Workspace,
) -> Option<BadgeAction> {
    let colors = crate::theme::palette(ui.ctx());
    let mut badges = summaries(page, Scope::Page, workspace);
    if let Some(columns) = columns {
        for (status, filter) in Status::ALL.into_iter().zip(columns) {
            badges.extend(summaries(filter, Scope::Column(status), workspace));
        }
    }
    let mut action = None;
    let frame = Frame::new()
        .fill(colors.bg)
        .inner_margin(Margin::symmetric(20, 10))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                design::icon(ui, design::Icon::Filter, colors.subtle, 13.0);
                ui.label(
                    RichText::new("Active filters")
                        .size(10.5)
                        .color(colors.muted),
                );
                ui.add_space(4.0);
                if badges.is_empty() {
                    ui.add_sized([0.0, 28.0], egui::Label::new(""));
                    ui.label(
                        RichText::new("No additional filters")
                            .size(11.0)
                            .color(colors.subtle),
                    );
                } else {
                    egui::ScrollArea::horizontal()
                        .id_salt("active_filter_badges")
                        .max_height(28.0)
                        .auto_shrink([false, true])
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                for badge in &badges {
                                    if let Some(next) = draw_badge(ui, badge) {
                                        action = Some(next);
                                    }
                                }
                            });
                        });
                }
            });
        });
    ui.interact(
        frame.response.rect,
        Id::new("filter_badge_row"),
        egui::Sense::hover(),
    );
    divider(ui);
    action
}

fn summaries(filter: &IssueFilter, scope: Scope, workspace: &Workspace) -> Vec<Badge> {
    let mut badges = Vec::new();
    let mut add = |field, value| {
        badges.push(Badge {
            scope,
            field,
            value,
        })
    };
    if !filter.statuses.is_empty() {
        add(
            Field::Status,
            filter
                .statuses
                .iter()
                .map(|s| s.label())
                .collect::<Vec<_>>()
                .join(", "),
        );
    }
    if !filter.priorities.is_empty() {
        add(
            Field::Priority,
            filter
                .priorities
                .iter()
                .map(|p| p.label())
                .collect::<Vec<_>>()
                .join(", "),
        );
    }
    for (field, value, empty) in [
        (Field::Assignee, &filter.assignee, "Unassigned"),
        (Field::Label, &filter.label, "No label"),
        (Field::Cycle, &filter.cycle, "No cycle"),
    ] {
        if let Some(value) = value {
            add(
                field,
                if value.is_empty() {
                    empty.into()
                } else if matches!(field, Field::Assignee) {
                    tackle::model::assignee_label(value).into()
                } else {
                    value.clone()
                },
            );
        }
    }
    if let Some(id) = filter.project {
        add(
            Field::Project,
            workspace
                .projects
                .iter()
                .find(|p| p.id == id)
                .map_or_else(|| format!("Missing #{id}"), |p| p.name.clone()),
        );
    }
    if let Some(starred) = filter.starred {
        add(Field::Starred, if starred { "Yes" } else { "No" }.into());
    }
    if let Some(pictures) = filter.pictures {
        add(
            Field::Pictures,
            if pictures {
                "Has pictures"
            } else {
                "No pictures"
            }
            .into(),
        );
    }
    if filter.estimate_min.is_some() || filter.estimate_max.is_some() {
        add(
            Field::Estimate,
            match (filter.estimate_min, filter.estimate_max) {
                (Some(min), Some(max)) if min == max => format!("{min} pts"),
                (Some(min), Some(max)) => format!("{min}–{max} pts"),
                (Some(min), None) => format!("≥ {min} pts"),
                (None, Some(max)) => format!("≤ {max} pts"),
                (None, None) => String::new(),
            },
        );
    }
    if filter.subtasks != SubtaskFilter::Any {
        add(
            Field::Subtasks,
            match filter.subtasks {
                SubtaskFilter::None => "None",
                SubtaskFilter::Incomplete => "Has incomplete",
                SubtaskFilter::Complete => "All complete",
                SubtaskFilter::Any => "Any",
            }
            .into(),
        );
    }
    for (field, date) in [
        (Field::Created, &filter.created),
        (Field::Completed, &filter.completed),
    ] {
        if date.window != DateWindow::Any {
            let value = if date.window == DateWindow::Custom {
                format!(
                    "{} → {}",
                    if date.from.is_empty() {
                        "Any date"
                    } else {
                        &date.from
                    },
                    if date.through.is_empty() {
                        "Any date"
                    } else {
                        &date.through
                    }
                )
            } else {
                date_label(date.window).to_owned()
            };
            add(field, value);
        }
    }
    badges
}

fn draw_badge(ui: &mut egui::Ui, badge: &Badge) -> Option<BadgeAction> {
    let colors = crate::theme::palette(ui.ctx());
    let prefix = match badge.scope {
        Scope::Page => badge.field.label().to_owned(),
        Scope::Column(status) => format!("{} · {}", status.label(), badge.field.label()),
    };
    let full = format!("{prefix}: {}", badge.value);
    let mut job = egui::text::LayoutJob::default();
    job.append(
        &format!("{prefix}  "),
        0.0,
        egui::TextFormat {
            font_id: FontId::proportional(10.5),
            color: colors.muted,
            ..Default::default()
        },
    );
    job.append(
        &badge.value,
        0.0,
        egui::TextFormat {
            font_id: design::medium(10.5),
            color: match badge.scope {
                Scope::Page => colors.accent,
                Scope::Column(status) => crate::status_color(status, colors),
            },
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping {
        max_width: 260.0,
        max_rows: 1,
        ..Default::default()
    };
    let galley = ui.painter().layout_job(job);
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(galley.size().x + 36.0, 28.0),
        egui::Sense::hover(),
    );
    let close_rect = Rect::from_min_max(egui::pos2(rect.right() - 25.0, rect.top()), rect.max);
    let body_rect = Rect::from_min_max(rect.min, egui::pos2(close_rect.left(), rect.bottom()));
    let body = ui.interact(
        body_rect,
        Id::new(("filter_badge", badge.scope.label(), badge.field.label())),
        egui::Sense::click(),
    );
    let close = ui.interact(
        close_rect,
        Id::new((
            "filter_badge_remove",
            badge.scope.label(),
            badge.field.label(),
        )),
        egui::Sense::click(),
    );
    ui.painter().rect_filled(
        rect,
        6,
        design::mix(
            colors.bg,
            colors.text,
            if body.hovered() || close.hovered() {
                0.065
            } else {
                0.035
            },
        ),
    );
    ui.painter().rect_stroke(
        rect,
        6,
        Stroke::new(
            1.0_f32,
            if body.has_focus() || close.has_focus() {
                colors.accent
            } else {
                colors.border
            },
        ),
        egui::StrokeKind::Inside,
    );
    ui.painter().galley(
        rect.left_center() + Vec2::new(10.0, -galley.size().y / 2.0),
        galley,
        colors.text,
    );
    design::draw(
        ui.painter(),
        close_rect.shrink(8.0),
        design::Icon::Close,
        if close.hovered() {
            colors.text
        } else {
            colors.subtle
        },
    );
    body.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            ui.is_enabled(),
            format!("Edit {full}"),
        )
    });
    close.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            ui.is_enabled(),
            format!("Remove {full}"),
        )
    });
    let action = if close.clicked() {
        Some(BadgeAction::Remove(badge.scope, badge.field))
    } else if body.clicked() {
        Some(BadgeAction::Edit(badge.scope, body_rect))
    } else {
        None
    };
    body.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!("{full}\nClick to edit"));
    close
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!("Remove {full}"));
    action
}
