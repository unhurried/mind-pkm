//! The size and border of an image the page shows: reading them, and writing
//! the image as `<img>` (Typora's `style="zoom:N%;"`) or as `![]()` again.

use super::Document;
use super::content::{self, ImgTag};
use super::edit::{Edited, Sel};
use super::parse::{matching_end, plain_text};
use pulldown_cmark::{Event, Tag};
use std::ops::Range;

/// The display sizes the image menu offers, in percent of the original size.
pub const SIZES: [u32; 8] = [25, 33, 50, 67, 80, 100, 150, 200];

/// An image of the page, as written.
#[derive(Debug, Clone, PartialEq)]
pub struct PageImage {
    /// The whole `![...](...)` or `<img ...>`.
    pub source: Range<usize>,
    pub src: String,
    pub alt: String,
    pub title: String,
    /// The `zoom` of its style, as a fraction.
    pub zoom: Option<f32>,
    pub width: Option<f32>,
    pub border: bool,
}

impl PageImage {
    /// The size the menu marks: none when a `width` says how large it is.
    pub fn percent(&self) -> Option<u32> {
        match self.zoom {
            Some(zoom) => Some((zoom * 100.0).round() as u32),
            None => self.width.is_none().then_some(100),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageChange {
    /// In percent of the original size.
    Size(u32),
    Border(bool),
}

const BORDER: &str = "border:1px solid black";

/// The image written from `at`.
pub fn image_at(doc: &Document, at: usize) -> Option<PageImage> {
    let rest = doc.text.get(at..)?;
    if let Some(tag) = content::img_tag(rest) {
        let value = |name: &str| tag.attr(name).unwrap_or_default().to_string();
        let style = value("style");
        return Some(PageImage {
            source: at..at + tag.len,
            src: value("src"),
            alt: value("alt"),
            title: value("title"),
            zoom: content::css_zoom(&style),
            width: tag.attr("width").and_then(content::html_width),
            border: content::css_border(&style),
        });
    }
    let i = doc.events.iter().position(|(e, r)| r.start == at && matches!(e, Event::Start(Tag::Image { .. })))?;
    let (Event::Start(Tag::Image { dest_url, title, .. }), range) = &doc.events[i] else { return None };
    let end = matching_end(&doc.events, i);
    Some(PageImage {
        source: range.clone(),
        src: dest_url.to_string(),
        alt: plain_text(&doc.events[i + 1..end]),
        title: title.to_string(),
        zoom: None,
        width: None,
        border: false,
    })
}

/// The page with the image at `at` changed, and `sel` where the text went.
pub fn change(doc: &Document, at: usize, change: ImageChange, sel: Sel) -> Option<Edited> {
    let image = image_at(doc, at)?;
    let text = doc.text.as_str();
    let tag = content::img_tag(&text[at..]);
    let mut zoom = image.zoom;
    let mut border = image.border;
    match change {
        ImageChange::Size(percent) => zoom = (percent != 100).then_some(percent as f32 / 100.0),
        ImageChange::Border(on) => border = on,
    }
    let resized = matches!(change, ImageChange::Size(_));
    let mut styles = Vec::new();
    if let Some(zoom) = zoom {
        styles.push(format!("zoom:{}%", (zoom * 100.0).round()));
    }
    if border {
        styles.push(BORDER.to_string());
    }
    let old_style = tag.as_ref().and_then(|t| t.attr("style")).unwrap_or_default();
    styles.extend(content::css_others(old_style, &["zoom", "border"]));
    let kept: Vec<&content::Attr> = tag
        .iter()
        .flat_map(|t| &t.attrs)
        .filter(|a| !(a.name == "style" || resized && matches!(a.name.as_str(), "width" | "height")))
        .collect();
    let plain = styles.is_empty() && kept.iter().all(|a| matches!(a.name.as_str(), "src" | "alt" | "title"));
    let new = if plain && !inside_html_block(doc, &image.source) {
        markdown(&image)
    } else {
        write_tag(&image, tag.as_ref().map(|t| (t, &text[at..], kept)), &styles)
    };
    let mut out = format!("{}{new}{}", &text[..image.source.start], &text[image.source.end..]);
    let written = image.source.start..image.source.start + new.len();
    let line_break = blank_line_needed(doc, &image.source, &out, &written);
    if let Some((at, inserted)) = &line_break {
        out.insert_str(*at, inserted);
    }
    let moved = |offset: usize| {
        let offset = if offset <= image.source.start {
            offset
        } else if offset >= image.source.end {
            offset - image.source.len() + new.len()
        } else {
            image.source.start
        };
        match &line_break {
            Some((at, inserted)) if offset >= *at => offset + inserted.len(),
            _ => offset,
        }
    };
    let sel = Sel { anchor: moved(sel.anchor), head: moved(sel.head) };
    Some(Edited { text: out, sel, pending: None })
}

/// The HTML block around `range`.
fn html_block(doc: &Document, range: &Range<usize>) -> Option<Range<usize>> {
    doc.events
        .iter()
        .find(|(e, r)| matches!(e, Event::Start(Tag::HtmlBlock)) && r.start <= range.start && range.start < r.end)
        .map(|(_, r)| r.clone())
}

/// Whether the image stands in an HTML block holding more than it, where
/// Markdown would not be read.
fn inside_html_block(doc: &Document, image: &Range<usize>) -> bool {
    html_block(doc, image).is_some_and(|block| {
        !doc.text[block.start..image.start].trim().is_empty() || !doc.text[image.end..block.end].trim().is_empty()
    })
}

/// Where an empty line goes (and the line) when the tag now at `written`
/// starts an HTML block that takes in the lines after it.
fn blank_line_needed(doc: &Document, old: &Range<usize>, out: &str, written: &Range<usize>) -> Option<(usize, String)> {
    if html_block(doc, old).is_some() {
        return None;
    }
    let block = html_block(&Document::parse(out), written)?;
    let line_end = written.end + out[written.end..].find('\n')?;
    let next = out.get(line_end + 1..)?.split('\n').next()?;
    let prefix: String = next.chars().take_while(|c| matches!(c, ' ' | '\t' | '>')).collect();
    let takes_next = block.end > line_end + 1 + prefix.len() && !next[prefix.len()..].trim().is_empty();
    let newline = if out[..line_end].ends_with('\r') { "\r\n" } else { "\n" };
    takes_next.then(|| (line_end + 1, format!("{}{newline}", prefix.trim_end())))
}

/// `![alt](src "title")`.
fn markdown(image: &PageImage) -> String {
    let escape = |s: &str, special: &[char]| {
        s.chars().flat_map(|c| special.contains(&c).then_some('\\').into_iter().chain([c])).collect::<String>()
    };
    let alt = escape(&image.alt, &['\\', '[', ']']);
    let mut src = image.src.replace('<', "%3C").replace('>', "%3E");
    let mut depth = 0i32;
    let unbalanced = src.chars().any(|c| {
        depth += i32::from(c == '(') - i32::from(c == ')');
        depth < 0
    }) || depth != 0;
    if unbalanced {
        src = src.replace('(', "%28").replace(')', "%29");
    }
    match image.title.as_str() {
        "" => format!("![{alt}]({src})"),
        title => format!("![{alt}]({src} \"{}\")", escape(title, &['\\', '"'])),
    }
}

/// The image as `<img>`, with `styles`: the attributes of the tag it was
/// (in its text) as written, the style in its place.
fn write_tag(image: &PageImage, old: Option<(&ImgTag, &str, Vec<&content::Attr>)>, styles: &[String]) -> String {
    let style = (!styles.is_empty()).then(|| format!("style=\"{};\"", styles.join("; ")));
    let attrs: Vec<String> = match old {
        Some((tag, source, kept)) => {
            let styled_at = tag.attrs.iter().position(|a| a.name == "style");
            let before = tag.attrs.iter().take(styled_at.unwrap_or(tag.attrs.len()));
            let at = before.filter(|a| kept.iter().any(|k| k.raw == a.raw)).count();
            let mut attrs: Vec<String> = kept.iter().map(|a| source[a.raw.clone()].to_string()).collect();
            attrs.splice(at..at, style);
            attrs
        }
        None => {
            let src = image.src.replace('"', "%22");
            let mut attrs =
                vec![format!("src=\"{}\"", escape_attr(&src)), format!("alt=\"{}\"", escape_attr(&image.alt))];
            if !image.title.is_empty() {
                attrs.push(format!("title=\"{}\"", escape_attr(&image.title)));
            }
            attrs.extend(style);
            attrs
        }
    };
    format!("<img {} />", attrs.join(" "))
}

/// `value` for a double-quoted attribute.
pub(crate) fn escape_attr(value: &str) -> String {
    value.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::content::{self, Inline, Node};

    /// `text` with the first image changed.
    fn changed(text: &str, change_: ImageChange) -> String {
        let at = text.find("![").into_iter().chain(text.find("<img")).min().unwrap();
        change(&Document::parse(text), at, change_, Sel::caret(0)).unwrap().text
    }

    #[test]
    fn a_size_writes_an_img_tag_and_100_percent_writes_markdown_again() {
        let md = "![map](Trip.assets/map.png)\n";
        let half = changed(md, ImageChange::Size(50));
        assert_eq!(half, "<img src=\"Trip.assets/map.png\" alt=\"map\" style=\"zoom:50%;\" />\n");
        assert_eq!(changed(&half, ImageChange::Size(100)), md);
    }

    #[test]
    fn a_path_with_spaces_and_a_title_survive_the_round_trip() {
        let md = "a ![my \"map\"](My Page.assets/photo 1.png \"A & B\") b\n";
        let half = changed(md, ImageChange::Size(33));
        assert_eq!(
            half,
            "a <img src=\"My Page.assets/photo 1.png\" alt=\"my &quot;map&quot;\" title=\"A &amp; B\" style=\"zoom:33%;\" /> b\n"
        );
        let doc = Document::parse(&half);
        let image = image_at(&doc, 2).unwrap();
        assert_eq!((image.alt.as_str(), image.title.as_str()), ("my \"map\"", "A & B"));
        assert_eq!(image.percent(), Some(33));
        assert_eq!(changed(&half, ImageChange::Size(100)), "a ![my \"map\"](My Page.assets/photo 1.png \"A & B\") b\n");
    }

    #[test]
    fn the_border_is_toggled_beside_the_size() {
        let half = changed("![](a.png)\n", ImageChange::Size(50));
        let framed = changed(&half, ImageChange::Border(true));
        assert_eq!(framed, "<img src=\"a.png\" alt=\"\" style=\"zoom:50%; border:1px solid black;\" />\n");
        let image = image_at(&Document::parse(&framed), 0).unwrap();
        assert!(image.border);
        assert_eq!(image.zoom, Some(0.5));
        // 100% keeps the tag for the border; without it, Markdown again.
        let full = changed(&framed, ImageChange::Size(100));
        assert_eq!(full, "<img src=\"a.png\" alt=\"\" style=\"border:1px solid black;\" />\n");
        assert_eq!(changed(&full, ImageChange::Border(false)), "![](a.png)\n");
        assert_eq!(changed(&framed, ImageChange::Border(false)), half);
    }

    #[test]
    fn a_tag_keeps_its_other_attributes_and_styles_and_drops_its_width() {
        let tag = "x <img class=\"c\" src=\"a.png\" width=\"300\" height=\"200\" style=\"float:right\"> y\n";
        assert_eq!(image_at(&Document::parse(tag), 2).unwrap().percent(), None);
        assert_eq!(
            changed(tag, ImageChange::Size(50)),
            "x <img class=\"c\" src=\"a.png\" style=\"zoom:50%; float:right;\" /> y\n"
        );
        // A border keeps the width.
        assert_eq!(
            changed(tag, ImageChange::Border(true)),
            "x <img class=\"c\" src=\"a.png\" width=\"300\" height=\"200\" style=\"border:1px solid black; float:right;\" /> y\n"
        );
    }

    /// The text shown in bold, and the images, anywhere in the page.
    fn shown(text: &str) -> (Vec<String>, usize) {
        fn walk(nodes: &[Node], bold: &mut Vec<String>, images: &mut usize) {
            for node in nodes {
                match node {
                    Node::Paragraph(inlines) | Node::Heading(_, inlines) | Node::Html(inlines) => {
                        for i in inlines {
                            match i {
                                Inline::Text { text, style, .. } if style.bold => bold.push(text.clone()),
                                Inline::Image { .. } => *images += 1,
                                _ => {}
                            }
                        }
                    }
                    Node::Quote(inner) => walk(inner, bold, images),
                    _ => {}
                }
            }
        }
        let doc = Document::parse(text);
        let (mut bold, mut images) = (Vec::new(), 0);
        for i in 0..doc.blocks.len() {
            walk(&content::nodes(&doc, doc.block_events(i)), &mut bold, &mut images);
        }
        (bold, images)
    }

    #[test]
    fn the_lines_after_a_new_tag_stay_markdown() {
        for (md, expected) in [
            ("![a](a.png)\n**Caption**\n", "<img src=\"a.png\" alt=\"a\" style=\"zoom:50%;\" />\n\n**Caption**\n"),
            (
                "![a](a.png)\r\n**Caption**\r\n",
                "<img src=\"a.png\" alt=\"a\" style=\"zoom:50%;\" />\r\n\r\n**Caption**\r\n",
            ),
            (
                "> ![a](a.png)\n> **Caption**\n",
                "> <img src=\"a.png\" alt=\"a\" style=\"zoom:50%;\" />\n>\n> **Caption**\n",
            ),
            (
                "- ![a](a.png)\n  **Caption**\n",
                "- <img src=\"a.png\" alt=\"a\" style=\"zoom:50%;\" />\n\n  **Caption**\n",
            ),
        ] {
            let out = changed(md, ImageChange::Size(50));
            assert_eq!(out, expected);
            assert_eq!(shown(&out), (vec!["Caption".to_string()], 1), "{out:?}");
        }
    }

    #[test]
    fn no_line_is_added_where_the_tag_starts_no_html_block() {
        assert_eq!(
            changed("text\n![a](a.png)\nmore\n", ImageChange::Size(50)),
            "text\n<img src=\"a.png\" alt=\"a\" style=\"zoom:50%;\" />\nmore\n"
        );
        assert_eq!(
            changed("- ![](a.png)\n- b\n", ImageChange::Size(50)),
            "- <img src=\"a.png\" alt=\"\" style=\"zoom:50%;\" />\n- b\n"
        );
    }

    #[test]
    fn a_tag_among_other_html_stays_a_tag() {
        let md = "<div>\n<img src=\"a.png\" style=\"zoom:50%;\" />\n</div>\n";
        assert_eq!(changed(md, ImageChange::Size(100)), "<div>\n<img src=\"a.png\" />\n</div>\n");
    }

    #[test]
    fn the_selection_after_the_image_moves_with_the_text() {
        let text = "![](a.png) end\n";
        let out = change(&Document::parse(text), 0, ImageChange::Size(50), Sel::caret(text.find("end").unwrap()));
        let out = out.unwrap();
        assert_eq!(out.sel, Sel::caret(out.text.find("end").unwrap()));
    }

    #[test]
    fn there_is_no_image_elsewhere() {
        let doc = Document::parse("text\n");
        assert_eq!(image_at(&doc, 0), None);
        assert_eq!(change(&doc, 0, ImageChange::Border(true), Sel::caret(0)), None);
    }
}
