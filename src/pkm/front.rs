//! The front matter of a page: the block of `key: value` lines between two
//! `---` lines at the very top of the text (without the byte-order mark).
//!
//! Only the lines concerned are read or changed: every other byte of the
//! page - other keys with their comments, order, line endings - stays.

use std::ops::Range;

const DELIMITER: &str = "---";
/// The line that may close the block instead of `---`.
const END: &str = "...";

/// A line: where its content starts and ends, and where it ends with its
/// line ending.
#[derive(Debug, Clone, Copy)]
struct Line {
    start: usize,
    content_end: usize,
    end: usize,
}

fn line_at(text: &str, start: usize) -> Option<Line> {
    if start >= text.len() {
        return None;
    }
    let rest = &text[start..];
    let (content, end) = match rest.find('\n') {
        Some(i) => (rest[..i].strip_suffix('\r').unwrap_or(&rest[..i]).len(), i + 1),
        None => (rest.len(), rest.len()),
    };
    Some(Line { start, content_end: start + content, end: start + end })
}

/// The lines of the block: between its delimiters.
struct Block {
    open: Line,
    inner: Vec<Line>,
    close: Line,
}

fn block(text: &str) -> Option<Block> {
    let open = line_at(text, 0).filter(|l| text[l.start..l.content_end].trim_end() == DELIMITER)?;
    let mut inner = Vec::new();
    let mut at = open.end;
    while let Some(line) = line_at(text, at) {
        let content = text[line.start..line.content_end].trim_end();
        if content == DELIMITER || content == END {
            return Some(Block { open, inner, close: line });
        }
        inner.push(line);
        at = line.end;
    }
    None
}

/// The key and the range of the value of a `key: value` line.
fn entry(text: &str, line: Line) -> Option<(&str, Range<usize>)> {
    let content = &text[line.start..line.content_end];
    let colon = content.find(':')?;
    let key = &content[..colon];
    if key.is_empty() || key.starts_with([' ', '\t', '#']) || key.contains(char::is_whitespace) {
        return None;
    }
    let after = &content[colon + 1..];
    let value = after.trim_start();
    let start = line.start + colon + 1 + (after.len() - value.len());
    Some((key, start..line.content_end))
}

/// The value of an unquoted or quoted scalar as it is written: without a
/// trailing comment (` #...`) and the quotes around it.
fn scalar(raw: &str) -> String {
    let raw = raw.trim();
    for quote in ['"', '\''] {
        if let Some(rest) = raw.strip_prefix(quote)
            && let Some(end) = rest.find(quote)
        {
            return rest[..end].to_string();
        }
    }
    let end =
        raw.char_indices().find(|&(i, c)| c == '#' && raw[..i].ends_with([' ', '\t'])).map_or(raw.len(), |(i, _)| i);
    raw[..end].trim_end().to_string()
}

/// The value of `key` in the front matter; None when the page has none or
/// it has no such key.
pub fn get(text: &str, key: &str) -> Option<String> {
    let block = block(text)?;
    block.inner.iter().find_map(|&line| {
        let (_, value) = entry(text, line).filter(|(k, _)| *k == key)?;
        Some(scalar(&text[value]))
    })
}

/// The line ending the text uses at its first line break.
fn ending_of(text: &str) -> &'static str {
    match text.find('\n') {
        Some(i) if text[..i].ends_with('\r') => "\r\n",
        _ => "\n",
    }
}

