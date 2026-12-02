use super::{
    IssueAction as Action, avatar, badge, design, design::Icon, estimate_label, icon, icon_button,
    mix, primary, status_dot,
};
use eframe::egui::{self, Align, FontId, Frame, Id, Layout, RichText, Stroke, Vec2};
use tackle::model::{Issue, Project, Status};

pub fn show(
    ui: &mut egui::Ui,
    issues: &[&Issue],
    projects: &[Project],
    filters: &crate::issue_filters::Columns<'_>,
) -> Vec<Action> {
    let colors = crate::theme::palette(ui.ctx());
    let mut actions = Vec::new();
    if issues.is_empty() && filters.totals.iter().all(|total| *total == 0) {
        if empty_state(ui) {
            actions.push(Action::New(Status::Backlog));
        }
        return actions;
    }
    // Every row shares one lead column so priority and titles line up even when
    // project keys and issue numbers differ in length.
    let lead = lead_layout(ui, issues, projects);
    egui::ScrollArea::vertical().show(ui, |ui| {
        for status in Status::ALL {
            let group: Vec<_> = issues.iter().filter(|i| i.status == status).collect();
            if group.is_empty()
                && filters.totals[crate::filter_preferences::status_index(status)] == 0
                && filters.filters[crate::filter_preferences::status_index(status)].active_count()
                    == 0
            {
                continue;
            }
            Frame::new()
                .fill(colors.well)
                .stroke(Stroke::new(1.0_f32, mix(colors.border, colors.well, 0.35)))
                .corner_radius(14)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let (heading, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 44.0),
                        egui::Sense::hover(),
                    );
                    ui.scope_builder(
                        egui::UiBuilder::new()
                            .max_rect(heading.shrink2(Vec2::new(18.0, 0.0)))
                            .layout(Layout::left_to_right(Align::Center)),
                        |ui| {
                            icon(ui, Icon::ChevronDown, colors.subtle, 12.0);
                            ui.add_space(4.0);
                            status_dot(ui, status);
                            ui.label(RichText::new(status.label()).font(design::semibold(13.5)));
                            ui.label(
                                RichText::new(group.len().to_string())
                                    .monospace()
                                    .size(11.0)
                                    .color(colors.subtle),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if icon_button(ui, Icon::Plus, "Add issue").clicked() {
                                    actions.push(Action::New(status));
                                }
                                if let Some(filter) = filters.control(ui, status, group.len()) {
                                    actions.push(Action::ColumnFilter {
                                        status,
                                        filter: Box::new(filter),
                                    });
                                }
                            });
                        },
                    );
                    if group.is_empty() {
                        empty_group(ui);
                    }
                    for i in group {
                        let (_, rect) = ui.allocate_space(Vec2::new(ui.available_width(), 46.0));
                        let response =
                            ui.interact(rect, Id::new(("issue_list", i.id)), egui::Sense::click());
                        design::hairline(ui.painter(), rect.left_top(), rect.right_top());
                        if response.hovered() {
                            ui.painter()
                                .rect_filled(rect, 0, mix(colors.well, colors.text, 0.035));
                        }
                        ui.scope_builder(
                            egui::UiBuilder::new()
                                .max_rect(rect.shrink2(Vec2::new(ROW_INSET, 0.0)))
                                .layout(Layout::left_to_right(Align::Center)),
                            |ui| row(ui, i, projects, lead, rect.width() > 800.0),
                        );
                        super::keyboard::focus(ui, &response);
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &i.title)
                        });
                        if response.clicked() {
                            actions.push(Action::Open(Box::new((**i).clone())));
                        }
                    }
                });
            ui.add_space(24.0);
        }
    });
    actions
}
fn empty_state(ui: &mut egui::Ui) -> bool {
    let colors = crate::theme::palette(ui.ctx());
    ui.add_space(65.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new("+").size(38.0).color(colors.accent));
        ui.add_space(12.0);
        ui.label(
            RichText::new("A little space for your next big idea")
                .size(18.0)
                .strong(),
        );
        ui.add_space(7.0);
        ui.label(
            RichText::new("Create an issue, or adjust your search and filters.")
                .color(colors.muted),
        );
        ui.add_space(18.0);
        primary(ui, "+  Create issue").clicked()
    })
    .inner
}

/// Where the priority sits inside the shared lead column, and the column's width.
#[derive(Clone, Copy)]
struct Lead {
    priority_x: f32,
    width: f32,
}

const TAG_SIZE: f32 = 10.5;
const STAR_SLOT: f32 = 18.0;

