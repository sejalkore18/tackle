use eframe::egui::{self, Id, Key, Modifiers, Rect, Response, RichText};

type ShortcutRow = (&'static str, &'static [&'static str]);

const NAVIGATION: &[ShortcutRow] = &[
    ("Search issues", &["⌘F"]),
    ("Board", &["⌘1"]),
    ("List", &["⌘2"]),
    ("Today", &["⌘3"]),
    ("Projects", &["⌘4"]),
    ("Settings", &["⌘,"]),
    ("Keyboard shortcuts", &["⌘/"]),
];
const CREATE: &[ShortcutRow] = &[
    ("New issue", &["N", "⌘N"]),
    ("New project", &["⌘⇧N"]),
    ("New workspace", &["⌘⌥N"]),
];
const MOVE: &[ShortcutRow] = &[
    ("Focus first search result", &["↓"]),
    ("Open first search result", &["Return"]),
    ("Move issue up / down", &["⌘⌥↑", "⌘⌥↓"]),
    ("Previous / next status", &["⌘⌥←", "⌘⌥→"]),
];
const SAVE: &[ShortcutRow] = &[
    ("Save changes", &["⌘Return"]),
    ("Save & open previous issue", &["⌘⇧↑"]),
    ("Save & open next issue", &["⌘⇧↓"]),
    ("Discard draft & close", &["Esc"]),
];
const FOCUS: &[ShortcutRow] = &[
    ("Next control", &["Tab"]),
    ("Previous control", &["⇧Tab"]),
    ("Activate control / open issue", &["Return", "Space"]),
    ("Previous / next menu choice", &["↑", "↓"]),
    ("Close menu / preview · cancel drag", &["Esc"]),
];
const TEXT: &[ShortcutRow] = &[
    ("Select all", &["⌘A"]),
    ("Copy / paste", &["⌘C", "⌘V"]),
    ("Undo / redo", &["⌘Z", "⌘⇧Z"]),
    ("New line in a description", &["Return"]),
    ("Add subtask / finish subtask edit", &["Return"]),
];
const REFERENCE: &[ShortcutRow] = &[
    ("Workspace / editor / controls", &["⌘1", "⌘2", "⌘3"]),
    ("Scroll", &["↑", "↓"]),
    ("Scroll a page", &["Page Up", "Page Down"]),
    ("Scroll to top / bottom", &["Home", "End"]),
];

/// Keyboard equivalents of board drag moves, using the same visible ordering
/// and commit path as pointer moves. No drafts or embedded pictures are cloned.
pub fn issue_move(
    ctx: &egui::Context,
    issues: &[&super::Issue],
    list: bool,
) -> Option<super::IssueAction> {
    let focused = ctx.memory(|memory| memory.focused())?;
    let issue = issues.iter().find(|issue| {
        focused == Id::new((if list { "issue_list" } else { "issue_click" }, issue.id))
    })?;
    let modifiers = Modifiers::COMMAND | Modifiers::ALT;
    let direction = ctx.input_mut(|input| {
        [
            Key::ArrowUp,
            Key::ArrowDown,
            Key::ArrowLeft,
            Key::ArrowRight,
        ]
        .into_iter()
        .find(|key| input.consume_key(modifiers, *key))
    })?;
    // Cancel egui's spatial focus movement for this command.
    ctx.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
    ctx.data_mut(|data| data.insert_temp(Id::new("keyboard_scroll_target"), focused));
    let (status, before) = match direction {
        Key::ArrowLeft | Key::ArrowRight => {
            let index = super::Status::ALL
                .iter()
                .position(|status| *status == issue.status)?;
            let next = if direction == Key::ArrowLeft {
                index.checked_sub(1)?
            } else {
                index + 1
            };
            (*super::Status::ALL.get(next)?, None)
        }
        _ => {
            let group: Vec<_> = issues
                .iter()
                .filter(|other| other.status == issue.status)
                .collect();
            let index = group.iter().position(|other| other.id == issue.id)?;
            let before = if direction == Key::ArrowUp {
                Some(group.get(index.checked_sub(1)?)?.id)
            } else {
                group.get(index + 1)?;
                group.get(index + 2).map(|other| other.id)
            };
            (issue.status, before)
        }
    };
    Some(super::IssueAction::Move {
        id: issue.id,
        status,
        before,
    })
}

pub const ISSUE_FIELDS: &[(Key, &str, &str)] = &[
    (Key::Num1, "issue_title", "Title"),
    (Key::Num2, "issue_description", "Description"),
    (Key::Num3, "status", "Status"),
    (Key::Num4, "priority", "Priority"),
    (Key::Num5, "issue_assignee_picker", "Assignee"),
    (Key::Num6, "issue_label_picker", "Label"),
    (Key::Num7, "issue_project", "Project (new issues)"),
    (Key::Num8, "issue_cycle", "Cycle"),
    (Key::Num9, "issue_estimate", "Estimate"),
];

pub fn help(ui: &mut egui::Ui) -> bool {
    let colors = crate::theme::palette(ui.ctx());
    use super::design;
    use egui::{Align, Layout};

    let mut close = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new("Keyboard shortcuts").font(design::semibold(20.0)));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            close = design::icon_button(ui, design::Icon::Close, "Close · Escape").clicked();
            design::mono_pill(ui, "Esc", colors.muted);
        });
    });
    ui.add_space(5.0);
    ui.label(
        RichText::new("Navigate your workspace. Keep your hands on the keyboard.")
            .size(12.0)
            .color(colors.muted),
    );
    ui.add_space(18.0);

    let tab_id = Id::new("keyboard_reference_tab");
    let mut tab = ui.data(|data| data.get_temp::<usize>(tab_id).unwrap_or_default());
    let previous = tab;
    for (index, key) in [Key::Num1, Key::Num2, Key::Num3].into_iter().enumerate() {
        if ui.input_mut(|input| input.consume_key(Modifiers::COMMAND, key)) {
            tab = index;
        }
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (index, label) in ["Workspace", "Issue editor", "Controls"].iter().enumerate() {
            if design::filter_tab(ui, label, None, tab == index) {
                tab = index;
            }
        }
    });
    ui.data_mut(|data| data.insert_temp(tab_id, tab));
    ui.add_space(16.0);

    let scroll_id = Id::new("keyboard_reference_scroll");
    let (mut offset, max_offset) =
        ui.data(|data| data.get_temp::<(f32, f32)>(scroll_id).unwrap_or_default());
    if tab != previous {
        offset = 0.0;
    }
    let height = (ui.ctx().content_rect().height() - 300.0).clamp(220.0, 480.0);
    ui.input_mut(|input| {
        for (key, delta) in [
            (Key::ArrowDown, 32.0),
            (Key::ArrowUp, -32.0),
            (Key::PageDown, height * 0.9),
            (Key::PageUp, -height * 0.9),
        ] {
            if input.consume_key(Modifiers::NONE, key) {
                offset = (offset + delta).clamp(0.0, max_offset);
            }
        }
        if input.consume_key(Modifiers::NONE, Key::Home) {
            offset = 0.0;
        }
        if input.consume_key(Modifiers::NONE, Key::End) {
            offset = max_offset;
        }
    });
    let scroll = egui::ScrollArea::vertical()
        .id_salt(scroll_id)
        .max_height(height)
        .vertical_scroll_offset(offset)
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            match tab {
                0 => {
                    shortcut_group(ui, "NAVIGATE", NAVIGATION);
                    shortcut_group(ui, "CREATE", CREATE);
                    note(ui, "Plain N works outside text fields. Global shortcuts pause while a dialog or menu is open.");
                    shortcut_group(ui, "BOARD & LIST", MOVE);
                    note(ui, "Move commands act on the focused issue. Search commands act in the search field.");
                }
                1 => {
                    group(ui, "JUMP TO A FIELD", |ui| {
                        for (index, (_, _, label)) in ISSUE_FIELDS.iter().enumerate() {
                            shortcut_row(ui, label, &[&format!("⌘{}", index + 1)], index > 0);
                        }
                    });
                    note(ui, "Description opens in Write mode. Project can be chosen when creating an issue; dates are recorded automatically.");
                    shortcut_group(ui, "SAVE & NAVIGATE", SAVE);
                    note(ui, "Close property menus before saving. Previous / next saves the current draft before opening another issue.");
                }
                _ => {
                    shortcut_group(ui, "FOCUS & MENUS", FOCUS);
                    note(ui, "Tab stays inside the active dialog. Menus return focus to their trigger when closed.");
                    shortcut_group(ui, "TEXT & SUBTASKS", TEXT);
                    note(ui, "Tab moves out of multiline fields. Paste images in the description with ⌘V.");
                    shortcut_group(ui, "THIS WINDOW", REFERENCE);
                }
            }
        });
    ui.data_mut(|data| {
        data.insert_temp(
            scroll_id,
            (
                scroll.state.offset.y,
                (scroll.content_size.y - scroll.inner_rect.height()).max(0.0),
            ),
        )
    });
    ui.add_space(16.0);
    design::hairline(
        ui.painter(),
        ui.cursor().min,
        ui.cursor().min + egui::vec2(ui.available_width(), 0.0),
    );
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        for (symbol, name) in [("⌘", "Command"), ("⌥", "Option"), ("⇧", "Shift")] {
            design::mono_pill(ui, symbol, colors.muted);
            ui.label(RichText::new(name).size(10.5).color(colors.muted));
            ui.add_space(4.0);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new("⌘1–3 sections · PgUp / PgDn scroll")
                    .size(10.5)
                    .color(colors.subtle),
            );
        });
    });
    close
}

