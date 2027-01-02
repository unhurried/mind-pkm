//! The editing rules of the page editor that go beyond inserting characters:
//! what Enter, Shift+Enter, Backspace, Delete, Tab and Ctrl+Up / Down do
//! depending on the block, as pure functions from the page text and the
//! cursor to the new text and cursor.
//!
//! The cursor is in the *active region*: the source the editor shows, which is
//! a block (or a few, while text is pasted or typed). A new empty paragraph
//! has no source until something is typed into it; it is `Pending`.
//!
//! `nested` applies a rule to a block inside quotes or list items: on the
//! container's lines without their prefixes, putting them back. `CodeBody` is
//! a code block's code the same way, without its fences, and the source of a
//! math or HTML block.

use super::parse::{
    BlockKind, ContainerKind, Document, ListItem, code_indent_len, looks_like_yaml_mapping, prefix_len,
};
use std::ops::Range;

/// A selection in the page text: `anchor` stays, `head` is the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Sel {
    pub anchor: usize,
    pub head: usize,
}

impl Sel {
    pub fn caret(at: usize) -> Sel {
        Sel { anchor: at, head: at }
    }

    pub fn range(&self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }

    pub fn is_empty(&self) -> bool {
        self.anchor == self.head
    }
}

/// An empty paragraph the cursor is in, which gets its source once typed
/// into: `prefix`, the typed text and `suffix` are inserted at `at`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pending {
    pub at: usize,
    pub prefix: String,
    pub suffix: String,
    /// The containers it is in (quotes, list items), outermost first.
    pub outer: Vec<ContainerKind>,
}

impl Pending {
    /// An empty paragraph after the block ending at `at`, separated from
    /// what follows by a blank line.
    fn after(text: &str, at: usize) -> Pending {
        let rest = &text[at..];
        let newlines = rest.len() - rest.trim_start_matches('\n').len();
        let suffix = if rest.trim().is_empty() { 0 } else { 2usize.saturating_sub(newlines) };
        // Nothing before it (the only item of a list ended): no blank lines.
        let prefix = if text[..at].trim().is_empty() { "" } else { "\n\n" };
        Pending { at, prefix: prefix.into(), suffix: "\n".repeat(suffix), outer: Vec::new() }
    }

    /// An empty paragraph at `at`, between blocks or in an empty page: blank
    /// lines are added on the sides where a block is near.
    pub fn gap(text: &str, at: usize) -> Pending {
        // At the end of a page, before its last line break (which stays last).
        let at = if at == text.len() && text.ends_with('\n') && !text.trim().is_empty() {
            text.trim_end_matches('\n').len()
        } else {
            at
        };
        let before = &text[..at];
        let after = &text[at..];
        let newlines_before = before.len() - before.trim_end_matches('\n').len();
        let newlines_after = after.len() - after.trim_start_matches('\n').len();
        let prefix = if before.trim().is_empty() { 0 } else { 2usize.saturating_sub(newlines_before) };
        let suffix = if after.trim().is_empty() { 0 } else { 2usize.saturating_sub(newlines_after) };
        Pending { at, prefix: "\n".repeat(prefix), suffix: "\n".repeat(suffix), outer: Vec::new() }
    }

    fn before(at: usize) -> Pending {
        Pending { at, prefix: String::new(), suffix: "\n\n".into(), outer: Vec::new() }
    }

    /// `typed` as it goes into the paragraph: its line breaks followed by
    /// the prefixes of the containers the paragraph is in.
    pub fn prefixed(&self, typed: &str) -> String {
        if self.outer.is_empty() {
            return typed.to_string();
        }
        typed
            .split('\n')
            .enumerate()
            .map(
                |(i, line)| {
                    if i == 0 { line.to_string() } else { container_prefix(&self.outer, line.trim().is_empty()) + line }
                },
            )
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The text with `typed` put in the paragraph, and where `typed` starts.
    pub fn materialize(&self, text: &str, typed: &str) -> (String, usize) {
        let typed = self.prefixed(typed);
        let mut out = String::with_capacity(text.len() + typed.len() + 4);
        out.push_str(&text[..self.at]);
        out.push_str(&self.prefix);
        let start = out.len();
        out.push_str(&typed);
        out.push_str(&self.suffix);
        out.push_str(&text[self.at..]);
        (out, start)
    }
}

/// The outcome of an editing rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edited {
    pub text: String,
    pub sel: Sel,
    /// The cursor is in a new empty paragraph.
    pub pending: Option<Pending>,
}

impl Edited {
    fn new(text: String, at: usize) -> Edited {
        Edited { text, sel: Sel::caret(at), pending: None }
    }

    fn pending(text: String, pending: Pending) -> Edited {
        let at = pending.at;
        Edited { text, sel: Sel::caret(at), pending: Some(pending) }
    }
}

/// The text with the blank lines around `at` (left by a block whose text was
/// all deleted) reduced to one blank line between blocks, or none at the
/// start and end of the page; and where `at` went.
pub fn collapse_blank_lines(text: &str, at: usize) -> (String, usize) {
    let start = at - (text[..at].len() - text[..at].trim_end_matches(['\n', ' ', '\t']).len());
    let end = at + (text[at..].len() - text[at..].trim_start_matches(['\n', ' ', '\t']).len());
    let with = if start == 0 || end == text.len() {
        if end == text.len() && start > 0 && text.ends_with('\n') { "\n" } else { "" }
    } else {
        "\n\n"
    };
    (splice(text, start..end, with), start)
}

/// `text` with `range` replaced by `with`.
pub fn splice(text: &str, range: Range<usize>, with: &str) -> String {
    let mut out = String::with_capacity(text.len() + with.len());
    out.push_str(&text[..range.start]);
    out.push_str(with);
    out.push_str(&text[range.end..]);
    out
}

/// The lines of a container without the prefixes (`>`, indentation) of the
/// containers around a block in it: the text the editing rules see for a
/// block inside quotes and list items, which they treat as a page.
struct Inner {
    /// The page's whole lines these are.
    span: Range<usize>,
    /// For each line: where it starts in the page and the length of its prefix.
    lines: Vec<(usize, usize)>,
    text: String,
    /// The containers, outermost first.
    kinds: Vec<ContainerKind>,
    /// Only empty lines are blank (code), not those of spaces too.
    exact: bool,
}

impl Inner {
    /// The lines of the innermost container around the block at `offset`
    /// (for a list item, its lines after the first); None for a block in no
    /// container.
    fn of(text: &str, doc: &Document, offset: usize) -> Option<Inner> {
        let block = doc.blocks.iter().position(|b| b.range.start <= offset && offset <= b.range.end)?;
        let &innermost = doc.blocks[block].outer.last()?;
        Some(Inner::within(text, doc, &doc.blocks[block].outer[..], innermost))
    }

    /// The lines of container `innermost`, inside the containers `outer` (it included).
    fn within(text: &str, doc: &Document, outer: &[usize], innermost: usize) -> Inner {
        let c = &doc.containers[innermost];
        let start = match c.kind {
            ContainerKind::Quote => line_range(text, c.range.start).start,
            ContainerKind::Item { .. } => (line_range(text, c.range.start).end + 1).min(c.range.end),
        };
        let span = start..line_range(text, c.range.end).end;
        let kinds: Vec<ContainerKind> = outer.iter().map(|&i| doc.containers[i].kind).collect();
        Inner::new(text, span, kinds, false)
    }

    /// The lines `span` of the page without the prefixes of the containers `kinds`.
    fn new(text: &str, span: Range<usize>, kinds: Vec<ContainerKind>, exact: bool) -> Inner {
        Self::with_prefix(text, span, kinds, exact, |line, kinds| prefix_len(line, kinds.iter().copied()))
    }

    fn with_prefix(
        text: &str,
        span: Range<usize>,
        kinds: Vec<ContainerKind>,
        exact: bool,
        prefix_len: impl Fn(&str, &[ContainerKind]) -> usize,
    ) -> Inner {
        let mut lines = Vec::new();
        let mut inner = String::with_capacity(span.len());
        let mut pos = span.start;
        for line in text[span.clone()].split('\n') {
            let prefix = prefix_len(line, &kinds);
            if !lines.is_empty() {
                inner.push('\n');
            }
            inner.push_str(&line[prefix..]);
            lines.push((pos, prefix));
            pos += line.len() + 1;
        }
        Inner { span, lines, text: inner, kinds, exact }
    }

    /// The page offset of an offset in the lines.
    fn to_page(&self, inner: usize) -> usize {
        let mut at = 0;
        for (k, &(start, prefix)) in self.lines.iter().enumerate() {
            let end = self.lines.get(k + 1).map_or(self.span.end, |next| next.0 - 1);
            let len = end - start - prefix;
            if inner <= at + len || k + 1 == self.lines.len() {
                return start + prefix + (inner - at).min(len);
            }
            at += len + 1;
        }
        self.span.start
    }

    fn blank(&self, line: &str) -> bool {
        if self.exact { line.is_empty() } else { line.trim().is_empty() }
    }

    /// The offset in the lines of a page offset (one in a prefix: its line's content start).
    fn to_inner(&self, offset: usize) -> usize {
        let offset = offset.clamp(self.span.start, self.span.end);
        let k = self.lines.partition_point(|&(start, _)| start <= offset).saturating_sub(1);
        let inner_start: usize = self.lines[..k].iter().zip(&self.lines[1..]).map(|(a, b)| b.0 - a.0 - a.1).sum();
        let (start, prefix) = self.lines[k];
        inner_start + offset.saturating_sub(start + prefix)
    }

    fn prefix(&self, blank: bool) -> String {
        container_prefix(&self.kinds, blank)
    }

    /// The page with the lines replaced by `new` (a rule's outcome on them):
    /// lines the rule left as they were keep their prefix, the others get the
    /// containers' prefix (that of a line with text on the line holding the
    /// offset `open`, where text is going to be typed); and the page offset
    /// of each offset of `new`.
    fn put_back(&self, page: &str, new: &str, open: Option<usize>) -> (String, impl Fn(usize) -> usize + use<>) {
        let old = &self.text;
        let same_start = old.bytes().zip(new.bytes()).take_while(|(a, b)| a == b).count();
        let same_end = old.bytes().rev().zip(new.bytes().rev()).take_while(|(a, b)| a == b).count();
        let same_end = same_end.min(old.len() - same_start).min(new.len() - same_start);
        let old_starts: Vec<usize> = std::iter::once(0).chain(old.match_indices('\n').map(|(i, _)| i + 1)).collect();
        let mut out = String::with_capacity(page.len() + new.len());
        out.push_str(&page[..self.span.start]);
        // For each line of `new`: where its content starts in the page.
        let mut starts: Vec<(usize, usize)> = Vec::new();
        let mut at = 0;
        for line in new.split('\n') {
            if at > 0 {
                out.push('\n');
            }
            let old_line = if at < same_start {
                old_starts.binary_search(&at).ok()
            } else if at >= new.len() - same_end {
                old_starts.binary_search(&(at + old.len() - new.len())).ok()
            } else {
                None
            };
            let typed_into = open.is_some_and(|o| at <= o && o <= at + line.len());
            let prefix = match old_line {
                // A blank line to type on gets a whole prefix, whatever it had.
                _ if typed_into && self.blank(line) => self.prefix(false),
                Some(k) => {
                    let (start, len) = self.lines[k];
                    page[start..start + len].to_string()
                }
                None => self.prefix(self.blank(line)),
            };
            out.push_str(&prefix);
            starts.push((at, out.len()));
            out.push_str(line);
            at += line.len() + 1;
        }
        out.push_str(&page[self.span.end..]);
        let map = move |o: usize| {
            let k = starts.partition_point(|&(s, _)| s <= o).saturating_sub(1);
            starts[k].1 + (o - starts[k].0)
        };
        (out, map)
    }

    /// A rule's outcome on the lines as the page's.
    fn edited(&self, page: &str, e: Edited) -> Edited {
        let open = match &e.pending {
            Some(p) => (!p.prefix.contains('\n')).then_some(p.at),
            None => Some(e.sel.head),
        };
        let (text, map) = self.put_back(page, &e.text, open);
        let sel = Sel { anchor: map(e.sel.anchor), head: map(e.sel.head) };
        let pending = e.pending.map(|p| {
            let at = map(p.at);
            // The new paragraph's lines get the prefixes as well.
            let ends_blank = text[at..].starts_with('\n') || at == text.len();
            Pending {
                at,
                prefix: self.prefixed(&p.prefix, false),
                suffix: self.prefixed(&p.suffix, ends_blank),
                outer: self.kinds.iter().copied().chain(p.outer).collect(),
            }
        });
        Edited { text, sel, pending }
    }