fn tag_text(issue: &Issue, projects: &[Project]) -> String {
    let key = projects
        .iter()
        .find(|p| p.id == issue.project_id)
        .map_or("", |p| p.key.as_str());
    format!("{key}-{}", issue.number)
}

/// The widest identifier tag, then a star slot, then the priority: at least the
/// web's 100-point lead, wider only when long keys or numbers need it.
fn lead_layout(ui: &egui::Ui, issues: &[&Issue], projects: &[Project]) -> Lead {
    let painter = ui.painter();
    let widest = issues
        .iter()
        .map(|issue| design::id_tag_size(painter, &tag_text(issue, projects), TAG_SIZE).0)
        .fold(0.0_f32, f32::max);
    let priority_x = widest + 6.0 + STAR_SLOT;
    Lead {
        priority_x,
        width: (priority_x + 13.0).max(100.0),
    }
}

/// One list row, laid out like the web's: the shared lead column with the
/// identifier, star and priority; the title; then label, estimate and assignee.
/// Narrow lists drop the estimate before the title shrinks.
fn row(ui: &mut egui::Ui, issue: &Issue, projects: &[Project], lead: Lead, wide: bool) {
    let colors = crate::theme::palette(ui.ctx());
    ui.spacing_mut().item_spacing.x = 6.0;
    let project = projects.iter().find(|p| p.id == issue.project_id);
    let (column, _) = ui.allocate_exact_size(Vec2::new(lead.width, 20.0), egui::Sense::hover());
    design::id_tag_at(
        ui.painter(),
        column.left_center(),
        &tag_text(issue, projects),
        project.map_or(colors.subtle, |p| {
            colors.categories[p.color % colors.categories.len()]
        }),
        TAG_SIZE,
    );
    if issue.starred {
        let star = egui::Rect::from_center_size(
            egui::pos2(
                column.left() + lead.priority_x - STAR_SLOT / 2.0,
                column.center().y,
            ),
            Vec2::splat(12.0),
        );
        design::star(ui.painter(), star, colors.categories[2], true);
    }
    let priority = egui::Rect::from_min_size(
        egui::pos2(column.left() + lead.priority_x, column.center().y - 6.5),
        Vec2::splat(13.0),
    );
    design::draw_priority(ui.painter(), priority, issue.priority);
    ui.interact(
        priority,
        Id::new(("issue_list_priority", issue.id)),
        egui::Sense::hover(),
    );
    ui.add_space(8.0);
    let trailing = if wide { 210.0 } else { 130.0 };
    let (title, _) = ui.allocate_exact_size(
        Vec2::new((ui.available_width() - trailing).max(120.0), 28.0),
        egui::Sense::hover(),
    );
    let mut job = egui::text::LayoutJob::simple(
        issue.title.clone(),
        FontId::proportional(13.5),
        colors.text,
        title.width(),
    );
    job.wrap.max_rows = 1;
    let galley = ui.painter().layout_job(job);
    ui.painter()
        .with_clip_rect(title.intersect(ui.clip_rect()))
        .galley(
            title.left_center() - Vec2::new(0.0, galley.size().y / 2.0),
            galley,
            colors.text,
        );
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        avatar(ui, &issue.assignee, 20.0);
        if wide && issue.estimate > 0 {
            ui.label(
                RichText::new(estimate_label(issue.estimate))
                    .monospace()
                    .size(10.5)
                    .color(colors.subtle),
            );
        }
        if !issue.label.is_empty() {
            badge(ui, &issue.label);
        }
    });
}

/// Rows and the empty-group message share this horizontal inset.
const ROW_INSET: f32 = 14.0;

/// Like the web's empty group: a row-height line under a hairline, inset to the
/// row text, so it aligns with the rows it stands in for.
fn empty_group(ui: &mut egui::Ui) {
    let colors = crate::theme::palette(ui.ctx());
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), egui::Sense::hover());
    design::hairline(ui.painter(), rect.left_top(), rect.right_top());
    let text = ui.painter().layout(
        "No matching issues. Adjust this group's filters to see more.".into(),
        FontId::proportional(12.0),
        colors.muted,
        rect.width() - ROW_INSET * 2.0,
    );
    ui.painter().galley(
        egui::pos2(
            rect.left() + ROW_INSET,
            rect.center().y - text.size().y / 2.0,
        ),
        text,
        colors.muted,
    );
    ui.interact(
        rect,
        Id::new("issue_list_empty_group"),
        egui::Sense::hover(),
    );
}
