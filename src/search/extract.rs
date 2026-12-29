//! Searchable text of a file by extension: Markdown/plain text directly, PDF,
//! and the current-format Office documents (docx/xlsx/pptx). Any other
//! extension, and any file that fails to parse, yields "" rather than an
//! error, so one bad file only costs its own content.

use quick_xml::Reader;
use quick_xml::events::Event;
use quick_xml::name::QName;
use std::borrow::Cow;
use std::io::Read;
use std::path::Path;

// Keeps one pathological file (e.g. a huge PDF) from blowing up the index.
pub const MAX_CONTENT_CHARS: usize = 2_000_000;

pub fn extract_text(path: &Path) -> String {
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let text = match ext.as_str() {
        "md" | "markdown" | "txt" => read_text(path),
        "pdf" => read_pdf(path),
        "docx" => read_ooxml(
            path,
            |name| name == "word/document.xml" || name.starts_with("word/header") || name.starts_with("word/footer"),
            &["w:t"],
            &["w:p", "w:tab", "w:br"],
        ),
        "xlsx" => read_ooxml(
            path,
            |name| {
                name == "xl/sharedStrings.xml"
                    || name == "xl/workbook.xml"
                    || (name.starts_with("xl/worksheets/") && name.ends_with(".xml"))
            },
            &["t", "v"],
            &["si", "c", "row", "sheet"],
        ),
        "pptx" => read_ooxml(
            path,
            |name| {
                (name.starts_with("ppt/slides/slide") || name.starts_with("ppt/notesSlides/")) && name.ends_with(".xml")
            },
            &["a:t"],
            &["a:p"],
        ),
        _ => String::new(),
    };
    truncate_chars(text, MAX_CONTENT_CHARS)
}

pub fn truncate_chars(s: String, max: usize) -> String {
    match s.char_indices().nth(max) {
        Some((i, _)) => s[..i].to_string(),
        None => s,
    }
}

/// A text file without its byte-order mark.
fn read_text(path: &Path) -> String {
    let Ok(bytes) = std::fs::read(path) else { return String::new() };
    let text = String::from_utf8_lossy(&bytes);
    text.strip_prefix('\u{feff}').unwrap_or(&text).to_string()
}

fn read_pdf(path: &Path) -> String {
    let Ok(bytes) = std::fs::read(path) else { return String::new() };
    // The PDF parser panics on some malformed files; a panic costs only this file.
    std::panic::catch_unwind(move || pdf_text(&bytes)).unwrap_or_default()
}

fn pdf_text(bytes: &[u8]) -> String {
    let Ok(doc) = lopdf::Document::load_mem(bytes) else { return String::new() };
    let mut text = String::new();
    let mut remaining = MAX_CONTENT_CHARS;
    for page in doc.page_iter() {
        let Ok(chunks) = doc.extract_page_text_chunks(page) else { continue };
        for chunk in chunks.into_iter().flatten() {
            for c in chunk.chars().chain(['\n']).take(remaining) {
                // Missing glyphs separate surrounding words without being indexed.
                text.push(if c == char::REPLACEMENT_CHARACTER { ' ' } else { c });
                remaining -= 1;
            }
            if remaining == 0 {
                return text;
            }
        }
    }
    text
}

/// Text of the parts of an Office Open XML package: the content of the
/// `text_elements`, with a line break after each of the `break_elements`.
fn read_ooxml(path: &Path, wanted: impl Fn(&str) -> bool, text_elements: &[&str], break_elements: &[&str]) -> String {
    let Ok(file) = std::fs::File::open(path) else { return String::new() };
    let Ok(mut archive) = zip::ZipArchive::new(file) else { return String::new() };
    let mut names: Vec<String> = archive.file_names().flatten().filter(|n| wanted(n)).map(Cow::into_owned).collect();
    // slide2 before slide10.
    names.sort_by_key(|n| {
        let digits: String = n.chars().filter(char::is_ascii_digit).collect();
        let rest: String = n.chars().filter(|c| !c.is_ascii_digit()).collect();
        (rest, digits.parse::<u64>().unwrap_or(0))
    });
    let mut out = String::new();
    for name in names {
        let mut xml = String::new();
        let Ok(mut entry) = archive.by_name(&name) else { continue };
        if entry.read_to_string(&mut xml).is_err() {
            continue;
        }
        collect_xml_text(&xml, text_elements, break_elements, &mut out);
        out.push('\n');
        if out.len() > MAX_CONTENT_CHARS * 4 {
            break;
        }
    }
    out
}

