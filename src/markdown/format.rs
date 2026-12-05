//! Formatting commands of the page editor: inline styles, links, headings,
//! quotes and lists, clearing formatting, auto-pairing, task boxes and the
//! selection helpers. Like the editing rules, they map the page text and a
//! selection to new text and selection.

use super::edit::{Edited, MarkerKind, Sel, line_marker, line_range, splice};
use super::parse::{BlockKind, Document, matching_end};
use pulldown_cmark::{Event, Tag, TagEnd};
use std::ops::Range;

/// An inline style that wraps text in delimiters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InlineStyle {
    Bold,
    Italic,
    Underline,
    Code,
    Strike,
    Highlight,
    Math,
    Subscript,
    Superscript,
}

impl InlineStyle {
    fn delimiters(self) -> (&'static str, &'static str) {
        match self {
            InlineStyle::Bold => ("**", "**"),
            InlineStyle::Italic => ("*", "*"),
            InlineStyle::Underline => ("<u>", "</u>"),
            InlineStyle::Code => ("`", "`"),
            InlineStyle::Strike => ("~~", "~~"),
            InlineStyle::Highlight => ("==", "=="),
            InlineStyle::Math => ("$", "$"),
            InlineStyle::Subscript => ("~", "~"),
            InlineStyle::Superscript => ("^", "^"),
        }
    }

    /// The character delimiters made of, when a run of it has a meaning by its length.
    fn run_char(self) -> Option<char> {
        match self {
            InlineStyle::Bold | InlineStyle::Italic => Some('*'),
            InlineStyle::Strike | InlineStyle::Subscript => Some('~'),
            _ => None,
        }
    }
}

/// How many `c` are right before `at` / right from `at`.
fn run_before(text: &str, at: usize, c: char) -> usize {
    text[..at].chars().rev().take_while(|&x| x == c).count()
}

fn run_after(text: &str, at: usize, c: char) -> usize {
    text[at..].chars().take_while(|&x| x == c).count()
}

/// Whether delimiters of `style` enclose `range` directly.
fn enclosed(text: &str, range: &Range<usize>, style: InlineStyle) -> bool {
    let (open, close) = style.delimiters();
    if range.start < open.len() || !text[..range.start].ends_with(open) || !text[range.end..].starts_with(close) {
        return false;
    }
    match (style, style.run_char()) {
        // `*` alone is italic, `**` bold, `***` both.
        (InlineStyle::Italic, Some(c)) => {
            let (b, a) = (run_before(text, range.start, c), run_after(text, range.end, c));
            b == a && b % 2 == 1
        }
        (InlineStyle::Bold, Some(c)) => {
            let (b, a) = (run_before(text, range.start, c), run_after(text, range.end, c));
            b == a && b >= 2
        }
        (InlineStyle::Subscript, Some(c)) => {
            run_before(text, range.start, c) == 1 && run_after(text, range.end, c) == 1
        }
        _ => true,
    }
}

/// The kind of character words are made of: a word is a run of one kind
/// (so that Japanese splits between kanji, hiragana and katakana).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WordClass {
    Han,
    Hiragana,
    Katakana,
    Other,
}

pub(crate) fn word_class(c: char) -> Option<WordClass> {
    match c {
        '\u{3040}'..='\u{309f}' => Some(WordClass::Hiragana),
        '\u{30a0}'..='\u{30ff}' | '\u{ff66}'..='\u{ff9f}' => Some(WordClass::Katakana),
        '\u{4e00}'..='\u{9fff}' | '\u{3400}'..='\u{4dbf}' | '\u{f900}'..='\u{faff}' | '々' => Some(WordClass::Han),
        c if c.is_alphanumeric() || c == '_' => Some(WordClass::Other),
        _ => None,
    }
}

/// The word at `at`, if any: preferably the one holding `at`, else the one ending there.
pub fn word_at(text: &str, at: usize) -> Option<Range<usize>> {
    let class_at = |i: usize| text[i..].chars().next().and_then(word_class);
    let class = class_at(at).or_else(|| text[..at].chars().next_back().and_then(word_class))?;
    let mut start = at;
    while let Some(c) = text[..start].chars().next_back() {
        if word_class(c) != Some(class) {
            break;
        }
        start -= c.len_utf8();
    }
    let mut end = at;
    while let Some(c) = text[end..].chars().next() {
        if word_class(c) != Some(class) {
            break;
        }
        end += c.len_utf8();
    }
    (start < end).then_some(start..end)
}

/// Toggles an inline style on the selection, or the word at the cursor; with
/// neither, inserts the delimiters with the cursor between them.
pub fn toggle_inline(text: &str, sel: Sel, style: InlineStyle) -> Edited {
    let (open, close) = style.delimiters();
    let mut range = sel.range();
    if range.is_empty() {
        match word_at(text, range.start) {
            Some(w) => range = w,
            None => {
                let t = splice(text, range.clone(), &format!("{open}{close}"));
                let at = range.start + open.len();
                return Edited { text: t, sel: Sel::caret(at), pending: None };
            }
        }
    }
    let (s, e) = (range.start, range.end);
    if enclosed(text, &range, style) {
        let t = splice(&splice(text, e..e + close.len(), ""), s - open.len()..s, "");
        return Edited { text: t, sel: Sel { anchor: s - open.len(), head: e - open.len() }, pending: None };
    }
    let inner = &text[range.clone()];
    if inner.len() >= open.len() + close.len() && inner.starts_with(open) && inner.ends_with(close) {
        let unwrapped = &inner[open.len()..inner.len() - close.len()];
        let t = splice(text, range.clone(), unwrapped);
        return Edited { text: t, sel: Sel { anchor: s, head: s + unwrapped.len() }, pending: None };
    }
    let t = splice(text, range.clone(), &format!("{open}{inner}{close}"));
    Edited { text: t, sel: Sel { anchor: s + open.len(), head: e + open.len() }, pending: None }
}

