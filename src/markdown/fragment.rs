//! Text of several lines going into and out of quotes and list items, whose
//! lines carry their prefixes (`>`, indentation): what is inserted gets the
//! prefixes of where it goes, what is copied loses those of the containers
//! it is only a part of, and replacing or deleting whole blocks leaves the
//! containers around them as they should be.
//!
//! Anything that moves such text goes through here, also pasted block
//! elements becoming blocks of their own.

use super::edit::{Edited, MarkerKind, Sel, container_prefix, line_marker, line_range, region_at};
use super::parse::{BlockKind, ContainerKind, Document, prefix_len};
use std::ops::Range;

/// The containers a line added to block `block` belongs to: those around it,
/// and the list item (or footnote definition) the block itself starts.
pub fn line_kinds(doc: &Document, block: usize) -> Vec<ContainerKind> {
    let mut kinds = doc.outer_kinds(block);
    let Some(b) = doc.blocks.get(block) else { return kinds };
    match &b.kind {
        BlockKind::ListItem(item) => {
            let line = &doc.text[line_range(&doc.text, b.range.start)];
            if let Some(m) = line_marker(&line[prefix_len(line, kinds.iter().copied())..]) {
                // Its content column (a task's box is part of its text).
                let indent = m.task.as_ref().map_or(m.end, |t| t.start);
                kinds.push(ContainerKind::Item { depth: item.depth, indent });
            }
        }
        BlockKind::Footnote(_) => kinds.push(ContainerKind::Item { depth: 0, indent: 4 }),
        _ => {}
    }
    kinds
}

/// `text` with the prefixes of the containers `kinds` after each of its line
/// breaks: the blank one on an empty line, except on its last line when
/// text follows it there (`followed`).
pub fn prefixed(text: &str, kinds: &[ContainerKind], followed: bool) -> String {
    let last = text.split('\n').count() - 1;
    let mut out = String::with_capacity(text.len());
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
            out.push_str(&container_prefix(kinds, line.is_empty() && !(i == last && followed)));
        }
        out.push_str(line);
    }
    out
}