    /// `s` with the prefix after each of its line breaks; `last_blank`:
    /// whether the line its last line break starts stays blank.
    fn prefixed(&self, s: &str, last_blank: bool) -> String {
        let mut out = String::new();
        let mut rest = s;
        while let Some(i) = rest.find('\n') {
            out.push_str(&rest[..=i]);
            rest = &rest[i + 1..];
            let blank = if rest.contains('\n') { rest.starts_with('\n') } else { rest.is_empty() && last_blank };
            out.push_str(&self.prefix(blank));
        }
        out.push_str(rest);
        out
    }
}

/// The prefix a new line inside the containers `kinds` (outermost first)
/// gets: their prefixes, `>` alone on a blank line.
pub fn container_prefix(kinds: &[ContainerKind], blank: bool) -> String {
    let n = kinds.len();
    let p: String = kinds.iter().enumerate().map(|(i, k)| k.line_prefix(blank && i + 1 == n)).collect();
    if blank { p.trim_end().to_string() } else { p }
}

/// `nested` for a range of blocks: inside their containers when they all
/// share them, else as it is.
pub fn nested_blocks(
    text: &str,
    doc: &Document,
    range: Range<usize>,
    sel: Sel,
    rule: impl FnOnce(&str, &Document, Range<usize>, Sel) -> Option<Edited>,
) -> Option<Edited> {
    let mut outers = doc
        .blocks
        .iter()
        .filter(|b| b.range.end >= range.start && b.range.start <= range.end.max(range.start))
        .map(|b| &b.outer);
    let first = outers.next();
    if first.is_some_and(|f| !f.is_empty() && outers.all(|o| o == f)) {
        let inner =
            Inner::of(text, doc, range.start.max(doc.blocks.iter().find(|b| b.range.end >= range.start)?.range.start))?;
        let inner_doc = Document::parse(&inner.text);
        let r = inner.to_inner(range.start)..inner.to_inner(range.end);
        let s = Sel { anchor: inner.to_inner(sel.anchor), head: inner.to_inner(sel.head) };
        let e = rule(&inner.text, &inner_doc, r, s)?;
        return Some(inner.edited(text, e));
    }
    rule(text, doc, range, sel)
}

/// Applies the editing `rule` to the block at `region` inside the containers
/// around it (quotes, list items): to the lines of the innermost one without
/// their prefixes, as to a page; the lines it changes get the prefixes back.
/// A block in no container gets the rule as it is.
pub fn nested(
    text: &str,
    doc: &Document,
    region: Range<usize>,
    sel: Sel,
    rule: impl FnOnce(&str, &Document, Range<usize>, Sel) -> Option<Edited>,
) -> Option<Edited> {
    let Some(inner) = Inner::of(text, doc, region.start) else { return rule(text, doc, region, sel) };
    let inner_doc = Document::parse(&inner.text);
    let r = inner.to_inner(region.start)..inner.to_inner(region.end);
    let s = Sel { anchor: inner.to_inner(sel.anchor), head: inner.to_inner(sel.head) };
    let e = rule(&inner.text, &inner_doc, r, s)?;
    Some(inner.edited(text, e))
}

/// Backspace (see `backspace`) inside the containers around the block: at
/// the start of the first block of a quote, the block leaves the quote; of
/// a list item, it joins the item's text as the block before it.
pub fn backspace_nested(text: &str, doc: &Document, region: Range<usize>, c: usize) -> Option<Edited> {
    let Some(inner) = Inner::of(text, doc, region.start) else { return backspace(text, doc, region, c) };
    let inner_doc = Document::parse(&inner.text);
    let r = inner.to_inner(region.start)..inner.to_inner(region.end);
    let ic = inner.to_inner(c);
    if let Some(e) = backspace(&inner.text, &inner_doc, r.clone(), ic) {
        return Some(inner.edited(text, e));
    }
    if ic != r.start {
        return None;
    }
    match inner.kinds.last() {
        Some(ContainerKind::Item { .. }) => backspace(text, doc, region.clone(), region.start),
        _ => leave_container(text, doc, region),
    }
}

/// The block at `region` out of the innermost container around it: that
/// container's prefix off its lines, and off a blank line after it.
fn leave_container(text: &str, doc: &Document, region: Range<usize>) -> Option<Edited> {
    let block = doc.blocks.iter().position(|b| b.range.start == region.start)?;
    let kinds = doc.outer_kinds(block);
    if kinds.is_empty() {
        return None;
    }
    let outer = &kinds[..kinds.len() - 1];
    let lines = line_range(text, region.start).start..line_range(text, region.end).end;
    // Its lines, and the blank one after it.
    let next = line_range(text, (lines.end + 1).min(text.len()));
    let next_blank = lines.end < text.len() && {
        let line = &text[next.clone()];
        line[prefix_len(line, kinds.iter().copied())..].trim().is_empty()
    };
    let end = if next_blank { next.end } else { lines.end };
    let content = content_start(text, region.start);
    let mut out = String::new();
    let mut removed_before = 0;
    let mut pos = lines.start;
    for (i, line) in text[lines.start..end].split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let keep = prefix_len(line, outer.iter().copied());
        let drop = prefix_len(line, kinds.iter().copied()) - keep;
        let rest = &line[keep + drop..];
        if rest.trim().is_empty() {
            out.push_str(line[..keep].trim_end());
        } else {
            out.push_str(&line[..keep]);
            out.push_str(rest);
        }
        if pos + keep + drop <= content {
            removed_before += drop;
        }
        pos += line.len() + 1;
    }
    let t = splice(text, lines.start..end, &out);
    Some(Edited::new(t, content - removed_before))
}

/// A new empty paragraph at `at`, a position between blocks, inside the
/// containers around `at` (their first `depth` only, when given).
pub fn gap_pending(text: &str, doc: &Document, at: usize, depth: Option<usize>) -> Pending {
    // The containers around it, outermost first (as they were found): those
    // whose lines it is on (a list item's after its first).
    let mut around: Vec<usize> = (0..doc.containers.len())
        .filter(|&c| {
            let r = &doc.containers[c].range;
            let first_line_end = line_range(text, r.start).end;
            let start = match doc.containers[c].kind {
                ContainerKind::Quote => r.start,
                ContainerKind::Item { .. } => first_line_end + 1,
            };
            start <= at && at <= line_range(text, r.end).end
        })
        .collect();
    if let Some(d) = depth {
        around.truncate(d);
    }
    let Some(&innermost) = around.last() else { return Pending::gap(text, at) };
    let inner = Inner::within(text, doc, &around, innermost);
    let mut p = Pending::gap(&inner.text, inner.to_inner(at));
    if p.at == 0
        && matches!(doc.containers[innermost].kind, ContainerKind::Item { .. })
        && inner.text.trim_start_matches([' ', '\t']).starts_with('\n')
    {
        // The item's first line is outside Inner. Separate the new paragraph from it.
        p.prefix.push('\n');
    }
    // The text stays as it is: a prefix the line it goes on lacks comes with it.
    let (_, map) = inner.put_back(text, &inner.text, None);
    let at = map(p.at);
    let mut prefix = inner.prefixed(&p.prefix, false);
    if !p.prefix.contains('\n') {
        let present = &text[line_range(text, at).start..at];
        if let Some(missing) = inner.prefix(false).strip_prefix(present) {
            prefix = format!("{missing}{prefix}");
        }
    }
    let ends_blank = text[at..].starts_with('\n') || at == text.len();
    Pending { at, prefix, suffix: inner.prefixed(&p.suffix, ends_blank), outer: inner.kinds }
}

/// The code of a code block (or a math or HTML block's source, see
/// `source`) as the editor shows it: its lines between the
/// fences, without the prefixes of the containers around it and the
/// indentation of its fence (an indented block's four spaces). Its fences
/// are not shown; the info string is edited on its own.
pub struct CodeBody {
    lines: Inner,
    /// A fenced block without a line between its fences: code typed into it
    /// gets lines of its own, before the closing fence (or after the opening
    /// one of an unclosed block).
    empty_at: Option<(usize, bool)>,
    /// The info string after the opening fence, and where it is.
    pub info: String,
    pub info_range: Range<usize>,
}

impl CodeBody {
    /// The code of block `block`, a code block other than a diagram.
    pub fn of(text: &str, doc: &Document, block: usize) -> Option<CodeBody> {
        let b = doc.blocks.get(block)?;
        let BlockKind::Code { fenced, .. } = b.kind else { return None };
        if b.kind.is_mermaid() {
            return None;
        }
        let mut kinds = doc.outer_kinds(block);
        let first = line_range(text, b.range.start);
        let last = line_range(text, b.range.end);
        let line = &text[first.clone()];
        let prefix = prefix_len(line, kinds.iter().copied());
        if !fenced {
            kinds.push(ContainerKind::Item { depth: 0, indent: 4 });
            let lines = Inner::with_prefix(text, first.start..last.end, kinds, true, |line, kinds| {
                let outer = prefix_len(line, kinds[..kinds.len() - 1].iter().copied());
                outer + code_indent_len(&line[outer..])
            });
            return Some(CodeBody { lines, empty_at: None, info: String::new(), info_range: first.end..first.end });
        }
        let rest = &line[prefix..];
        let indent = rest.len() - rest.trim_start_matches(' ').len();
        let fence = &rest[indent..];
        let ch = fence.chars().next()?;
        let len = fence.len() - fence.trim_start_matches(ch).len();
        let info_start = first.start + prefix + indent + len;
        let info = text[info_start..first.end].trim();
        let info_at = info_start + (text[info_start..first.end].len() - text[info_start..first.end].trim_start().len());
        let info_range = if info.is_empty() { info_start..info_start } else { info_at..info_at + info.len() };
        // The closing fence: the block's last line, when it is one.
        let closed = last.start > first.start && {
            let line = &text[last.clone()];
            let t = line[prefix_len(line, kinds.iter().copied())..].trim();
            t.len() >= len && t.chars().all(|c| c == ch)
        };
        let info = info.to_string();
        if indent > 0 {
            kinds.push(ContainerKind::Item { depth: 0, indent });
        }
        let (start, end) = (first.end + 1, if closed { last.start.saturating_sub(1) } else { last.end });
        if start > end || first.end == text.len() {
            let empty_at = if closed { (last.start, true) } else { (first.end, false) };
            let lines = Inner::new(text, empty_at.0..empty_at.0, kinds, true);
            return Some(CodeBody { lines, empty_at: Some(empty_at), info, info_range });
        }
        Some(CodeBody { lines: Inner::new(text, start..end, kinds, true), empty_at: None, info, info_range })
    }

    /// The source of a math or HTML block (`region`) without the prefixes of
    /// the containers `kinds` around it; it has no fences to hide.
    pub fn source(text: &str, region: Range<usize>, kinds: Vec<ContainerKind>) -> CodeBody {
        let info_range = region.start..region.start;
        let lines = Inner::new(text, region, kinds, true);
        CodeBody { lines, empty_at: None, info: String::new(), info_range }
    }

    /// The containers whose prefixes its lines do not show.
    pub fn kinds(&self) -> &[ContainerKind] {
        &self.lines.kinds
    }

    pub fn text(&self) -> &str {
        &self.lines.text
    }

    /// The source offset of the start of each displayed code line.
    pub fn line_starts(&self) -> impl Iterator<Item = usize> + '_ {
        self.lines.lines.iter().map(|&(start, prefix)| start + prefix)
    }

    /// The offset in the code of a page offset (on a fence: the code's start or end).
    pub fn to_body(&self, offset: usize) -> usize {
        if self.empty_at.is_some() {
            return 0;
        }
        self.lines.to_inner(offset)
    }

    /// The page offset of an offset in the code.
    pub fn to_page(&self, body: usize) -> usize {
        match self.empty_at {
            Some((at, _)) => at,
            None => self.lines.to_page(body),
        }
    }

    /// The page with the code replaced by `new`: lines it leaves as they were
    /// keep their prefixes, the others get the containers' (and the fence's
    /// indentation); and the page offset of each offset of `new`.
    pub fn replace(&self, page: &str, new: &str) -> (String, Box<dyn Fn(usize) -> usize>) {
        match self.empty_at {
            Some(_) if new.is_empty() => {
                let at = self.lines.span.start;
                (page.to_string(), Box::new(move |_| at))
            }
            Some((at, before_closing)) => {
                // New lines: before the closing fence, or after the opening one.
                let mut out = page[..at].to_string();
                if !before_closing {
                    out.push('\n');
                }
                let mut starts = Vec::new();
                let mut pos = 0;
                for (k, line) in new.split('\n').enumerate() {
                    if k > 0 {
                        out.push('\n');
                    }
                    out.push_str(&self.lines.prefix(line.is_empty()));
                    starts.push((pos, out.len()));
                    out.push_str(line);
                    pos += line.len() + 1;
                }
                if before_closing {
                    out.push('\n');
                }
                out.push_str(&page[at..]);
                let map = move |o: usize| {
                    let k = starts.partition_point(|&(s, _)| s <= o).saturating_sub(1);
                    starts[k].1 + (o - starts[k].0)
                };
                (out, Box::new(map))
            }
            None => {
                let (out, map) = self.lines.put_back(page, new, None);
                (out, Box::new(map))
            }
        }
    }
}