fn note(ui: &mut egui::Ui, text: &str) {
    let colors = crate::theme::palette(ui.ctx());
    ui.add(egui::Label::new(RichText::new(text).size(11.0).color(colors.muted)).wrap());
    ui.add_space(16.0);
}

fn group(ui: &mut egui::Ui, heading: &str, contents: impl FnOnce(&mut egui::Ui)) {
    let colors = crate::theme::palette(ui.ctx());
    ui.label(
        RichText::new(heading)
            .monospace()
            .size(10.0)
            .extra_letter_spacing(1.0)
            .color(colors.subtle),
    );
    ui.add_space(8.0);
    egui::Frame::new()
        .fill(super::mix(colors.bg, colors.card, 0.55))
        .stroke(egui::Stroke::new(1.0_f32, colors.border))
        .corner_radius(9)
        .inner_margin(egui::Margin::symmetric(14, 4))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            contents(ui);
        });
    ui.add_space(16.0);
}

fn shortcut_group(ui: &mut egui::Ui, heading: &str, rows: &[ShortcutRow]) {
    group(ui, heading, |ui| {
        for (index, (action, keys)) in rows.iter().enumerate() {
            shortcut_row(ui, action, keys, index > 0);
        }
    });
}

fn shortcut_row(ui: &mut egui::Ui, action: &str, keys: &[&str], divider: bool) {
    let colors = crate::theme::palette(ui.ctx());
    if divider {
        let start = ui.cursor().min;
        super::design::hairline(
            ui.painter(),
            start,
            start + egui::vec2(ui.available_width(), 0.0),
        );
    }
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 34.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_height(34.0);
            ui.label(RichText::new(action).size(12.0).color(colors.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                for key in keys.iter().rev() {
                    super::design::mono_pill(ui, key, colors.text);
                }
            });
        },
    );
}

