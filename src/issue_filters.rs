use crate::{collaborators, design, filter_preferences::status_index};
use eframe::egui::{self, Align, Frame, Id, Layout, Margin, Rect, RichText, Stroke, Vec2};
use tackle::model::{
    AI_ASSIGNEE, DateFilter, DateWindow, IssueFilter, Priority, Status, SubtaskFilter, Workspace,
};

mod badges;
pub use badges::{BadgeAction, Scope, badge_row};

/// The web filter panel mirrors this popup at 90%; at the app's 1:1 scale the
/// panel keeps that geometry so both clients match (470 points outside its border).
const SCALE: f32 = 0.9;
const PANEL_WIDTH: f32 = 520.0 * SCALE;

fn s(value: f32) -> f32 {
    value * SCALE
}

fn margin(x: f32, y: f32) -> Margin {
    Margin::symmetric(s(x).round() as i8, s(y).round() as i8)
}

fn radius(value: f32) -> u8 {
    s(value).round() as u8
}

/// Scales the shared dropdown style's text and spacing to the panel's geometry.
fn scale_style(style: &mut egui::Style) {
    for font in style.text_styles.values_mut() {
        font.size = s(font.size);
    }
    let spacing = &mut style.spacing;
    spacing.item_spacing *= SCALE;
    spacing.button_padding *= SCALE;
    spacing.interact_size *= SCALE;
    spacing.icon_width = s(spacing.icon_width);
    spacing.icon_width_inner = s(spacing.icon_width_inner);
    spacing.icon_spacing = s(spacing.icon_spacing);
}
const DATE_WINDOWS: [(DateWindow, &str); 7] = [
    (DateWindow::Any, "All time"),
    (DateWindow::Today, "Today"),
    (DateWindow::ThisWeek, "This week"),
    (DateWindow::Last7Days, "Last 7 days"),
    (DateWindow::Last30Days, "Last 30 days"),
    (DateWindow::Unknown, "Unknown date"),
    (DateWindow::Custom, "Date range…"),
];

#[derive(Clone)]
struct Draft {
    filter: IssueFilter,
    estimates: [String; 2],
}
impl Draft {
    fn new(filter: IssueFilter) -> Self {
        let estimates = [filter.estimate_min, filter.estimate_max]
            .map(|value| value.map_or(String::new(), |n| n.to_string()));
        Self { filter, estimates }
    }
    fn validate(&mut self) -> Result<(), String> {
        let mut bounds = [None; 2];
        for (index, input) in self.estimates.iter().enumerate() {
            if !input.trim().is_empty() {
                bounds[index] = Some(input.trim().parse::<u32>().map_err(|_| {
                    "Estimate bounds must be positive whole numbers or zero.".to_string()
                })?);
            }
        }
        self.filter.estimate_min = bounds[0];
        self.filter.estimate_max = bounds[1];
        self.filter.validate()
    }
}

pub struct Columns<'a> {
    pub filters: &'a [IssueFilter; 4],
    pub totals: [usize; 4],
    pub options: Options<'a>,
    pub scope: &'a str,
}

pub(super) struct Options<'a> {
    pub workspace: &'a Workspace,
    pub teamspace: u64,
    pub username: &'a str,
    pub members: Option<&'a crate::workspace_members::Members>,
    pub request_members: &'a std::cell::Cell<bool>,
}

impl Columns<'_> {
    pub fn control(
        &self,
        ui: &mut egui::Ui,
        status: Status,
        visible: usize,
    ) -> Option<IssueFilter> {
        let index = status_index(status);
        let filter = &self.filters[index];
        let hidden = self.totals[index].saturating_sub(visible);
        let summary = if filter.completed.window != DateWindow::Any {
            date_label(filter.completed.window).to_owned()
        } else if filter.active_count() > 0 {
            format!("{} filters", filter.active_count())
        } else {
            "All time".into()
        };
        popup(
            ui,
            Id::new(("column_filter", self.scope, status.label())),
            Trigger::Column {
                summary: &summary,
                hidden,
            },
            filter,
            &self.options,
            Some(status),
        )
    }
}

/// What opens a filter panel: a column's quiet pill or the toolbar's icon button.
pub enum Trigger<'a> {
    /// A board lane's or list group's window summary, plus how many issues it hides.
    Column { summary: &'a str, hidden: usize },
    /// The toolbar's advanced-filter button; it shows the page's active rule count.
    Icon,
}