/// The marker at the start of a block's first line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marker {
    /// Leading spaces.
    pub indent: usize,
    pub kind: MarkerKind,
    /// Where the marker ends (the content starts), from the line start.
    pub end: usize,
    /// For a task item, the range of `[ ] ` from the line start.
    pub task: Option<Range<usize>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkerKind {
    Heading(u8),
    Bullet(char),
    /// The number and its delimiter (`.` or `)`).
    Ordered(u64, char),
    /// Quote markers, possibly nested (`> > `).
    Quote,
}

/// The block marker a line starts with, if any.
pub fn line_marker(line: &str) -> Option<Marker> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    let rest = &line[indent..];
    let bytes = rest.as_bytes();
    let first = *bytes.first()?;
    // At least one space after the marker, or the end of the line.
    let spaced = |len: usize| rest.len() == len || rest[len..].starts_with([' ', '\t']);
    let with_space = |len: usize| {
        let spaces = rest[len..].len() - rest[len..].trim_start_matches([' ', '\t']).len();
        indent + len + spaces.min(4)
    };
    match first {
        b'#' => {
            let n = rest.len() - rest.trim_start_matches('#').len();
            (n <= 6 && spaced(n)).then(|| Marker {
                indent,
                kind: MarkerKind::Heading(n as u8),
                end: with_space(n),
                task: None,
            })
        }
        b'-' | b'*' | b'+' if spaced(1) => {
            let end = with_space(1);
            let task = task_marker(line, end);
            let end = task.as_ref().map_or(end, |t| t.end);
            Some(Marker { indent, kind: MarkerKind::Bullet(first as char), end, task })
        }
        b'0'..=b'9' => {
            let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
            let delim = *bytes.get(digits)?;
            if digits > 9 || !matches!(delim, b'.' | b')') || !spaced(digits + 1) {
                return None;
            }
            let n = rest[..digits].parse().ok()?;
            let end = with_space(digits + 1);
            let task = task_marker(line, end);
            let end = task.as_ref().map_or(end, |t| t.end);
            Some(Marker { indent, kind: MarkerKind::Ordered(n, delim as char), end, task })
        }
        b'>' => {
            let mut end = indent;
            let b = line.as_bytes();
            while end < b.len() && (b[end] == b'>' || b[end] == b' ') {
                end += 1;
            }
            Some(Marker { indent, kind: MarkerKind::Quote, end, task: None })
        }
        _ => None,
    }
}

/// `[ ] ` or `[x] ` at `at` in a list item's first line.
fn task_marker(line: &str, at: usize) -> Option<Range<usize>> {
    let rest = &line[at..];
    let ok = rest.len() >= 3
        && rest.as_bytes()[0] == b'['
        && rest.as_bytes()[2] == b']'
        && matches!(rest.as_bytes()[1], b' ' | b'x' | b'X');
    if !ok || !(rest.len() == 3 || rest[3..].starts_with(' ')) {
        return None;
    }
    let end = at + 3 + usize::from(rest.len() > 3);
    Some(at..end)
}

/// The range of the line holding `offset`, without its line break.
pub fn line_range(text: &str, offset: usize) -> Range<usize> {
    let start = text[..offset].rfind('\n').map_or(0, |i| i + 1);
    let end = text[offset..].find('\n').map_or(text.len(), |i| offset + i);
    start..end
}

/// The kind of the active region's block: the page's block starting there,
/// else the region parsed on its own.
fn region_kind(doc: &Document, text: &str, region: &Range<usize>) -> BlockKind {
    if let Some(b) =
        doc.blocks.iter().find(|b| b.range.start == region.start && b.range.end <= region.end.max(b.range.end))
    {
        return b.kind.clone();
    }
    let own = Document::parse(&text[region.clone()]);
    own.blocks.first().map_or(BlockKind::Paragraph, |b| b.kind.clone())
}

/// The region of the block holding `offset`: its range with the spaces
/// that follow it on its last line (`- ` of an empty item keeps its space).
pub fn region_at(doc: &Document, offset: usize) -> Option<Range<usize>> {
    let with_spaces = |r: Range<usize>| {
        let rest = &doc.text[r.end..];
        let spaces = rest.len() - rest.trim_start_matches([' ', '\t']).len();
        r.start..r.end + spaces
    };
    if let Some(b) = doc.block_at(offset) {
        return Some(with_spaces(doc.blocks[b].range.clone()));
    }
    let b = doc.blocks.iter().rev().find(|b| b.range.end <= offset)?;
    let r = with_spaces(b.range.clone());
    (offset <= r.end).then_some(r)
}

/// A line consisting of a code fence opening: its fence characters.
fn fence_opening(line: &str) -> Option<&str> {
    let t = line.trim_start_matches(' ');
    if line.len() - t.len() > 3 {
        return None;
    }
    let c = t.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let n = t.len() - t.trim_start_matches(c).len();
    let info = &t[n..];
    (n >= 3 && !(c == '`' && info.contains('`'))).then(|| &t[..n])
}

/// A table header row: `| a | b |`.
pub(crate) fn is_table_header(line: &str) -> bool {
    let t = line.trim();
    t.len() >= 3 && !line.contains('\n') && t.starts_with('|') && t.ends_with('|') && !t.ends_with("\\|")
}

/// The number of cells of a table row.
pub fn row_cells(line: &str) -> usize {
    super::table::split_row(line).len()
}

/// The block before / after the region, in the page's parse.
fn neighbors(doc: &Document, region: &Range<usize>) -> (Option<usize>, Option<usize>) {
    let before = doc.blocks.iter().rposition(|b| b.range.end <= region.start && b.range.start < region.start);
    let after = doc.blocks.iter().position(|b| b.range.start >= region.end && b.range.end > region.end);
    (before, after)
}

/// Where the content of a block's source starts (after its first line's marker).
pub fn content_start(text: &str, block_start: usize) -> usize {
    let line = line_range(text, block_start);
    match line_marker(&text[line.clone()]) {
        Some(m) => line.start + m.end,
        None => block_start + (text[block_start..line.end].len() - text[block_start..line.end].trim_start().len()),
    }
}

/// Enter at the cursor of the active `region`. None when the text editor's
/// own line break is wanted (tables are edited elsewhere).
pub fn enter(text: &str, doc: &Document, region: Range<usize>, sel: Sel) -> Option<Edited> {
    if let Some((line, content)) = enter_above(text, doc, &region, sel) {
        return Some(Edited::new(splice(text, line..line, "\n\n"), content + 2));
    }
    enter_block(text, doc, region, sel)
}

/// The source line and text position when Enter at the start of a displayed
/// heading or paragraph inserts a row above it.
pub(crate) fn enter_above(text: &str, doc: &Document, region: &Range<usize>, sel: Sel) -> Option<(usize, usize)> {
    if sel.is_empty() && sel.head < region.end {
        let line = line_range(text, region.start);
        let source = &text[line.clone()];
        if let Some(index) = doc.block_at(region.start)
            && matches!(doc.blocks[index].kind, BlockKind::Heading(_) | BlockKind::Paragraph)
            && !doc.block_events(index).is_empty()
        {
            let prefix = prefix_len(source, doc.outer_kinds(index));
            let source = &source[prefix..];
            let marker = if matches!(doc.blocks[index].kind, BlockKind::Heading(_)) {
                line_marker(source).filter(|m| matches!(m.kind, MarkerKind::Heading(_))).map_or(0, |m| m.end)
            } else {
                0
            };
            let content = line.end - source[marker..].trim_start_matches([' ', '\t']).len();
            if sel.head <= content {
                return Some((line.start, content));
            }
        }
    }
    None
}

fn enter_block(text: &str, doc: &Document, region: Range<usize>, sel: Sel) -> Option<Edited> {
    if !sel.is_empty() {
        // Replace the selection, then break there.
        let r = sel.range();
        let cut = splice(text, r.clone(), "");
        let region = region.start..region.end - (r.end.min(region.end) - r.start.max(region.start).min(region.end));
        let cut_doc = Document::parse(&cut);
        return enter_block(&cut, &cut_doc, region, Sel::caret(r.start)).or_else(|| Some(Edited::new(cut, r.start)));
    }
    let c = sel.head;
    let src = &text[region.clone()];
    let line = line_range(text, c);
    let line_text = &text[line.clone()];
    let at_end = c == region.end;
    let kind = region_kind(doc, text, &region);

    // Syntax completed by Enter on a single line.
    if !src.contains('\n') && at_end {
        if let Some(fence) = fence_opening(src) {
            return Some(Edited::new(splice(text, c..c, &format!("\n\n{fence}")), c + 1));
        }
        if src.trim() == "$$" {
            return Some(Edited::new(splice(text, c..c, "\n\n$$"), c + 1));
        }
        if src.trim() == "---" && text[..region.start].trim().is_empty() {
            return Some(Edited::new(splice(text, c..c, "\n\n---"), c + 1));
        }
        if is_table_header(src) && !matches!(kind, BlockKind::Table) {
            let cells = row_cells(src).max(1);
            let delimiter = format!("|{}", " --- |".repeat(cells));
            let empty = format!("|{}", "  |".repeat(cells));
            let insert = format!("\n{delimiter}\n{empty}");
            let first_cell = c + 1 + delimiter.len() + 1 + 2;
            return Some(Edited::new(splice(text, c..c, &insert), first_cell));
        }
    }

    match kind {
        BlockKind::Table => None,
        BlockKind::Code { .. } | BlockKind::Math | BlockKind::FrontMatter | BlockKind::Html => {
            let first = line_range(text, region.start);
            let marker = text[first.clone()].trim_matches([' ', '\t']);
            let opening = matches!((&kind, marker), (BlockKind::FrontMatter, "---") | (BlockKind::Math, "$$"));
            let c = if opening && c <= first.end && first.end < region.end { first.end + 1 } else { c };
            let line = line_range(text, c);
            if kind == BlockKind::FrontMatter
                && line.start == first.end + 1
                && text[line.start..c].trim().is_empty()
                && !looks_like_yaml_mapping(&text[line.start..region.end])
            {
                // An empty first line makes a non-mapping body ambiguous with a rule.
                return Some(Edited::new(splice(text, line.end..line.end, "\n"), line.end + 1));
            }
            let indent: String = text[line.start..c].chars().take_while(|c| *c == ' ' || *c == '\t').collect();
            Some(Edited::new(splice(text, c..c, &format!("\n{indent}")), c + 1 + indent.len()))
        }
        BlockKind::ListItem(item) => {
            if at_end
                && let Some(index) = doc.block_at(region.start).filter(|&i| doc.blocks[i].range.start == region.start)
                && let Some((text, at)) = super::blanks::insert_before_item_child(doc, index)
            {
                return Some(Edited::new(text, at));
            }
            Some(enter_list_item(text, region, c, &item))
        }
        BlockKind::Quote => Some(enter_quote(text, region, c, line, line_text)),
        BlockKind::ThematicBreak => Some(Edited::pending(text.to_string(), Pending::after(text, region.end))),
        _ => {
            let content = content_start(text, region.start).min(region.end);
            if at_end {
                Some(Edited::pending(text.to_string(), Pending::after(text, region.end)))
            } else if c <= content && c < region.end {
                Some(Edited::pending(text.to_string(), Pending::before(region.start)))
            } else {
                // A line break at the caret already supplies a newline. Turn
                // it into the paragraph separator instead of adding a blank row.
                let split = doc
                    .block_at(region.start)
                    .and_then(|block| {
                        doc.block_events(block).iter().find_map(|(event, range)| {
                            (matches!(event, pulldown_cmark::Event::SoftBreak | pulldown_cmark::Event::HardBreak)
                                && range.start <= c
                                && c <= range.end)
                                .then(|| range.clone())
                        })
                    })
                    .unwrap_or(c..c);
                let at = split.start + 2;
                Some(Edited::new(splice(text, split, "\n\n"), at))
            }
        }
    }
}