/// Painted controls use egui's built-in Tab and Enter/Space handling. Keep their
/// focus visible and scroll the newly focused control into its containing viewport.
pub fn focus(ui: &egui::Ui, response: &Response) {
    focus_at(ui, response, response.rect);
}

pub fn focus_at(ui: &egui::Ui, response: &Response, rect: Rect) {
    let colors = crate::theme::palette(ui.ctx());
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.shrink(1.0),
            5,
            egui::Stroke::new(1.0_f32, colors.accent),
            egui::StrokeKind::Inside,
        );
        let scroll_requested = ui.data(|data| {
            data.get_temp::<Id>(Id::new("keyboard_scroll_target")) == Some(response.id)
        });
        if response.gained_focus() || scroll_requested {
            response.scroll_to_me(None);
            if scroll_requested {
                ui.data_mut(|data| data.remove::<Id>(Id::new("keyboard_scroll_target")));
            }
        }
    }
}

/// Register each choice with the surrounding property menu, including choices
/// rendered in nested scroll areas. IDs belong to the popup layer, not its layout.
pub fn menu_choice(ui: &egui::Ui, response: Response) -> Response {
    ui.data_mut(|data| {
        let items = data.get_temp_mut_or_default::<Vec<Id>>(ui.layer_id().id.with("choices"));
        items.push(response.id);
    });
    focus(ui, &response);
    response
}

