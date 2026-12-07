//! Offline CommonMark preview. Source text stays in the issue draft; preview never rewrites it.
use super::{design, mix};
use eframe::egui::{self, Align, FontId, Frame, Id, Pos2, Rect, RichText, Stroke, Vec2};
use pulldown_cmark::{Alignment, CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use std::{ops::Range, sync::Arc};

#[derive(Clone, Default)]
struct InlineStyle {
    bold: bool,
    italic: bool,
    strike: bool,
    code: bool,
    link: Option<String>,
}
struct Run {
    text: String,
    style: InlineStyle,
}
#[derive(Default)]
enum Kind {
    #[default]
    Paragraph,
    Heading(u8),
    Code(String),
}
#[cfg_attr(test, derive(PartialEq))]
enum Marker {
    Bullet,
    Number(u64),
    Task(bool),
}
#[derive(Default)]
struct Line {
    kind: Kind,
    indent: usize,
    quote: usize,
    marker: Option<Marker>,
    runs: Vec<Run>,
}
#[derive(Default)]
struct Table {
    alignments: Vec<Alignment>,
    header: Vec<Vec<Run>>,
    rows: Vec<Vec<Vec<Run>>>,
    row: Vec<Vec<Run>>,
}
enum Block {
    Line(Line),
    Rule,
    Table(Table),
}
#[derive(Default)]
struct Builder {
    blocks: Vec<Block>,
    line: Line,
    style: InlineStyle,
    styles: Vec<InlineStyle>,
    lists: Vec<Option<u64>>,
    quote: usize,
    table: Option<Table>,
}
impl Builder {
    fn flush(&mut self) {
        if !self.line.runs.is_empty() || matches!(self.line.kind, Kind::Code(_)) {
            self.blocks
                .push(Block::Line(std::mem::take(&mut self.line)));
        }
        self.line = Line {
            indent: self.lists.len().saturating_sub(1),
            quote: self.quote,
            ..Line::default()
        };
    }
    fn text(&mut self, text: &str) {
        self.line.runs.push(Run {
            text: text.into(),
            style: self.style.clone(),
        });
    }
    fn span(&mut self, change: impl FnOnce(&mut InlineStyle)) {
        self.styles.push(self.style.clone());
        change(&mut self.style);
    }
    fn end_span(&mut self) {
        if let Some(style) = self.styles.pop() {
            self.style = style;
        }
    }
}
fn parse(source: &str) -> Vec<Block> {
    let mut b = Builder::default();
    let options =
        Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS | Options::ENABLE_TABLES;
    for event in Parser::new_ext(source, options) {
        match event {
            Event::Start(Tag::Paragraph) => {
                if !b.line.runs.is_empty() {
                    b.flush();
                }
            }
            Event::End(TagEnd::Paragraph) => b.flush(),
            Event::Start(Tag::Heading { level, .. }) => {
                b.flush();
                b.line.kind = Kind::Heading(level as u8);
            }
            Event::End(TagEnd::Heading(_)) => b.flush(),
            Event::Start(Tag::BlockQuote(_)) => {
                b.flush();
                b.quote += 1;
                b.line.quote = b.quote;
            }
            Event::End(TagEnd::BlockQuote(_)) => {
                b.flush();
                b.quote = b.quote.saturating_sub(1);
                b.line.quote = b.quote;
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                b.flush();
                b.line.kind = Kind::Code(match kind {
                    CodeBlockKind::Fenced(language) => language.into_string(),
                    CodeBlockKind::Indented => String::new(),
                });
            }
            Event::End(TagEnd::CodeBlock) => b.flush(),
            Event::Start(Tag::List(number)) => {
                b.flush();
                b.lists.push(number);
            }
            Event::End(TagEnd::List(_)) => {
                b.flush();
                b.lists.pop();
                b.line.indent = b.lists.len().saturating_sub(1);
            }
            Event::Start(Tag::Item) => {
                b.flush();
                b.line.indent = b.lists.len().saturating_sub(1);
                b.line.marker = Some(match b.lists.last_mut() {
                    Some(Some(number)) => {
                        let marker = Marker::Number(*number);
                        *number = number.saturating_add(1);
                        marker
                    }
                    _ => Marker::Bullet,
                });
            }
            Event::End(TagEnd::Item) => b.flush(),
            Event::TaskListMarker(done) => b.line.marker = Some(Marker::Task(done)),
            Event::Start(Tag::Strong) => b.span(|style| style.bold = true),
            Event::Start(Tag::Emphasis) => b.span(|style| style.italic = true),
            Event::Start(Tag::Strikethrough) => b.span(|style| style.strike = true),
            Event::End(
                TagEnd::Strong
                | TagEnd::Emphasis
                | TagEnd::Strikethrough
                | TagEnd::Link
                | TagEnd::Image,
            ) => b.end_span(),
            Event::Start(Tag::Link { dest_url, .. }) => {
                b.span(|style| style.link = Some(dest_url.into_string()))
            }
            Event::Start(Tag::Image { dest_url, .. }) => {
                b.span(|style| style.link = Some(dest_url.into_string()));
                b.text("Image: ");
            }
            Event::Code(code) => {
                let old = b.style.clone();
                b.style.code = true;
                b.text(&code);
                b.style = old;
            }
            Event::Text(text) => b.text(&text),
            Event::SoftBreak => b.text(" "),
            Event::HardBreak => b.text("\n"),
            Event::Html(html) | Event::InlineHtml(html) => {
                let old = b.style.clone();
                b.style.code = true;
                b.text(&html);
                b.style = old;
            }
            Event::Rule => {
                b.flush();
                b.blocks.push(Block::Rule);
            }
            Event::Start(Tag::Table(alignments)) => {
                b.flush();
                b.table = Some(Table {
                    alignments,
                    ..Table::default()
                });
            }
            Event::Start(Tag::TableCell) => b.line.runs.clear(),
            Event::End(TagEnd::TableCell) => {
                if let Some(table) = &mut b.table {
                    table.row.push(std::mem::take(&mut b.line.runs));
                }
            }
            Event::End(TagEnd::TableHead) => {
                if let Some(table) = &mut b.table {
                    table.header = std::mem::take(&mut table.row);
                }
            }
            Event::End(TagEnd::TableRow) => {
                if let Some(table) = &mut b.table {
                    table.rows.push(std::mem::take(&mut table.row));
                }
            }
            Event::End(TagEnd::Table) => {
                if let Some(table) = b.table.take() {
                    b.blocks.push(Block::Table(table));
                }
            }
            _ => {}
        }
    }
    b.flush();
    b.blocks
}

struct Cached {
    source: String,
    blocks: Vec<Block>,
}
pub fn show(ui: &mut egui::Ui, source: &str) -> bool {
    let colors = crate::theme::palette(ui.ctx());
    let cache_id = Id::new("issue_markdown_document");
    let cached = ui
        .ctx()
        .data_mut(|data| data.get_temp::<Arc<Cached>>(cache_id));
    let cached = match cached {
        Some(cached) if cached.source == source => cached,
        _ => {
            let cached = Arc::new(Cached {
                source: source.into(),
                blocks: parse(source),
            });
            ui.ctx()
                .data_mut(|data| data.insert_temp(cache_id, cached.clone()));
            cached
        }
    };
    let mut edit_requested = false;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        if cached.blocks.is_empty() {
            ui.label(
                RichText::new("Nothing to preview yet.")
                    .size(13.5)
                    .color(colors.subtle),
            );
        }
        for (index, block) in cached.blocks.iter().enumerate() {
            ui.push_id(index, |ui| match block {
                Block::Line(line) => render_line(ui, line, &mut edit_requested),
                Block::Rule => {
                    ui.separator();
                }
                Block::Table(table) => render_table(ui, table, &mut edit_requested),
            });
        }
    });
    edit_requested
}
fn render_line(ui: &mut egui::Ui, line: &Line, edit_requested: &mut bool) {
    let colors = crate::theme::palette(ui.ctx());
    if let Kind::Code(language) = &line.kind {
        let text = line
            .runs
            .iter()
            .map(|run| run.text.as_str())
            .collect::<String>();
        let width = ui.available_width();
        Frame::new()
            .fill(mix(colors.bg, colors.text, 0.025))
            .stroke(Stroke::new(1.0_f32, colors.border))
            .corner_radius(6)
            .inner_margin(10)
            .show(ui, |ui| {
                ui.set_width((width - 22.0).max(1.0));
                if !language.is_empty() {
                    ui.label(
                        RichText::new(language)
                            .monospace()
                            .size(10.0)
                            .color(colors.subtle),
                    );
                    ui.add_space(3.0);
                }
                egui::ScrollArea::horizontal()
                    .id_salt("code_scroll")
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        runs(
                            ui,
                            &[Run {
                                text,
                                style: InlineStyle {
                                    code: true,
                                    ..InlineStyle::default()
                                },
                            }],
                            12.5,
                            false,
                            f32::INFINITY,
                        );
                    });
            });
        return;
    }
    let size = match line.kind {
        Kind::Heading(level) => {
            [21.0, 18.0, 16.0, 15.0, 14.0, 13.5][level.saturating_sub(1) as usize]
        }
        _ => 13.5,
    };
    let heading = matches!(line.kind, Kind::Heading(_));
    if heading {
        ui.add_space(3.0);
    }
    let indent = (line.indent as f32 * 14.0 + line.quote as f32 * 10.0)
        .min((ui.available_width() - 80.0).max(0.0));
    let row = ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        if indent > 0.0 {
            ui.add_space(indent);
        }
        if let Some(marker) = &line.marker {
            marker_view(ui, marker);
        }
        let width = ui.available_width();
        ui.vertical(|ui| {
            ui.set_width(width);
            *edit_requested |= runs(ui, &line.runs, size, heading, width);
        });
    });
    if line.quote > 0 {
        let r = row.response.rect;
        ui.painter().line_segment(
            [r.left_top(), r.left_bottom()],
            Stroke::new(2.0_f32, colors.subtle),
        );
    }
}
fn marker_view(ui: &mut egui::Ui, marker: &Marker) {
    let colors = crate::theme::palette(ui.ctx());
    let label = match marker {
        Marker::Number(number) => format!("{number}."),
        _ => String::new(),
    };
    let width = if label.is_empty() {
        15.0
    } else {
        ui.painter()
            .layout_no_wrap(label.clone(), FontId::monospace(12.0), colors.muted)
            .size()
            .x
            + 5.0
    };
    let (r, _) = ui.allocate_exact_size(Vec2::new(width, 19.0), egui::Sense::hover());
    match marker {
        Marker::Bullet => {
            ui.painter().circle_filled(r.center(), 2.0, colors.muted);
        }
        Marker::Number(_) => {
            ui.painter().text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                label,
                FontId::monospace(12.0),
                colors.muted,
            );
        }
        Marker::Task(done) => {
            let square = egui::Rect::from_center_size(r.center(), Vec2::splat(10.0));
            ui.painter()
                .rect_filled(square, 2, if *done { colors.accent } else { colors.bg });
            ui.painter().rect_stroke(
                square,
                2,
                Stroke::new(1.0_f32, if *done { colors.accent } else { colors.subtle }),
                egui::StrokeKind::Inside,
            );
            if *done {
                let center = square.center();
                ui.painter().add(egui::Shape::line(
                    vec![
                        center + Vec2::new(-3.0, 0.0),
                        center + Vec2::new(-1.0, 2.0),
                        center + Vec2::new(3.0, -2.0),
                    ],
                    Stroke::new(1.0_f32, colors.on_accent),
                ));
            }
        }
    }
}
/// A wrapped table cell: its text, link ranges, and horizontal alignment.
type LaidOutCell = (Arc<egui::Galley>, Links, Align);
const TABLE_CELL_PADDING: Vec2 = Vec2::new(10.0, 7.0);
const TABLE_MIN_COLUMN: f32 = 72.0;
const TABLE_TEXT_SIZE: f32 = 12.5;