fn enter_list_item(text: &str, region: Range<usize>, c: usize, item: &ListItem) -> Edited {
    let first = line_range(text, region.start);
    let Some(m) = line_marker(&text[first.clone()]) else { return Edited::new(splice(text, c..c, "\n"), c + 1) };
    let content = (first.start + m.end).min(region.end);
    let c = c.max(content);
    let empty = text[content..region.end].trim().is_empty();
    if empty {
        if m.indent > 0 {
            // Outdent a nested empty item to its parent's level.
            let parent_indent = parent_indent(text, region.start, m.indent);
            let removed = m.indent - parent_indent;
            let t = splice(text, first.start..first.start + removed, "");
            return Edited::new(t, c - removed);
        }
        // End the list: the empty item goes, an empty paragraph follows the list.
        let line_with_break = if first.start > 0 { first.start - 1..region.end } else { first.start..region.end };
        let t = splice(text, line_with_break.clone(), "");
        let pending = Pending::after(&t, line_with_break.start);
        return Edited::pending(t, pending);
    }
    let marker = match &m.kind {
        MarkerKind::Bullet(b) => format!("{b} "),
        // Keep the width of the item's marker until the newly split list has been parsed.
        MarkerKind::Ordered(_, d) => {
            let (digits, _) = text[first.start + m.indent..content].split_once(*d).unwrap();
            format!("{digits}{d} ")
        }
        _ => String::new(),
    };
    let indent = " ".repeat(m.indent);
    let separator = if item.loose { "\n\n" } else { "\n" };
    // Carry a continuation onto the new item's first line when the split is
    // at the end of a line. A lazy continuation cannot follow an empty marker.
    let rest = text[c..region.end].trim_start_matches(' ');
    let rest = rest.strip_prefix('\n').map_or(rest, |line| line.trim_start_matches([' ', '\t']));
    let rest_start = region.end - rest.len();
    let task = match item.task {
        Some(true) if rest_start < region.end => "[x] ",
        Some(_) => "[ ] ",
        None => "",
    };
    let insert = format!("{separator}{indent}{marker}{task}");
    let finish = |mut edited: String, cursor: usize| {
        let starts_item = text.get(content..c).is_some_and(|part| part.trim_matches([' ', '\t']).is_empty());
        if item.task == Some(true)
            && starts_item
            && let Some(task) = &m.task
        {
            let check = first.start + task.start + 1;
            edited.replace_range(check..check + 1, " ");
        }
        let mut edited = Edited::new(edited, cursor);
        let renumber = matches!(m.kind, MarkerKind::Ordered(..)) && item.number.is_some();
        if !starts_item && !renumber {
            return edited;
        }
        let mut parsed = Document::parse(&edited.text);
        if starts_item
            && !parsed.block_at(first.start).is_some_and(|i| {
                let block = &parsed.blocks[i];
                block.range.start == first.start && matches!(block.kind, BlockKind::ListItem(_))
            })
        {
            // An empty item cannot interrupt a paragraph. A bare `-` can
            // even turn that paragraph into a Setext heading.
            edited.text.insert(first.start, '\n');
            edited.sel = Sel::caret(edited.sel.head + 1);
            if renumber {
                parsed = Document::parse(&edited.text);
            }
        }
        if renumber { renumber_split_list(edited, &parsed) } else { edited }
    };
    let end = if rest_start < region.end {
        rest_start
    } else {
        // Nested items stay nested, in the new item: an empty item can't have
        // a blank line before its first block, so the blank lines go.
        nested_item_gap(text, region.end, item.subtree_end, m.indent).unwrap_or(rest_start)
    };
    finish(splice(text, c..end, &insert), c + insert.len())
}

/// Writes the displayed numbers of the ordered list that received the split.
fn renumber_split_list(edited: Edited, doc: &Document) -> Edited {
    let text = &doc.text;
    let line = line_range(text, edited.sel.head);
    let Some(block) = doc.blocks.iter().find(|b| b.range.start == line.start) else { return edited };
    let BlockKind::ListItem(item) = &block.kind else { return edited };
    let Some(list) = doc.lists.iter().rev().find(|l| l.depth == item.depth && l.range.contains(&line.start)) else {
        return edited;
    };
    let mut out = String::with_capacity(text.len());
    let mut pos = 0;
    let mut caret = edited.sel.head;
    for sibling in &doc.blocks {
        if !list.range.contains(&sibling.range.start) || sibling.outer != block.outer {
            continue;
        }
        let BlockKind::ListItem(item) = &sibling.kind else { continue };
        let Some(number) = item.number.filter(|_| item.depth == list.depth) else { continue };
        // CommonMark markers accept at most nine digits.
        let number = number.min(999_999_999).to_string();
        let span = item_span(text, sibling, item);
        let (replacement, map) = renumber(&text[span.clone()], &number);
        out.push_str(&text[pos..span.start]);
        if span.contains(&edited.sel.head) || span.end == edited.sel.head {
            caret = out.len() + map(edited.sel.head - span.start);
        }
        out.push_str(&replacement);
        pos = span.end;
    }
    out.push_str(&text[pos..]);
    Edited::new(out, caret)
}

/// The gap before a nested item immediately below its parent's text, starting
/// at the end of the parent text's last line, before any blank lines.
fn nested_item_gap(text: &str, end: usize, subtree_end: usize, indent: usize) -> Option<usize> {
    let mut pos = end;
    while text[pos..].starts_with('\n') {
        let next = line_range(text, pos + 1);
        if next.start >= subtree_end {
            break;
        }
        let line = &text[next.clone()];
        if !line.trim().is_empty() {
            let nested = line.len() - line.trim_start().len() > indent;
            let item =
                line_marker(line).is_some_and(|m| matches!(m.kind, MarkerKind::Bullet(_) | MarkerKind::Ordered(..)));
            return (nested && item).then_some(pos);
        }
        pos = next.end;
    }
    None
}

/// The indentation of the list item a nested item at `start` (indented by
/// `indent`) belongs to.
fn parent_indent(text: &str, start: usize, indent: usize) -> usize {
    let mut pos = start;
    while pos > 0 {
        let line = line_range(text, pos - 1);
        if let Some(m) = line_marker(&text[line.clone()])
            && matches!(m.kind, MarkerKind::Bullet(_) | MarkerKind::Ordered(..))
            && m.indent < indent
        {
            return m.indent;
        }
        pos = line.start;
    }
    0
}

fn enter_quote(text: &str, region: Range<usize>, c: usize, line: Range<usize>, line_text: &str) -> Edited {
    let markers: String = line_text.chars().take_while(|c| *c == '>' || *c == ' ').collect();
    if line_text.trim().chars().all(|ch| ch == '>') {
        // An empty quoted line: leave the quote, removing the line (and the
        // empty line before it, that Enter added).
        let mut start = line.start;
        if start > region.start {
            let prev = line_range(text, start - 1);
            if text[prev.clone()].trim().chars().all(|ch| ch == '>') && prev.start > region.start {
                start = prev.start;
            }
        }
        let remove = start.saturating_sub(1).max(region.start)..line.end;
        let t = splice(text, remove.clone(), "");
        let pending = Pending::after(&t, remove.start);
        return Edited::pending(t, pending);
    }
    let quote = markers.trim_end();
    let marker = if markers.ends_with(' ') { markers.clone() } else { format!("{markers} ") };
    let insert = format!("\n{quote}\n{marker}");
    Edited::new(splice(text, c..c, &insert), c + insert.len())
}

/// Shift+Enter: a line break inside the block, as a `<br>` tag in text.
pub fn shift_enter(text: &str, doc: &Document, region: Range<usize>, sel: Sel) -> Option<Edited> {
    match region_kind(doc, text, &region) {
        BlockKind::Table => None,
        BlockKind::Heading(_) => enter_block(text, doc, region, sel),
        BlockKind::Code { .. } | BlockKind::Math | BlockKind::FrontMatter | BlockKind::Html => {
            enter(text, doc, region, sel)
        }
        kind => {
            let r = sel.range();
            let c = r.start;
            let tagged = splice(text, r.clone(), "<br>");
            // The first line holding nothing but the tag would be an HTML block.
            let first = line_range(&tagged, region.start);
            let line = &tagged[first.clone()];
            let marker = line_marker(line).map_or(0, |m| m.end);
            if c <= first.end && line[marker..].trim() == "<br>" {
                return Some(Edited::new(text.to_string(), sel.head));
            }
            if reads_as_tag(&tagged, c) {
                return Some(Edited::new(tagged, c + "<br>".len()));
            }
            // In code or a formula the tag would be text: a new source line.
            let insert = match kind {
                BlockKind::ListItem(_) => {
                    let first = line_range(text, region.start);
                    let width = line_marker(&text[first]).map_or(0, |m| m.end - m.task.map_or(0, |t| t.len()));
                    format!("\n{}", " ".repeat(width))
                }
                BlockKind::Quote => {
                    let markers: String =
                        text[line_range(text, c)].chars().take_while(|c| *c == '>' || *c == ' ').collect();
                    format!("\n{markers}")
                }
                _ => "\n".to_string(),
            };
            Some(Edited::new(splice(text, r, &insert), c + insert.len()))
        }
    }
}

/// Whether the parser reads a tag in a line of text at `at`.
fn reads_as_tag(text: &str, at: usize) -> bool {
    let doc = Document::parse(text);
    doc.block_at(at).is_some_and(|block| {
        doc.block_events(block)
            .iter()
            .any(|(event, range)| matches!(event, pulldown_cmark::Event::InlineHtml(_)) && range.start == at)
    })
}

/// Backspace with nothing selected: removes a block's marker right before
/// the cursor, or joins the block to the one before. None leaves it to the
/// text editor.
pub fn backspace(text: &str, doc: &Document, region: Range<usize>, c: usize) -> Option<Edited> {
    let first = line_range(text, region.start);
    if c > region.start
        && c <= first.end
        && let Some(m) = line_marker(&text[first.clone()])
        && c == first.start + m.end
    {
        let content = first.start + m.end;
        let empty = text[content..region.end.max(content)].trim().is_empty();
        if (m.task.is_none() || empty)
            && let Some(e) = into_previous_item(text, doc, &region, first.clone(), &m)
        {
            return Some(e);
        }
        // A task item with text loses its box first, then its bullet; an
        // empty one both at once.
        let remove = match &m.task {
            Some(task) if !empty => first.start + task.start..first.start + task.end,
            _ => first.start + m.indent..content,
        };
        return Some(Edited::new(splice(text, remove.clone(), ""), remove.start));
    }
    if c != region.start {
        return None;
    }
    let (before, _) = neighbors(doc, &region);
    let prev = &doc.blocks[before?];
    let kind = region_kind(doc, text, &region);
    if prev.kind.is_text() && kind.is_text() {
        Some(join_text_blocks(text, doc, prev.range.clone(), region))
    } else if prev.kind == BlockKind::ThematicBreak {
        // The rule goes with the lines up to the block; a blank line stays
        // after a block above it.
        let start = line_range(text, prev.range.start).start;
        let blank_before = start == 0 || text[line_range(text, start - 1)].trim().is_empty();
        let insert = if blank_before { "" } else { "\n" };
        let end = line_range(text, region.start).start;
        Some(Edited::new(splice(text, start..end, insert), start + insert.len() + (c - end)))
    } else {
        Some(Edited::new(text.to_string(), prev.range.end))
    }
}

/// The formula in the source `src` of a math block (without the prefixes
/// of containers): between its first and last `$$`, without the line
/// breaks right inside them. An empty one is at the start of the closing line.
pub fn math_formula(src: &str) -> Range<usize> {
    let open = src.find("$$").map_or(0, |i| i + 2);
    let close = src.rfind("$$").filter(|&i| i >= open).unwrap_or(src.len());
    let start = if src[open..close].starts_with('\n') { open + 1 } else { open };
    let end = if close > start && src[..close].ends_with('\n') { close - 1 } else { close };
    start..end.max(start)
}

/// Joins at the end of the first block's text. Heading suffixes belong
/// after the joined text, and the second block's heading syntax goes away.
fn join_text_blocks(text: &str, doc: &Document, first: Range<usize>, second: Range<usize>) -> Edited {
    let heading_content = |region: &Range<usize>| {
        let index = doc.block_at(region.start)?;
        let block = &doc.blocks[index];
        (block.range.start == region.start && matches!(block.kind, BlockKind::Heading(_)))
            .then(|| super::live::Display::new(doc, doc.block_events(index), region.clone(), usize::MAX).content)
    };
    let at = heading_content(&first).map_or(first.end, |r| r.end);
    let content = heading_content(&second).unwrap_or_else(|| content_start(text, second.start)..second.end);
    if at == first.end && content.end == second.end {
        return Edited::new(splice(text, at..content.start, ""), at);
    }
    let suffix = &text[at..first.end];
    let body = &text[content];
    let suffix_at = if suffix.contains('\n') { body.len() } else { body.find('\n').unwrap_or(body.len()) };
    let insert = format!("{}{suffix}{}", &body[..suffix_at], &body[suffix_at..]);
    Edited::new(splice(text, at..second.end, &insert), at)
}