/// The text with `key` set to `value` (removed for None) in its front
/// matter, which is made when the page has none and a value is to be set.
/// Everything else stays as it is.
pub fn set(text: &str, key: &str, value: Option<&str>) -> String {
    let Some(block) = block(text) else {
        return match value {
            Some(value) => {
                let eol = ending_of(text);
                format!("{DELIMITER}{eol}{key}: {value}{eol}{DELIMITER}{eol}{text}")
            }
            None => text.to_string(),
        };
    };
    let found = block.inner.iter().copied().find(|&line| entry(text, line).is_some_and(|(k, _)| k == key));
    match (found, value) {
        (Some(line), Some(value)) => {
            let (_, current) = entry(text, line).expect("found by its entry");
            let head = &text[..current.start];
            let space = if head.ends_with(':') { " " } else { "" };
            format!("{head}{space}{value}{}", &text[current.end..])
        }
        (Some(_), None) if block.inner.len() == 1 => {
            // The last key: the block goes with it.
            format!("{}{}", &text[..block.open.start], &text[block.close.end..])
        }
        (Some(line), None) => format!("{}{}", &text[..line.start], &text[line.end..]),
        (None, Some(value)) => {
            let close = block.close;
            // The new line takes the ending of the line before it.
            let eol = ending_of(&text[block.open.start..]);
            let before = &text[..close.start];
            let lead = if before.ends_with('\n') { "" } else { eol };
            format!("{before}{lead}{key}: {value}{eol}{}", &text[close.start..])
        }
        (None, None) => text.to_string(),
    }
}

/// The keys of the front matter, in order.
pub fn keys(text: &str) -> Vec<String> {
    block(text)
        .map(|b| b.inner.iter().filter_map(|&l| entry(text, l).map(|(k, _)| k.to_string())).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str =
        "---\ntitle: a # note\nstatus: open   # open / done\ndue: \"26/12/20\"\n---\n[assets](P.assets)\n";

    #[test]
    fn reads_values_without_comments_and_quotes() {
        assert_eq!(get(PAGE, "title").as_deref(), Some("a"));
        assert_eq!(get(PAGE, "status").as_deref(), Some("open"));
        assert_eq!(get(PAGE, "due").as_deref(), Some("26/12/20"));
        assert_eq!(get(PAGE, "done"), None);
        assert_eq!(keys(PAGE), ["title", "status", "due"]);
    }

    #[test]
    fn a_page_without_a_closed_block_has_no_front_matter() {
        assert_eq!(get("[assets](P.assets)\n---\nstatus: open\n---\n", "status"), None);
        assert_eq!(get("---\nstatus: open\n", "status"), None);
        assert_eq!(get("--- \nstatus: open\n...\n", "status").as_deref(), Some("open"));
        assert_eq!(get("", "status"), None);
    }

    #[test]
    fn setting_changes_only_the_value() {
        let changed = set(PAGE, "status", Some("done"));
        assert_eq!(changed, PAGE.replace("open   # open / done", "done"));
        assert_eq!(set(&changed, "status", Some("open")), PAGE.replace("open   # open / done", "open"));
    }

    #[test]
    fn a_new_key_goes_before_the_closing_line_with_the_blocks_ending() {
        let text = "---\r\nstatus: open\r\n---\r\nbody\r\n";
        assert_eq!(set(text, "due", Some("26/12/20")), "---\r\nstatus: open\r\ndue: 26/12/20\r\n---\r\nbody\r\n");
        assert_eq!(set("---\n---\nbody", "status", Some("open")), "---\nstatus: open\n---\nbody");
    }

    #[test]
    fn removing_takes_the_line() {
        assert_eq!(set(PAGE, "due", None), PAGE.replace("due: \"26/12/20\"\n", ""));
        assert_eq!(set(PAGE, "done", None), PAGE);
    }

    #[test]
    fn removing_the_last_key_takes_the_block() {
        assert_eq!(set("---\nstatus: open\n---\nbody\n", "status", None), "body\n");
        assert_eq!(set("---\r\nstatus: open\r\n---\r\nbody", "status", None), "body");
    }

    #[test]
    fn a_page_gets_a_block_with_its_line_ending() {
        assert_eq!(
            set("[assets](P.assets)\r\n\r\ntext", "status", Some("open")),
            "---\r\nstatus: open\r\n---\r\n[assets](P.assets)\r\n\r\ntext"
        );
        assert_eq!(set("text", "status", Some("open")), "---\nstatus: open\n---\ntext");
        assert_eq!(set("text", "status", None), "text");
    }

    #[test]
    fn the_last_line_may_lack_its_ending() {
        assert_eq!(set("---\nstatus: open\n---", "status", Some("done")), "---\nstatus: done\n---");
        assert_eq!(set("---\nstatus: open\n---", "due", Some("26/12/20")), "---\nstatus: open\ndue: 26/12/20\n---");
    }
}