/// A link around the selection to `dest`, with the cursor after it; without
/// a selection, a link with an empty text holding the cursor. Without `dest`,
/// the URL is empty and holds the cursor when there is a selection.
pub fn insert_link(text: &str, sel: Sel, dest: Option<&str>) -> Edited {
    let r = sel.range();
    let inner = &text[r.clone()];
    let link = format!("[{inner}]({})", dest.unwrap_or(""));
    let t = splice(text, r.clone(), &link);
    let at = match dest {
        _ if inner.is_empty() => r.start + 1,
        Some(_) => r.start + link.len(),
        None => r.start + inner.len() + 3,
    };
    Edited { text: t, sel: Sel::caret(at), pending: None }
}

/// The link destination a text copied to the clipboard names, as written in
/// a link: a URL (`scheme://...`, `mailto:`, `file:`) or a path - absolute
/// (`C:\`, `\\server`, `/`) or relative with `./` / `../` - on one line,
/// without the double quotes around it and with backslashes as `/` (which
/// Markdown would take as escapes). None for other text, and for text that
/// would end the link early (`<`, `>`, unbalanced parentheses).
pub fn link_destination(clip: &str) -> Option<String> {
    let s = clip.trim();
    let s = s.strip_prefix('"').and_then(|t| t.strip_suffix('"')).map_or(s, str::trim);
    if s.is_empty() || s.contains(['\n', '\r', '<', '>']) || !balanced_parens(s) {
        return None;
    }
    let lower = s.to_ascii_lowercase();
    let url = url_scheme(s).is_some() || lower.starts_with("mailto:") || lower.starts_with("file:");
    if url {
        return (!s.contains(char::is_whitespace)).then(|| s.to_string());
    }
    let b = s.as_bytes();
    let drive = b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/');
    let rooted = s.starts_with(['/', '\\']);
    let relative = ["./", "../", ".\\", "..\\"].iter().any(|p| s.starts_with(p));
    (drive || rooted || relative).then(|| s.replace('\\', "/"))
}

/// The scheme of `scheme://...`.
fn url_scheme(s: &str) -> Option<&str> {
    let (scheme, _) = s.split_once("://")?;
    let mut chars = scheme.chars();
    let valid = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    valid.then_some(scheme)
}

/// Whether every `)` closes a `(` and every `(` is closed.
fn balanced_parens(s: &str) -> bool {
    let mut depth = 0usize;
    for c in s.chars() {
        match c {
            '(' => depth += 1,
            ')' => match depth.checked_sub(1) {
                Some(d) => depth = d,
                None => return false,
            },
            _ => {}
        }
    }
    depth == 0
}

/// The heading level of a paragraph or heading block's source (0 for a paragraph), and its content range.
fn heading_parts(text: &str, region: &Range<usize>) -> Option<(u8, Range<usize>)> {
    let src = &text[region.clone()];
    let first = line_range(text, region.start);
    if let Some(m) = line_marker(&text[first.clone()])
        && let MarkerKind::Heading(n) = m.kind
    {
        // Without a closing sequence of `#`.
        let line = &text[first.start + m.end..first.end];
        let trimmed = line.trim_end();
        let without = trimmed.trim_end_matches('#');
        let end = if without.len() < trimmed.len() && (without.is_empty() || without.ends_with(' ')) {
            without.trim_end().len()
        } else {
            trimmed.len()
        };
        return Some((n, first.start + m.end..first.start + m.end + end));
    }
    // Setext: the text above an `===` / `---` underline.
    let lines: Vec<&str> = src.lines().collect();
    if lines.len() >= 2 {
        let last = lines[lines.len() - 1].trim();
        let underline = !last.is_empty() && (last.chars().all(|c| c == '=') || last.chars().all(|c| c == '-'));
        if underline {
            let level = if last.starts_with('=') { 1 } else { 2 };
            let content_end = region.start + src.len() - lines[lines.len() - 1].len();
            return Some((level, region.start..text[..content_end].trim_end().len()));
        }
    }
    Some((0, region.clone()))
}

/// Makes a paragraph or heading block a heading of `level` (0: a paragraph).
pub fn set_heading(text: &str, doc: &Document, region: Range<usize>, sel: Sel, level: u8) -> Option<Edited> {
    let kind = doc.blocks.iter().find(|b| b.range.start == region.start).map(|b| b.kind.clone());
    if !matches!(kind, None | Some(BlockKind::Paragraph | BlockKind::Heading(_))) {
        return None;
    }
    let (_, content) = heading_parts(text, &region)?;
    // A heading is one line.
    let body = text[content.clone()].split('\n').map(str::trim).collect::<Vec<_>>().join(" ");
    let marker = if level == 0 { String::new() } else { format!("{} ", "#".repeat(level.min(6) as usize)) };
    let new = format!("{marker}{body}");
    let t = splice(text, region.clone(), &new);
    let map = |o: usize| {
        let rel = o.saturating_sub(content.start).min(body.len());
        region.start + marker.len() + rel
    };
    Some(Edited { text: t, sel: Sel { anchor: map(sel.anchor), head: map(sel.head) }, pending: None })
}

/// The heading level of a paragraph or heading block (0 for a paragraph).
pub fn heading_level(text: &str, region: &Range<usize>) -> u8 {
    heading_parts(text, region).map_or(0, |(n, _)| n)
}