/// Notion-style grid: every cell is bordered, the header row and first column are
/// shaded, and row heights come from this frame's wrapped text so rows never overlap.
fn render_table(ui: &mut egui::Ui, table: &Table, edit_requested: &mut bool) {
    let colors = crate::theme::palette(ui.ctx());
    let rows: Vec<&Vec<Vec<Run>>> = std::iter::once(&table.header)
        .chain(table.rows.iter())
        .filter(|row| !row.is_empty())
        .collect();
    let columns = rows.iter().map(|row| row.len()).max().unwrap_or(0);
    if columns == 0 {
        return;
    }
    let has_header = !table.header.is_empty();
    let header_column = columns > 1;
    let bold =
        |row: usize, column: usize| (has_header && row == 0) || (header_column && column == 0);
    let natural: Vec<f32> = (0..columns)
        .map(|column| {
            rows.iter()
                .enumerate()
                .filter_map(|(index, row)| {
                    let cell = row.get(column)?;
                    let (job, _) = runs_job(
                        ui,
                        cell,
                        TABLE_TEXT_SIZE,
                        bold(index, column),
                        f32::INFINITY,
                        Align::LEFT,
                    );
                    Some(ui.painter().layout_job(job).size().x)
                })
                .fold(0.0, f32::max)
                + TABLE_CELL_PADDING.x * 2.0
                + 1.0
        })
        .collect();
    let widths = fit_columns(&natural, ui.available_width().max(1.0), TABLE_MIN_COLUMN);
    let total_width: f32 = widths.iter().sum();
    let laid_out: Vec<Vec<LaidOutCell>> = rows
        .iter()
        .enumerate()
        .map(|(index, row)| {
            (0..columns)
                .map(|column| {
                    let align = match table.alignments.get(column) {
                        Some(Alignment::Center) => Align::Center,
                        Some(Alignment::Right) => Align::RIGHT,
                        _ => Align::LEFT,
                    };
                    let cell = row.get(column).map(Vec::as_slice).unwrap_or_default();
                    let wrap = (widths[column] - TABLE_CELL_PADDING.x * 2.0).max(1.0);
                    let (job, links) =
                        runs_job(ui, cell, TABLE_TEXT_SIZE, bold(index, column), wrap, align);
                    (ui.painter().layout_job(job), links, align)
                })
                .collect()
        })
        .collect();
    let heights: Vec<f32> = laid_out
        .iter()
        .map(|row| {
            row.iter()
                .map(|(galley, _, _)| galley.size().y)
                .fold(0.0, f32::max)
                + TABLE_CELL_PADDING.y * 2.0
        })
        .collect();
    let total_height: f32 = heights.iter().sum();
    egui::ScrollArea::horizontal()
        .id_salt("markdown_table")
        .auto_shrink([false, true])
        .show(ui, |ui| {
            let (table_rect, _) =
                ui.allocate_exact_size(Vec2::new(total_width, total_height), egui::Sense::hover());
            let header_fill = mix(colors.bg, colors.text, 0.06);
            let column_fill = mix(colors.bg, colors.text, 0.03);
            let line = Stroke::new(1.0_f32, mix(colors.border, colors.text, 0.06));
            let mut y = table_rect.top();
            for (row_index, row) in laid_out.into_iter().enumerate() {
                let mut x = table_rect.left();
                for (column, (galley, links, align)) in row.into_iter().enumerate() {
                    let cell = Rect::from_min_size(
                        Pos2::new(x, y),
                        Vec2::new(widths[column], heights[row_index]),
                    );
                    let fill = if has_header && row_index == 0 {
                        Some(header_fill)
                    } else if header_column && column == 0 {
                        Some(column_fill)
                    } else {
                        None
                    };
                    if let Some(fill) = fill {
                        ui.painter().rect_filled(cell, 0, fill);
                    }
                    let anchor_x = match align {
                        Align::Center => cell.center().x,
                        Align::RIGHT => cell.right() - TABLE_CELL_PADDING.x,
                        Align::LEFT => cell.left() + TABLE_CELL_PADDING.x,
                    };
                    let origin = Pos2::new(anchor_x, cell.top() + TABLE_CELL_PADDING.y);
                    let response = ui.interact(
                        cell,
                        ui.id().with(("markdown_table_cell", row_index, column)),
                        egui::Sense::click(),
                    );
                    ui.painter().galley(origin, galley.clone(), colors.text);
                    *edit_requested |= text_interaction(ui, &response, origin, &galley, &links);
                    x += widths[column];
                }
                y += heights[row_index];
            }
            let painter = ui.painter();
            let mut y = table_rect.top();
            for height in std::iter::once(0.0).chain(heights.iter().copied()) {
                y += height;
                painter.hline(table_rect.x_range(), y, line);
            }
            let mut x = table_rect.left();
            for width in std::iter::once(0.0).chain(widths.iter().copied()) {
                x += width;
                painter.vline(x, table_rect.y_range(), line);
            }
        });
}
/// Fits natural column widths into `available`: narrow columns keep their width,
/// wide ones share what remains, and spare space widens every column in proportion.
/// Columns never go below `min`, so a table that cannot fit scrolls horizontally.
fn fit_columns(natural: &[f32], available: f32, min: f32) -> Vec<f32> {
    let natural: Vec<f32> = natural.iter().map(|width| width.max(min)).collect();
    let sum: f32 = natural.iter().sum();
    if sum <= available {
        let scale = available / sum.max(1.0);
        return natural.iter().map(|width| width * scale).collect();
    }
    let mut widths: Vec<Option<f32>> = vec![None; natural.len()];
    let mut remaining = available;
    loop {
        let open = widths.iter().filter(|width| width.is_none()).count();
        if open == 0 {
            break;
        }
        let share = remaining / open as f32;
        let mut settled = false;
        for (width, natural) in widths.iter_mut().zip(&natural) {
            if width.is_none() && *natural <= share {
                *width = Some(*natural);
                remaining -= natural;
                settled = true;
            }
        }
        if !settled {
            for width in widths.iter_mut().filter(|width| width.is_none()) {
                *width = Some(share.max(min));
            }
            break;
        }
    }
    widths.into_iter().map(Option::unwrap_or_default).collect()
}
fn runs(ui: &mut egui::Ui, parts: &[Run], size: f32, bold: bool, width: f32) -> bool {
    let (job, links) = runs_job(ui, parts, size, bold, width, Align::LEFT);
    let galley = ui.painter().layout_job(job);
    let (rect, response) = ui.allocate_exact_size(
        galley.size(),
        if links.is_empty() {
            egui::Sense::hover()
        } else {
            egui::Sense::click()
        },
    );
    let colors = crate::theme::palette(ui.ctx());
    ui.painter().galley(rect.min, galley.clone(), colors.text);
    text_interaction(ui, &response, rect.min, &galley, &links)
}
type Links = Vec<(Range<usize>, String)>;
fn runs_job(
    ui: &egui::Ui,
    parts: &[Run],
    size: f32,
    bold: bool,
    width: f32,
    halign: Align,
) -> (egui::text::LayoutJob, Links) {
    let colors = crate::theme::palette(ui.ctx());
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = width;
    job.halign = halign;
    let mut links = Vec::new();
    let mut characters = 0;
    for run in parts {
        let font = if run.style.code {
            FontId::monospace(size.min(12.5))
        } else if bold || run.style.bold {
            design::semibold(size)
        } else {
            FontId::proportional(size)
        };
        let color = if run.style.link.is_some() {
            colors.accent
        } else {
            colors.text
        };
        let format = egui::TextFormat {
            font_id: font,
            color,
            italics: run.style.italic,
            strikethrough: if run.style.strike {
                Stroke::new(1.0_f32, colors.muted)
            } else {
                Stroke::NONE
            },
            underline: if run.style.link.is_some() {
                Stroke::new(0.6_f32, colors.accent)
            } else {
                Stroke::NONE
            },
            background: if run.style.code {
                mix(colors.bg, colors.text, 0.035)
            } else {
                egui::Color32::TRANSPARENT
            },
            line_height: Some(size * 1.4),
            ..Default::default()
        };
        let end = characters + run.text.chars().count();
        if let Some(url) = &run.style.link {
            links.push((characters..end, url.clone()));
        }
        job.append(&run.text, 0.0, format);
        characters = end;
    }
    (job, links)
}
/// Opens allowed links under the pointer and reports a primary click elsewhere on
/// the text, which the editor treats as a request to edit.
fn text_interaction(
    ui: &egui::Ui,
    response: &egui::Response,
    origin: Pos2,
    galley: &egui::Galley,
    links: &Links,
) -> bool {
    if response.hovered()
        && let Some(pointer) = response.hover_pos()
        && galley.rect.translate(origin.to_vec2()).contains(pointer)
    {
        let cursor = galley.cursor_from_pos(pointer - origin);
        if let Some((_, url)) = links
            .iter()
            .find(|(range, _)| range.contains(&cursor.index))
        {
            let response = response.clone().on_hover_text(url.as_str());
            if allowed_link(url) {
                let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                if response.clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(url.trim()));
                }
            }
            return false;
        }
    }
    // Lines with links receive their own clicks. Forward clicks on the surrounding text.
    response.clicked_by(egui::PointerButton::Primary)
}
fn allowed_link(url: &str) -> bool {
    url.trim().split_once(':').is_some_and(|(scheme, _)| {
        ["http", "https", "mailto"]
            .iter()
            .any(|allowed| scheme.eq_ignore_ascii_case(allowed))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn commonmark_preview_preserves_nested_styles_lists_code_and_links() {
        let blocks = parse(
            "# Heading\n\n**bold *and italic*** with `code` and [a link](https://example.com).\n\n- [x] Done\n- [ ] Next\n\n> Quoted\n\n```rust\nlet value = \"**literal**\";\n```\n",
        );
        assert!(matches!(
            &blocks[0],
            Block::Line(Line {
                kind: Kind::Heading(1),
                ..
            })
        ));
        let lines: Vec<_> = blocks
            .iter()
            .filter_map(|block| {
                if let Block::Line(line) = block {
                    Some(line)
                } else {
                    None
                }
            })
            .collect();
        assert!(
            lines
                .iter()
                .flat_map(|line| &line.runs)
                .any(|run| run.style.bold && run.style.italic && run.text == "and italic")
        );
        assert!(
            lines
                .iter()
                .flat_map(|line| &line.runs)
                .any(|run| run.style.code && run.text == "code")
        );
        assert!(
            lines
                .iter()
                .flat_map(|line| &line.runs)
                .any(|run| run.style.link.as_deref() == Some("https://example.com"))
        );
        assert!(
            lines
                .iter()
                .any(|line| line.marker == Some(Marker::Task(true)))
        );
        assert!(
            lines
                .iter()
                .any(|line| line.marker == Some(Marker::Task(false)))
        );
        assert!(lines.iter().any(|line| line.quote == 1));
        assert!(lines.iter().any(
            |line| matches!(&line.kind,Kind::Code(language) if language=="rust")
                && line.runs.iter().any(|run| run.text.contains("**literal**"))
        ));
    }
    #[test]
    fn tables_remain_structured_and_html_is_literal_text() {
        let blocks = parse(
            "| Name | State |\n| --- | --- |\n| **Tackle** | Ready |\n\n<script>alert('text');</script>",
        );
        let Block::Table(table) = &blocks[0] else {
            panic!("Expected a table")
        };
        assert_eq!(table.header.len(), 2);
        assert_eq!(table.rows.len(), 1);
        assert!(table.rows[0][0][0].style.bold);
        assert!(blocks.iter().any(|block|matches!(block,Block::Line(line) if line.runs.iter().any(|run|run.text.contains("<script>")))));
        assert!(allowed_link("https://example.com"));
        assert!(allowed_link("mailto:team@example.com"));
        assert!(!allowed_link("javascript:alert(1)"));
        assert!(!allowed_link("file:///tmp/private"));
    }
    #[test]
    fn tables_keep_column_alignment_from_the_separator_row() {
        let blocks =
            parse("| Metric | Value | Note |\n| :-- | --: | :-: |\n| Max drawdown | 30% | ok |\n");
        let Block::Table(table) = &blocks[0] else {
            panic!("Expected a table")
        };
        assert_eq!(
            table.alignments,
            [Alignment::Left, Alignment::Right, Alignment::Center]
        );
    }
    #[test]
    fn table_columns_fill_the_width_and_share_space_with_long_text() {
        let fill = fit_columns(&[100.0, 100.0], 400.0, 72.0);
        assert_eq!(fill, [200.0, 200.0]);

        // The short column keeps its natural width; the long one wraps in the rest.
        let shared = fit_columns(&[120.0, 900.0], 600.0, 72.0);
        assert_eq!(shared, [120.0, 480.0]);

        // Two long columns split evenly instead of one taking everything.
        let even = fit_columns(&[700.0, 900.0], 600.0, 72.0);
        assert_eq!(even, [300.0, 300.0]);

        // Too many columns for the width keep their minimum and scroll instead.
        let narrow = fit_columns(&[300.0; 5], 200.0, 72.0);
        assert!(narrow.iter().all(|width| *width == 72.0));
    }
}
