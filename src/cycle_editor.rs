//! Draft editor for a teamspace's dated cycles. Edits stay local until Save.
use super::design::{self, Icon, icon_button, mix};
use chrono::NaiveDate;
use eframe::egui::{self, Align, FontId, Frame, Id, Layout, Margin, RichText, Stroke, Vec2};
use tackle::model::{Cycle, CycleDraft, CycleState, Workspace};

const DATE_FORMAT: &str = "%Y-%m-%d";
const WIDTH: f32 = 560.0;

#[derive(Clone, Debug)]
pub struct Row {
    pub id: Option<u64>,
    original: String,
    pub name: String,
    pub start: String,
    pub end: String,
    /// Issues that reference the saved name, which Save renames or clears.
    issues: usize,
}

#[derive(Clone, Debug)]
pub struct Draft {
    pub teamspace: u64,
    pub rows: Vec<Row>,
    /// A saved cycle with issues waiting for delete confirmation.
    pub confirm_delete: Option<usize>,
    focus: Option<usize>,
}

#[derive(Default)]
pub struct Actions {
    pub close: bool,
    pub save: bool,
}

impl Draft {
    pub fn new(state: &Workspace, teamspace: u64) -> Self {
        let cycles = state
            .teamspaces
            .iter()
            .find(|team| team.id == teamspace)
            .map_or(&[][..], |team| team.cycles.as_slice());
        Self {
            teamspace,
            rows: cycles
                .iter()
                .map(|cycle| Row {
                    id: Some(cycle.id),
                    original: cycle.name.clone(),
                    name: cycle.name.clone(),
                    start: cycle.start.format(DATE_FORMAT).to_string(),
                    end: cycle.end.format(DATE_FORMAT).to_string(),
                    issues: state.issues_in_cycle(teamspace, &cycle.name),
                })
                .collect(),
            confirm_delete: None,
            focus: None,
        }
    }

    /// Append a two-week cycle that starts after the latest one (or today).
    pub fn add(&mut self, today: NaiveDate) {
        let start = self
            .rows
            .iter()
            .filter_map(|row| parse(&row.end))
            .max()
            .and_then(|end| end.succ_opt())
            .unwrap_or(today);
        let end = start + chrono::Days::new(13);
        let name = (self.rows.len() + 1..)
            .map(|n| format!("Cycle {n}"))
            .find(|name| {
                !self
                    .rows
                    .iter()
                    .any(|row| row.name.trim().eq_ignore_ascii_case(name))
            })
            .unwrap_or_default();
        self.rows.push(Row {
            id: None,
            original: String::new(),
            name,
            start: start.format(DATE_FORMAT).to_string(),
            end: end.format(DATE_FORMAT).to_string(),
            issues: 0,
        });
        self.focus = Some(self.rows.len() - 1);
    }

    /// Remove a row, asking first when Save would clear the cycle from issues.
    pub fn delete(&mut self, index: usize) {
        if self.rows[index].issues > 0 && self.confirm_delete != Some(index) {
            self.confirm_delete = Some(index);
        } else {
            self.rows.remove(index);
            self.confirm_delete = None;
        }
    }

    /// The first problem with each row, matching what Save would reject.
    pub fn errors(&self) -> Vec<Option<String>> {
        self.rows
            .iter()
            .enumerate()
            .map(|(index, row)| {
                let name = row.name.trim();
                if name.is_empty() {
                    return Some("Give this cycle a name.".into());
                }
                if self.rows[..index]
                    .iter()
                    .any(|other| other.name.trim().to_lowercase() == name.to_lowercase())
                {
                    return Some("Another cycle already uses this name.".into());
                }
                match (parse(&row.start), parse(&row.end)) {
                    (None, _) | (_, None) => Some("Use dates like 2026-11-30.".into()),
                    (Some(start), Some(end)) if end < start => {
                        Some("The end date is before the start date.".into())
                    }
                    _ => None,
                }
            })
            .collect()
    }

    pub fn changes(&self) -> Result<Vec<CycleDraft>, String> {
        if let Some(error) = self.errors().into_iter().flatten().next() {
            return Err(error);
        }
        Ok(self
            .rows
            .iter()
            .filter_map(|row| {
                Some(CycleDraft {
                    id: row.id,
                    name: row.name.trim().into(),
                    start: parse(&row.start)?,
                    end: parse(&row.end)?,
                })
            })
            .collect())
    }
}

fn parse(text: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(text.trim(), DATE_FORMAT).ok()
}

/// State text reuses the workflow colors: amber in progress, green done.
pub fn state_color(state: CycleState, colors: crate::theme::Palette) -> egui::Color32 {
    match state {
        CycleState::Upcoming => colors.muted,
        CycleState::Active => colors.categories[2],
        CycleState::Completed => colors.categories[1],
    }
}

/// Cycles ordered by start date, then name, for pickers and filters.
pub fn ordered(cycles: &[Cycle]) -> Vec<&Cycle> {
    let mut sorted: Vec<_> = cycles.iter().collect();
    sorted.sort_by(|a, b| a.start.cmp(&b.start).then_with(|| a.name.cmp(&b.name)));
    sorted
}