pub fn popup(
    ui: &mut egui::Ui,
    id: Id,
    trigger: Trigger<'_>,
    current: &IssueFilter,
    options: &Options<'_>,
    column: Option<Status>,
) -> Option<IssueFilter> {
    let colors = crate::theme::palette(ui.ctx());
    let button = match trigger {
        Trigger::Column { summary, hidden } => column_trigger(ui, summary, hidden, current),
        Trigger::Icon => icon_trigger(ui, current.active_count()),
    };
    ui.interact(button.rect, id, egui::Sense::hover());
    button.clone().on_hover_text(if column.is_some() {
        "Filter this column. Changes are remembered for this view. Issues stay in your workspace."
    } else {
        "Advanced filters: combine filters to narrow this page. Column filters also apply."
    });
    let draft_id = id.with("draft");
    let open_id = id.with("open");
    let frame = ui.ctx().cumulative_frame_nr();
    let (was_open, last_seen, mut anchor) = ui
        .ctx()
        .data_mut(|data| data.get_temp::<(bool, u64, Option<Rect>)>(open_id))
        .unwrap_or((false, 0, None));
    let mut open = was_open && last_seen.saturating_add(1) >= frame;
    let requested = ui
        .ctx()
        .data_mut(|data| data.remove_temp::<bool>(id.with("request_open")))
        .unwrap_or(false);
    if button.clicked() || requested {
        open = requested || !open;
        anchor = ui
            .ctx()
            .data_mut(|data| data.remove_temp::<Option<Rect>>(id.with("request_anchor")))
            .flatten();
        ui.ctx()
            .data_mut(|data| data.insert_temp(draft_id, Draft::new(current.clone())));
    }
    let mut result = None;
    let nested_open = egui::Popup::is_any_open(ui.ctx());
    egui::Popup::menu(&button)
        .id(id.with("popup"))
        // A badge stays in view even when its column/group is scrolled offscreen.
        .anchor(anchor.map_or_else(
            || egui::PopupAnchor::from(&button),
            egui::PopupAnchor::ParentRect,
        ))
        // The parent must not consume egui's single memory-backed popup slot:
        // nested property pickers use that slot while the draft remains open.
        .open_bool(&mut open)
        .close_behavior(if nested_open {
            egui::PopupCloseBehavior::IgnoreClicks
        } else {
            egui::PopupCloseBehavior::CloseOnClickOutside
        })
        .frame(
            design::dropdown_frame(colors)
                .inner_margin(0)
                .corner_radius(radius(12.0)),
        )
        .style(move |style: &mut egui::Style| {
            design::dropdown_style(style, colors);
            scale_style(style);
        })
        .show(|ui| {
            options.request_members.set(true);
            ui.set_width(PANEL_WIDTH);
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut draft = ui
                .ctx()
                .data_mut(|data| data.get_temp::<Draft>(draft_id))
                .unwrap_or_else(|| Draft::new(current.clone()));
            let error_space = if draft.validate().is_err() {
                s(60.0)
            } else {
                0.0
            };
            panel_header(ui, id, column, draft.filter.active_count());
            divider(ui);
            Frame::new()
                .inner_margin(margin(16.0, 14.0))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt(id.with("scroll"))
                        .max_height(
                            (ui.ctx().content_rect().height() - s(280.0) - error_space)
                                .clamp(s(120.0), s(520.0)),
                        )
                        .auto_shrink([false, true])
                        // The fields still scroll, but like the web panel no bar is drawn.
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                        .show(ui, |ui| {
                            ui.push_id(id, |ui| {
                                fields(
                                    ui,
                                    &mut draft.filter,
                                    options,
                                    column.is_some(),
                                    &mut draft.estimates,
                                )
                            });
                        });
                });
            divider(ui);
            Frame::new()
                .inner_margin(margin(16.0, 12.0))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = s(8.0);
                    if let Err(error) = draft.validate() {
                        crate::feedback::error(
                            ui,
                            id.with("validation_error"),
                            "Check your filters",
                            &error,
                        );
                    }
                    // Clear, Cancel and Apply share one 29-point line, as on the web.
                    let actions = Vec2::new(ui.available_width(), FOOTER_ACTION_HEIGHT);
                    ui.allocate_ui_with_layout(
                        actions,
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            let clear = if column.is_some() {
                                "Show all"
                            } else {
                                "Clear"
                            };
                            if text_action(ui, id.with("clear"), clear, s(11.5), colors.muted, 0.0)
                                .clicked()
                            {
                                draft = Draft::new(IssueFilter::default());
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 6.3;
                                let apply = ui
                                    .add_enabled_ui(draft.validate().is_ok(), |ui| {
                                        crate::primary_scaled(ui, "Apply", SCALE)
                                    })
                                    .inner;
                                ui.interact(apply.rect, id.with("apply"), egui::Sense::hover());
                                if apply.clicked() {
                                    result = Some(draft.filter.clone());
                                    ui.close();
                                }
                                if text_action(
                                    ui,
                                    id.with("footer_cancel"),
                                    "Cancel",
                                    10.8,
                                    colors.text,
                                    8.0,
                                )
                                .clicked()
                                {
                                    ui.close();
                                }
                            });
                        },
                    );
                });
            ui.interact(ui.min_rect(), id.with("bounds"), egui::Sense::hover());
            ui.ctx().data_mut(|data| data.insert_temp(draft_id, draft));
        });
    ui.ctx()
        .data_mut(|data| data.insert_temp(open_id, (open, frame, anchor)));
    result
}