pub fn menu_value<T: PartialEq>(
    ui: &mut egui::Ui,
    current: &mut T,
    value: T,
    label: impl Into<egui::WidgetText>,
) -> Response {
    let response = ui.selectable_value(current, value, label);
    menu_choice(ui, response)
}

pub fn menu_label(
    ui: &mut egui::Ui,
    selected: bool,
    label: impl Into<egui::WidgetText>,
) -> Response {
    let response = ui.selectable_label(selected, label);
    menu_choice(ui, response)
}

/// Constrain keyboard traversal to a property menu and restore its trigger on
/// selection/Escape. This also prevents arrow keys escaping into the editor.
pub fn property_menu(
    ui: &egui::Ui,
    anchor: &Response,
    width: f32,
    contents: impl FnOnce(&mut egui::Ui),
) {
    let colors = crate::theme::palette(ui.ctx());
    let ctx = ui.ctx();
    let popup_id = egui::Popup::default_response_id(anchor);
    let focused = ctx.memory(|memory| memory.focused());
    let mut items = Vec::new();
    let mut step = 0_isize;
    let shown = egui::Popup::menu(anchor)
        .frame(super::design::dropdown_frame(colors))
        .style(move |style: &mut egui::Style| super::design::dropdown_style(style, colors))
        .width(width)
        .show(|ui| {
            step = ui.input_mut(|input| {
                if input.consume_key(Modifiers::NONE, Key::ArrowDown)
                    || input.consume_key(Modifiers::NONE, Key::Tab)
                {
                    1
                } else if input.consume_key(Modifiers::NONE, Key::ArrowUp)
                    || input.consume_key(Modifiers::SHIFT, Key::Tab)
                {
                    -1
                } else {
                    0
                }
            });
            let id = ui.layer_id().id.with("choices");
            ui.data_mut(|data| data.insert_temp(id, Vec::<Id>::new()));
            contents(ui);
            items = ui
                .data(|data| data.get_temp::<Vec<Id>>(id))
                .unwrap_or_default();
        });
    let Some(shown) = shown else {
        return;
    };
    if !egui::Popup::is_id_open(ctx, popup_id) {
        let restore = ctx.input(|input| {
            input.key_pressed(Key::Escape)
                || input.key_pressed(Key::Enter)
                || input.key_pressed(Key::Space)
                || input
                    .pointer
                    .interact_pos()
                    .is_some_and(|pos| shown.response.rect.contains(pos))
        });
        if restore {
            anchor.request_focus();
            ctx.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
        }
    } else if !items.is_empty() {
        let index = focused.and_then(|id| items.iter().position(|item| *item == id));
        let keyboard_open = anchor.has_focus() && anchor.clicked();
        if step != 0 || keyboard_open {
            let next = index.map_or(if step < 0 { items.len() - 1 } else { 0 }, |index| {
                (index as isize + step).rem_euclid(items.len() as isize) as usize
            });
            ctx.memory_mut(|memory| {
                memory.request_focus(items[next]);
                memory.move_focus(egui::FocusDirection::None);
            });
            ctx.data_mut(|data| data.insert_temp(Id::new("keyboard_scroll_target"), items[next]));
            ctx.request_repaint();
        }
    }
}
