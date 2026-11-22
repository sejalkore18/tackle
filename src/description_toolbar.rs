use super::{
    description_images,
    design::{self},
};
use eframe::egui::{self, Align, FontId, Frame, Id, Layout, Margin, RichText, Stroke, Vec2};
use std::ops::Range;

#[derive(Clone, Copy)]
enum Format {
    Bold,
    Italic,
    Code,
    Heading,
    List,
    Checklist,
    Link,
}

pub fn show(ui: &mut egui::Ui, text: &mut String, images: &mut description_images::Editor) -> bool {
    let colors = crate::theme::palette(ui.ctx());
    let mut formatted = false;
    Frame::new()
        .fill(design::mix(colors.card, colors.text, 0.03))
        .corner_radius(egui::CornerRadius {
            nw: 11,
            ne: 11,
            sw: 0,
            se: 0,
        })
        .inner_margin(Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.x = 3.0;
            ui.horizontal(|ui| {
                for (format, id, label, tooltip) in [
                    (
                        Format::Bold,
                        "description_bold",
                        "B",
                        "Bold · Wrap selected text in **bold**",
                    ),
                    (
                        Format::Italic,
                        "description_italic",
                        "I",
                        "Italic · Wrap selected text in *italics*",
                    ),
                    (
                        Format::Code,
                        "description_code",
                        "</>",
                        "Inline code · Wrap selected text in `code`",
                    ),
                    (Format::Heading, "description_heading", "H3", "Heading 3"),
                    (Format::List, "description_list", "", "Bullet list"),
                    (
                        Format::Checklist,
                        "description_checklist",
                        "",
                        "Checklist · Toggle tasks for the selected lines",
                    ),
                    (Format::Link, "description_link", "", "Insert link"),
                ] {
                    if matches!(format, Format::Heading) {
                        let (divider, _) =
                            ui.allocate_exact_size(Vec2::new(5.0, 16.0), egui::Sense::hover());
                        design::hairline(
                            ui.painter(),
                            divider.center_top(),
                            divider.center_bottom(),
                        );
                    }
                    let (_, rect) = ui.allocate_space(Vec2::splat(28.0));
                    let response = ui.interact(rect, Id::new(id), egui::Sense::click());
                    if response.hovered() || response.has_focus() {
                        ui.painter().rect_filled(rect, 5, colors.card);
                    }
                    let color = if response.hovered() {
                        colors.text
                    } else {
                        colors.muted
                    };
                    if matches!(format, Format::Checklist) {
                        let check = egui::Rect::from_center_size(rect.center(), Vec2::splat(12.0));
                        ui.painter().rect_stroke(
                            check,
                            2,
                            Stroke::new(1.0_f32, color),
                            egui::StrokeKind::Inside,
                        );
                        ui.painter().line_segment(
                            [
                                check.min + Vec2::new(3.0, 6.0),
                                check.min + Vec2::new(5.0, 8.0),
                            ],
                            Stroke::new(1.2_f32, color),
                        );
                        ui.painter().line_segment(
                            [
                                check.min + Vec2::new(5.0, 8.0),
                                check.min + Vec2::new(9.0, 4.0),
                            ],
                            Stroke::new(1.2_f32, color),
                        );
                    } else if matches!(format, Format::List | Format::Link) {
                        let glyph = if matches!(format, Format::List) {
                            design::Icon::List
                        } else {
                            design::Icon::Link
                        };
                        design::draw(ui.painter(), rect.shrink(7.0), glyph, color);
                    } else {
                        let label = match format {
                            Format::Bold => RichText::new(label).font(design::semibold(13.0)),
                            Format::Italic => {
                                RichText::new(label).font(FontId::monospace(13.0)).italics()
                            }
                            _ => RichText::new(label).font(FontId::monospace(11.0)),
                        }
                        .color(color);
                        let galley = egui::WidgetText::from(label).into_galley(
                            ui,
                            Some(egui::TextWrapMode::Extend),
                            f32::INFINITY,
                            FontId::proportional(13.0),
                        );
                        ui.painter()
                            .galley(rect.center() - galley.size() / 2.0, galley, color);
                    }
                    super::keyboard::focus(ui, &response);
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tooltip)
                    });
                    if response
                        .on_hover_text(tooltip)
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        images.markdown_preview = false;
                        apply(ui, text, format);
                        formatted = true;
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    images.paste_button(ui)
                });
            });
        });
    formatted
}

fn apply(ui: &mut egui::Ui, text: &mut String, format: Format) {
    use egui::text::{CCursor, CCursorRange};
    let id = Id::new("issue_description");
    let mut state = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
    let range = state
        .cursor
        .char_range()
        .map(|r| r.as_sorted_char_range())
        .unwrap_or_else(|| text.chars().count()..text.chars().count());
    let before = CCursorRange::two(CCursor::new(range.start), CCursor::new(range.end));
    let mut undoer = state.undoer();
    undoer.add_undo(&(before, text.clone()));
    let range = edit(text, range, format);
    state.cursor.set_char_range(Some(CCursorRange::two(
        CCursor::new(range.start),
        CCursor::new(range.end),
    )));
    if let Some(cursor) = state.cursor.char_range() {
        undoer.add_undo(&(cursor, text.clone()));
    }
    state.set_undoer(undoer);
    state.store(ui.ctx(), id);
}