/// Backspace at the start of the text of the list item at `region` (`m`
/// the marker on its first line `first`): the item becomes a block of the
/// item before it at its level, or of the item its list is nested in - its
/// text a paragraph after a blank line, an empty item a new empty paragraph.
/// None when there is no such item (the first item of a list at the top).
fn into_previous_item(
    text: &str,
    doc: &Document,
    region: &Range<usize>,
    first: Range<usize>,
    m: &Marker,
) -> Option<Edited> {
    let i = doc.blocks.iter().position(|b| b.range.start == region.start)?;
    let BlockKind::ListItem(item) = &doc.blocks[i].kind else { return None };
    let (owner, o) = doc.blocks[..i].iter().rev().find_map(|b| match &b.kind {
        BlockKind::ListItem(o) if o.depth <= item.depth => Some((b, o)),
        _ => None,
    })?;
    let sibling = o.depth == item.depth && o.list == item.list;
    let parent = o.depth + 1 == item.depth && o.subtree_end >= doc.blocks[i].range.end;
    if !(sibling || parent) {
        return None;
    }
    let owner_line = line_range(text, owner.range.start);
    let om = line_marker(&text[owner_line.clone()])?;
    // An empty item can't have a blank line before its first block.
    if text[owner_line.start + om.end..owner_line.end].trim().is_empty() {
        return None;
    }
    // Its content column (a task's box is part of its text).
    let column = om.task.as_ref().map_or(om.end, |t| t.start);
    let content = first.start + m.end;
    if text[content..region.end].trim().is_empty() {
        // The empty item goes, with the blank lines before it.
        let before = text[..first.start].trim_end_matches(['\n', ' ', '\t']).len();
        let t = splice(text, before..first.end, "");
        let mut pending = Pending::after(&t, before);
        pending.prefix.push_str(&" ".repeat(column));
        pending.outer.push(ContainerKind::Item { depth: o.depth, indent: column });
        return Some(Edited::pending(t, pending));
    }
    let blank_before = text[line_range(text, first.start - 1)].trim().is_empty();
    let insert = format!("{}{}", if blank_before { "" } else { "\n" }, " ".repeat(column));
    Some(Edited::new(splice(text, first.start..content, &insert), first.start + insert.len()))
}

/// A new empty paragraph right below the text of the list item at
/// `region`, inside the item (before its nested lists and other blocks),
/// where a block is inserted. None for another block.
pub fn block_below_item(text: &str, doc: &Document, region: Range<usize>, _sel: Sel) -> Option<Edited> {
    let block = doc.blocks.iter().find(|b| b.range.start == region.start)?;
    let BlockKind::ListItem(item) = &block.kind else { return None };
    let first = line_range(text, block.range.start);
    let m = line_marker(&text[first.clone()])?;
    // Its content column (a task's box is part of its text).
    let column = m.task.as_ref().map_or(m.end, |t| t.start);
    let at = block.range.end;
    let mut pending = Pending::after(text, at);
    // An empty item cannot have a blank line before its first block.
    if text[first.start + m.end..at].trim().is_empty() {
        pending.prefix = "\n".into();
    }
    pending.prefix.push_str(&" ".repeat(column));
    pending.outer.push(ContainerKind::Item { depth: item.depth, indent: column });
    Some(Edited::pending(text.to_string(), pending))
}

/// Delete with nothing selected at the end of the region: joins the next
/// block. None leaves it to the text editor.
pub fn delete(text: &str, doc: &Document, region: Range<usize>, c: usize) -> Option<Edited> {
    if c != region.end {
        return None;
    }
    let (_, after) = neighbors(doc, &region);
    let next = &doc.blocks[after?];
    let kind = region_kind(doc, text, &region);
    if next.kind.is_text() && kind.is_text() {
        Some(join_text_blocks(text, doc, region, next.range.clone()))
    } else if next.kind == BlockKind::ThematicBreak {
        let end =
            doc.blocks.iter().find(|b| b.range.start > next.range.start).map_or(next.range.end, |b| b.range.start);
        Some(Edited::new(splice(text, region.end..end, "\n\n"), c))
    } else {
        Some(Edited::new(text.to_string(), c))
    }
}

/// Tab or Shift+Tab while editing a block in the rendered page.
pub fn indent(text: &str, doc: &Document, region: Range<usize>, sel: Sel, outdent: bool) -> Option<Edited> {
    let block = doc.block_at(region.start)?;
    if matches!(doc.blocks[block].kind, BlockKind::ListItem(_)) {
        return shift_list_items(text, doc, block, block, sel, outdent, true)
            .or_else(|| Some(Edited { text: text.to_string(), sel, pending: None }));
    }
    match region_kind(doc, text, &region) {
        BlockKind::Code { .. } | BlockKind::Math | BlockKind::Html | BlockKind::FrontMatter => {
            nested(text, doc, region, sel, |t, _, _, s| Some(indent_lines(t, s, outdent)))
        }
        _ => None,
    }
}

const CODE_INDENT: &str = "    ";

/// Indents (or outdents) the lines of the selection, or inserts an
/// indentation at the cursor.
fn indent_lines(text: &str, sel: Sel, outdent: bool) -> Edited {
    let r = sel.range();
    if r.is_empty() && !outdent {
        return Edited::new(splice(text, r.clone(), CODE_INDENT), r.start + CODE_INDENT.len());
    }
    let first = line_range(text, r.start).start;
    let last = line_range(text, r.end).end;
    let mut out = String::new();
    let mut shift_start: isize = 0;
    let mut shift_end: isize = 0;
    let mut pos = first;
    for line in text[first..last].split('\n') {
        let (new, delta) = if outdent {
            let spaces = (line.len() - line.trim_start_matches(' ').len()).min(CODE_INDENT.len());
            (line[spaces..].to_string(), -(spaces as isize))
        } else {
            (format!("{CODE_INDENT}{line}"), CODE_INDENT.len() as isize)
        };
        if pos <= r.start {
            shift_start += delta;
        }
        if pos <= r.end {
            shift_end += delta;
        }
        out.push_str(&new);
        out.push('\n');
        pos += line.len() + 1;
    }
    out.pop();
    let t = splice(text, first..last, &out);
    let s = (r.start as isize + shift_start).max(first as isize) as usize;
    let e = (r.end as isize + shift_end).max(s as isize) as usize;
    Edited { text: t, sel: Sel { anchor: s, head: e }, pending: None }
}

/// Moves selected list blocks by one level. The endpoints are in document order.
pub fn indent_list_blocks(
    text: &str,
    doc: &Document,
    first: usize,
    last: usize,
    sel: Sel,
    outdent: bool,
) -> Option<Edited> {
    shift_list_items(text, doc, first, last, sel, outdent, outdent)
}

fn shift_list_items(
    text: &str,
    doc: &Document,
    first: usize,
    last: usize,
    sel: Sel,
    outdent: bool,
    include_children: bool,
) -> Option<Edited> {
    let (head, tail) = (&doc.blocks[first], &doc.blocks[last]);
    let (BlockKind::ListItem(item), BlockKind::ListItem(last_item)) = (&head.kind, &tail.kind) else { return None };
    let list = item_list(doc, first, item)?;
    if head.outer != tail.outer || item.depth > last_item.depth || tail.range.start > list.range.end {
        return None;
    }

    let preceding = doc.blocks[..first].iter().rev().filter(|b| b.outer == head.outer);
    let parent = if outdent {
        let depth = item.depth.checked_sub(1)?;
        preceding.filter(|b| b.range.start <= list.range.start).find(
            |b| matches!(&b.kind, BlockKind::ListItem(i) if i.depth == depth && i.subtree_end > head.range.start),
        )?
    } else {
        preceding
            .take_while(|b| b.range.start >= list.range.start)
            .find(|b| matches!(&b.kind, BlockKind::ListItem(i) if i.depth == item.depth))?
    };

    let outer = doc.outer_kinds(first);
    let item_line = |at| {
        let line = &text[line_range(text, at)];
        &line[prefix_len(line, outer.iter().copied())..]
    };
    let marker = line_marker(item_line(head.range.start))?;
    let parent_line = item_line(parent.range.start);
    let parent_marker = line_marker(parent_line)?;
    let column = if outdent { parent_marker.indent } else { list_content_column(parent_line, &parent_marker) };

    let mut end = item_span(text, tail, last_item).end;
    if !include_children
        && let Some(next) = doc.blocks[last + 1..]
            .iter()
            .take_while(|b| b.range.start < end)
            .find(|b| b.outer == tail.outer && matches!(b.kind, BlockKind::ListItem(_)))
    {
        end = text[..line_range(text, next.range.start).start].trim_end_matches([' ', '\t', '\r', '\n']).len();
        end = line_range(text, end.max(tail.range.end)).end;
    }
    let start = line_range(text, head.range.start).start;
    // Siblings can start at different columns in the source. Each selected
    // sibling and its contents shift from its own marker to the destination.
    let mut columns = vec![(start, marker.indent, column)];
    let mut last_root = first;
    let mut root_end = item.subtree_end;
    for (i, b) in doc.blocks.iter().enumerate().take(last + 1).skip(first + 1) {
        if let BlockKind::ListItem(sibling) = &b.kind
            && b.outer == head.outer
            && sibling.depth == item.depth
        {
            let start = line_range(text, b.range.start).start;
            columns.push((start, line_marker(item_line(start))?.indent, column));
            last_root = i;
            root_end = sibling.subtree_end;
        }
    }
    if !include_children && doc.blocks.get(last + 1).is_some_and(|b| b.range.start < root_end) {
        // Trailing descendants keep their depth. Their new parents can have
        // different marker widths, so old source columns may be too shallow
        // or too deep for the new parent.
        let root_indent = columns.last()?.1;
        let mut parent_columns = vec![column];
        for b in &doc.blocks[last_root..=last] {
            if let BlockKind::ListItem(ancestor) = &b.kind
                && b.outer == head.outer
                && ancestor.subtree_end > tail.range.start
            {
                let line = item_line(b.range.start);
                let marker = line_marker(line)?;
                parent_columns.push(column + list_content_column(line, &marker).saturating_sub(root_indent));
            }
        }

        let mut after_branch = end + 1;
        columns.push((after_branch, 0, 0));
        for b in doc.blocks[last + 1..].iter().take_while(|b| b.range.start < root_end) {
            if let BlockKind::ListItem(branch) = &b.kind
                && b.outer == head.outer
                && b.range.start >= after_branch
            {
                let span = item_span(text, b, branch);
                after_branch = span.end + 1;
                let dest = *parent_columns.get(branch.depth.checked_sub(item.depth + 1)?)?;
                let indent = line_marker(item_line(span.start))?.indent;
                if indent != dest {
                    columns.extend([(span.start, indent, dest), (after_branch, 0, 0)]);
                    end = span.end;
                }
            }
        }
    }
    let span = start..end;
    let mut edited = shift_list_lines(text, span.clone(), sel, &outer, &columns);
    if !outdent && matches!(marker.kind, MarkerKind::Ordered(n, _) if n != 1) {
        // An ordered list cannot interrupt a paragraph unless it starts at 1.
        // If this marker was absorbed into the parent, separate the blocks.
        let parsed = Document::parse(&edited.text);
        let nested = parsed
            .block_at(span.start)
            .is_some_and(|i| matches!(&parsed.blocks[i].kind, BlockKind::ListItem(it) if it.depth == item.depth + 1));
        if !nested {
            let separator = format!("{}\n", container_prefix(&outer, true));
            edited.text.insert_str(span.start, &separator);
            edited.sel.anchor += separator.len() * usize::from(sel.anchor >= span.start);
            edited.sel.head += separator.len() * usize::from(sel.head >= span.start);
        }
    }
    Some(edited)
}

fn shift_list_lines(
    text: &str,
    span: Range<usize>,
    sel: Sel,
    outer: &[ContainerKind],
    columns: &[(usize, usize, usize)],
) -> Edited {
    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..span.start]);
    let mut mapped = sel;
    let mut pos = span.start;
    let mut columns = columns.iter().copied().peekable();
    let (mut from, mut to) = (0, 0);
    for line in text[span.clone()].split('\n') {
        while let Some((start, old, new)) = columns.peek().copied()
            && start == pos
        {
            (from, to) = (old, new);
            columns.next();
        }
        let prefix = prefix_len(line, outer.iter().copied());
        out.push_str(&line[..prefix]);
        let rest = &line[prefix..];
        let spaces = rest.len() - rest.trim_start_matches(' ').len();
        let remove = spaces.min(from.saturating_sub(to));
        let blank = rest.trim_matches([' ', '\t', '\r']).is_empty();
        let mut add = if blank { 0 } else { to.saturating_sub(from) };
        if add > 0 && line[..prefix].ends_with('>') {
            // A quote can originally have no space between its marker and text.
            add += 1;
        }
        let out_start = out.len();
        out.push_str(&" ".repeat(add));
        out.push_str(&rest[remove..]);
        let map = |offset: usize, mapped: &mut usize| {
            if (pos..=pos + line.len()).contains(&offset) {
                let at = offset - pos;
                *mapped = if at < prefix {
                    out_start - prefix + at
                } else {
                    out_start + add + (at - prefix).saturating_sub(remove)
                };
            }
        };
        map(sel.anchor, &mut mapped.anchor);
        map(sel.head, &mut mapped.head);
        pos += line.len() + 1;
        if pos <= span.end {
            out.push('\n');
        }
    }
    let map_after = |offset: usize, mapped: &mut usize| {
        if offset > span.end {
            *mapped = out.len() + offset - span.end;
        }
    };
    map_after(sel.anchor, &mut mapped.anchor);
    map_after(sel.head, &mut mapped.head);
    out.push_str(&text[span.end..]);
    Edited { text: out, sel: mapped, pending: None }
}

