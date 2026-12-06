//! A rendered excerpt projected from the page's parsed Markdown and source offsets.

use super::content::{self, Inline};
use super::html::{self, HtmlOptions, escape};
use super::parse::{Block, BlockKind, Document, Events, matching_end};
use super::table::CellRange;
use pulldown_cmark::{Alignment, Event, Tag, TagEnd};
use std::collections::HashMap;
use std::fmt::Write;
use std::ops::Range;

#[derive(Debug)]
pub enum Selection {
    Blocks(Range<usize>),
    Text(Range<usize>),
    Code(String),
    Cells { table: usize, range: CellRange },
    CellText { table: usize, cell: (usize, usize), range: Range<usize> },
}

pub(super) fn body(doc: &Document, selection: &Selection, opts: &HtmlOptions) -> String {
    match selection {
        Selection::Blocks(range) | Selection::Text(range) => {
            let excerpt = Excerpt {
                doc,
                range,
                whole_blocks: matches!(selection, Selection::Blocks(_)),
                opts,
                items: doc
                    .blocks
                    .iter()
                    .filter(|b| matches!(b.kind, BlockKind::ListItem(_)))
                    .map(|b| (b.events.start - 1, b))
                    .collect(),
            };
            let mut events = Vec::new();
            excerpt.project(0..doc.events.len(), &mut events);
            html::body_events(doc, &events, Some(range), opts)
        }
        Selection::Code(code) => html::code_fragment(code),
        Selection::Cells { table, range } => table_events(doc, *table)
            .map(|(align, rows)| html::sanitize(&table_markup(align, rows, *range, opts)))
            .unwrap_or_default(),
        Selection::CellText { table, cell: (row, col), range } => {
            let Some((_, rows)) = table_events(doc, *table) else { return String::new() };
            let Some(cell) = children(rows).nth(*row).and_then(|(_, cells)| children(cells).nth(*col)) else {
                return String::new();
            };
            let source = &doc.text[cell.0.clone()];
            let start = cell.0.start + source.len() - source.trim_start().len();
            let range = start + range.start..start + range.end;
            html::sanitize(&format!("<p>{}</p>", selected_inlines(doc, cell.1, &range, opts)))
        }
    }
}