/// The height of the panel's footer actions.
const FOOTER_ACTION_HEIGHT: f32 = 29.0;

/// A borderless footer action: its text centered in a 29-point row with
/// `padding` on each side and a hover fill only.
fn text_action(
    ui: &mut egui::Ui,
    id: Id,
    text: &str,
    size: f32,
    color: egui::Color32,
    padding: f32,
) -> egui::Response {
    let colors = crate::theme::palette(ui.ctx());
    let galley = ui
        .painter()
        .layout_no_wrap(text.into(), egui::FontId::proportional(size), color);
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(galley.size().x + padding * 2.0, FOOTER_ACTION_HEIGHT),
        egui::Sense::hover(),
    );
    let response = ui.interact(rect, id, egui::Sense::click());
    if response.hovered() && padding > 0.0 {
        ui.painter().rect_filled(rect, radius(6.0), colors.hover);
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::proportional(size),
        if response.hovered() {
            colors.text
        } else {
            color
        },
    );
    crate::keyboard::focus(ui, &response);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The web's quiet column filter: a borderless pill with a filter glyph, the
/// window summary, and any hidden count; accent colored while rules apply.
fn column_trigger(
    ui: &mut egui::Ui,
    summary: &str,
    hidden: usize,
    current: &IssueFilter,
) -> egui::Response {
    let colors = crate::theme::palette(ui.ctx());
    let active = current.active_count() > 0;
    let font = egui::FontId::proportional(11.0);
    let mut job = egui::text::LayoutJob::default();
    let text = if active { colors.accent } else { colors.muted };
    job.append(summary, 0.0, egui::TextFormat::simple(font.clone(), text));
    if hidden > 0 {
        job.append(
            &format!(" · {hidden} hidden"),
            0.0,
            egui::TextFormat::simple(font, colors.subtle),
        );
    }
    // Padding 8, a 12-point glyph and a 5-point gap; long summaries end in an ellipsis.
    let chrome = 8.0 + 12.0 + 5.0 + 8.0;
    job.wrap =
        egui::text::TextWrapping::truncate_at_width((ui.available_width() - chrome).max(0.0));
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(galley.size().x + chrome, 24.0),
        egui::Sense::click(),
    );
    let fill = design::mix(
        colors.well,
        colors.text,
        if response.hovered() { 0.07 } else { 0.04 },
    );
    ui.painter().rect_filled(rect, 12, fill);
    if active {
        ui.painter().rect_stroke(
            rect,
            12,
            Stroke::new(1.0_f32, design::mix(colors.border, colors.accent, 0.3)),
            egui::StrokeKind::Inside,
        );
    }
    design::draw(
        ui.painter(),
        Rect::from_center_size(rect.left_center() + Vec2::new(14.0, 0.0), Vec2::splat(12.0)),
        design::Icon::Filter,
        text,
    );
    ui.painter().galley(
        rect.left_center() + Vec2::new(25.0, -galley.size().y / 2.0),
        galley,
        text,
    );
    crate::keyboard::focus(ui, &response);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Column filters")
    });
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Height shared by the toolbar's quick-filter dropdowns, filter button and search.
pub const TOOLBAR_CONTROL_HEIGHT: f32 = 30.0;