fn list_content_column(line: &str, marker: &Marker) -> usize {
    let end = marker.end - marker.task.as_ref().map_or(0, |task| task.len());
    end + usize::from(end == line.len() && !line.ends_with([' ', '\t']))
}

fn item_list<'a>(doc: &'a Document, block: usize, item: &ListItem) -> Option<&'a super::parse::List> {
    let start = doc.blocks[block].range.start;
    doc.lists.iter().rev().find(|l| l.depth == item.depth && l.range.start <= start && start <= l.range.end)
}

/// Ctrl+Up / Ctrl+Down in a list item: the item, with its nested items and
/// the blocks under it, swaps places with the previous (or next) item of its
/// list; the numbers of an ordered list stay in their places. None when the
/// region is no list item or the item has no neighbor that way.
pub fn move_item(text: &str, doc: &Document, region: Range<usize>, sel: Sel, down: bool) -> Option<Edited> {
    let index = doc.blocks.iter().position(|b| b.range.start == region.start)?;
    let block = &doc.blocks[index];
    let BlockKind::ListItem(item) = &block.kind else { return None };
    let list = item_list(doc, index, item)?;
    // The items of its list: the deeper ones are nested in them, those in
    // other containers (a quote in an item) belong to lists of their own.
    let siblings: Vec<usize> = (0..doc.blocks.len())
        .filter(|&i| {
            let b = &doc.blocks[i];
            b.outer == block.outer
                && list.range.start <= b.range.start
                && b.range.start <= list.range.end
                && matches!(&b.kind, BlockKind::ListItem(p) if p.depth == item.depth)
        })
        .collect();
    let at = siblings.iter().position(|&i| i == index)?;
    let other = if down { *siblings.get(at + 1)? } else { siblings[at.checked_sub(1)?] };
    // An item's whole lines, with its nested items and the blocks under it.
    let span = |i: usize| {
        let b = &doc.blocks[i];
        let BlockKind::ListItem(p) = &b.kind else { return b.range.clone() };
        item_span(text, b, p)
    };
    let (a, b) = if down { (span(index), span(other)) } else { (span(other), span(index)) };
    let digits = |r: &Range<usize>| -> Option<&str> {
        let line = &text[line_range(text, r.start)];
        let m = line_marker(line)?;
        matches!(m.kind, MarkerKind::Ordered(..)).then(|| {
            let rest = &line[m.indent..];
            &rest[..rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len()]
        })
    };
    // Each takes the other's number (none for bullets).
    let (new_b, map_b) = renumber(&text[b.clone()], digits(&a).unwrap_or(""));
    let (new_a, map_a) = renumber(&text[a.clone()], digits(&b).unwrap_or(""));
    let mut out = String::with_capacity(text.len() + 8);
    out.push_str(&text[..a.start]);
    out.push_str(&new_b);
    out.push_str(&text[a.end..b.start]);
    let a_at = out.len();
    out.push_str(&new_a);
    out.push_str(&text[b.end..]);
    let grown = out.len() as isize - text.len() as isize;
    let map = |o: usize| {
        if o < a.start {
            o
        } else if o <= a.end {
            a_at + map_a(o - a.start)
        } else if o < b.start {
            a.start + new_b.len() + (o - a.end)
        } else if o <= b.end {
            a.start + map_b(o - b.start)
        } else {
            (o as isize + grown) as usize
        }
    };
    Some(Edited { sel: Sel { anchor: map(sel.anchor), head: map(sel.head) }, text: out, pending: None })
}

fn item_span(text: &str, block: &super::Block, item: &ListItem) -> Range<usize> {
    let end = text[..item.subtree_end.max(block.range.end)]
        .trim_end_matches([' ', '\t', '\r', '\n'])
        .len()
        .max(block.range.end);
    block.range.start..line_range(text, end).end
}