/// Ctrl+= (`raise`) / Ctrl+-: one heading level up or down; a paragraph
/// becomes a level-6 heading going up, a level-6 heading a paragraph going down.
pub fn step_heading(text: &str, doc: &Document, region: Range<usize>, sel: Sel, raise: bool) -> Option<Edited> {
    let level = heading_level(text, &region);
    let new = match (level, raise) {
        (0, true) => 6,
        (0, false) => return None,
        (n, true) => n.saturating_sub(1).max(1),
        (6, false) => 0,
        (n, false) => n + 1,
    };
    set_heading(text, doc, region, sel, new)
}

/// Quotes the lines of `range`, or unquotes them when they all are quoted.
pub fn toggle_quote(text: &str, range: Range<usize>, sel: Sel) -> Edited {
    let lines_range = line_range(text, range.start).start..line_range(text, range.end).end;
    let lines: Vec<&str> = text[lines_range.clone()].split('\n').collect();
    let quoted = lines.iter().filter(|l| !l.trim().is_empty()).all(|l| l.trim_start().starts_with('>'));
    let new: Vec<String> = lines
        .iter()
        .map(|l| {
            if quoted {
                let t = l.trim_start();
                t.strip_prefix("> ").or_else(|| t.strip_prefix('>')).unwrap_or(t).to_string()
            } else if l.trim().is_empty() {
                ">".to_string()
            } else {
                format!("> {l}")
            }
        })
        .collect();
    let new = new.join("\n");
    let delta = new.len() as isize - lines_range.len() as isize;
    let t = splice(text, lines_range.clone(), &new);
    let shift = |o: usize| -> usize {
        if quoted {
            o.saturating_sub(2).max(lines_range.start).min(lines_range.start + new.len())
        } else {
            (o as isize + if o == lines_range.start { 0 } else { 2 }) as usize
        }
    };
    let _ = delta;
    Edited { text: t, sel: Sel { anchor: shift(sel.anchor), head: shift(sel.head) }, pending: None }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ListKind {
    Ordered,
    Bullet,
    Task,
}

/// Changes the kind of selected list items, preserving their descendants.
pub fn toggle_list(text: &str, doc: &Document, range: Range<usize>, sel: Sel, kind: ListKind) -> Edited {
    let blocks: Vec<&super::parse::Block> = doc
        .blocks
        .iter()
        .filter(|b| b.range.end >= range.start && b.range.start <= range.end.max(range.start))
        .collect();
    if blocks.is_empty() {
        let marker = match kind {
            ListKind::Ordered => "1. ",
            ListKind::Bullet => "- ",
            ListKind::Task => "- [ ] ",
        };
        let t = splice(text, range.start..range.start, marker);
        return Edited { text: t, sel: Sel::caret(range.start + marker.len()), pending: None };
    }
    // Change list markers in place, including the indentation of every line
    // belonging to each changed item. A marker's width is the content column
    // for its descendants, independent of the task checkbox.
    let has_list = blocks.iter().any(|b| matches!(b.kind, BlockKind::ListItem(_)));
    if !has_list && !blocks[0].outer.is_empty() && blocks.iter().all(|b| b.outer == blocks[0].outer) {
        if let Some(edited) =
            super::edit::nested_blocks(text, doc, range.clone(), sel, |inner, parsed, selected, cursor| {
                Some(toggle_list(inner, parsed, selected, cursor, kind))
            })
        {
            return edited;
        }
    }
    let flat_toggle = has_list
        && blocks.iter().all(|b| match &b.kind {
            BlockKind::ListItem(i) => {
                (match kind {
                    ListKind::Ordered => i.number.is_some() && i.task.is_none(),
                    ListKind::Bullet => i.number.is_none() && i.task.is_none(),
                    ListKind::Task => i.task.is_some(),
                }) && i.depth == 0
                    && b.outer.is_empty()
                    && !doc
                        .blocks
                        .iter()
                        .any(|child| child.range.start > b.range.start && child.range.start < i.subtree_end)
            }
            _ => false,
        });
    if has_list && !flat_toggle {
        return convert_list_items(text, doc, &blocks, sel, kind);
    }
    let span = blocks[0].range.start..blocks[blocks.len() - 1].range.end;
    let is_kind = |b: &&super::parse::Block| match &b.kind {
        BlockKind::ListItem(i) => match kind {
            ListKind::Ordered => i.number.is_some() && i.task.is_none(),
            ListKind::Bullet => i.number.is_none() && i.task.is_none(),
            ListKind::Task => i.task.is_some(),
        },
        _ => false,
    };
    let all = blocks.iter().all(is_kind);
    let mut parts = Vec::new();
    for (i, b) in blocks.iter().enumerate() {
        let src = &text[b.range.clone()];
        let first_line = src.lines().next().unwrap_or("");
        let content = match line_marker(first_line) {
            Some(m) if !matches!(m.kind, MarkerKind::Quote) => &src[m.end.min(src.len())..],
            _ => src,
        };
        // Continuation lines without the old indentation.
        let lines: Vec<&str> = content.lines().map(|l| l.trim_start()).collect();
        if all {
            parts.push(lines.join("\n"));
        } else {
            let marker = match kind {
                ListKind::Ordered => format!("{}. ", i + 1),
                ListKind::Bullet => "- ".to_string(),
                ListKind::Task => match &b.kind {
                    BlockKind::ListItem(item) if item.task == Some(true) => "- [x] ".to_string(),
                    _ => "- [ ] ".to_string(),
                },
            };
            let indent = " ".repeat(if kind == ListKind::Task { 2 } else { marker.len() });
            parts.push(format!("{marker}{}", lines.join(&format!("\n{indent}"))));
        }
    }
    let new = parts.join(if all { "\n\n" } else { "\n" });
    let t = splice(text, span.clone(), &new);
    Edited { text: t, sel: Sel::caret(span.start + new.len()), pending: None }
}

/// Convert selected items without rebuilding their subtrees. Offsets in the
/// edit list refer to the original document, so nested changes compose.
fn convert_list_items(text: &str, doc: &Document, blocks: &[&super::parse::Block], sel: Sel, kind: ListKind) -> Edited {
    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    let mut number = 0usize;
    let mut previous: Option<(usize, Vec<usize>)> = None;
    for b in blocks {
        let BlockKind::ListItem(item) = &b.kind else { continue };
        let line = line_range(text, b.range.start);
        let kinds = b.outer.iter().map(|&i| doc.containers[i].kind);
        let prefix = super::parse::prefix_len(&text[line.clone()], kinds);
        let Some(marker) = line_marker(&text[line.start + prefix..line.end]) else { continue };
        let marker_end = marker.task.as_ref().map_or(marker.end, |r| r.start);
        if previous.as_ref().is_some_and(|(depth, outer)| *depth == item.depth && *outer == b.outer) {
            number += 1;
        } else {
            number = 1;
        }
        previous = Some((item.depth, b.outer.clone()));
        let replacement = match kind {
            ListKind::Ordered => format!("{number}. "),
            ListKind::Bullet => "- ".to_string(),
            ListKind::Task if item.task == Some(true) => "- [x] ".to_string(),
            ListKind::Task => "- [ ] ".to_string(),
        };
        let old_width = marker_end - marker.indent;
        let width = if kind == ListKind::Task { 2 } else { replacement.len() };
        let delta = width as isize - old_width as isize;
        let start = line.start + prefix + marker.indent;
        // Switching away from a task removes its checkbox as well.
        edits.push((start..line.start + prefix + marker.end, replacement));
        if delta == 0 {
            continue;
        }
        let mut pos = (line.end + 1).min(text.len());
        while pos < item.subtree_end && pos < text.len() {
            let end = line_range(text, pos).end;
            let source = &text[pos..end];
            let outer = super::parse::prefix_len(source, b.outer.iter().map(|&i| doc.containers[i].kind));
            let at = (outer + marker.indent).min(source.len());
            if !source.trim().is_empty() {
                if delta > 0 {
                    edits.push((pos + at..pos + at, " ".repeat(delta as usize)));
                } else {
                    let available = source[at..].bytes().take_while(|&c| c == b' ').count();
                    let n = available.min((-delta) as usize);
                    edits.push((pos + at..pos + at + n, String::new()));
                }
            }
            pos = (end + 1).min(text.len());
        }
    }
    edits.sort_by_key(|(r, _)| (r.start, r.end));
    let map = |offset: usize| {
        let mut mapped = offset as isize;
        for (r, replacement) in &edits {
            if offset >= r.end {
                mapped += replacement.len() as isize - r.len() as isize;
            } else if offset > r.start {
                mapped += replacement.len() as isize - (offset - r.start) as isize;
            }
        }
        mapped.max(0) as usize
    };
    let selection = Sel { anchor: map(sel.anchor), head: map(sel.head) };
    let mut result = text.to_string();
    for (range, replacement) in edits.into_iter().rev() {
        result.replace_range(range, &replacement);
    }
    Edited { text: result, sel: selection, pending: None }
}

/// Removes inline formatting (emphasis, strikethrough, highlight, code,
/// sub/superscript, inline HTML) from `range`, keeping text and links. The
/// range grows to whole formatted spans it touches.
pub fn clear_formatting(text: &str, doc: &Document, range: Range<usize>) -> Edited {
    let mut span = range.clone();
    // The formatting elements touching the span, growing it until none sticks out.
    let elements: Vec<Range<usize>> = doc
        .events
        .iter()
        .filter_map(|(e, r)| match e {
            Event::Start(Tag::Emphasis | Tag::Strong | Tag::Strikethrough | Tag::Subscript | Tag::Superscript)
            | Event::Code(_)
            | Event::InlineHtml(_) => Some(r.clone()),
            _ => None,
        })
        .collect();
    loop {
        let before = span.clone();
        for r in &elements {
            if r.start < span.end && r.end > span.start {
                span.start = span.start.min(r.start);
                span.end = span.end.max(r.end);
            }
        }
        if span == before {
            break;
        }
    }
    let mut out = String::new();
    let mut pos = span.start;
    let mut i = 0;
    let events = &doc.events;
    while i < events.len() {
        let (event, r) = &events[i];
        if r.end <= span.start || r.start >= span.end || r.start < pos {
            i += 1;
            continue;
        }
        match event {
            Event::Text(t) => {
                // An escaping backslash the event leaves out is kept.
                if r.start > pos && text[..r.start].ends_with('\\') {
                    out.push('\\');
                }
                // Text with escapes is copied as written.
                if t.len() == r.len() {
                    out.push_str(&remove_highlight_marks(t));
                } else {
                    out.push_str(&text[r.clone()]);
                }
                pos = r.end;
            }
            Event::Code(t) => {
                out.push_str(t);
                pos = r.end;
            }
            Event::InlineHtml(_) => pos = r.end,
            Event::SoftBreak | Event::HardBreak | Event::InlineMath(_) | Event::FootnoteReference(_) => {
                out.push_str(&text[r.clone()]);
                pos = r.end;
            }
            Event::Start(Tag::Image { .. }) => {
                out.push_str(&text[r.clone()]);
                pos = r.end;
                i = matching_end(events, i);
            }
            Event::Start(Tag::Link { .. }) => {
                // Keep the link: its text cleared, its destination as written.
                let end = matching_end(events, i);
                let inner: Vec<_> = events[i + 1..end].iter().map(|(_, r)| r.clone()).collect();
                let text_end = inner.iter().map(|r| r.end).max().unwrap_or(r.start + 1);
                let inner_range = r.start + 1..text_end;
                let sub = Document::parse(&text[inner_range.clone()]);
                let cleared = clear_formatting(&text[inner_range.clone()], &sub, 0..inner_range.len()).text;
                let tail = &text[text_end..r.end];
                out.push('[');
                out.push_str(&cleared);
                out.push_str(tail.strip_prefix(']').map_or(tail, |_| tail));
                if !tail.starts_with(']') {
                    out.push(']');
                }
                pos = r.end;
                i = end;
            }
            _ => {}
        }
        i += 1;
    }
    let t = splice(text, span.clone(), &out);
    Edited { text: t, sel: Sel { anchor: span.start, head: span.start + out.len() }, pending: None }
}

fn remove_highlight_marks(t: &str) -> String {
    if t.matches("==").count() >= 2 { t.replace("==", "") } else { t.to_string() }
}

/// The opening characters auto-pairing closes, with their closing character.
const PAIRS: &[(char, char)] = &[
    ('(', ')'),
    ('[', ']'),
    ('{', '}'),
    ('"', '"'),
    ('\'', '\''),
    ('`', '`'),
    ('（', '）'),
    ('「', '」'),
    ('『', '』'),
    ('【', '】'),
];
/// The ones paired in code.
const CODE_PAIRS: &[char] = &['(', '[', '{', '"', '\''];
/// Characters that only enclose a selection.
const ENCLOSERS: &[char] = &['*', '_', '~', '$'];

fn closing(c: char) -> Option<char> {
    PAIRS.iter().find(|(o, _)| *o == c).map(|(_, cl)| *cl)
}

/// Typing `c` with auto-pairing: encloses a selection, closes an opening
/// character, or steps over a closing one. None types `c` as it is.
pub fn auto_pair(text: &str, sel: Sel, c: char, in_code: bool) -> Option<Edited> {
    let r = sel.range();
    let pairs_here = |c: char| !in_code || CODE_PAIRS.contains(&c);
    if !r.is_empty() {
        let close =
            closing(c).filter(|_| pairs_here(c)).or_else(|| (ENCLOSERS.contains(&c) && !in_code).then_some(c))?;
        let inner = &text[r.clone()];
        let t = splice(text, r.clone(), &format!("{c}{inner}{close}"));
        let s = r.start + c.len_utf8();
        return Some(Edited { text: t, sel: Sel { anchor: s, head: s + inner.len() }, pending: None });
    }
    let at = r.start;
    let next = text[at..].chars().next();
    let prev = text[..at].chars().next_back();
    // A closing character typed before the same one steps over it.
    // (In code, the closing character of a pair code pairs.)
    let opener = PAIRS.iter().find(|(_, cl)| *cl == c).map(|(o, _)| *o);
    if opener.is_some_and(pairs_here) && next == Some(c) {
        return Some(Edited { text: text.to_string(), sel: Sel::caret(at + c.len_utf8()), pending: None });
    }
    let close = closing(c).filter(|_| pairs_here(c))?;
    let symmetric = close == c;
    // Not inside a word (`don't`), nor before one.
    if next.is_some_and(char::is_alphanumeric) || (symmetric && prev.is_some_and(char::is_alphanumeric)) {
        return None;
    }
    let t = splice(text, at..at, &format!("{c}{close}"));
    Some(Edited { text: t, sel: Sel::caret(at + c.len_utf8()), pending: None })
}

/// Backspace between an empty pair deletes both characters.
pub fn pair_backspace(text: &str, at: usize) -> Option<Edited> {
    let prev = text[..at].chars().next_back()?;
    let next = text[at..].chars().next()?;
    (closing(prev) == Some(next)).then(|| {
        let t = splice(text, at - prev.len_utf8()..at + next.len_utf8(), "");
        Edited { text: t, sel: Sel::caret(at - prev.len_utf8()), pending: None }
    })
}

/// Checks or unchecks the task box of the list item whose first line is at `line_start`.
pub fn toggle_task(text: &str, line_start: usize) -> Option<Edited> {
    let line = line_range(text, line_start);
    let m = line_marker(&text[line.clone()])?;
    let task = m.task?;
    let mark = line.start + task.start + 1;
    let new = if text[mark..mark + 1].trim().is_empty() { "x" } else { " " };
    Some(Edited { text: splice(text, mark..mark + 1, new), sel: Sel::caret(line.start), pending: None })
}

/// The text inside the innermost formatted span (emphasis, strikethrough,
/// code, link, sub/superscript, highlight) holding `at`.
pub fn styled_span_at(text: &str, doc: &Document, at: usize) -> Option<Range<usize>> {
    let mut best: Option<Range<usize>> = None;
    let events = &doc.events;
    for (i, (event, r)) in events.iter().enumerate() {
        if !(r.start <= at && at <= r.end) {
            continue;
        }
        let inner = match event {
            Event::Start(
                Tag::Emphasis | Tag::Strong | Tag::Strikethrough | Tag::Subscript | Tag::Superscript | Tag::Link { .. },
            ) => {
                let end = matching_end(events, i);
                let rs: Vec<&Range<usize>> = events[i + 1..end].iter().map(|(_, r)| r).collect();
                match (rs.first(), rs.iter().map(|r| r.end).max()) {
                    (Some(f), Some(e)) => f.start..e,
                    _ => continue,
                }
            }
            Event::Code(_) => {
                let s = &text[r.clone()];
                let ticks = s.len() - s.trim_start_matches('`').len();
                r.start + ticks..r.end - ticks
            }
            _ => continue,
        };
        if best.as_ref().is_none_or(|b| inner.len() < b.len()) {
            best = Some(inner);
        }
    }
    // `==highlight==` within a text.
    let line = line_range(text, at);
    let l = &text[line.clone()];
    let marks: Vec<usize> = l.match_indices("==").map(|(i, _)| line.start + i).collect();
    for pair in marks.chunks(2) {
        if let [a, b] = pair
            && *a + 2 <= at
            && at <= *b
        {
            let inner = *a + 2..*b;
            if best.as_ref().is_none_or(|x| inner.len() < x.len()) {
                best = Some(inner);
            }
        }
    }
    let _ = TagEnd::Paragraph;
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `‸` marks the cursor; `«…»` a selection.
    fn parse(marked: &str) -> (String, Sel) {
        if let Some(a) = marked.find('«') {
            let b = marked.find('»').unwrap();
            let text = marked.replace(['«', '»'], "");
            let head = b - '«'.len_utf8();
            return (text, Sel { anchor: a, head });
        }
        let c = marked.find('‸').expect("cursor");
        (marked.replace('‸', ""), Sel::caret(c))
    }

    fn show(e: &Edited) -> String {
        let mut t = e.text.clone();
        if e.sel.is_empty() {
            t.insert(e.sel.head, '‸');
        } else {
            let r = e.sel.range();
            t.insert(r.end, '»');
            t.insert(r.start, '«');
        }
        t
    }

    fn toggle(marked: &str, style: InlineStyle) -> String {
        let (text, sel) = parse(marked);
        show(&toggle_inline(&text, sel, style))
    }

    #[test]
    fn bold_and_back() {
        assert_eq!(toggle("a «word» b", InlineStyle::Bold), "a **«word»** b");
        assert_eq!(toggle("a **«word»** b", InlineStyle::Bold), "a «word» b");
        assert_eq!(toggle("a «**word**» b", InlineStyle::Bold), "a «word» b");
        // The word at the cursor.
        assert_eq!(toggle("a wo‸rd b", InlineStyle::Bold), "a **«word»** b");
        assert_eq!(toggle("a ‸ b", InlineStyle::Bold), "a **‸** b");
    }

    #[test]
    fn italic_is_not_bold() {
        assert_eq!(toggle("**«w»**", InlineStyle::Italic), "***«w»***");
        assert_eq!(toggle("***«w»***", InlineStyle::Italic), "**«w»**");
        assert_eq!(toggle("*«w»*", InlineStyle::Bold), "***«w»***");
    }

    #[test]
    fn other_styles() {
        assert_eq!(toggle("«x»", InlineStyle::Underline), "<u>«x»</u>");
        assert_eq!(toggle("<u>«x»</u>", InlineStyle::Underline), "«x»");
        assert_eq!(toggle("«x»", InlineStyle::Code), "`«x»`");
        assert_eq!(toggle("«x»", InlineStyle::Strike), "~~«x»~~");
        assert_eq!(toggle("~~«x»~~", InlineStyle::Subscript), "~~~«x»~~~");
        assert_eq!(toggle("«x»", InlineStyle::Highlight), "==«x»==");
        assert_eq!(toggle("日本‸語のテキスト", InlineStyle::Bold).replace(['«', '»'], ""), "**日本語**のテキスト");
    }

    #[test]
    fn links() {
        let (t, s) = parse("see «docs» now");
        assert_eq!(show(&insert_link(&t, s, None)), "see [docs](‸) now");
        let (t, s) = parse("x‸");
        assert_eq!(show(&insert_link(&t, s, None)), "x[‸]()");
        // To a destination: after the link, or in its empty text.
        let (t, s) = parse("see «docs» now");
        assert_eq!(show(&insert_link(&t, s, Some("https://x.org"))), "see [docs](https://x.org)‸ now");
        let (t, s) = parse("x‸ y");
        assert_eq!(show(&insert_link(&t, s, Some("https://x.org"))), "x[‸](https://x.org) y");
    }

    #[test]
    fn link_destinations_from_the_clipboard() {
        let dest = |s: &str| link_destination(s);
        // URLs.
        assert_eq!(dest("https://example.com/a?b=c#d").as_deref(), Some("https://example.com/a?b=c#d"));
        assert_eq!(dest("  http://x.org\n").as_deref(), Some("http://x.org"));
        assert_eq!(dest("mailto:a@b.c").as_deref(), Some("mailto:a@b.c"));
        assert_eq!(dest("file:///C:/a/b.txt").as_deref(), Some("file:///C:/a/b.txt"));
        assert_eq!(dest("svn+ssh://host/repo").as_deref(), Some("svn+ssh://host/repo"));
        assert_eq!(
            dest("https://en.wikipedia.org/wiki/Rust_(language)").as_deref(),
            Some("https://en.wikipedia.org/wiki/Rust_(language)")
        );
        // Paths: backslashes as `/`, quotes removed, spaces kept.
        assert_eq!(dest("C:\\Work\\report.pdf").as_deref(), Some("C:/Work/report.pdf"));
        assert_eq!(dest("\"C:\\My Docs\\_plan.md\"").as_deref(), Some("C:/My Docs/_plan.md"));
        assert_eq!(dest("d:/x").as_deref(), Some("d:/x"));
        assert_eq!(dest("\\\\server\\share\\a.txt").as_deref(), Some("//server/share/a.txt"));
        assert_eq!(dest("/home/me/a b.txt").as_deref(), Some("/home/me/a b.txt"));
        assert_eq!(dest("./Plan.assets/a.png").as_deref(), Some("./Plan.assets/a.png"));
        assert_eq!(dest("..\\Other.md").as_deref(), Some("../Other.md"));
        // Not a destination.
        for s in [
            "",
            "hello",
            "notes.md",
            "foo/bar",
            "a https://x.org",
            "https://x.org/a b",
            "https://x.org\nhttps://y.org",
            "C:\\a)b",
            "C:\\a(b",
            "/a<b>",
            "\"\"",
            "://x",
            "1http://x",
            "C:",
        ] {
            assert_eq!(dest(s), None, "{s:?}");
        }
    }

    fn heading(marked: &str, level: u8) -> String {
        let (text, sel) = parse(marked);
        let doc = Document::parse(&text);
        let region = doc.blocks[doc.block_at(sel.head).unwrap()].range.clone();
        show(&set_heading(&text, &doc, region, sel, level).unwrap())
    }

    fn step(marked: &str, raise: bool) -> Option<String> {
        let (text, sel) = parse(marked);
        let doc = Document::parse(&text);
        let region = doc.blocks[doc.block_at(sel.head).unwrap()].range.clone();
        step_heading(&text, &doc, region, sel, raise).map(|e| show(&e))
    }

    #[test]
    fn headings() {
        assert_eq!(heading("Pl‸an", 2), "## Pl‸an");
        assert_eq!(heading("## Pl‸an", 0), "Pl‸an");
        assert_eq!(heading("# Pl‸an #", 3), "### Pl‸an");
        assert_eq!(heading("Ti‸tle\n===", 2), "## Ti‸tle");
        assert_eq!(heading("one\ntw‸o", 1), "# one tw‸o");
        assert_eq!(step("Pl‸an", true).as_deref(), Some("###### Pl‸an"));
        assert_eq!(step("### Pl‸an", true).as_deref(), Some("## Pl‸an"));
        assert_eq!(step("# Pl‸an", true).as_deref(), Some("# Pl‸an"));
        assert_eq!(step("###### Pl‸an", false).as_deref(), Some("Pl‸an"));
        assert_eq!(step("Pl‸an", false), None);
        // Not on other blocks.
        let (text, sel) = parse("- it‸em");
        let doc = Document::parse(&text);
        assert_eq!(set_heading(&text, &doc, doc.blocks[0].range.clone(), sel, 1), None);
    }

    #[test]
    fn quotes() {
        let (t, s) = parse("a‸\n\nb");
        let r = 0..t.len();
        assert_eq!(toggle_quote(&t, r.clone(), s).text, "> a\n>\n> b");
        let q = toggle_quote(&t, r, s).text;
        assert_eq!(toggle_quote(&q, 0..q.len(), s).text, "a\n\nb");
    }

    #[test]
    fn lists() {
        let text = "one\n\ntwo\nmore";
        let doc = Document::parse(text);
        let e = toggle_list(text, &doc, 0..text.len(), Sel::caret(0), ListKind::Bullet);
        assert_eq!(e.text, "- one\n- two\n  more");
        let doc = Document::parse(&e.text);
        let e2 = toggle_list(&e.text, &doc, 0..e.text.len(), Sel::caret(0), ListKind::Ordered);
        assert_eq!(e2.text, "1. one\n2. two\n   more");
        let doc = Document::parse(&e2.text);
        let e3 = toggle_list(&e2.text, &doc, 0..e2.text.len(), Sel::caret(0), ListKind::Ordered);
        assert_eq!(e3.text, "one\n\ntwo\nmore");
    }

    #[test]
    fn task_lists_toggle_and_convert() {
        let convert = |text: &str, kind| {
            let doc = Document::parse(text);
            toggle_list(text, &doc, 0..text.len(), Sel::caret(0), kind).text
        };
        assert_eq!(convert("one\n\ntwo\nmore", ListKind::Task), "- [ ] one\n- [ ] two\n  more");
        assert_eq!(convert("- [x] one\n- [ ] two", ListKind::Task), "one\n\ntwo");
        assert_eq!(convert("- one\n- [x] two", ListKind::Task), "- [ ] one\n- [x] two");
        assert_eq!(convert("- [x] one", ListKind::Bullet), "- one");
        assert_eq!(convert("1. one", ListKind::Task), "- [ ] one");
    }

    #[test]
    fn list_conversion_preserves_nested_items_and_contents() {
        let convert = |text: &str, selected: &str, ordered| {
            let doc = Document::parse(text);
            let start = text.find(selected).unwrap();
            let b = doc.blocks.iter().find(|b| b.range.contains(&start)).unwrap();
            toggle_list(
                text,
                &doc,
                b.range.clone(),
                Sel::caret(start),
                if ordered { ListKind::Ordered } else { ListKind::Bullet },
            )
            .text
        };
        assert_eq!(convert("- a\n  - b\n    - c\n- d\n", "a", true), "1. a\n   - b\n     - c\n- d\n");
        assert_eq!(convert("- a\n  - b\n    - c\n- d\n", "b", true), "- a\n  1. b\n     - c\n- d\n");
        assert_eq!(convert("10. a\n    - b\n    ```\n    x\n    ```\n", "a", false), "- a\n  - b\n  ```\n  x\n  ```\n");
        assert_eq!(convert("> - [x] a\n>   - b\n", "a", true), "> 1. a\n>    - b\n");
    }

    #[test]
    fn conversions_across_kinds_and_depths_keep_the_list_tree() {
        let samples = [
            "- a\n  - b\n    - c\n- d\n",
            "1. a\n   1. b\n      1. c\n2. d\n",
            "- [ ] a\n  - [x] b\n    - [ ] c\n- [ ] d\n",
        ];
        for text in samples {
            for kind in [ListKind::Ordered, ListKind::Bullet, ListKind::Task] {
                for selected in ["a", "b", "c", "d"] {
                    let doc = Document::parse(text);
                    let pos = text.find(selected).unwrap();
                    let block = doc.blocks.iter().find(|b| b.range.contains(&pos)).unwrap();
                    let out = toggle_list(text, &doc, block.range.clone(), Sel::caret(pos), kind);
                    let parsed = Document::parse(&out.text);
                    let depths: Vec<_> = parsed
                        .blocks
                        .iter()
                        .filter_map(|b| match &b.kind {
                            BlockKind::ListItem(i) => Some(i.depth),
                            _ => None,
                        })
                        .collect();
                    // Toggling an isolated top-level leaf off is the existing menu behavior.
                    if selected != "d"
                        || !matches!((text, kind), (t, ListKind::Bullet) if t.starts_with("- a"))
                            && !matches!((text, kind), (t, ListKind::Ordered) if t.starts_with("1. a"))
                            && !matches!((text, kind), (t, ListKind::Task) if t.starts_with("- [ ] a"))
                    {
                        assert_eq!(depths, [0, 1, 2, 0], "{text:?}: {selected} -> {:?}", out.text);
                    }
                }
            }
        }
    }

    #[test]
    fn nested_task_conversion_keeps_parentage_and_checked_state() {
        let text = "1. a\n   - [x] b\n     - c\n2. d\n";
        let doc = Document::parse(text);
        let e = toggle_list(text, &doc, 0..text.len(), Sel::caret(text.find('b').unwrap()), ListKind::Task);
        assert_eq!(e.text, "- [ ] a\n  - [x] b\n    - [ ] c\n- [ ] d\n");
        let doc = Document::parse(&e.text);
        let depths: Vec<_> = doc
            .blocks
            .iter()
            .filter_map(|b| match &b.kind {
                BlockKind::ListItem(i) => Some((i.depth, i.task)),
                _ => None,
            })
            .collect();
        assert_eq!(depths, [(0, Some(false)), (1, Some(true)), (2, Some(false)), (0, Some(false))]);
    }

    #[test]
    fn converting_a_selection_at_multiple_depths_preserves_hierarchy() {
        let text = "- a\n  - b\n    - [x] c\n- d\n";
        let doc = Document::parse(text);
        let e = toggle_list(text, &doc, 0..text.len(), Sel::caret(text.find('c').unwrap()), ListKind::Ordered);
        assert_eq!(e.text, "1. a\n   1. b\n      1. c\n1. d\n");
        assert_eq!(&e.text[e.sel.head..e.sel.head + 1], "c");
        let parsed = Document::parse(&e.text);
        let depths: Vec<_> = parsed
            .blocks
            .iter()
            .filter_map(|b| match &b.kind {
                BlockKind::ListItem(i) => Some(i.depth),
                _ => None,
            })
            .collect();
        assert_eq!(depths, [0, 1, 2, 0]);
    }

    #[test]
    fn clearing_formatting() {
        let clear = |text: &str| {
            let doc = Document::parse(text);
            clear_formatting(text, &doc, 0..text.len()).text
        };
        assert_eq!(clear("a **b** _c_ <u>d</u>"), "a b c d");
        assert_eq!(clear("x ~~s~~ `c` ==h== ^p^ ~q~"), "x s c h p q");
        assert_eq!(clear("keep [**the** link](http://x.y \"t\") here"), "keep [the link](http://x.y \"t\") here");
        assert_eq!(clear("escaped \\*star\\* stays"), "escaped \\*star\\* stays");
        // Only what the range touches.
        let text = "**a** b **c**";
        let doc = Document::parse(text);
        assert_eq!(clear_formatting(text, &doc, 2..3).text, "a b **c**");
    }

    fn pair(marked: &str, c: char, code: bool) -> Option<String> {
        let (text, sel) = parse(marked);
        auto_pair(&text, sel, c, code).map(|e| show(&e))
    }

    #[test]
    fn auto_pairing() {
        assert_eq!(pair("a ‸", '(', false).as_deref(), Some("a (‸)"));
        assert_eq!(pair("(x‸)", ')', false).as_deref(), Some("(x)‸"));
        assert_eq!(pair("‸", '「', false).as_deref(), Some("「‸」"));
        assert_eq!(pair("«word»", '*', false).as_deref(), Some("*«word»*"));
        assert_eq!(pair("«word»", '(', false).as_deref(), Some("(«word»)"));
        assert_eq!(pair("‸", '*', false), None);
        // Not inside words.
        assert_eq!(pair("don‸", '\'', false), None);
        assert_eq!(pair("‸word", '(', false), None);
        // In code only some.
        assert_eq!(pair("‸", '`', true), None);
        assert_eq!(pair("‸", '[', true).as_deref(), Some("[‸]"));
        assert_eq!(pair("f(x‸)", ')', true).as_deref(), Some("f(x)‸"));
        let (t, s) = parse("a(‸)b");
        assert_eq!(show(&pair_backspace(&t, s.head).unwrap()), "a‸b");
        assert!(pair_backspace("a(b", 2).is_none());
    }

    #[test]
    fn tasks() {
        assert_eq!(toggle_task("- [ ] call", 0).unwrap().text, "- [x] call");
        assert_eq!(toggle_task("a\n  1. [x] b", 2).unwrap().text, "a\n  1. [ ] b");
        assert!(toggle_task("- call", 0).is_none());
    }

    #[test]
    fn selection_helpers() {
        let text = "some **bold text** and `code` ==hi== [link](u)";
        let doc = Document::parse(text);
        let at = |s: &str| text.find(s).unwrap() + 1;
        assert_eq!(&text[styled_span_at(text, &doc, at("old")).unwrap()], "bold text");
        assert_eq!(&text[styled_span_at(text, &doc, at("ode")).unwrap()], "code");
        assert_eq!(&text[styled_span_at(text, &doc, at("hi")).unwrap()], "hi");
        assert_eq!(&text[styled_span_at(text, &doc, at("ink")).unwrap()], "link");
        assert_eq!(styled_span_at(text, &doc, 1), None);
        assert_eq!(&text[word_at(text, 2).unwrap()], "some");
        assert_eq!(&text[word_at(text, 4).unwrap()], "some");
        let jp = "日本語のテキスト";
        assert_eq!(&jp[word_at(jp, jp.find("ス").unwrap()).unwrap()], "テキスト");
        assert_eq!(word_at("a  b", 2), None);
    }
}