fn icon_trigger(ui: &mut egui::Ui, active: usize) -> egui::Response {
    let colors = crate::theme::palette(ui.ctx());
    let count = (active > 0).then(|| {
        ui.painter().layout_no_wrap(
            active.to_string(),
            egui::FontId::monospace(10.5),
            colors.accent,
        )
    });
    let width = TOOLBAR_CONTROL_HEIGHT + count.as_ref().map_or(0.0, |g| g.size().x + 4.0);
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(width, TOOLBAR_CONTROL_HEIGHT),
        egui::Sense::click(),
    );
    let fill = if response.hovered() {
        colors.hover
    } else {
        colors.card
    };
    ui.painter().rect_filled(rect, 6, fill);
    ui.painter().rect_stroke(
        rect,
        6,
        Stroke::new(
            1.0_f32,
            if active > 0 {
                design::mix(colors.border, colors.accent, 0.35)
            } else {
                colors.border
            },
        ),
        egui::StrokeKind::Inside,
    );
    let icon_center = rect.left_center() + Vec2::new(TOOLBAR_CONTROL_HEIGHT / 2.0, 0.0);
    design::draw(
        ui.painter(),
        Rect::from_center_size(icon_center, Vec2::splat(12.0)),
        design::Icon::Filter,
        if active > 0 {
            colors.accent
        } else {
            colors.muted
        },
    );
    if let Some(galley) = count {
        let pos = egui::pos2(icon_center.x + 9.0, rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(pos, galley, colors.accent);
    }
    crate::keyboard::focus(ui, &response);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Advanced filters")
    });
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The toolbar's quick priority and assignee filters, which edit the same page
/// filter as the advanced panel. Returns the updated filter when one changes.
pub fn quick_filters(
    ui: &mut egui::Ui,
    current: &IssueFilter,
    options: &Options<'_>,
) -> Option<IssueFilter> {
    let mut filter = current.clone();
    // Laid out right to left: the assignee sits nearer the advanced-filter button.
    let assignee_text = match filter.assignee.as_deref() {
        None => "All assignees".to_owned(),
        Some("") => "Unassigned".to_owned(),
        Some(name) => tackle::model::assignee_label(name).to_owned(),
    };
    let assignees = assignee_choices(options, filter.assignee.as_deref());
    toolbar_picker(
        ui,
        "quick_assignee",
        &assignee_text,
        filter.assignee.is_some(),
        |ui| {
            ui.selectable_value(&mut filter.assignee, None, "All assignees");
            ui.selectable_value(&mut filter.assignee, Some(String::new()), "Unassigned");
            for name in &assignees {
                ui.selectable_value(
                    &mut filter.assignee,
                    Some(name.clone()),
                    tackle::model::assignee_label(name),
                );
            }
        },
    );
    let priority_text = match filter.priorities.as_slice() {
        [] => "All priorities".to_owned(),
        [priority] => priority.label().to_owned(),
        many => format!("{} priorities", many.len()),
    };
    toolbar_picker(
        ui,
        "quick_priority",
        &priority_text,
        !filter.priorities.is_empty(),
        |ui| {
            if ui
                .selectable_label(filter.priorities.is_empty(), "All priorities")
                .clicked()
            {
                filter.priorities.clear();
            }
            for priority in Priority::ALL {
                if ui
                    .selectable_label(filter.priorities == [priority], priority.label())
                    .clicked()
                {
                    filter.priorities = vec![priority];
                }
            }
        },
    );
    (filter != *current).then_some(filter)
}

/// AI first, then workspace members and anyone already assigned, without repeats.
fn assignee_choices(options: &Options<'_>, current: Option<&str>) -> Vec<String> {
    let project_ids: std::collections::HashSet<_> = options
        .workspace
        .projects
        .iter()
        .filter(|p| p.teamspace_id == options.teamspace)
        .map(|p| p.id)
        .collect();
    let mut seen = std::collections::HashSet::new();
    [AI_ASSIGNEE]
        .into_iter()
        .chain(collaborators::member_assignees(
            options.username,
            options.members,
        ))
        .chain(
            options
                .workspace
                .issues
                .iter()
                .filter(|i| project_ids.contains(&i.project_id))
                .map(|i| i.assignee.as_str()),
        )
        .chain(current)
        .filter(|name| !name.is_empty() && seen.insert(*name))
        .map(str::to_owned)
        .collect()
}

fn toolbar_picker(
    ui: &mut egui::Ui,
    id: &str,
    text: &str,
    active: bool,
    contents: impl FnOnce(&mut egui::Ui),
) {
    let colors = crate::theme::palette(ui.ctx());
    let galley_width = ui
        .painter()
        .layout_no_wrap(text.into(), egui::FontId::proportional(11.0), colors.text)
        .size()
        .x;
    // Like the web select, the control grows with its value up to 124 points.
    let width = (galley_width + 34.0).min(124.0);
    let response = ui
        .scope(move |ui| {
            let widgets = &mut ui.visuals_mut().widgets;
            for state in [
                &mut widgets.inactive,
                &mut widgets.hovered,
                &mut widgets.active,
            ] {
                state.corner_radius = egui::CornerRadius::same(6);
            }
            widgets.inactive.weak_bg_fill = colors.card;
            widgets.inactive.bg_fill = colors.card;
            widgets.inactive.bg_stroke = Stroke::new(
                1.0_f32,
                if active {
                    design::mix(colors.border, colors.accent, 0.35)
                } else {
                    colors.border
                },
            );
            widgets.hovered.weak_bg_fill = colors.hover;
            widgets.hovered.bg_stroke =
                Stroke::new(1.0_f32, design::mix(colors.border, colors.accent, 0.5));
            ui.spacing_mut().button_padding = Vec2::new(8.0, 0.0);
            ui.spacing_mut().interact_size.y = TOOLBAR_CONTROL_HEIGHT;
            egui::ComboBox::from_id_salt(id)
                .selected_text(RichText::new(text).size(11.0).color(if active {
                    colors.accent
                } else {
                    colors.text
                }))
                .width(width)
                .height(280.0)
                .truncate()
                .icon(move |ui, rect, _, _| {
                    design::draw(
                        ui.painter(),
                        rect.shrink(2.0),
                        design::Icon::ChevronDown,
                        colors.muted,
                    )
                })
                .popup_style(egui::style::StyleModifier::from(
                    move |style: &mut egui::Style| menu_style(style, colors, 1.0),
                ))
                .show_ui(ui, |ui| {
                    ui.set_min_width(150.0);
                    ui.set_max_width(240.0);
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                    contents(ui);
                })
                .response
        })
        .inner;
    ui.interact(
        response.rect,
        Id::new(("toolbar_filter", id)),
        egui::Sense::hover(),
    );
}