fn collect_xml_text(xml: &str, text_elements: &[&str], break_elements: &[&str], out: &mut String) {
    let mut reader = Reader::from_str(xml);
    let mut depth_in_text = 0usize;
    let is_one_of = |names: &[&str], name: QName| names.contains(&name.as_ref());
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) if is_one_of(text_elements, e.name()) => depth_in_text += 1,
            Ok(Event::End(e)) => {
                if is_one_of(text_elements, e.name()) {
                    depth_in_text = depth_in_text.saturating_sub(1);
                    if !out.ends_with([' ', '\n']) {
                        out.push(' ');
                    }
                }
                if is_one_of(break_elements, e.name()) && !out.ends_with('\n') {
                    out.push('\n');
                }
            }
            Ok(Event::Empty(e)) if is_one_of(break_elements, e.name()) && !out.ends_with('\n') => out.push('\n'),
            Ok(Event::Text(t)) if depth_in_text > 0 => {
                out.push_str(&crate::xml::unescape(&t));
            }
            Ok(Event::GeneralRef(r)) if depth_in_text > 0 => {
                out.push_str(&crate::xml::unescape(&format!("&{};", &*r)));
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;

    /// A minimal Office Open XML package holding the given parts.
    pub fn write_zip(path: &Path, parts: &[(&str, &str)]) {
        let file = std::fs::File::create(path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        for (name, content) in parts {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(content.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }

    /// A two-font PDF. One font has a partial two-byte ToUnicode map.
    pub(in crate::search) fn write_pdf(path: &Path, mapped: bool) {
        use lopdf::{Document, Object, Stream, dictionary};

        let mut doc = Document::with_version("1.7");
        let cmap = doc.add_object(Stream::new(
            dictionary! {},
            br#"/CIDInit /ProcSet findresource begin
12 dict begin
begincmap
/CIDSystemInfo << /Registry (Test) /Ordering (UCS) /Supplement 0 >> def
/CMapName /Test-UCS def
/CMapType 2 def
1 begincodespacerange
<0000> <FFFF>
endcodespacerange
4 beginbfchar
<0001> <6771>
<0002> <4EAC>
<0003> <7A7A>
<0004> <6E2F>
endbfchar
endcmap
CMapName currentdict /CMap defineresource pop
end
end
"#
            .to_vec(),
        ));
        let mut font = dictionary! { "Type" => "Font", "Subtype" => "Type0", "Encoding" => "Identity-H" };
        if mapped {
            font.set("ToUnicode", cmap);
        }
        let fonts = dictionary! {
            "Mapped" => doc.add_object(font),
            "Unmapped" => doc.add_object(dictionary! {
                "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding"
            }),
        };
        let contents = doc.add_object(Stream::new(
            dictionary! {},
            b"BT /Mapped 12 Tf [<00010002DEAD> <00030004>] TJ /Unmapped 12 Tf (undecodable) Tj ET".to_vec(),
        ));
        let pages = doc.new_object_id();
        let page = doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages,
            "Resources" => dictionary! { "Font" => fonts },
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
            "Contents" => contents,
        });
        doc.objects.insert(
            pages,
            Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1 }),
        );
        let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
        doc.trailer.set("Root", catalog);
        doc.save(path).unwrap();
    }

    #[test]
    fn pdf_decodes_mapped_text_after_an_unknown_two_byte_code() {
        let dir = tempfile::tempdir().unwrap();
        let pdf = dir.path().join("map.pdf");
        write_pdf(&pdf, true);
        assert_eq!(extract_text(&pdf).trim(), "東京 空港");
    }

    #[test]
    fn extracts_office_documents() {
        let dir = tempfile::tempdir().unwrap();
        let docx = dir.path().join("a.docx");
        write_zip(
            &docx,
            &[(
                "word/document.xml",
                "<w:document><w:body><w:p><w:r><w:t>Hello</w:t></w:r><w:r><w:t>日本語&amp;</w:t></w:r></w:p><w:p><w:r><w:t>Next</w:t></w:r></w:p></w:body></w:document>",
            )],
        );
        let text = extract_text(&docx);
        assert!(text.contains("Hello") && text.contains("日本語&") && text.contains("Next"), "{text}");

        let xlsx = dir.path().join("b.xlsx");
        write_zip(
            &xlsx,
            &[
                ("xl/sharedStrings.xml", "<sst><si><t>Budget</t></si></sst>"),
                (
                    "xl/worksheets/sheet1.xml",
                    "<worksheet><sheetData><row><c><v>42</v></c></row></sheetData></worksheet>",
                ),
            ],
        );
        let text = extract_text(&xlsx);
        assert!(text.contains("Budget") && text.contains("42"), "{text}");

        let pptx = dir.path().join("c.pptx");
        write_zip(&pptx, &[("ppt/slides/slide1.xml", "<p:sld><a:p><a:r><a:t>Slide text</a:t></a:r></a:p></p:sld>")]);
        assert!(extract_text(&pptx).contains("Slide text"));
    }

    #[test]
    fn broken_files_yield_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let bad = dir.path().join("bad.pdf");
        std::fs::write(&bad, b"not a pdf").unwrap();
        assert_eq!(extract_text(&bad), "");
        let bad = dir.path().join("bad.docx");
        std::fs::write(&bad, b"not a zip").unwrap();
        assert_eq!(extract_text(&bad), "");
        let other = dir.path().join("x.bin");
        std::fs::write(&other, b"abc").unwrap();
        assert_eq!(extract_text(&other), "");
    }

    #[test]
    fn markdown_without_bom() {
        let dir = tempfile::tempdir().unwrap();
        let md = dir.path().join("a.md");
        std::fs::write(&md, "\u{feff}# Title").unwrap();
        assert_eq!(extract_text(&md), "# Title");
    }
}
