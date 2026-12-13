//! Text of several lines going into and out of quotes and list items, whose
//! lines carry their prefixes (`>`, indentation): what is inserted gets the
//! prefixes of where it goes, what is copied loses those of the containers
//! it is only a part of, and replacing or deleting whole blocks leaves the
//! containers around them as they should be.

use super::edit::{Edited, Sel, container_prefix, line_marker, line_range};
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
    }
}