pub fn show(
    ui: &mut egui::Ui,
    draft: &mut Draft,
    workspace_name: &str,
    today: NaiveDate,
    error: &str,
    read_only: bool,
) -> Actions {
    let colors = crate::theme::palette(ui.ctx());
    let mut actions = Actions::default();
    ui.set_width(WIDTH);
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    Frame::new()
        .inner_margin(Margin::symmetric(24, 18))
        .show(ui, |ui| {
            ui.set_width(WIDTH - 48.0);
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(36.0), egui::Sense::hover());
                ui.painter()
                    .rect_filled(rect, 9, mix(colors.card, colors.accent, 0.12));
                ui.painter().rect_stroke(
                    rect,
                    9,
                    Stroke::new(1.0_f32, mix(colors.border, colors.accent, 0.25)),
                    egui::StrokeKind::Inside,
                );
                design::draw(
                    ui.painter(),
                    rect.shrink(9.0),
                    Icon::Calendar,
                    colors.accent,
                );
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 5.0;
                    ui.label(RichText::new("Cycles").font(design::semibold(18.0)));
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("Dated cycles for {workspace_name}."))
                                .size(10.0)
                                .color(colors.muted),
                        )
                        .truncate(),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, Icon::Close, "Close · Escape").clicked() {
                        actions.close = true;
                    }
                });
            });
        });
    rule(ui);
    let errors = draft.errors();
    Frame::new().inner_margin(24).show(ui, |ui| {
        ui.set_width(WIDTH - 48.0);
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for (text, width) in [("Name", 196.0), ("Starts", 104.0), ("Ends", 104.0)] {
                ui.allocate_ui_with_layout(
                    Vec2::new(width, 14.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.set_min_width(width);
                        ui.add_space(2.0);
                        ui.label(RichText::new(text).size(10.5).color(colors.muted));
                    },
                );
            }
        });
        if draft.rows.is_empty() {
            ui.add_space(4.0);
            ui.label(
                RichText::new("No cycles yet. Add one to plan work in dated cycles.")
                    .size(11.0)
                    .color(colors.muted),
            );
        }
        egui::ScrollArea::vertical()
            .id_salt("cycle_rows")
            .max_height(320.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let mut delete = None;
                for (index, row) in draft.rows.iter_mut().enumerate() {
                    ui.push_id(("cycle_row", index), |ui| {
                        cycle_row(ui, index, row, today, read_only, &mut delete);
                        if draft.focus == Some(index) {
                            ui.memory_mut(|memory| {
                                memory.request_focus(Id::new(("cycle_name", index)));
                            });
                        }
                        let note = match &errors[index] {
                            Some(error) => Some((error.clone(), colors.danger)),
                            None if row.id.is_some()
                                && row.issues > 0
                                && row.name.trim() != row.original =>
                            {
                                Some((renames(row.issues, &row.original), colors.muted))
                            }
                            None => None,
                        };
                        if let Some((text, color)) = note {
                            ui.label(RichText::new(text).size(10.5).color(color));
                        }
                        if draft.confirm_delete == Some(index) {
                            delete_confirmation(
                                ui,
                                row,
                                index,
                                &mut delete,
                                &mut draft.confirm_delete,
                            );
                        }
                    });
                    ui.add_space(4.0);
                }
                draft.focus = None;
                if let Some(index) = delete {
                    draft.delete(index);
                }
            });
        ui.add_space(6.0);
        let add = ui.add_enabled(
            !read_only,
            egui::Button::new(RichText::new("+  Add cycle").size(11.0))
                .min_size(Vec2::new(96.0, 28.0)),
        );
        ui.interact(add.rect, Id::new("cycle_add"), egui::Sense::hover());
        if add.clicked() {
            draft.add(today);
        }
        if !error.is_empty() {
            ui.add_space(8.0);
            super::feedback::error(ui, "cycle_error", "Couldn’t save cycles", error);
        }
    });
    rule(ui);
    Frame::new()
        .inner_margin(Margin::symmetric(24, 14))
        .show(ui, |ui| {
            ui.set_width(WIDTH - 48.0);
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.horizontal(|ui| {
                design::mono_pill(ui, "⌘↵", colors.muted);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    // Like other dialogs, Save stays visible; invalid rows reject it
                    // with the first inline error and nothing is written.
                    let save = super::primary(ui, "Save");
                    ui.interact(save.rect, Id::new("cycles_save"), egui::Sense::hover());
                    if save.clicked() && !read_only {
                        actions.save = true;
                    }
                    if ui
                        .add(egui::Button::new("Cancel").min_size(Vec2::new(64.0, 30.0)))
                        .clicked()
                    {
                        actions.close = true;
                    }
                });
            });
        });
    actions
}

fn renames(count: usize, original: &str) -> String {
    format!(
        "Save renames “{original}” on {count} {}.",
        if count == 1 { "issue" } else { "issues" }
    )
}