fn panel_header(ui: &mut egui::Ui, id: Id, column: Option<Status>, active: usize) {
    let colors = crate::theme::palette(ui.ctx());
    Frame::new()
        .inner_margin(margin(16.0, 16.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = s(12.0);
                let (mark, _) = ui.allocate_exact_size(Vec2::splat(s(34.0)), egui::Sense::hover());
                ui.painter().rect_filled(
                    mark,
                    radius(8.0),
                    design::mix(colors.card, colors.accent, 0.10),
                );
                if let Some(status) = column {
                    crate::draw_status(ui.painter(), mark.shrink(s(9.0)), status);
                } else {
                    design::draw(
                        ui.painter(),
                        mark.shrink(s(9.0)),
                        design::Icon::Filter,
                        colors.accent,
                    );
                }
                let title_width =
                    (ui.available_width() - s(if active > 0 { 118.0 } else { 43.0 })).max(s(200.0));
                ui.allocate_ui_with_layout(
                    Vec2::new(title_width, s(34.0)),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.spacing_mut().item_spacing.y = s(4.0);
                        ui.label(
                            RichText::new(column.map_or_else(
                                || "Advanced filters".into(),
                                |status| format!("{} filters", status.label()),
                            ))
                            .font(design::semibold(s(15.0)))
                            .color(colors.text),
                        );
                        ui.label(
                            RichText::new(if column.is_some() {
                                "Saved for this column in the current view"
                            } else {
                                "A focused view of your issues"
                            })
                            .size(s(11.0))
                            .color(colors.muted),
                        );
                    },
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let close = design::icon_button_sized(
                        ui,
                        design::Icon::Close,
                        "Discard filter changes",
                        s(25.0),
                    );
                    ui.interact(close.rect, id.with("cancel"), egui::Sense::hover());
                    if close.clicked() {
                        ui.close();
                    }
                    if active > 0 {
                        design::mono_pill_sized(
                            ui,
                            &format!("{active} active"),
                            colors.accent,
                            s(10.5),
                        );
                    }
                });
            });
        });
}

fn divider(ui: &mut egui::Ui) {
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover());
    design::hairline(ui.painter(), rect.left_center(), rect.right_center());
}

fn section(ui: &mut egui::Ui, label: &str) {
    let colors = crate::theme::palette(ui.ctx());
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .font(design::semibold(s(11.5)))
                .color(colors.muted),
        );
        let hint = match label { "Workflow" => Some("Match any selected option"), "Dates" => Some("Local timezone"), _ => None };
        if let Some(hint) = hint {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(hint).size(s(10.0)).color(colors.subtle)).on_hover_text(if label == "Dates" {
                    "Weeks begin Monday. Dated windows exclude unknown dates. Date ranges include both endpoints."
                } else { "Select multiple statuses or priorities to match any of them. All other conditions must match." });
            });
        }
    });
    ui.add_space(s(6.0));
}