type SpannedEvent = (Event<'static>, Range<usize>);

struct Excerpt<'a, 'opt> {
    doc: &'a Document,
    range: &'a Range<usize>,
    whole_blocks: bool,
    opts: &'a HtmlOptions<'opt>,
    items: HashMap<usize, &'a Block>,
}

fn overlaps(a: &Range<usize>, b: &Range<usize>) -> bool {
    a.start < b.end && b.start < a.end
}

impl Excerpt<'_, '_> {
    fn project(&self, span: Range<usize>, out: &mut Vec<SpannedEvent>) {
        let all = &self.doc.events;
        let mut i = span.start;
        while i < span.end {
            let (event, source) = &all[i];
            let Event::Start(tag) = event else {
                if overlaps(source, self.range) {
                    out.push(all[i].clone());
                }
                i += 1;
                continue;
            };
            let end = matching_end(all, i);
            if overlaps(source, self.range) {
                match tag {
                    Tag::List(number) => self.list(i + 1..end, *number, out),
                    Tag::BlockQuote(_) | Tag::FootnoteDefinition(_) => {
                        let start = out.len();
                        out.push(all[i].clone());
                        self.project(i + 1..end, out);
                        if out.len() == start + 1 {
                            out.pop();
                        } else {
                            out.push(all[end].clone());
                        }
                    }
                    Tag::Paragraph | Tag::Heading { .. } => {
                        let mut open = all[i].clone();
                        if let Event::Start(Tag::Heading { id, .. }) = &mut open.0
                            && let Some(heading) =
                                self.doc.headings.iter().find(|h| self.doc.blocks[h.block].events.start == i + 1)
                        {
                            *id = Some(heading.anchor.clone().into());
                        }
                        out.push(open);
                        self.inlines(i + 1..end, out);
                        out.push(all[end].clone());
                    }
                    Tag::MetadataBlock(_) => {}
                    _ if self.whole_blocks => out.extend_from_slice(&all[i..=end]),
                    _ => {
                        // The code-like editor exposes source text for these blocks.
                        let span = source.start.max(self.range.start)..source.end.min(self.range.end);
                        if let Some(text) = self.doc.text.get(span.clone()) {
                            out.push((Event::Html(html::code_fragment(text).into()), span));
                        }
                    }
                }
            }
            i = end + 1;
        }
    }

    fn inlines(&self, span: Range<usize>, out: &mut Vec<SpannedEvent>) {
        let slice = &self.doc.events[span];
        if self.whole_blocks {
            out.extend_from_slice(slice);
        } else if !slice.is_empty() {
            out.extend(slice.iter().filter(|(event, _)| matches!(event, Event::TaskListMarker(_))).cloned());
            let markup = selected_inlines(self.doc, slice, self.range, self.opts);
            out.push((Event::InlineHtml(markup.into()), self.range.clone()));
        }
    }

    fn list(&self, span: Range<usize>, first_number: Option<u64>, out: &mut Vec<SpannedEvent>) {
        let all = &self.doc.events;
        let ordered = first_number.is_some();
        let mut open = false;
        let mut index = 0;
        let mut i = span.start;
        while i < span.end {
            let end = matching_end(all, i);
            if let Some(item) = self.items.get(&i).filter(|item| overlaps(&item.range, self.range)) {
                if !open {
                    let number = first_number.map(|n| n + index);
                    out.push((Event::Start(Tag::List(number)), item.range.clone()));
                    open = true;
                }
                out.push(all[i].clone());
                let prefix_end = i + 1 + html::tight_item_prefix(&all[i + 1..item.events.end]);
                // The task marker is part of the selected item's list decoration.
                let mut start = i + 1;
                if matches!(all[start].0, Event::TaskListMarker(_)) {
                    out.push(all[start].clone());
                    start += 1;
                }
                self.inlines(start..prefix_end, out);
                self.project(prefix_end..end, out);
                out.push(all[end].clone());
            } else {
                if open {
                    out.push((Event::End(TagEnd::List(ordered)), all[i].1.clone()));
                    open = false;
                }
                // An unselected item's own block is absent, but its later blocks and
                // nested lists can still be selected and lifted into this container.
                let first_child = self.items.get(&i).map_or(i + 1, |item| item.events.end);
                self.project(first_child..end, out);
            }
            index += 1;
            i = end + 1;
        }
        if open {
            out.push((Event::End(TagEnd::List(ordered)), all[span.end].1.clone()));
        }
    }
}

fn selected_inlines(doc: &Document, events: &Events, range: &Range<usize>, opts: &HtmlOptions) -> String {
    let mut out = String::new();
    for run in content::inlines(doc, events).into_iter().filter(|run| overlaps(&run.source(), range)) {
        let (markup, link) = match run {
            Inline::Text { text, style, link, map } => {
                let mut fragment = String::new();
                for (shown, source) in map.pieces().filter(|(_, source)| overlaps(source, range)) {
                    let shown = if shown.len() == source.len() {
                        let from = range.start.saturating_sub(source.start);
                        let to = range.end.min(source.end) - source.start;
                        shown.start + from..shown.start + to
                    } else {
                        shown
                    };
                    if let Some(text) = text.get(shown) {
                        fragment.push_str(&escape(text));
                    }
                }
                if fragment.is_empty() {
                    continue;
                }
                for (enabled, tag) in [
                    (style.bold, "strong"),
                    (style.italic, "em"),
                    (style.strike, "del"),
                    (style.underline, "u"),
                    (style.code, "code"),
                    (style.highlight, "mark"),
                    (style.sub, "sub"),
                    (style.sup, "sup"),
                    (style.kbd, "kbd"),
                ] {
                    if enabled {
                        fragment = format!("<{tag}>{fragment}</{tag}>");
                    }
                }
                if let Some(content::Rgb(r, g, b)) = style.color {
                    fragment = format!("<span style=\"color:#{r:02x}{g:02x}{b:02x}\">{fragment}</span>");
                }
                (fragment, link)
            }
            Inline::Break { .. } => ("<br>".into(), None),
            Inline::Math { tex, display, link, source } if range.start <= source.start && source.end <= range.end => {
                (html::math_markup(&tex, display, opts), link)
            }
            Inline::Image { src, alt, title, link, source, .. }
                if range.start <= source.start && source.end <= range.end =>
            {
                (
                    format!(
                        "<img src=\"{}\" alt=\"{}\" title=\"{}\">",
                        escape(&(opts.image_src)(&src)),
                        escape(&alt),
                        escape(&title)
                    ),
                    link,
                )
            }
            Inline::FootnoteRef { number, .. } => (format!("<sup>{number}</sup>"), None),
            _ => continue,
        };
        if let Some(link) = link {
            write!(out, "<a href=\"{}\" title=\"{}\">{markup}</a>", escape(&link.dest), escape(&link.title)).unwrap();
        } else {
            out.push_str(&markup);
        }
    }
    out
}

/// Iterates the immediate children of a table or row, yielding each source range and its contents.
fn children(events: &Events) -> impl Iterator<Item = (&Range<usize>, &Events)> {
    let mut i = 0;
    std::iter::from_fn(move || {
        let (_, source) = events.get(i)?;
        let end = matching_end(events, i);
        let inner = &events[i + 1..end];
        i = end + 1;
        Some((source, inner))
    })
}

fn table_events(doc: &Document, at: usize) -> Option<(&[Alignment], &Events)> {
    let table = doc.blocks.iter().find(|b| b.kind == BlockKind::Table && b.range.start == at)?;
    let Event::Start(Tag::Table(align)) = &doc.events.get(table.events.start.checked_sub(1)?)?.0 else {
        return None;
    };
    Some((align, &doc.events[table.events.clone()]))
}

fn table_markup(align: &[Alignment], rows: &Events, range: CellRange, opts: &HtmlOptions) -> String {
    let mut out = String::from("<table>");
    for (row, (_, cells)) in children(rows).enumerate().skip(range.top).take(range.rows().count()) {
        if row == 0 {
            out.push_str("<thead>");
        } else if row == range.top.max(1) {
            out.push_str("<tbody>");
        }
        out.push_str("<tr>");
        let tag = if row == 0 { "th" } else { "td" };
        for (col, (_, cell)) in children(cells).enumerate().skip(range.left).take(range.cols().count()) {
            let style = match align[col] {
                Alignment::Left => " style=\"text-align:left\"",
                Alignment::Center => " style=\"text-align:center\"",
                Alignment::Right => " style=\"text-align:right\"",
                Alignment::None => "",
            };
            write!(out, "<{tag}{style}>{}</{tag}>", html::inline_markup(cell, opts)).unwrap();
        }
        out.push_str("</tr>");
        if row == 0 {
            out.push_str("</thead>");
        } else if row == range.bottom {
            out.push_str("</tbody>");
        }
    }
    out.push_str("</table>");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blocks(text: &str, first: usize, last: usize) -> String {
        let doc = Document::parse(text);
        let range = doc.blocks[first].range.start..doc.blocks[last].range.end;
        body(&doc, &Selection::Blocks(range), &HtmlOptions::plain())
    }

    #[test]
    fn promotes_children_and_preserves_selected_descendants() {
        let text = "- parent\n  - child\n    - grandchild\n  - sibling\n- next\n";
        let child = blocks(text, 1, 1);
        assert_eq!(child, "<ul>\n<li>child</li>\n</ul>\n");
        let branch = blocks(text, 1, 4);
        assert_eq!(
            branch,
            "<ul>\n<li>child\n<ul>\n<li>grandchild</li>\n</ul>\n</li>\n<li>sibling</li>\n</ul>\n<ul>\n<li>next</li>\n</ul>\n"
        );
    }

    #[test]
    fn promotes_numbered_tasks_without_renumbering() {
        let text = "- parent\n\n  7. [ ] first\n  1. [x] second\n  1. [ ] third\n";
        let html = blocks(text, 2, 3);
        assert!(html.starts_with("<ol start=\"8\">"), "{html}");
        assert!(html.contains("checked=\"\"") && html.contains("second") && html.contains("third"), "{html}");
        assert!(!html.contains("parent") && !html.contains("first"), "{html}");
    }

    #[test]
    fn preserves_the_formatting_and_reference_target_of_a_text_selection() {
        let text = "Outside **[日本語の資料][ref]** then ==highlight== outside.\n\n[ref]: https://example.org/doc\n";
        let doc = Document::parse(text);
        let start = text.find("語の").unwrap();
        let end = text.find("highlight").unwrap() + "high".len();
        let html = body(&doc, &Selection::Text(start..end), &HtmlOptions::plain());
        assert!(
            html.contains("href=\"https://example.org/doc\"") && html.contains("<strong>語の資料</strong>"),
            "{html}"
        );
        assert!(html.contains("<mark>high</mark>"), "{html}");
        assert!(!html.contains("日本") && !html.contains("outside") && !html.contains("light"), "{html}");
    }

    #[test]
    fn preserves_context_for_a_partial_item_in_a_loose_list() {
        let text = "- outside\n\n  7. [x] **partially** selected\n\n  1. another\n";
        let doc = Document::parse(text);
        let start = text.find("partially").unwrap();
        let html = body(&doc, &Selection::Text(start..start + 4), &HtmlOptions::plain());
        assert!(html.contains("<ol start=\"7\">") && html.contains("checked=\"\""), "{html}");
        assert!(
            html.contains("<strong>part</strong>") && !html.contains("outside") && !html.contains("another"),
            "{html}"
        );
    }

    #[test]
    fn a_cell_range_only_exports_its_own_rows_and_columns() {
        let text = "| Key | Name |\n| --- | ---: |\n| a | **Value** |\n| b | Other |\n";
        let doc = Document::parse(text);
        let range = CellRange::new((1, 1), (1, 1));
        let html = body(&doc, &Selection::Cells { table: 0, range }, &HtmlOptions::plain());
        assert_eq!(
            html,
            "<table><tbody><tr><td style=\"text-align:right\"><strong>Value</strong></td></tr></tbody></table>"
        );
        let html = body(&doc, &Selection::CellText { table: 0, cell: (1, 1), range: 3..5 }, &HtmlOptions::plain());
        assert_eq!(html, "<p><strong>al</strong></p>");
        let range = CellRange::new((0, 1), (1, 1));
        let html = body(&doc, &Selection::Cells { table: 0, range }, &HtmlOptions::plain());
        assert!(html.contains("<thead><tr><th style=\"text-align:right\">Name</th></tr></thead>"), "{html}");
    }

    #[test]
    fn a_selected_table_of_contents_only_links_to_included_headings() {
        let html = blocks("# Outside\n\n[toc]\n\n## Included\n\n\n### Later\n", 1, 2);
        assert!(html.contains("href=\"#included\">Included</a>") && html.contains("<h2 id=\"included\">"), "{html}");
        assert!(!html.contains("Outside") && !html.contains("Later"), "{html}");
    }
}