fn cycle_row(
    ui: &mut egui::Ui,
    index: usize,
    row: &mut Row,
    today: NaiveDate,
    read_only: bool,
    delete: &mut Option<usize>,
) {
    let colors = crate::theme::palette(ui.ctx());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.add_enabled_ui(!read_only, |ui| {
            ui.add_sized(
                [196.0, 30.0],
                egui::TextEdit::singleline(&mut row.name)
                    .id(Id::new(("cycle_name", index)))
                    .font(FontId::proportional(12.0))
                    .margin(Vec2::new(10.0, 8.0))
                    .hint_text("Cycle name"),
            );
            for (value, id) in [(&mut row.start, "cycle_start"), (&mut row.end, "cycle_end")] {
                ui.add_sized(
                    [104.0, 30.0],
                    egui::TextEdit::singleline(value)
                        .id(Id::new((id, index)))
                        .font(FontId::monospace(11.5))
                        .margin(Vec2::new(10.0, 8.0))
                        .hint_text("YYYY-MM-DD"),
                );
            }
        });
        if let (Some(start), Some(end)) = (parse(&row.start), parse(&row.end))
            && start <= end
        {
            let state = Cycle {
                id: 0,
                name: String::new(),
                start,
                end,
            }
            .state(today);
            ui.label(
                RichText::new(state.label())
                    .size(10.5)
                    .color(state_color(state, colors)),
            );
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_enabled_ui(!read_only, |ui| {
                let label = format!("Delete cycle {}", row.name.trim());
                if design::icon_button_with_id(
                    ui,
                    Id::new(("cycle_delete", index)),
                    Icon::Trash,
                    &label,
                )
                .clicked()
                {
                    *delete = Some(index);
                }
            });
        });
    });
}

fn delete_confirmation(
    ui: &mut egui::Ui,
    row: &Row,
    index: usize,
    delete: &mut Option<usize>,
    pending: &mut Option<usize>,
) {
    let colors = crate::theme::palette(ui.ctx());
    ui.add_space(4.0);
    Frame::new()
        .inner_margin(10)
        .fill(mix(colors.card, colors.danger, 0.035))
        .stroke(Stroke::new(
            1.0_f32,
            mix(colors.border, colors.danger, 0.22),
        ))
        .corner_radius(8)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.add(
                    egui::Label::new(
                        RichText::new(format!(
                            "Delete “{}”? Save clears it from {} {}.",
                            row.original,
                            row.issues,
                            if row.issues == 1 { "issue" } else { "issues" }
                        ))
                        .size(11.0)
                        .color(colors.muted),
                    )
                    .wrap(),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let confirm = ui.add(
                        egui::Button::new(
                            RichText::new("Delete cycle")
                                .size(10.5)
                                .color(colors.danger),
                        )
                        .fill(mix(colors.card, colors.danger, 0.06))
                        .stroke(Stroke::new(
                            1.0_f32,
                            mix(colors.border, colors.danger, 0.25),
                        )),
                    );
                    ui.interact(
                        confirm.rect,
                        Id::new(("cycle_delete_confirm", index)),
                        egui::Sense::hover(),
                    );
                    if confirm.clicked() {
                        *delete = Some(index);
                    }
                    if ui.button("Keep").clicked() {
                        *pending = None;
                    }
                });
            });
        });
}

fn rule(ui: &mut egui::Ui) {
    let colors = crate::theme::palette(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(Vec2::new(WIDTH, 1.0), egui::Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0_f32, colors.border),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(text: &str) -> NaiveDate {
        parse(text).unwrap()
    }

    #[test]
    fn rows_report_inline_errors_and_new_cycles_follow_the_latest() {
        let mut draft = Draft {
            teamspace: 1,
            rows: vec![],
            confirm_delete: None,
            focus: None,
        };
        draft.add(day("2026-11-30"));
        draft.add(day("2026-11-30"));
        assert_eq!(draft.rows[0].name, "Cycle 1");
        assert_eq!(
            (draft.rows[1].start.as_str(), draft.rows[1].end.as_str()),
            ("2026-12-14", "2026-12-27")
        );
        assert!(draft.errors().iter().all(Option::is_none));
        draft.rows[1].name = " cycle 1 ".into();
        draft.rows[0].end = "2026-11-01".into();
        let errors = draft.errors();
        assert!(errors[0].as_deref().unwrap().contains("before"));
        assert!(errors[1].as_deref().unwrap().contains("already"));
        assert!(draft.changes().is_err());
        draft.rows[0].end = "2026-13-01".into();
        assert!(draft.errors()[0].as_deref().unwrap().contains("dates like"));
    }

    #[test]
    fn pickers_order_cycles_by_start_date_then_name() {
        let cycle = |id, name: &str, start| Cycle {
            id,
            name: name.into(),
            start: day(start),
            end: day("2027-01-01"),
        };
        let cycles = [
            cycle(1, "Later", "2026-12-07"),
            cycle(2, "B", "2026-11-23"),
            cycle(3, "A", "2026-11-23"),
        ];
        let names: Vec<_> = ordered(&cycles).iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["A", "B", "Later"]);
    }
}