fn fields(
    ui: &mut egui::Ui,
    filter: &mut IssueFilter,
    options: &Options<'_>,
    column: bool,
    estimates: &mut [String; 2],
) {
    let colors = crate::theme::palette(ui.ctx());
    ui.spacing_mut().item_spacing = Vec2::new(s(6.0), s(4.0));
    section(ui, "Workflow");
    if !column {
        caption(ui, "Status", !filter.statuses.is_empty());
        ui.horizontal_wrapped(|ui| {
            for status in Status::ALL {
                let selected = filter.statuses.contains(&status);
                if choice(ui, status.label(), selected, Choice::Status(status)).clicked() {
                    toggle(&mut filter.statuses, status);
                }
            }
        });
        ui.add_space(s(8.0));
    }
    caption(ui, "Priority", !filter.priorities.is_empty());
    ui.horizontal_wrapped(|ui| {
        for priority in Priority::ALL {
            let selected = filter.priorities.contains(&priority);
            if choice(ui, priority.label(), selected, Choice::Priority(priority)).clicked() {
                toggle(&mut filter.priorities, priority);
            }
        }
    });
    ui.add_space(s(14.0));
    section(ui, "Dates");
    ui.columns(2, |columns| {
        date_picker(&mut columns[0], "Created", &mut filter.created);
        date_picker(&mut columns[1], "Completed", &mut filter.completed);
    });
    ui.add_space(s(14.0));
    section(ui, "People & organization");
    let projects: Vec<_> = options
        .workspace
        .projects
        .iter()
        .filter(|p| p.teamspace_id == options.teamspace)
        .collect();
    let project_ids: std::collections::HashSet<_> = projects.iter().map(|p| p.id).collect();
    let issues: Vec<_> = options
        .workspace
        .issues
        .iter()
        .filter(|i| project_ids.contains(&i.project_id))
        .collect();
    ui.columns(2, |columns| {
        string_picker(
            &mut columns[0],
            "Assignee",
            &mut filter.assignee,
            "Unassigned",
            collaborators::member_assignees(options.username, options.members)
                .chain([AI_ASSIGNEE])
                .chain(issues.iter().map(|i| i.assignee.as_str())),
        );
        string_picker(
            &mut columns[1],
            "Label",
            &mut filter.label,
            "No label",
            issues.iter().map(|i| i.label.as_str()),
        );
    });
    ui.add_space(s(8.0));
    ui.columns(2, |columns| {
        let cycles = options
            .workspace
            .teamspaces
            .iter()
            .find(|team| team.id == options.teamspace)
            .map_or(&[][..], |team| team.cycles.as_slice());
        string_picker_with(
            &mut columns[0],
            "Cycle",
            &mut filter.cycle,
            "No cycle",
            super::cycle_editor::ordered(cycles)
                .into_iter()
                .map(|cycle| cycle.name.as_str()),
            issues.iter().map(|i| i.cycle.as_str()),
        );
        field(&mut columns[1], "Project", filter.project.is_some(), |ui| {
            let selected = filter.project.map_or("Any project".into(), |id| {
                projects
                    .iter()
                    .find(|p| p.id == id)
                    .map_or_else(|| format!("Missing project #{id}"), |p| p.name.clone())
            });
            picker(ui, "Project", &selected, filter.project.is_some(), |ui| {
                ui.selectable_value(&mut filter.project, None, "Any project");
                for p in &projects {
                    ui.selectable_value(&mut filter.project, Some(p.id), &p.name);
                }
            });
        });
    });
    ui.add_space(s(14.0));
    section(ui, "Details");
    ui.columns(2, |columns| {
        bool_picker(
            &mut columns[0],
            "Starred",
            &mut filter.starred,
            "Starred",
            "Not starred",
        );
        bool_picker(
            &mut columns[1],
            "Pictures",
            &mut filter.pictures,
            "Has pictures",
            "No pictures",
        );
    });
    ui.add_space(s(8.0));
    ui.columns(2, |columns| {
        field(
            &mut columns[0],
            "Subtasks",
            filter.subtasks != SubtaskFilter::Any,
            |ui| {
                let values = [
                    (SubtaskFilter::Any, "Any progress"),
                    (SubtaskFilter::None, "No subtasks"),
                    (SubtaskFilter::Incomplete, "Has incomplete"),
                    (SubtaskFilter::Complete, "All complete"),
                ];
                let text = values
                    .iter()
                    .find(|(value, _)| *value == filter.subtasks)
                    .map_or("Any progress", |(_, label)| *label);
                picker(
                    ui,
                    "Subtasks",
                    text,
                    filter.subtasks != SubtaskFilter::Any,
                    |ui| {
                        for (value, label) in values {
                            ui.selectable_value(&mut filter.subtasks, value, label);
                        }
                    },
                );
            },
        );
        field(
            &mut columns[1],
            "Estimate",
            filter.estimate_min.is_some() || filter.estimate_max.is_some(),
            |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = s(6.0);
                    let width = (ui.available_width() - s(20.0)) / 2.0;
                    estimate(ui, &mut estimates[0], "Min", width);
                    ui.label(RichText::new("–").color(colors.subtle));
                    estimate(ui, &mut estimates[1], "Max", width);
                });
            },
        );
    });
}