/// A list item's lines `sub` with the number of its marker replaced by
/// `number` (nothing changes when it is empty), its further lines indented
/// as much more or less as the marker got wider or narrower; and where each
/// offset of `sub` went.
fn renumber(sub: &str, number: &str) -> (String, impl Fn(usize) -> usize + use<>) {
    let indent = sub.len() - sub.trim_start_matches(' ').len();
    let old = sub[indent..].len() - sub[indent..].trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let number = if number.is_empty() { &sub[indent..indent + old] } else { number };
    let wider = number.len() as isize - old as isize;
    // For each line: where it starts and its content starts, before and after.
    let mut lines: Vec<(usize, usize, usize, usize)> = Vec::new();
    let mut out = String::with_capacity(sub.len() + 8);
    let mut pos = 0;
    for (k, line) in sub.split('\n').enumerate() {
        if k > 0 {
            out.push('\n');
        }
        let new_start = out.len();
        let (skip, new_skip) = if k == 0 {
            out.push_str(&line[..indent]);
            out.push_str(number);
            (indent + old, indent + number.len())
        } else if line.trim_matches([' ', '\t', '\r']).is_empty() {
            (0, 0)
        } else if wider >= 0 {
            out.push_str(&" ".repeat(wider as usize));
            (0, wider as usize)
        } else {
            let spaces = line.len() - line.trim_start_matches(' ').len();
            (spaces.min(-wider as usize), 0)
        };
        out.push_str(&line[skip..]);
        lines.push((pos, pos + skip, new_start, new_start + new_skip));
        pos += line.len() + 1;
    }
    let map = move |o: usize| {
        let k = lines.partition_point(|l| l.0 <= o).saturating_sub(1);
        let (start, content, new_start, new_content) = lines[k];
        if o >= content { new_content + (o - content) } else { new_start + (o - start).min(new_content - new_start) }
    };
    (out, map)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `text` with `‸` as the cursor; the region is the block holding it.
    fn setup(marked: &str) -> (String, Range<usize>, usize) {
        let (c, len) = match marked.find('‸') {
            Some(c) => (c, '‸'.len_utf8()),
            None => (marked.rfind('|').expect("cursor"), 1),
        };
        let text = format!("{}{}", &marked[..c], &marked[c + len..]);
        let doc = Document::parse(&text);
        let region = region_at(&doc, c).unwrap_or(c..c);
        (text, region, c)
    }

    fn show(e: &Edited) -> String {
        let mut t = e.text.clone();
        match &e.pending {
            Some(p) => {
                let (m, start) = p.materialize(&t, "¶");
                t = m;
                let _ = start;
            }
            None => t.insert(e.sel.head, '‸'),
        }
        t
    }

    fn enter_at(marked: &str) -> String {
        let (text, region, c) = setup(marked);
        let doc = Document::parse(&text);
        show(&nested(&text, &doc, region, Sel::caret(c), enter).expect("handled"))
    }

    #[test]
    fn a_heading_start_splits_before_the_heading() {
        assert_eq!(enter_at("## ‸見出し"), "\n\n## ‸見出し");
        assert_eq!(enter_at("before\n  ## ‸Plan ##"), "before\n\n\n  ## ‸Plan ##");
        assert_eq!(enter_at("##      ‸Plan"), "\n\n##      ‸Plan");
        assert_eq!(enter_at("‸Plan\n===="), "\n\n‸Plan\n====");
        assert_eq!(enter_at("‸　Plan\n===="), "\n\n‸　Plan\n====");
        assert_eq!(enter_at("> > ## ‸Plan"), "> >\n> >\n> > ## ‸Plan");
        assert_eq!(enter_at("- item\n  ## ‸Plan"), "- item\n\n\n  ## ‸Plan");
        assert_eq!(shift_enter_at("## ‸Plan"), "¶\n\n## Plan");
    }

    fn shift_enter_at(marked: &str) -> String {
        let (text, region, c) = setup(marked);
        let doc = Document::parse(&text);
        show(&nested(&text, &doc, region, Sel::caret(c), shift_enter).expect("handled"))
    }

    fn backspace_at(marked: &str) -> Option<String> {
        let (text, region, c) = setup(marked);
        let doc = Document::parse(&text);
        backspace_nested(&text, &doc, region, c).map(|e| show(&e))
    }

    fn delete_at(marked: &str) -> Option<String> {
        let (text, region, c) = setup(marked);
        let doc = Document::parse(&text);
        nested(&text, &doc, region, Sel::caret(c), |t, d, r, s| delete(t, d, r, s.head)).map(|e| show(&e))
    }

    /// `typed` put in the new paragraph below the text of the item at the cursor.
    fn below_item_at(marked: &str, typed: &str) -> String {
        let (text, region, c) = setup(marked);
        let doc = Document::parse(&text);
        let e = nested(&text, &doc, region, Sel::caret(c), block_below_item).expect("an item");
        e.pending.expect("a new paragraph").materialize(&e.text, typed).0
    }

    #[test]
    fn a_block_below_an_items_text() {
        assert_eq!(below_item_at("* a\n* b‸\n* c", "```\n```"), "* a\n* b\n\n  ```\n  ```\n\n* c");
        assert_eq!(below_item_at("* a\n* b‸", "x"), "* a\n* b\n\n  x");
        // Before the item's nested list.
        assert_eq!(below_item_at("* a‸\n  * n", "x"), "* a\n\n  x\n\n  * n");
        assert_eq!(below_item_at("1. a‸\n2. b", "x"), "1. a\n\n   x\n\n2. b");
        assert_eq!(below_item_at("- [ ] a‸", "x"), "- [ ] a\n\n  x");
        assert_eq!(below_item_at("* a\n  * n‸", "x"), "* a\n  * n\n\n    x");
        // In a quote: the lines keep its `>`.
        assert_eq!(below_item_at("> * a‸\n> * b", "```\n```"), "> * a\n>\n>   ```\n>   ```\n>\n> * b");
        // Not an item.
        let (text, region, c) = setup("para‸");
        assert!(block_below_item(&text, &Document::parse(&text), region, Sel::caret(c)).is_none());
    }

    fn tab_at(marked: &str, outdent: bool) -> String {
        let (text, region, c) = setup(marked);
        let doc = Document::parse(&text);
        show(&indent(&text, &doc, region, Sel::caret(c), outdent).expect("handled"))
    }

    #[test]
    fn enter_splits_and_appends_paragraphs() {
        assert_eq!(enter_at("one‸two"), "one\n\n‸two");
        // At the end or the start: an empty paragraph, without source yet.
        assert_eq!(enter_at("one‸\n\nthree"), "one\n\n¶\n\nthree");
        assert_eq!(enter_at("one‸"), "one\n\n¶");
        assert_eq!(enter_at("‸one"), "\n\n‸one");
        assert_eq!(enter_at("> ‸one\n>\n> two"), ">\n>\n> ‸one\n>\n> two");
        assert_eq!(enter_at("# Plan‸"), "# Plan\n\n¶");
        assert_eq!(enter_at("# Pl‸an"), "# Pl\n\n‸an");
    }

    #[test]
    fn enter_at_an_existing_line_break_uses_one_separator() {
        assert_eq!(enter_at("one\n‸two"), "one\n\n‸two");
        assert_eq!(enter_at("one‸\ntwo"), "one\n\n‸two");
        assert_eq!(enter_at("one  \n‸two"), "one\n\n‸two");
        assert_eq!(enter_at("> one\n> ‸two"), "> one\n>\n> ‸two");
        assert_eq!(enter_at("- item\n\n  one\n  ‸two"), "- item\n\n  one\n\n  ‸two");
    }

    #[test]
    fn enter_completes_fences_front_matter_and_tables() {
        assert_eq!(enter_at("```rust‸"), "```rust\n‸\n```");
        assert_eq!(enter_at("text\n\n~~~‸"), "text\n\n~~~\n‸\n~~~");
        assert_eq!(enter_at("$$‸"), "$$\n‸\n$$");
        assert_eq!(enter_at("---‸"), "---\n‸\n---");
        assert_eq!(enter_at("para\n\n---‸"), "para\n\n---\n\n¶");
        let (text, region, c) = setup("| Name | Note |‸");
        let doc = Document::parse(&text);
        let e = enter(&text, &doc, region, Sel::caret(c)).unwrap();
        assert_eq!(e.text, "| Name | Note |\n| --- | --- |\n|  |  |");
        // The cursor in the first body cell.
        assert_eq!(&e.text[..e.sel.head], "| Name | Note |\n| --- | --- |\n| ");
    }

    #[test]
    fn enter_in_code_keeps_the_indentation() {
        assert_eq!(enter_at("```\n    let x;‸\n```"), "```\n    let x;\n    ‸\n```");
    }

    #[test]
    fn enter_preserves_legacy_front_matter_with_a_scalar_body() {
        let text = enter_at("---\n‸title\n---");
        assert_eq!(text, "---\ntitle\n‸\n---");
        assert_eq!(Document::parse(&text.replace('‸', "")).blocks[0].kind, BlockKind::FrontMatter);
    }

    #[test]
    fn enter_continues_lists() {
        assert_eq!(enter_at("- one‸"), "- one\n- ‸");
        assert_eq!(enter_at("* one‸"), "* one\n* ‸");
        assert_eq!(enter_at("3. one‸"), "3. one\n4. ‸");
        assert_eq!(enter_at("1) one‸"), "1) one\n2) ‸");
        assert_eq!(enter_at("- [x] done‸"), "- [x] done\n- [ ] ‸");
        assert_eq!(enter_at("- [x] ‸done"), "- [ ] \n- [x] ‸done");
        assert_eq!(enter_at("- [x] do‸ne"), "- [x] do\n- [x] ‸ne");
        assert_eq!(enter_at("- on‸e"), "- on\n- ‸e");
        assert_eq!(enter_at("- a\n  - b‸"), "- a\n  - b\n  - ‸");
        assert_eq!(enter_at("- a\n\n- b‸"), "- a\n\n- b\n\n- ‸");
    }

    #[test]
    fn an_empty_first_list_item_does_not_change_the_preceding_paragraph() {
        for bullet in ['-', '*', '+'] {
            assert_eq!(
                enter_at(&format!("before\n{bullet} ‸one\n{bullet} two")),
                format!("before\n\n{bullet} \n{bullet} ‸one\n{bullet} two")
            );
        }
        assert_eq!(enter_at("> before\n> - ‸one\n> - two"), "> before\n>\n> - \n> - ‸one\n> - two");
        assert_eq!(enter_at("before\n1. ‸one\n2. two"), "before\n\n1. \n2. ‸one\n3. two");
    }

    #[test]
    fn enter_keeps_the_items_below_nested() {
        // The children of the item stay children, of the new item.
        assert_eq!(enter_at("* a‸\n  * b"), "* a\n* ‸\n  * b");
        assert_eq!(enter_at("* a\n  * b‸\n    * c"), "* a\n  * b\n  * ‸\n    * c");
        // An empty item can't have a blank line before its blocks: the blank
        // line goes before the new item.
        assert_eq!(enter_at("* a‸\n\n  * b"), "* a\n\n* ‸\n  * b");
        assert_eq!(enter_at("* x\n\n  * a‸\n\n    * b"), "* x\n\n  * a\n\n  * ‸\n    * b");
        assert_eq!(enter_at("> * a‸\n>\n>   * b"), "> * a\n>\n> * ‸\n>   * b");
        // A non-list block stays in the item, below an editable blank row.
        assert_eq!(enter_at("- a‸\n\n  more"), "- a\n\n‸\n  more");
        assert_eq!(enter_at("* aaa‸\n\n  \n  ```json\n  aaa\n  ```\n"), "* aaa\n\n  \n‸\n  ```json\n  aaa\n  ```\n");
        assert_eq!(enter_at("1. a‸\n   ```\n   x\n   ```\n2. b"), "1. a\n\n‸\n   ```\n   x\n   ```\n2. b");
        assert_eq!(enter_at("> - a‸\n>\n>   > q"), "> - a\n>\n> ‸\n>   > q");
        // With text moving into the new item, the blank line stays.
        assert_eq!(enter_at("* a‸b\n\n  * c"), "* a\n\n* ‸b\n\n  * c");
        // Not the next item at the same level.
        assert_eq!(enter_at("- a‸\n\n- b"), "- a\n\n- ‸\n\n- b");
    }

    #[test]
    fn enter_in_an_empty_item_ends_or_outdents() {
        assert_eq!(enter_at("- a\n- ‸"), "- a\n\n¶");
        assert_eq!(enter_at("- a\n- ‸\n- c"), "- a\n\n¶\n\n- c");
        // (An empty `  - ` right under `- a` would be a setext underline.)
        assert_eq!(enter_at("- a\n  - b\n  - ‸"), "- a\n  - b\n- ‸");
    }

    #[test]
    fn enter_in_quotes() {
        // A new paragraph in the quote, which gets its source once typed into.
        assert_eq!(enter_at("> one‸"), "> one\n>\n> ¶");
        assert_eq!(enter_at("> > deep‸"), "> > deep\n> >\n> > ¶");
        assert_eq!(enter_at("> one‸two"), "> one\n>\n> ‸two");
        // Lists in a quote.
        assert_eq!(enter_at("> - a‸"), "> - a\n> - ‸");
        assert_eq!(enter_at("> 1. a‸\n> 2. b"), "> 1. a\n> 2. ‸\n> 3. b");
        assert_eq!(enter_at("> Before\n> 1. ‸one\n> 1. two"), "> Before\n>\n> 1. \n> 2. ‸one\n> 3. two");
        assert_eq!(enter_at("> - a\n> - ‸"), "> - a\n>\n> ¶");
        assert_eq!(enter_at("> - ‸"), "> ¶");
        // A heading in a quote.
        assert_eq!(enter_at("> # H‸\n>\n> p"), "> # H\n>\n> ¶\n>\n> p");
        // A quote in a list item.
        assert_eq!(enter_at("- a\n\n  > q‸"), "- a\n\n  > q\n  >\n  > ¶");
    }

    #[test]
    fn splitting_an_ordered_item_renumbers_its_siblings_and_keeps_children() {
        assert_eq!(enter_at("3. ‸one\n3. two\n9. three"), "3. \n4. ‸one\n5. two\n6. three");
        assert_eq!(enter_at("9. ‸one\n   - child\n9. two"), "9. \n10. ‸one\n    - child\n11. two");
        assert_eq!(enter_at("999999999. ‸one"), "999999999. \n999999999. ‸one");
    }

    #[test]
    fn tab_and_backspace_in_a_quote() {
        assert_eq!(tab_at("> - a\n> - b‸", false), "> - a\n>   - b‸");
        assert_eq!(tab_at("> - a\n>   - b‸", true), "> - a\n> - b‸");
        assert_eq!(backspace_at("> - ‸a").as_deref(), Some("> ‸a"));
        // The first block of a quote leaves it; a later one joins the one before.
        assert_eq!(backspace_at("> ‸one\n>\n> two").as_deref(), Some("‸one\n\n> two"));
        assert_eq!(backspace_at("> one\n>\n> ‸two").as_deref(), Some("> one‸two"));
        assert_eq!(delete_at("> one‸\n>\n> two").as_deref(), Some("> one‸two"));
        assert_eq!(backspace_at("> > ‸deep").as_deref(), Some("> ‸deep"));
    }

    #[test]
    fn new_paragraphs_in_gaps_inside_a_quote() {
        let gap = |text: &str, at: usize| {
            let doc = Document::parse(text);
            let p = gap_pending(text, &doc, at, None);
            p.materialize(text, "x").0
        };
        // On a quote's blank line between two paragraphs.
        assert_eq!(gap("> a\n>\n> b", 5), "> a\n>\n> x\n>\n> b");
        // On a quote's blank first line.
        assert_eq!(gap(">\n> b", 1), "> x\n>\n> b");
        // Out of the quote: none.
        assert_eq!(gap("> a\n\nb", 4), "> a\n\nx\n\nb");
    }

    /// The code of the first code block of `text`, and the page after replacing it by `new`.
    fn code(text: &str, new: &str) -> (String, String, String) {
        let doc = Document::parse(text);
        let b = doc.blocks.iter().position(|b| matches!(b.kind, BlockKind::Code { .. })).expect("a code block");
        let body = CodeBody::of(text, &doc, b).expect("its code");
        let (page, map) = body.replace(text, new);
        let mut marked = page.clone();
        marked.insert(map(new.len()), '‸');
        (body.text().to_string(), body.info.clone(), marked)
    }

    #[test]
    fn the_code_of_code_blocks() {
        // Fenced: the lines between the fences, the info string apart.
        assert_eq!(
            code("a\n\n```rust\nlet x;\n```\n", "let x;\nlet y;"),
            ("let x;".into(), "rust".into(), "a\n\n```rust\nlet x;\nlet y;‸\n```\n".into())
        );
        // In a quote: lines typed get its `>`, a blank one `>` alone.
        assert_eq!(code("> ```\n> a\n> ```", "a\n\nb").2, "> ```\n> a\n>\n> b‸\n> ```");
        // In a list item, under an indented fence.
        assert_eq!(
            code("- x\n\n  ```\n  a\n  ```", "a\nb"),
            ("a".into(), "".into(), "- x\n\n  ```\n  a\n  b‸\n  ```".into())
        );
        // A line of spaces is code.
        assert_eq!(code("> ```\n> a\n> ```", "a\n  ").2, "> ```\n> a\n>   ‸\n> ```");
        // Without lines: new ones before the closing fence, or after an unclosed opening one.
        assert_eq!(code("```\n```\n\nz", "x"), ("".into(), "".into(), "```\nx‸\n```\n\nz".into()));
        assert_eq!(code("```js", "x\ny"), ("".into(), "js".into(), "```js\nx\ny‸".into()));
        // Indented: its four spaces.
        assert_eq!(code("    a\n    b", "a\nc"), ("a\nb".into(), "".into(), "    a\n    c‸".into()));
        // An unclosed fence: up to its last line.
        assert_eq!(code("```\na\nb", "a\nb!").2, "```\na\nb!‸");
    }

    #[test]
    fn code_offsets_both_ways() {
        let text = "> ```rust\n> one\n> two\n> ```";
        let doc = Document::parse(text);
        let body = CodeBody::of(text, &doc, 0).unwrap();
        assert_eq!(body.text(), "one\ntwo");
        let two = text.find("two").unwrap();
        assert_eq!(body.to_body(two), 4);
        assert_eq!(body.to_page(4), two);
        assert_eq!(body.to_page(7), two + 3);
        // On the fences: the code's start and end.
        assert_eq!(body.to_body(0), 0);
        assert_eq!(body.to_body(text.len()), 7);
        assert_eq!(&text[body.info_range.clone()], "rust");
        // Diagrams have none.
        let doc = Document::parse("```mermaid\ngraph TD\n```");
        assert!(CodeBody::of("```mermaid\ngraph TD\n```", &doc, 0).is_none());
    }

    #[test]
    fn rules_in_the_blocks_of_a_list_item() {
        // A new paragraph in the item, under its text.
        assert_eq!(enter_at("- p1\n\n  p2‸\n- b"), "- p1\n\n  p2\n\n  ¶\n- b");
        assert_eq!(shift_enter_at("- p1\n\n  p2‸"), "- p1\n\n  p2<br>‸");
        // A fence typed there is completed inside the item.
        assert_eq!(enter_at("- a\n\n  ```‸"), "- a\n\n  ```\n  ‸\n  ```");
        // Typed before other blocks, the fence is a paragraph until Enter (the editor masks it).
        let text = "- a\n\n  ```\n\n  > q";
        let fence = text.find('`').unwrap();
        let doc = Document::parse_masked(text, Some(fence));
        let region = region_at(&doc, fence + 3).unwrap();
        let e = nested(text, &doc, region, Sel::caret(fence + 3), enter).unwrap();
        assert_eq!(show(&e), "- a\n\n  ```\n  ‸\n  ```\n\n  > q");
        // The first block after the item's text joins it.
        assert_eq!(backspace_at("- p1\n\n  ‸p2").as_deref(), Some("- p1‸p2"));
        assert_eq!(delete_at("- p1‸\n\n  p2").as_deref(), Some("- p1‸p2"));
    }

    #[test]
    fn shift_enter_where_a_tag_would_be_text_breaks_the_source_line() {
        assert_eq!(shift_enter_at("`a‸b`"), "`a\n‸b`");
        assert_eq!(shift_enter_at("- `a‸b`"), "- `a\n  ‸b`");
        assert_eq!(shift_enter_at("$a‸b$ c"), "$a\n‸b$ c");
        assert_eq!(shift_enter_at("a \\‸b"), "a \\\n‸b");
    }

    #[test]
    fn shift_enter_leaves_an_empty_item_or_quote_line_as_it_is() {
        // A line holding only `<br>` would be an HTML block.
        assert_eq!(shift_enter_at("- ‸"), "- ‸");
        assert_eq!(shift_enter_at("- [ ] ‸"), "- [ ] ‸");
        assert_eq!(shift_enter_at("> ‸"), "> ‸");
    }

    #[test]
    fn shift_enter_breaks_lines() {
        assert_eq!(shift_enter_at("one‸two"), "one<br>‸two");
        assert_eq!(shift_enter_at("‸one"), "<br>‸one");
        assert_eq!(shift_enter_at("one<br>‸"), "one<br><br>‸");
        assert_eq!(shift_enter_at("- one‸"), "- one<br>‸");
        assert_eq!(shift_enter_at("1. one‸"), "1. one<br>‸");
        assert_eq!(shift_enter_at("- [ ] one‸"), "- [ ] one<br>‸");
        assert_eq!(shift_enter_at("> one‸"), "> one<br>‸");
        assert_eq!(shift_enter_at("# H‸"), "# H\n\n¶");
    }

    #[test]
    fn backspace_removes_markers() {
        assert_eq!(backspace_at("## ‸Plan").as_deref(), Some("‸Plan"));
        assert_eq!(backspace_at("- ‸item").as_deref(), Some("‸item"));
        assert_eq!(backspace_at("- [ ] ‸item").as_deref(), Some("- ‸item"));
        assert_eq!(backspace_at("- [ ] ‸").as_deref(), Some("‸"));
        assert_eq!(backspace_at("- [x] ‸").as_deref(), Some("‸"));
        assert_eq!(backspace_at("1. [ ] ‸").as_deref(), Some("‸"));
        assert_eq!(backspace_at("> - [ ] ‸").as_deref(), Some("> ‸"));
        assert_eq!(backspace_at("> ‸q").as_deref(), Some("‸q"));
        assert_eq!(backspace_at("1. ‸x").as_deref(), Some("‸x"));
        assert_eq!(backspace_at("ab‸c"), None);
    }

    #[test]
    fn backspace_makes_a_list_item_a_block_of_the_item_before() {
        // An empty item: a new empty paragraph of the item before.
        assert_eq!(backspace_at("* aaa\n* ‸").as_deref(), Some("* aaa\n\n  ¶"));
        assert_eq!(backspace_at("* a\n\n* ‸\n\nafter").as_deref(), Some("* a\n\n  ¶\n\nafter"));
        assert_eq!(backspace_at("* a\n* ‸\n* c").as_deref(), Some("* a\n\n  ¶\n\n* c"));
        assert_eq!(backspace_at("1. a\n2. ‸").as_deref(), Some("1. a\n\n   ¶"));
        assert_eq!(backspace_at("- [ ] a\n- ‸").as_deref(), Some("- [ ] a\n\n  ¶"));
        // An empty task item loses its box and its bullet at once.
        assert_eq!(backspace_at("- [ ] a\n- [ ] ‸").as_deref(), Some("- [ ] a\n\n  ¶"));
        assert_eq!(backspace_at("* a\n  * [x] ‸").as_deref(), Some("* a\n\n  ¶"));
        // A nested first item: of the item its list is in.
        assert_eq!(backspace_at("* a\n  * ‸").as_deref(), Some("* a\n\n  ¶"));
        assert_eq!(backspace_at("* a\n  * b\n  * ‸").as_deref(), Some("* a\n  * b\n\n    ¶"));
        // After the item's other blocks.
        assert_eq!(backspace_at("* a\n  * n\n* ‸").as_deref(), Some("* a\n  * n\n\n  ¶"));
        // An item with text: a paragraph of the item before.
        assert_eq!(backspace_at("* a\n* ‸b\n* c").as_deref(), Some("* a\n\n  ‸b\n* c"));
        assert_eq!(backspace_at("* a\n\n* ‸b").as_deref(), Some("* a\n\n  ‸b"));
        // In a quote, and in a list item's blocks.
        assert_eq!(backspace_at("> * a\n> * ‸").as_deref(), Some("> * a\n>\n>   ¶"));
        assert_eq!(backspace_at("> * a\n> * ‸b").as_deref(), Some("> * a\n>\n>   ‸b"));
        assert_eq!(backspace_at("- a\n\n  p\n\n  * x\n  * ‸").as_deref(), Some("- a\n\n  p\n\n  * x\n\n    ¶"));
        // Not into an empty item, nor out of another list.
        assert_eq!(backspace_at("* \n* ‸b").as_deref(), Some("* \n‸b"));
        assert_eq!(backspace_at("* a\n\n- ‸b").as_deref(), Some("* a\n\n‸b"));
    }

    #[test]
    fn backspace_joins_blocks() {
        assert_eq!(backspace_at("one\n\n‸two").as_deref(), Some("one‸two"));
        assert_eq!(backspace_at("- a\n‸- b").as_deref(), Some("- a‸b"));
        // A rule before goes.
        assert_eq!(backspace_at("a\n\n---\n\n‸b").as_deref(), Some("a\n\n‸b"));
        // Into another non-text block: only the cursor moves.
        assert_eq!(backspace_at("```\nx\n```\n\n‸b").as_deref(), Some("```\nx\n```‸\n\nb"));
        assert_eq!(backspace_at("‸first"), None);
    }

    #[test]
    fn delete_joins_the_next_block() {
        assert_eq!(delete_at("one‸\n\n# two").as_deref(), Some("one‸two"));
        assert_eq!(delete_at("o‸ne"), None);
        assert_eq!(delete_at("one‸\n\n***\n\ntwo").as_deref(), Some("one‸\n\ntwo"));
    }

    #[test]
    fn joining_text_preserves_the_first_headings_syntax() {
        assert_eq!(backspace_at("## one ##\n\n‸two").as_deref(), Some("## one‸two ##"));
        assert_eq!(backspace_at("one\n===\n\n‸two").as_deref(), Some("one‸two\n==="));
        assert_eq!(backspace_at("## one ##\n\n‸two\nthree").as_deref(), Some("## one‸two ##\nthree"));
        assert_eq!(backspace_at("> ## one ##\n>\n> ‸two").as_deref(), Some("> ## one‸two ##"));
        assert_eq!(delete_at("one‸\n\n## two ##").as_deref(), Some("one‸two"));
        assert_eq!(delete_at("one‸\n\ntwo\n---").as_deref(), Some("one‸two"));
    }

    #[test]
    fn tab_nests_the_active_item_with_its_children() {
        assert_eq!(tab_at("- a\n- b‸\n  - c\n  - d", false), "- a\n  - b‸\n    - c\n    - d");
        assert_eq!(
            tab_at("> - a\n> - b‸\n>   - c\n>   - d\n> - e", false),
            "> - a\n>   - b‸\n>     - c\n>     - d\n> - e"
        );
        assert_eq!(tab_at("- a\n- b‸\n  - c\n- d", false), "- a\n  - b‸\n    - c\n- d");
        assert_eq!(tab_at("- a‸\n  - b\n  - c", false), "- a‸\n  - b\n  - c");
    }

    #[test]
    fn tab_on_a_leaf_uses_its_previous_sibling() {
        assert_eq!(tab_at("- a\n- ‸b\n- c", false), "- a\n  - ‸b\n- c");
        assert_eq!(tab_at("1. a\n2. ‸b", false), "1. a\n\n   2. ‸b");
        assert_eq!(tab_at("- ‸a\n- b", false), "- ‸a\n- b");
        assert_eq!(tab_at("- a\n\n+ b‸", false), "- a\n\n+ b‸");
        assert_eq!(tab_at("- a\n- ‸", false), "- a\n  - ‸");
        assert_eq!(tab_at("- a\n  - ‸b\n    - c", true), "- a\n- ‸b\n  - c");
        assert_eq!(tab_at("- ‸a", true), "- ‸a");
    }

    fn move_at(marked: &str, down: bool) -> Option<String> {
        let (text, region, c) = setup(marked);
        let doc = Document::parse(&text);
        nested(&text, &doc, region, Sel::caret(c), |t, d, r, s| move_item(t, d, r, s, down)).map(|e| show(&e))
    }

    #[test]
    fn moving_list_items() {
        let up = |m: &str| move_at(m, false);
        let down = |m: &str| move_at(m, true);
        assert_eq!(up("- [x] a\n- [ ] b‸").as_deref(), Some("- [ ] b‸\n- [x] a"));
        assert_eq!(down("- [x] a‸\n- [ ] b\n").as_deref(), Some("- [ ] b\n- [x] a‸\n"));
        assert_eq!(up("- a\n- b‸\n- c").as_deref(), Some("- b‸\n- a\n- c"));
        // With the nested items, past the nested items of the other.
        assert_eq!(down("- a‸\n  - a1\n- b").as_deref(), Some("- b\n- a‸\n  - a1"));
        assert_eq!(up("- a\n  - a1\n- b‸\n  - b1").as_deref(), Some("- b‸\n  - b1\n- a\n  - a1"));
        // A nested item among its siblings only.
        assert_eq!(down("- a\n  - x‸\n  - y\n- b").as_deref(), Some("- a\n  - y\n  - x‸\n- b"));
        assert_eq!(up("- a\n  - x‸\n- b"), None);
        assert_eq!(down("- a\n  - x‸\n- b"), None);
        assert_eq!(up("- a‸\n- b"), None);
        assert_eq!(down("- a\n- b‸"), None);
        // Not across a paragraph into another list, nor outside lists.
        assert_eq!(up("- a\n\ntext\n\n- b‸"), None);
        assert_eq!(up("one\n\ntwo‸"), None);
        // The cursor keeps its place in the text; an empty item moves too.
        assert_eq!(up("- a\n- b‸c").as_deref(), Some("- b‸c\n- a"));
        assert_eq!(up("- a\n- ‸").as_deref(), Some("- ‸\n- a"));
    }

    #[test]
    fn moving_items_with_blocks_under_them() {
        // The blank lines between the items stay where they are.
        assert_eq!(move_at("- a\n\n  para a\n\n- b‸", false).as_deref(), Some("- b‸\n\n- a\n\n  para a"));
        assert_eq!(
            move_at("- a‸\n\n  para a\n\n- b\n\n  para b\n", true).as_deref(),
            Some("- b\n\n  para b\n\n- a‸\n\n  para a\n")
        );
    }

    #[test]
    fn moving_ordered_items_keeps_the_numbers() {
        assert_eq!(move_at("1. a\n2. b‸", false).as_deref(), Some("1. b‸\n2. a"));
        assert_eq!(move_at("1) a‸\n2) b\n3) c", true).as_deref(), Some("1) b\n2) a‸\n3) c"));
        // A wider or narrower number indents the item's further lines alike.
        assert_eq!(
            move_at("9. a\n   - a1\n10. b‸\n    - b1", false).as_deref(),
            Some("9. b‸\n   - b1\n10. a\n    - a1")
        );
    }

    #[test]
    fn moving_items_in_a_quote_and_an_item() {
        assert_eq!(move_at("> - a\n> - b‸", false).as_deref(), Some("> - b‸\n> - a"));
        assert_eq!(move_at("> - a‸\n>   - a1\n> - b", true).as_deref(), Some("> - b\n> - a‸\n>   - a1"));
        assert_eq!(
            move_at("- a\n\n  para\n\n  - x\n  - y‸\n", false).as_deref(),
            Some("- a\n\n  para\n\n  - y‸\n  - x\n")
        );
    }

    #[test]
    fn tab_in_code_indents() {
        assert_eq!(tab_at("```\n‸x\n```", false), "```\n    ‸x\n```");
        assert_eq!(tab_at("```\n    ‸x\n```", true), "```\n‸x\n```");
    }

    #[test]
    fn markers() {
        assert_eq!(line_marker("## a").map(|m| (m.kind, m.end)), Some((MarkerKind::Heading(2), 3)));
        assert_eq!(line_marker("#a"), None);
        assert_eq!(line_marker("  - [x] t").map(|m| (m.indent, m.end, m.task)), Some((2, 8, Some(4..8))));
        assert_eq!(line_marker("10. x").map(|m| m.kind), Some(MarkerKind::Ordered(10, '.')));
        assert_eq!(line_marker("-x"), None);
    }

    #[test]
    fn gaps_and_collapsing() {
        assert_eq!(Pending::gap("", 0).materialize("", "x").0, "x");
        assert_eq!(Pending::gap("a\n", 2).materialize("a\n", "x").0, "a\n\nx\n");
        assert_eq!(Pending::gap("a\n\n\nb", 3).materialize("a\n\n\nb", "x").0, "a\n\nx\n\nb");
        assert_eq!(collapse_blank_lines("a\n\n\n\nb", 3), ("a\n\nb".to_string(), 1));
        assert_eq!(collapse_blank_lines("a\n\n\n", 3), ("a\n".to_string(), 1));
        assert_eq!(collapse_blank_lines("\n\nb", 1), ("b".to_string(), 0));
    }

    #[test]
    fn pending_paragraphs_get_their_source_when_typed_into() {
        let p = Pending::after("one\n\ntwo", 3);
        assert_eq!(p.materialize("one\n\ntwo", "x"), ("one\n\nx\n\ntwo".to_string(), 5));
        let p = Pending::before(0);
        assert_eq!(p.materialize("one", "x").0, "x\n\none");
    }
}