// TextEdit cursors use character indices; String edits use UTF-8 byte boundaries.
fn edit(text: &mut String, range: Range<usize>, format: Format) -> Range<usize> {
    let length = text.chars().count();
    let range = range.start.min(length)..range.end.max(range.start).min(length);
    let byte = |n| text.char_indices().nth(n).map_or(text.len(), |(i, _)| i);
    let start = byte(range.start);
    let end = byte(range.end.max(range.start));
    if matches!(format, Format::Checklist) {
        let start = text[..start].rfind('\n').map_or(0, |i| i + 1);
        // A selection ending at the next line's start belongs to the previous line.
        let last = if end > start && text[..end].ends_with('\n') {
            end - 1
        } else {
            end
        };
        let end = text[last..].find('\n').map_or(text.len(), |i| last + i);
        let selected = &text[start..end];
        let prefix = |line: &str| {
            ["- [ ] ", "- [x] ", "- [X] "]
                .into_iter()
                .find(|prefix| line.starts_with(prefix))
        };
        let remove = selected.split('\n').all(|line| prefix(line).is_some());
        let replacement = selected
            .split('\n')
            .map(|line| {
                if remove {
                    line[6..].to_owned()
                } else if prefix(line).is_some() {
                    line.to_owned()
                } else if let Some(content) = line.strip_prefix("- ") {
                    format!("- [ ] {content}")
                } else {
                    format!("- [ ] {line}")
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        let from = text[..start].chars().count();
        let length = replacement.chars().count();
        let caret = if remove {
            range.start.saturating_sub(6).max(from)
        } else {
            range.start + length - selected.chars().count()
        };
        text.replace_range(start..end, &replacement);
        return if range.is_empty() {
            caret.min(from + length)..caret.min(from + length)
        } else {
            from..from + length
        };
    }
    let insertion = match format {
        Format::Heading => Some(("\n### ", "")),
        Format::List => Some(("\n- ", "")),
        Format::Link => Some(("[", "](https://)")),
        _ => None,
    };
    if let Some((prefix, suffix)) = insertion {
        let replacement = format!("{prefix}{}{suffix}", &text[start..end]);
        text.replace_range(start..end, &replacement);
        let from = range.start + prefix.len();
        return from..from + range.len();
    }
    let marker = match format {
        Format::Bold => "**",
        Format::Italic => "*",
        Format::Code => "`",
        _ => return range,
    };
    let n = marker.len();
    // A pair of asterisks is bold, so toggling italic must preserve that pair.
    let wraps = |before: &str, after: &str| {
        if matches!(format, Format::Italic) {
            before.chars().rev().take_while(|c| *c == '*').count() % 2 == 1
                && after.chars().take_while(|c| *c == '*').count() % 2 == 1
        } else {
            before.ends_with(marker) && after.starts_with(marker)
        }
    };
    // Keep the content selected so another click can remove the same formatting.
    if start >= n && wraps(&text[..start], &text[end..]) {
        text.replace_range(end..end + n, "");
        text.replace_range(start - n..start, "");
        return range.start - n..range.end - n;
    }
    let content = &text[start..end];
    if content.len() >= 2 * n && wraps(content, content) {
        let replacement = content[n..content.len() - n].to_owned();
        let length = replacement.chars().count();
        text.replace_range(start..end, &replacement);
        return range.start..range.start + length;
    }
    let content = if content.is_empty() { "text" } else { content };
    let length = content.chars().count();
    let replacement = format!("{marker}{content}{marker}");
    text.replace_range(start..end, &replacement);
    range.start + n..range.start + n + length
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_formatting_preserves_unicode_and_selects_content_for_toggle_or_replacement() {
        for (format, expected, selection) in [
            (Format::Bold, "**café ☕**", 2..8),
            (Format::Italic, "*café ☕*", 1..7),
            (Format::Code, "`café ☕`", 1..7),
        ] {
            let mut text = "café ☕".to_owned();
            let range = edit(&mut text, 0..6, format);
            assert_eq!(text, expected);
            assert_eq!(range, selection);
            assert_eq!(edit(&mut text, range, format), 0..6);
            assert_eq!(text, "café ☕");
        }
        let mut combined = "**café**".to_owned();
        let range = edit(&mut combined, 2..6, Format::Italic);
        assert_eq!(combined, "***café***");
        edit(&mut combined, range, Format::Italic);
        assert_eq!(combined, "**café**");
        let mut text = "Before ☕ after".to_owned();
        let range = edit(&mut text, 7..7, Format::Bold);
        assert_eq!(text, "Before **text**☕ after");
        assert_eq!(range, 9..13);
        let mut empty = String::new();
        assert_eq!(edit(&mut empty, 0..0, Format::Checklist), 6..6);
        assert_eq!(empty, "- [ ] ");
    }

    #[test]
    fn checklist_formats_whole_selected_lines_without_touching_the_next_line() {
        let mut text = "café\nship it\nKeep this".to_owned();
        let range = edit(&mut text, 2..14, Format::Checklist);
        // The selection includes the K, so all three lines are included.
        assert_eq!(text, "- [ ] café\n- [ ] ship it\n- [ ] Keep this");
        edit(&mut text, range, Format::Checklist);
        assert_eq!(text, "café\nship it\nKeep this");
        edit(&mut text, 0..13, Format::Checklist);
        assert_eq!(text, "- [ ] café\n- [ ] ship it\nKeep this");
        let mut mixed = "- [x] Done\n- Task\nplain".to_owned();
        let end = mixed.chars().count();
        edit(&mut mixed, 0..end, Format::Checklist);
        assert_eq!(mixed, "- [x] Done\n- [ ] Task\n- [ ] plain");
        let mut bullet = "- Task".to_owned();
        assert_eq!(edit(&mut bullet, 6..6, Format::Checklist), 10..10);
    }
}