fn caption(ui: &mut egui::Ui, label: &str, active: bool) {
    let colors = crate::theme::palette(ui.ctx());
    ui.label(
        RichText::new(label)
            .font(design::medium(s(11.0)))
            .color(if active { colors.text } else { colors.muted }),
    );
}

fn field(ui: &mut egui::Ui, label: &str, active: bool, contents: impl FnOnce(&mut egui::Ui)) {
    ui.push_id(label, |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = s(5.0);
            caption(ui, label, active);
            contents(ui);
        });
    });
}

fn picker(
    ui: &mut egui::Ui,
    label: &str,
    text: &str,
    active: bool,
    contents: impl FnOnce(&mut egui::Ui),
) {
    let colors = crate::theme::palette(ui.ctx());
    let response = ui
        .scope(move |ui| {
            let widgets = &mut ui.visuals_mut().widgets;
            widgets.inactive.weak_bg_fill = colors.bg;
            widgets.inactive.bg_fill = colors.bg;
            widgets.inactive.bg_stroke = Stroke::new(
                1.0_f32,
                if active {
                    design::mix(colors.border, colors.accent, 0.35)
                } else {
                    colors.border
                },
            );
            widgets.inactive.corner_radius = egui::CornerRadius::same(radius(6.0));
            widgets.hovered.bg_stroke =
                Stroke::new(1.0_f32, design::mix(colors.border, colors.accent, 0.5));
            ui.spacing_mut().button_padding = Vec2::new(s(10.0), s(8.0));
            egui::ComboBox::from_id_salt(label)
                .selected_text(RichText::new(text).size(s(11.5)).color(if active {
                    colors.text
                } else {
                    colors.muted
                }))
                .width(ui.available_width())
                .height(s(240.0))
                .truncate()
                .icon(move |ui, rect, _, _| {
                    design::draw(
                        ui.painter(),
                        rect.shrink(s(2.0)),
                        design::Icon::ChevronDown,
                        colors.muted,
                    )
                })
                .popup_style(egui::style::StyleModifier::from(
                    move |style: &mut egui::Style| picker_style(style, colors),
                ))
                .show_ui(ui, |ui| {
                    ui.set_max_width(s(280.0));
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                    contents(ui);
                })
                .response
        })
        .inner;
    ui.interact(
        response.rect,
        Id::new(("filter_choice", label)),
        egui::Sense::hover(),
    );
}

fn picker_style(style: &mut egui::Style, colors: crate::theme::Palette) {
    menu_style(style, colors, SCALE);
}

/// The shared dropdown menu at `scale`: 1.0 for toolbar menus, `SCALE` inside the panel.
fn menu_style(style: &mut egui::Style, colors: crate::theme::Palette, scale: f32) {
    design::dropdown_style(style, colors);
    if scale != 1.0 {
        scale_style(style);
    }
    let frame = design::dropdown_frame(colors);
    let px = |value: i8| (f32::from(value) * scale).round() as i8;
    style.spacing.menu_margin =
        Margin::symmetric(px(frame.inner_margin.left), px(frame.inner_margin.top));
    style.visuals.menu_corner_radius =
        egui::CornerRadius::same((f32::from(frame.corner_radius.nw) * scale).round() as u8);
    style.visuals.popup_shadow = frame.shadow;
    style.visuals.window_fill = frame.fill;
    style.visuals.window_stroke = frame.stroke;
}

enum Choice {
    Status(Status),
    Priority(Priority),
}
fn choice(ui: &mut egui::Ui, label: &str, selected: bool, kind: Choice) -> egui::Response {
    let colors = crate::theme::palette(ui.ctx());
    let color = match kind {
        Choice::Status(status) => crate::status_color(status, colors),
        Choice::Priority(priority) => crate::priority_color(priority, colors),
    };
    let galley = ui.painter().layout_no_wrap(
        label.into(),
        design::medium(s(11.0)),
        if selected { colors.text } else { colors.muted },
    );
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(galley.size().x + s(34.0), s(28.0)),
        egui::Sense::hover(),
    );
    let field = match kind {
        Choice::Status(_) => "Status",
        Choice::Priority(_) => "Priority",
    };
    let response = ui.interact(
        rect,
        Id::new(("filter_option", field, label)),
        egui::Sense::click(),
    );
    let fill = if selected {
        design::mix(colors.card, color, 0.13)
    } else if response.hovered() {
        design::mix(colors.card, colors.text, 0.04)
    } else {
        colors.bg
    };
    ui.painter().rect_filled(rect, radius(6.0), fill);
    ui.painter().rect_stroke(
        rect,
        radius(6.0),
        Stroke::new(
            1.0_f32,
            if selected || response.has_focus() {
                design::mix(colors.border, color, 0.65)
            } else {
                colors.border
            },
        ),
        egui::StrokeKind::Inside,
    );
    let mark = Rect::from_center_size(
        rect.left_center() + Vec2::new(s(13.0), 0.0),
        Vec2::splat(s(13.0)),
    );
    match kind {
        Choice::Status(status) => crate::draw_status(ui.painter(), mark, status),
        Choice::Priority(priority) => design::draw_priority(ui.painter(), mark, priority),
    }
    ui.painter().galley(
        rect.left_center() + Vec2::new(s(25.0), -galley.size().y / 2.0),
        galley,
        colors.text,
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            ui.is_enabled(),
            selected,
            label,
        )
    });
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn toggle<T: Copy + PartialEq>(values: &mut Vec<T>, value: T) {
    if values.contains(&value) {
        values.retain(|item| *item != value);
    } else {
        values.push(value);
    }
}