/// The Markdown of `range`, text selected inside a block: without the
/// block's prefixes on its later lines.
pub fn copy_text(doc: &Document, range: Range<usize>) -> String {
    let source = &doc.text[range.clone()];
    let Some(block) = doc.block_at(range.start) else { return source.to_string() };
    let kinds = line_kinds(doc, block);
    source
        .split('\n')
        .enumerate()
        .map(|(i, line)| if i == 0 { line } else { &line[prefix_len(line, kinds.iter().copied())..] })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The Markdown of blocks `first` to `last`: without the list items and the
/// quotes around them that they are only a part of, and nested list items
/// without the indentation they all share.
pub fn copy_blocks(doc: &Document, first: usize, last: usize) -> String {
    let selected = first..=last;
    // A quote goes along when all its blocks do; a list item's indentation,
    // when the item itself does.
    let keep: Vec<bool> = doc
        .containers
        .iter()
        .enumerate()
        .map(|(c, container)| match container.kind {
            ContainerKind::Quote => {
                doc.blocks.iter().enumerate().all(|(i, b)| !b.outer.contains(&c) || selected.contains(&i))
            }
            ContainerKind::Item { .. } => {
                let head = line_range(&doc.text, container.range.start).start;
                doc.blocks.iter().position(|b| b.range.start >= head).is_some_and(|i| selected.contains(&i))
            }
        })
        .collect();
    let mut pos = doc.blocks[first].range.start;
    let mut block = first;
    let mut lines = Vec::new();
    for line in doc.text[pos..doc.blocks[last].range.end].split('\n') {
        while block < last && doc.blocks[block].range.end < pos {
            block += 1;
        }
        // A line between two blocks may carry the prefixes of either.
        let mut outer = &doc.blocks[block].outer;
        if pos < doc.blocks[block].range.start && block > first && doc.blocks[block - 1].outer.len() > outer.len() {
            outer = &doc.blocks[block - 1].outer;
        }
        let mut out = String::new();
        let mut at = 0;
        for &c in outer {
            let n = prefix_len(&line[at..], [doc.containers[c].kind]);
            if keep[c] {
                out.push_str(&line[at..at + n]);
            }
            at += n;
        }
        out.push_str(&line[at..]);
        lines.push(out);
        pos += line.len() + 1;
    }
    if matches!(doc.blocks[first].kind, BlockKind::ListItem(_)) {
        let indent = |line: &String| line.len() - line.trim_start_matches(' ').len();
        let shared = lines.iter().filter(|l| !l.trim().is_empty()).map(indent).min().unwrap_or(0);
        for line in &mut lines {
            let n = indent(line).min(shared);
            line.drain(..n);
        }
    }
    lines.join("\n")
}

/// The containers both blocks are in.
fn shared_kinds(doc: &Document, a: usize, b: usize) -> Vec<ContainerKind> {
    let (a, b) = (&doc.blocks[a].outer, &doc.blocks[b].outer);
    a.iter().zip(b).take_while(|(x, y)| x == y).map(|(&c, _)| doc.containers[c].kind).collect()
}

/// Where what comes after block `last` starts: the line of the next block,
/// or of the first quote or list item it is in and `last` is not.
fn next_start(doc: &Document, last: usize) -> Option<usize> {
    let next = doc.blocks.get(last + 1)?;
    let own = &doc.blocks[last].outer;
    let start = next
        .outer
        .iter()
        .find(|c| !own.contains(c))
        .map_or(next.range.start, |&c| doc.containers[c].range.start.min(next.range.start));
    Some(line_range(&doc.text, start).start.max(doc.blocks[last].range.end))
}

/// The lines between two blocks, the quote markers of its blank ones reduced
/// to those of the containers `kinds`, which both blocks are in.
fn reduced(gap: &str, kinds: &[ContainerKind]) -> String {
    let quotes = kinds.iter().filter(|k| **k == ContainerKind::Quote).count();
    gap.split_inclusive('\n')
        .map(|line| {
            let blank = line.chars().all(|c| c == '>' || c.is_whitespace());
            if blank && line.ends_with('\n') && line.matches('>').count() > quotes {
                format!("{}\n", container_prefix(kinds, true))
            } else {
                line.to_string()
            }
        })
        .collect()
}

/// The page with blocks `first` to `last` replaced by `with`, which goes into
/// the quotes and list item of the first one; the cursor after it.
pub fn replace_blocks(doc: &Document, first: usize, last: usize, with: &str) -> Edited {
    let text = &doc.text;
    let kinds = doc.outer_kinds(first);
    let start = doc.blocks[first].range.start;
    let line = line_range(text, start);
    let start = line.start + prefix_len(&text[line.clone()], kinds.iter().copied());
    let end = doc.blocks[last].range.end;
    let with = prefixed(with, &kinds, false);
    let mut tail = text[end..].to_string();
    if let Some(next) = next_start(doc, last) {
        // The lines after the replaced ones, from the one following them.
        let from = (line_range(text, end).end + 1).min(next);
        tail = format!(
            "{}{}{}",
            &text[end..from],
            reduced(&text[from..next], &shared_kinds(doc, first, last + 1)),
            &text[next..]
        );
    }
    let at = start + with.len();
    Edited { text: format!("{}{with}{tail}", &text[..start]), sel: Sel::caret(at), pending: None }
}

/// The page without blocks `first` to `last`, the blank lines after them (at
/// the end of the page, before them) gone with them; the cursor in the block
/// that followed them.
pub fn delete_blocks(doc: &Document, first: usize, last: usize) -> Edited {
    let text = &doc.text;
    let previous = first.checked_sub(1);
    let start = line_range(text, doc.blocks[first].range.start).start;
    let Some(next) = next_start(doc, last) else {
        let before = previous.map_or(0, |i| doc.blocks[i].range.end);
        let end = if before == 0 { "" } else { "\n" };
        return Edited { text: format!("{}{end}", &text[..before]), sel: Sel::caret(before), pending: None };
    };
    // The blank lines before them now separate the blocks around them.
    let from = previous.map_or(start, |i| (line_range(text, doc.blocks[i].range.end).end + 1).min(start));
    let gap = reduced(&text[from..start], &shared_kinds(doc, previous.unwrap_or(first), last + 1));
    let head = format!("{}{gap}", &text[..from]);
    let block = &doc.blocks[last + 1];
    let line = line_range(text, block.range.start);
    let prefix = prefix_len(&text[line], doc.outer_kinds(last + 1));
    let at = head.len() + block.range.start.saturating_sub(next) + prefix;
    let new = format!("{head}{}", &text[next..]);
    let at = at.min(new.len());
    Edited { text: new, sel: Sel::caret(at), pending: None }
}

/// Whether the first and the last block of Markdown are block elements,
/// which are not to be joined with a line of text; and whether it starts
/// with a list item.
struct Ends {
    first: bool,
    last: bool,
    list: bool,
}

impl Ends {
    fn of(markdown: &str) -> Ends {
        let doc = Document::parse(markdown);
        let single = !markdown.contains('\n');
        // As where a paragraph is interrupted: an empty marker is text, and
        // so is one line numbered other than 1.
        let bare = single && line_marker(markdown).is_some_and(|m| markdown[m.end..].trim().is_empty());
        let is_block = |i: usize| {
            let b = &doc.blocks[i];
            !bare
                && (!b.outer.is_empty()
                    || match &b.kind {
                        BlockKind::ListItem(item) => !single || item.number.is_none_or(|n| n == 1),
                        BlockKind::Math => !single,
                        BlockKind::Code { fenced, .. } => *fenced,
                        BlockKind::Heading(_)
                        | BlockKind::ThematicBreak
                        | BlockKind::Table
                        | BlockKind::Quote
                        | BlockKind::FrontMatter => true,
                        _ => false,
                    })
        };
        let Some(end) = doc.blocks.len().checked_sub(1) else {
            return Ends { first: false, last: false, list: false };
        };
        let first = is_block(0);
        let list = first && doc.blocks[0].outer.is_empty() && matches!(doc.blocks[0].kind, BlockKind::ListItem(_));
        Ends { first, last: is_block(end), list }
    }
}

/// Markdown without the blank lines around it, and a list without the
/// indentation all its lines share.
fn trimmed(markdown: &str) -> String {
    let start = markdown.len() - markdown.trim_start().len();
    let start = markdown[..start].rfind('\n').map_or(0, |i| i + 1);
    let markdown = markdown[start..].trim_end();
    let first = markdown.split('\n').next().unwrap_or_default();
    let indent = |line: &str| line.len() - line.trim_start_matches(' ').len();
    let listed = line_marker(first).is_some_and(|m| matches!(m.kind, MarkerKind::Bullet(_) | MarkerKind::Ordered(..)));
    let shared =
        if listed { markdown.split('\n').filter(|l| !l.trim().is_empty()).map(indent).min().unwrap_or(0) } else { 0 };
    markdown.split('\n').map(|line| &line[indent(line).min(shared)..]).collect::<Vec<_>>().join("\n")
}

/// The page with `markdown` pasted at `at` as blocks of their own, apart
/// from the text around it; list items pasted into a list item join its
/// list. None when inserting it at `at` as it is does the same.
pub fn paste_blocks(doc: &Document, at: usize, markdown: &str) -> Option<Edited> {
    let text = &doc.text;
    let region = region_at(doc, at)?;
    let block = doc.blocks.iter().position(|b| b.range.start == region.start)?;
    let b = &doc.blocks[block];
    let item = match &b.kind {
        BlockKind::ListItem(item) => Some(item),
        BlockKind::Paragraph | BlockKind::Heading(_) | BlockKind::Footnote(_) => None,
        _ => return None,
    };
    let markdown = trimmed(markdown);
    let ends = Ends::of(&markdown);
    if !ends.first && !ends.last {
        return None;
    }
    let outer = doc.outer_kinds(block);
    let line = line_range(text, b.range.start);
    let prefix = prefix_len(&text[line.clone()], outer.iter().copied());
    let rest = &text[line.start + prefix..line.end];
    let marker = match b.kind {
        BlockKind::ListItem(_) | BlockKind::Heading(_) => line_marker(rest),
        _ => None,
    };
    let lead = match (&marker, &b.kind) {
        (Some(m), _) => m.end,
        (None, BlockKind::Footnote(_)) => rest.find("]:").map_or(0, |i| i + 2),
        _ => rest.len() - rest.trim_start().len(),
    };
    let content = line.start + prefix + lead;
    let at = at.max(content);
    let end = b.range.end.max(content);
    // The end of the block's last line.
    let line_end = line_range(text, end.min(text.len())).end;
    let before = !text[content..at].trim().is_empty();
    let after = at < end && !text[at..end].trim().is_empty();
    let edited = |new: String, cursor: usize| Some(Edited { text: new, sel: Sel::caret(cursor), pending: None });

    if let (Some(item), Some(m), true) = (item, &marker, ends.list) {
        // Before the nested items or blocks under it, a nested item.
        let under = doc.blocks.get(block + 1).is_some_and(|next| {
            matches!(&next.kind, BlockKind::ListItem(n) if n.depth > item.depth)
                || next.outer.iter().any(|&c| {
                    matches!(doc.containers[c].kind, ContainerKind::Item { .. })
                        && line_range(text, doc.containers[c].range.start).start == line.start
                })
        });
        let column = m.task.as_ref().map_or(m.end, |t| t.start);
        let indent = if before && !after && under { column } else { m.indent };
        let lead = format!("{}{}", container_prefix(&outer, false), " ".repeat(indent));
        let blank = container_prefix(&outer, true);
        let items = markdown
            .split('\n')
            .map(|l| if l.is_empty() { blank.clone() } else { format!("{lead}{l}") })
            .collect::<Vec<_>>()
            .join("\n");
        return match (before, after) {
            (false, false) => {
                edited(format!("{}{items}{}", &text[..line.start], &text[line_end..]), line.start + items.len())
            }
            (false, true) => {
                edited(format!("{}{items}\n{}", &text[..line.start], &text[line.start..]), line.start + items.len())
            }
            (true, false) => {
                let head = text[..end].trim_end();
                edited(format!("{head}\n{items}{}", &text[line_end..]), head.len() + 1 + items.len())
            }
            (true, true) => {
                // The text after the cursor in an item like this one.
                let head = text[..at].trim_end();
                let next = format!("{}{}", container_prefix(&outer, false), " ".repeat(m.indent));
                let marker = &rest[m.indent..m.end];
                let tail = text[at..].trim_start_matches([' ', '\t']);
                edited(format!("{head}\n{items}\n{next}{marker}{tail}"), head.len() + 1 + items.len())
            }
        };
    }

    let kinds = line_kinds(doc, block);
    let blank = container_prefix(&kinds, true);
    // Text of the next line would join the last block pasted.
    let next_line = (line_end < text.len()).then(|| &text[line_range(text, line_end + 1)]);
    let followed = ends.last
        && !after
        && next_line.is_some_and(|l| !l[prefix_len(l, outer.iter().copied())..].trim().is_empty())
        && !doc.blocks.get(block + 1).is_some_and(|b| matches!(b.kind, BlockKind::ListItem(_)));

    // At the start of a heading's text: before the heading.
    if matches!(b.kind, BlockKind::Heading(_)) && !before && ends.first {
        let start = line.start + prefix;
        let pasted = prefixed(&markdown, &outer, false);
        let cursor = start + pasted.len();
        let new = if after {
            let blank = container_prefix(&outer, true);
            format!("{}{pasted}\n{blank}\n{}", &text[..start], &text[line.start..])
        } else {
            format!("{}{pasted}{}", &text[..start], &text[line_end..])
        };
        return edited(new, cursor);
    }

    let apart_before = ends.first && before;
    let apart_after = ends.last && after;
    if !apart_before && !apart_after && !followed {
        return None;
    }
    let separator = format!("\n{blank}\n{}", container_prefix(&kinds, false));
    let mut head = &text[..at];
    if apart_before {
        // Without the start of the line, when nothing but it precedes the cursor there.
        while let Some(i) = head.rfind('\n')
            && head[i..].chars().all(|c| c == '>' || c.is_whitespace())
        {
            head = &head[..i];
        }
        head = head.trim_end();
    }
    let mut new = head.to_string();
    if apart_before {
        new.push_str(&separator);
    }
    new.push_str(&prefixed(&markdown, &kinds, false));
    let cursor = new.len();
    let mut tail = &text[at..];
    if apart_after {
        tail = tail.trim_start_matches([' ', '\t']);
        if tail.starts_with('\n') {
            // The next line has its prefixes.
            new.push_str(&format!("\n{blank}"));
        } else {
            new.push_str(&separator);
        }
    } else if followed {
        new.push_str(&text[at..line_end]);
        new.push_str(&format!("\n{blank}"));
        tail = &text[line_end..];
    }
    new.push_str(tail);
    edited(new, cursor)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// A page of paragraphs, quotes (with nested ones) and list items with
    /// paragraphs under them.
    fn page() -> impl Strategy<Value = String> {
        let paragraph = Just(vec!["p".to_string()]);
        let quote = prop::collection::vec(any::<bool>(), 1..4).prop_map(|nested| {
            let lines: Vec<String> =
                nested.iter().map(|&n| if n { "> > p".to_string() } else { "> p".to_string() }).collect();
            vec![lines.join("\n>\n")]
        });
        let item = (0..3usize).prop_map(|children| vec![format!("- p{}", "\n\n  p".repeat(children))]);
        let quoted_item = (1..3usize).prop_map(|children| vec![format!("> - p{}", "\n>\n>   p".repeat(children))]);
        prop::collection::vec(prop_oneof![paragraph, quote, item, quoted_item], 1..5).prop_map(|parts| {
            // A paragraph between them keeps two lists from being one.
            let text = parts.concat().join("\n\np\n\n");
            // Each paragraph a text of its own.
            let mut n = 0;
            let mut out = String::new();
            for c in text.chars() {
                out.push(c);
                if c == 'p' {
                    n += 1;
                    out.push_str(&n.to_string());
                }
            }
            out + "\n"
        })
    }

    /// Each block's text without prefixes and the containers around it, and
    /// how many of them it shares with the block before.
    fn blocks(doc: &Document) -> Vec<(String, Vec<bool>, usize)> {
        (0..doc.blocks.len())
            .map(|i| {
                let kinds = doc.outer_kinds(i);
                let text = copy_text(doc, doc.blocks[i].range.clone());
                let text = text[prefix_len(&text, kinds.iter().copied())..].to_string();
                let quotes = kinds.iter().map(|k| *k == ContainerKind::Quote).collect();
                let shared = if i == 0 { 0 } else { shared_kinds(doc, i - 1, i).len() };
                (text, quotes, shared)
            })
            .collect()
    }

    /// The list items with blocks under them that `first..=last` takes
    /// without all of those blocks: these lose what they were under.
    fn orphans(doc: &Document, first: usize, last: usize) -> bool {
        doc.containers.iter().enumerate().any(|(c, container)| {
            let head = line_range(&doc.text, container.range.start).start;
            let head = doc.blocks.iter().position(|b| b.range.start >= head).unwrap_or(0);
            matches!(container.kind, ContainerKind::Item { .. })
                && (first..=last).contains(&head)
                && doc.blocks.iter().enumerate().any(|(i, b)| b.outer.contains(&c) && i > last)
        })
    }

    fn selection() -> impl Strategy<Value = (String, prop::sample::Index, prop::sample::Index)> {
        (page(), any::<prop::sample::Index>(), any::<prop::sample::Index>())
    }

    proptest! {
        #[test]
        fn deleting_blocks_leaves_the_others_where_they_were((text, a, b) in selection()) {
            let doc = Document::parse(&text);
            let (a, b) = (a.index(doc.blocks.len()), b.index(doc.blocks.len()));
            let (first, last) = (a.min(b), a.max(b));
            prop_assume!(!orphans(&doc, first, last));
            let edited = delete_blocks(&doc, first, last);
            let after = Document::parse(&edited.text);
            let mut expected = blocks(&doc);
            expected.drain(first..=last);
            let found = blocks(&after);
            prop_assert_eq!(found.len(), expected.len(), "{:?} -> {:?}", text, edited.text);
            for (i, (f, e)) in found.iter().zip(&expected).enumerate() {
                prop_assert_eq!((&f.0, &f.1), (&e.0, &e.1), "{:?} -> {:?}", text, edited.text);
                // Blocks that were neighbours share what they did.
                if i != first {
                    prop_assert_eq!(f.2, e.2, "{:?} -> {:?}", text, edited.text);
                }
            }
        }

        #[test]
        fn what_replaces_blocks_goes_into_the_containers_of_the_first((text, a, b) in selection()) {
            let doc = Document::parse(&text);
            let (a, b) = (a.index(doc.blocks.len()), b.index(doc.blocks.len()));
            let (first, last) = (a.min(b), a.max(b));
            prop_assume!(!orphans(&doc, first, last));
            // Replacing an item's first block takes its marker, as anywhere.
            prop_assume!(!matches!(doc.blocks[first].kind, BlockKind::ListItem(_)));
            let edited = replace_blocks(&doc, first, last, "x\n\ny");
            let after = Document::parse(&edited.text);
            let before = blocks(&doc);
            let found = blocks(&after);
            prop_assert_eq!(found.len(), first + 2 + before.len() - last - 1, "{:?} -> {:?}", text, edited.text);
            for (i, f) in found.iter().enumerate() {
                let (content, quotes) = match i {
                    i if i < first => (before[i].0.clone(), before[i].1.clone()),
                    i if i == first => ("x".to_string(), before[first].1.clone()),
                    i if i == first + 1 => ("y".to_string(), before[first].1.clone()),
                    i => (before[i + last - first - 1].0.clone(), before[i + last - first - 1].1.clone()),
                };
                prop_assert_eq!((&f.0, &f.1), (&content, &quotes), "{:?} -> {:?}", text, edited.text);
            }
        }

        #[test]
        fn inserted_lines_stay_in_the_containers_they_went_into(
            (text, a, _) in selection(),
            fragment in prop::sample::select(vec!["x\n\ny", "x\ny", "x\n", "x\n\n```\nk\n\nm\n```"]),
        ) {
            let doc = Document::parse(&text);
            let block = a.index(doc.blocks.len());
            let at = doc.blocks[block].range.end;
            let inserted = prefixed(fragment, &line_kinds(&doc, block), false);
            let new = format!("{}{inserted}{}", &text[..at], &text[at..]);
            let after = Document::parse(&new);
            // Every block of the new text there is in the containers of the block, or deeper.
            let outer = doc.outer_kinds(block).iter().filter(|k| **k == ContainerKind::Quote).count();
            for i in 0..after.blocks.len() {
                let range = &after.blocks[i].range;
                if range.end > at && range.start < at + inserted.len() {
                    let quotes = after.outer_kinds(i).iter().filter(|k| **k == ContainerKind::Quote).count();
                    prop_assert_eq!(quotes, outer, "{:?} -> {:?}", text, new);
                }
            }
            // And the blocks after it are as they were.
            let rest = blocks(&doc).split_off(block + 1);
            let found = blocks(&after);
            let found = &found[found.len() - rest.len()..];
            for (f, e) in found.iter().zip(&rest) {
                prop_assert_eq!((&f.0, &f.1), (&e.0, &e.1), "{:?} -> {:?}", text, new);
            }
        }

        #[test]
        fn pasted_blocks_keep_the_text_around_them(
            (text, a, b) in selection(),
            fragment in prop::sample::select(vec![
                "- x\n- y", "# x\n\ny", "> x\n>\n> y", "x\n\n- y", "- x\n\ny", "```\nx\n\ny\n```",
            ]),
        ) {
            let doc = Document::parse(&text);
            let block = a.index(doc.blocks.len());
            let range = doc.blocks[block].range.clone();
            // Anywhere in the block's line, its markers left alone.
            let content = range.start + doc.source(block).find('p').unwrap_or(0);
            let at = content + b.index(range.end - content + 1);
            prop_assume!(text.is_char_boundary(at));
            let Some(edited) = paste_blocks(&doc, at, fragment) else { return Ok(()) };
            let letters = |s: &str| s.chars().filter(char::is_ascii_alphanumeric).collect::<String>();
            let expected = format!("{}{}{}", letters(&text[..at]), letters(fragment), letters(&text[at..]));
            let new = &edited.text;
            // Ordered markers aside, nothing is lost or moved.
            prop_assert_eq!(letters(new), expected, "{:?} at {} -> {:?}", text, at, new);
            // The quotes around the blocks before and after are as they were.
            let after = Document::parse(new);
            let quotes = |d: &Document, i: usize| d.outer_kinds(i).iter().filter(|k| **k == ContainerKind::Quote).count();
            if block > 0 {
                prop_assert_eq!(quotes(&after, 0), quotes(&doc, 0), "{:?} -> {:?}", text, new);
            }
            if block + 1 < doc.blocks.len() {
                let (now, then) = (quotes(&after, after.blocks.len() - 1), quotes(&doc, doc.blocks.len() - 1));
                prop_assert_eq!(now, then, "{:?} -> {:?}", text, new);
            }
        }
    }
}