fn string_picker<'a>(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut Option<String>,
    empty: &str,
    values: impl Iterator<Item = &'a str>,
) {
    string_picker_with(ui, label, value, empty, std::iter::empty(), values);
}

/// `leading` choices keep their order ahead of the remaining sorted values.
fn string_picker_with<'a>(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut Option<String>,
    empty: &str,
    leading: impl Iterator<Item = &'a str>,
    values: impl Iterator<Item = &'a str>,
) {
    let leading: Vec<&str> = leading.collect();
    let mut values: std::collections::BTreeSet<_> = values
        .filter(|s| !s.is_empty() && !leading.contains(s))
        .collect();
    let option_label: fn(&str) -> &str = if label == "Assignee" {
        tackle::model::assignee_label
    } else {
        |s| s
    };
    if let Some(current) = value
        .as_deref()
        .filter(|s| !s.is_empty() && !leading.contains(s))
    {
        values.insert(current);
    }
    let values: Vec<String> = leading
        .into_iter()
        .chain(values)
        .map(str::to_owned)
        .collect();
    field(ui, label, value.is_some(), |ui| {
        let text = value.as_deref().map_or_else(
            || format!("Any {}", label.to_lowercase()),
            |s| {
                if s.is_empty() {
                    empty.to_owned()
                } else {
                    option_label(s).to_owned()
                }
            },
        );
        picker(ui, label, &text, value.is_some(), |ui| {
            ui.selectable_value(value, None, "Any");
            ui.selectable_value(value, Some(String::new()), empty);
            for option in values {
                ui.selectable_value(value, Some(option.clone()), option_label(&option));
            }
        });
    });
}

fn bool_picker(ui: &mut egui::Ui, label: &str, value: &mut Option<bool>, yes: &str, no: &str) {
    field(ui, label, value.is_some(), |ui| {
        picker(
            ui,
            label,
            value.map_or("Any", |v| if v { yes } else { no }),
            value.is_some(),
            |ui| {
                ui.selectable_value(value, None, "Any");
                ui.selectable_value(value, Some(true), yes);
                ui.selectable_value(value, Some(false), no);
            },
        );
    });
}

fn estimate(ui: &mut egui::Ui, text: &mut String, label: &str, width: f32) {
    let response = ui.add_sized(
        [width, s(31.0)],
        crate::design::text_field(
            egui::TextEdit::singleline(text)
                .id_salt(label)
                .hint_text(label)
                .font(egui::FontId::proportional(s(11.5)))
                .margin(Vec2::new(s(9.0), s(8.0))),
        ),
    );
    ui.interact(
        response.rect,
        Id::new(("filter_estimate", label)),
        egui::Sense::hover(),
    );
}

fn date_label(window: DateWindow) -> &'static str {
    DATE_WINDOWS
        .iter()
        .find(|(value, _)| *value == window)
        .map_or("All time", |(_, label)| *label)
}
fn date_picker(ui: &mut egui::Ui, label: &str, value: &mut DateFilter) {
    field(ui, label, value.window != DateWindow::Any, |ui| {
        picker(
            ui,
            label,
            date_label(value.window),
            value.window != DateWindow::Any,
            |ui| {
                for (window, text) in DATE_WINDOWS {
                    ui.selectable_value(&mut value.window, window, text);
                }
            },
        );
        if value.window == DateWindow::Custom {
            for (endpoint, text) in [("From", &mut value.from), ("Through", &mut value.through)] {
                ui.add(crate::design::text_field(
                    egui::TextEdit::singleline(text)
                        .id_salt(endpoint)
                        .hint_text(format!("{endpoint} YYYY-MM-DD"))
                        .desired_width(ui.available_width())
                        .font(egui::FontId::proportional(s(11.0)))
                        .margin(Vec2::new(s(9.0), s(8.0))),
                ));
            }
        }
    });
}
