//! An open page: its text, the active region (the block with the cursor), the
//! selection and the undo history.
//!
//! The text is the truth. A paragraph, heading, list item, quote or table
//! cell is edited in its rendered form (`Live`): what it shows is derived
//! from the text and the cursor, and every edit of the shown text becomes an
//! edit of the source, after which the page is parsed again. Code-like
//! blocks show their source in a text editor (`Content`), whose edits are
//! spliced back the same way. Rules that change more (Enter, joining blocks,
//! formatting) return a new text and selection, after which the region is
//! derived anew.
//!
//! An undetermined marker is left out of the parse until the element is
//! determined.
//!
//! `Page::apply` (the editing rules) and leaving a block typed in tidy the
//! blank lines of lists (`lists::tidy`), mapping offsets through its `Shift`;
//! `set_text`, for find and replace and the source mode, is a plain
//! replacement.

use crate::markdown::blanks::{self, BlankLine};
use crate::markdown::edit::{self, CodeBody, Edited, Pending, Sel};
use crate::markdown::fragment;
use crate::markdown::history::{AssetRename, History, Snapshot};
use crate::markdown::lists::{self, Shift};
use crate::markdown::live::{self, Display};
use crate::markdown::page::PageText;
use crate::markdown::parse::{ContainerKind, prefix_len};
use crate::markdown::table::{self, CellRange, Table};
use crate::markdown::{BlockKind, Document};
use iced::widget::text_editor::{Action, Content, Cursor, Edit, Motion, Position};
use std::cell::OnceCell;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};
use unicode_segmentation::UnicodeSegmentation;

/// The table being edited, cell by cell, while the cursor is in it.
#[derive(Debug, Clone)]
pub struct TableState {
    pub table: Table,
    /// The cell being edited.
    pub cell: (usize, usize),
    /// A rectangle of selected cells.
    pub range: Option<CellRange>,
    /// The cursor and selection in the cell's Markdown.
    pub cell_sel: Sel,
}

/// A block (or table cell) edited in its rendered form.
#[derive(Debug, Clone, Default)]
pub struct Live {
    pub display: Display,
    /// The selection in the shown text.
    pub sel: Sel,
}

/// How the active region is edited.
pub enum Mode {
    /// In its rendered form: a paragraph, heading, list item or quote, or a
    /// new paragraph.
    Live(Live),
    /// A table, cell by cell, the cell in its rendered form.
    Table(TableState, Live),
    /// A code block, as its code (without the fences) in a text editor.
    Code(CodeBody, Content),
    /// Another code-like block (math, HTML, front matter...), as its source
    /// in a text editor.
    Source(CodeBody, Content),
}

pub struct Active {
    /// Its bytes in the page text.
    pub region: Range<usize>,
    /// The kind of the region.
    pub kind: BlockKind,
    pub mode: Mode,
}

impl Active {
    /// What it shows, when it is edited in its rendered form (a table: its cell).
    pub fn live(&self) -> Option<&Live> {
        match &self.mode {
            Mode::Live(live) | Mode::Table(_, live) => Some(live),
            Mode::Code(..) | Mode::Source(..) => None,
        }
    }

    /// The table, when it is one.
    pub fn table(&self) -> Option<&TableState> {
        match &self.mode {
            Mode::Table(state, _) => Some(state),
            _ => None,
        }
    }

    pub fn table_mut(&mut self) -> Option<&mut TableState> {
        match &mut self.mode {
            Mode::Table(state, _) => Some(state),
            _ => None,
        }
    }

    /// The code block's code, when it is one.
    pub fn code(&self) -> Option<&CodeBody> {
        match &self.mode {
            Mode::Code(code, _) => Some(code),
            _ => None,
        }
    }

    /// The text editor, when the region is edited as code or source.
    /// The lines a math or HTML block's source editor shows.
    pub fn source_body(&self) -> Option<&CodeBody> {
        match &self.mode {
            Mode::Source(body, _) => Some(body),
            _ => None,
        }
    }

    pub fn content(&self) -> Option<&Content> {
        match &self.mode {
            Mode::Code(_, content) | Mode::Source(_, content) => Some(content),
            Mode::Live(_) | Mode::Table(..) => None,
        }
    }
}

/// The Markdown of the table at `start` in `doc`, with the prefixes of the
/// containers it is in (a quote's `>`, a list item's indentation) on its lines.
fn table_source(table: &Table, doc: &Document, start: usize) -> String {
    let kinds = doc.blocks.iter().position(|b| b.range.start == start).map(|b| doc.outer_kinds(b)).unwrap_or_default();
    let prefix = edit::container_prefix(&kinds, false);
    table.to_markdown().split('\n').map(|line| format!("{prefix}{line}")).collect::<Vec<_>>().join("\n")
}

/// `source` without the prefixes of the containers `kinds` on its lines.
fn without_prefixes(source: &str, kinds: &[ContainerKind]) -> String {
    source.split('\n').map(|line| &line[prefix_len(line, kinds.iter().copied())..]).collect::<Vec<_>>().join("\n")
}

/// Typed text as a table cell stores it: line breaks as `<br>`, `|` escaped.
fn cell_text(text: &str) -> String {
    text.replace('\n', "<br>").replace('|', "\\|")
}

/// The source after replacing the shown range `shown` of `display` (or
/// inserting at the source offset `cursor` when it is empty) with `insert`,
/// its lines in the containers `kinds`; and the cursor after it.
fn replace_shown(
    source: &str,
    display: &Display,
    shown: Range<usize>,
    cursor: usize,
    insert: &str,
    kinds: &[ContainerKind],
) -> (String, usize) {
    let mut out = source.to_string();
    let at = if shown.is_empty() {
        cursor.min(out.len())
    } else {
        let deletions = display.deletion(shown);
        let at = deletions.first().map_or(cursor, |d| d.start);
        for d in deletions.iter().rev() {
            out.replace_range(d.clone(), "");
        }
        at
    };
    let followed = !out[at..].split('\n').next().unwrap_or_default().trim().is_empty();
    let insert = fragment::prefixed(insert, kinds, followed);
    out.insert_str(at, &insert);
    (out, at + insert.len())
}

/// The kind of a piece of source parsed on its own.
pub fn own_kind(source: &str) -> BlockKind {
    Document::parse(source).blocks.first().map_or(BlockKind::Paragraph, |b| b.kind.clone())
}

/// The byte offset of a text editor position in its text.
pub fn offset_of(text: &str, p: Position) -> usize {
    let mut offset = 0;
    for (i, line) in text.split('\n').enumerate() {
        if i == p.line {
            return offset + p.column.min(line.len());
        }
        offset += line.len() + 1;
    }
    text.len()
}

/// The text editor position of a byte offset of its text.
pub fn position_of(text: &str, offset: usize) -> Position {
    let offset = offset.min(text.len());
    let line = text[..offset].matches('\n').count();
    let start = text[..offset].rfind('\n').map_or(0, |i| i + 1);
    Position { line, column: offset - start }
}

/// The selection of a text editor's content, as offsets in its text.
pub fn content_sel(content: &Content, text: &str) -> Sel {
    let c = content.cursor();
    let head = offset_of(text, c.position);
    let anchor = c.selection.map_or(head, |p| offset_of(text, p));
    Sel { anchor, head }
}

/// Puts the cursor (and selection) of a text editor at `sel` in its `text`.
pub fn move_content(content: &mut Content, text: &str, sel: Sel) {
    if sel.is_empty() && content.selection().is_some() {
        // `move_to` keeps a selection; a new content has none.
        *content = Content::with_text(text);
    }
    let position = position_of(text, sel.head);
    let selection = (!sel.is_empty()).then(|| position_of(text, sel.anchor));
    content.move_to(Cursor { position, selection });
}

/// The page's state is changed only through its methods, which keep it
/// consistent: the parse with the text, the active region with both, the
/// history with every change.
pub struct Page {
    path: PathBuf,
    text: String,
    crlf: bool,
    doc: Document,
    blank_lines: OnceCell<Vec<BlankLine>>,
    /// Source lines left by deleting all the text in the active paragraph.
    vacated: Vec<Range<usize>>,
    /// The text as last loaded or saved.
    saved: String,
    /// The file's modification time when it was last loaded or saved.
    modified: Option<SystemTime>,
    /// The cursor and selection in `text`.
    sel: Sel,
    active: Option<Active>,
    /// The active region is a new empty paragraph without source yet.
    pending: Option<Pending>,
    /// A byte of the block being edited the parse leaves out: where a block
    /// marker was typed whose element is not determined yet (it shows as
    /// typed until then).
    tentative: Option<usize>,
    /// The next `place` comes from an edit: a line break typed at the end of
    /// a block's text stays the block's (Shift+Enter at its end).
    hold_break: bool,
    /// Whole blocks selected (anchor, head), while no region is active.
    blocks: Option<(usize, usize)>,
    history: History,
    /// Counts the changes of the text.
    revision: u64,
    /// The text was edited since the lists at the edit were last written in
    /// their form (see `lists::tidy`): typing, or a rule leaving a new empty
    /// paragraph. Leaving the active block tidies them.
    untidy: bool,
    /// Where a block left by `deactivate` was edited: its lists are tidied by
    /// the next `place`, which maps the offset it is given (offsets read from
    /// the view before stay right until then).
    deferred: Option<Range<usize>>,
}

fn modified_time(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

impl Page {
    pub fn open(path: &Path) -> Result<Page, String> {
        let page = PageText::read(path)?;
        let mut p = Page::new(path.to_path_buf(), page.text, page.crlf);
        p.modified = modified_time(path);
        Ok(p)
    }

    pub fn new(path: PathBuf, text: String, crlf: bool) -> Page {
        let doc = Document::parse(&text);
        Page {
            path,
            saved: text.clone(),
            text,
            crlf,
            doc,
            blank_lines: OnceCell::new(),
            vacated: Vec::new(),
            modified: None,
            sel: Sel::default(),
            active: None,
            pending: None,
            tentative: None,
            hold_break: false,
            blocks: None,
            history: History::default(),
            revision: 0,
            untidy: false,
            deferred: None,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// The text parsed into blocks.
    pub fn doc(&self) -> &Document {
        &self.doc
    }

    pub fn blank_lines(&self) -> &[BlankLine] {
        self.blank_lines.get_or_init(|| blanks::rows(&self.doc))
    }

    pub fn shows_blank_line(&self, line: &BlankLine) -> bool {
        !self.vacated.contains(&line.range)
    }

    pub fn blank_line(&self, at: usize) -> Option<&BlankLine> {
        let lines = self.blank_lines();
        lines.binary_search_by_key(&at, |line| line.at).ok().map(|i| &lines[i])
    }

    fn active_blank_line(&self) -> Option<&BlankLine> {
        let pending = self.pending()?;
        self.blank_line(pending.at).filter(|line| line.kinds(&self.doc) == pending.outer)
    }

    /// The cursor and selection in the text.
    pub fn sel(&self) -> Sel {
        self.sel
    }

    /// The region the cursor is in, being edited.
    pub fn active(&self) -> Option<&Active> {
        self.active.as_ref()
    }

    /// The active region is a new empty paragraph without source yet.
    pub fn pending(&self) -> Option<&Pending> {
        self.pending.as_ref()
    }

    /// Whole blocks selected (anchor, head), while no region is active.
    pub fn selected_blocks(&self) -> Option<(usize, usize)> {
        self.blocks
    }

    /// Counts the changes of the text.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn is_dirty(&self) -> bool {
        self.text != self.saved
    }

    pub fn save(&mut self) -> Result<(), String> {
        PageText { text: self.text.clone(), crlf: self.crlf }.write(&self.path)?;
        self.mark_saved();
        Ok(())
    }

    pub(crate) fn save_in(&mut self, doc_dir: &Path) -> Result<(), String> {
        let error = |e| format!("failed to save {}: {e}", self.path.display());
        let path = crate::paths::resolve_inside(&self.path, doc_dir).map_err(error)?;
        let original = std::fs::OpenOptions::new().write(true).open(&path).map_err(error)?;
        let permissions = original.metadata().map_err(error)?.permissions();
        drop(original);
        let text = PageText { text: self.text.clone(), crlf: self.crlf }.encoded_text();
        crate::markdown::page::stage_page(&path, &text, permissions)
            .map_err(error)?
            .persist(&path)
            .map_err(|e| error(e.error))?;
        self.mark_saved();
        Ok(())
    }

    fn mark_saved(&mut self) {
        self.saved = self.text.clone();
        self.modified = modified_time(&self.path);
    }

    /// Takes the file as it is on disk as seen, keeping the text, which is
    /// what is saved next.
    pub fn ignore_disk_change(&mut self) {
        self.modified = modified_time(&self.path);
    }

    /// Whether the file changed on disk since it was loaded or saved.
    pub fn changed_on_disk(&self) -> bool {
        self.path.exists() && modified_time(&self.path) != self.modified
    }

    /// Reads the file again, keeping the cursor about where it was. The
    /// change can be undone.
    pub fn reload(&mut self) -> Result<(), String> {
        let page = PageText::read(&self.path)?;
        self.crlf = page.crlf;
        self.modified = modified_time(&self.path);
        self.saved = page.text.clone();
        if page.text != self.text {
            let at = self.sel.head.min(page.text.len());
            let at = (0..=at).rev().find(|&i| page.text.is_char_boundary(i)).unwrap_or(0);
            self.set_text(page.text, Sel::caret(at));
            self.history.break_typing();
        }
        Ok(())
    }

    /// Follows a rename of the file. If the rename changed the text (the
    /// references to the old names), nothing before it can be undone: that
    /// would bring the old names back into a page whose files are renamed.
    pub fn moved_to(&mut self, path: PathBuf) -> Result<(), String> {
        self.path = path;
        let before = self.text.clone();
        let result = self.reload();
        if self.text != before {
            self.history.clear();
        }
        result
    }

    /// Parses the text again - in part, around where it changed, when that
    /// gives the same (`Document::reparse`).
    fn reparse(&mut self) {
        self.doc = std::mem::take(&mut self.doc).reparse(&self.text, self.tentative);
        self.blank_lines.take();
        self.revision += 1;
    }

    /// `reparse`, with `doc` the parse of the text (no marker left out).
    fn parsed(&mut self, doc: Document) {
        debug_assert!(doc.text == self.text && self.tentative.is_none());
        self.doc = doc;
        self.blank_lines.take();
        self.revision += 1;
    }

    /// Parses the text after an edit of the live region (the cursor at
    /// `cursor`, `typed` inserted where the block's text or a line of it
    /// starts at `segment`, the block `before` it was), leaving out a marker
    /// whose element is not determined yet.
    fn settle(&mut self, cursor: usize, segment: usize, before: &live::Shape, typed: &str) {
        self.tentative = None;
        self.reparse();
        self.tentative = live::undetermined(&self.doc, cursor, segment, before, typed);
        if self.tentative.is_some() {
            self.reparse();
        }
    }

    /// What the block being edited is (a new paragraph: a paragraph in its containers).
    fn shape(&self) -> live::Shape {
        if let Some(p) = &self.pending {
            return live::Shape::new(&BlockKind::Paragraph, p.outer.clone());
        }
        match self.active.as_ref().and_then(|a| self.doc.blocks.iter().position(|b| b.range.start == a.region.start)) {
            Some(b) => live::Shape::of(&self.doc, b),
            None => live::Shape::new(&BlockKind::Paragraph, Vec::new()),
        }
    }

    /// Where the text typed at the cursor starts the live block's text or a
    /// line of it: the block's content start on its first line, else the
    /// line's start after the prefixes of its containers.
    fn segment(&self) -> usize {
        let head = self.sel.range().start;
        let Some(live) = self.live() else { return head };
        let content = live.display.content.start;
        let line = edit::line_range(&self.text, head);
        if line.start <= content && content <= line.end {
            return content.min(head);
        }
        let block =
            self.active.as_ref().and_then(|a| self.doc.blocks.iter().position(|b| b.range.start == a.region.start));
        let kinds = block.map_or(Vec::new(), |b| self.doc.outer_kinds(b));
        line.start + crate::markdown::parse::prefix_len(&self.text[line], kinds)
    }

    /// The source of the active region.
    #[cfg(test)]
    pub fn region_text(&self) -> Option<&str> {
        self.active.as_ref().map(|a| &self.text[a.region.clone()])
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot { text: self.text.clone(), sel: self.sel }
    }

    /// Puts the cursor (and selection) at `sel`, making the block there the
    /// active region.
    pub fn place(&mut self, sel: Sel) {
        self.blocks = None;
        let len = self.text.len();
        let clamp = |o: usize| {
            let o = o.min(len);
            (0..=o).rev().find(|&i| self.text.is_char_boundary(i)).unwrap_or(0)
        };
        let sel = Sel { anchor: clamp(sel.anchor), head: clamp(sel.head) };
        let hold_break = std::mem::take(&mut self.hold_break);
        // An undetermined marker stays so only while its block is edited.
        if let Some(m) = self.tentative
            && !edit::region_at(&self.doc, sel.head).is_some_and(|r| r.start <= m && m < r.end)
        {
            self.tentative = None;
            self.reparse();
        }
        if let Some(a) = &mut self.active
            && self.pending.is_none()
            && a.region.contains(&sel.head).then_some(()).or((sel.head == a.region.end).then_some(())).is_some()
            && a.region.start <= sel.anchor
            && sel.anchor <= a.region.end
        {
            match &mut a.mode {
                // A table is entered anew, at the cell there.
                Mode::Table(..) => {}
                Mode::Live(_) => {
                    self.sel = sel;
                    self.refresh_live();
                    self.snap_to_shown();
                    return;
                }
                Mode::Code(code, content) => {
                    let local = Sel { anchor: code.to_body(sel.anchor), head: code.to_body(sel.head) };
                    move_content(content, code.text(), local);
                    self.sel = Sel { anchor: code.to_page(local.anchor), head: code.to_page(local.head) };
                    return;
                }
                Mode::Source(body, content) => {
                    let local = Sel { anchor: body.to_body(sel.anchor), head: body.to_body(sel.head) };
                    move_content(content, body.text(), local);
                    self.sel = Sel { anchor: body.to_page(local.anchor), head: body.to_page(local.head) };
                    return;
                }
            }
        }
        let shift = self.leave();
        let sel = Sel { anchor: shift.map(sel.anchor), head: shift.map(sel.head) };
        let head = sel.head;
        let line_break = hold_break.then(|| self.with_break(head)).flatten();
        if line_break.is_none()
            && sel.is_empty()
            && let Some(blank) = self.blank_line(head)
        {
            let pending =
                Pending { at: head, prefix: String::new(), suffix: String::new(), outer: blank.kinds(&self.doc) };
            self.start_pending(pending);
            return;
        }
        let region = edit::region_at(&self.doc, head).or(line_break);
        match region {
            Some(region) => {
                // Each mode makes only what it uses: a text editor shapes its
                // whole text when it is made.
                let source = &self.text[region.clone()];
                let kind = own_kind(source);
                let block = self.doc.blocks.iter().position(|b| b.range.start == region.start);
                // A table in a quote is the quote's source on its own.
                let in_table = block.is_some_and(|b| self.doc.blocks[b].kind == BlockKind::Table);
                let kinds = block.map(|b| self.doc.outer_kinds(b)).unwrap_or_default();
                if (in_table || kind == BlockKind::Table)
                    && let Some(t) = Table::parse(&without_prefixes(source, &kinds))
                {
                    let cell = table::cell_at_offset(source, head - region.start);
                    let cell = (cell.0.min(t.rows.len() - 1), cell.1.min(t.columns() - 1));
                    // The cursor (a selection within the cell) where it is in the source.
                    let raw = &t.rows[cell.0][cell.1];
                    let start = region.start + table::cell_offset(source, cell);
                    let local =
                        |o: usize| Some(o.checked_sub(start)?.min(raw.len())).filter(|&i| raw.is_char_boundary(i));
                    let same_cell = table::cell_at_offset(source, sel.anchor.saturating_sub(region.start)) == cell;
                    let h = local(head).unwrap_or(0);
                    let a = if same_cell { local(sel.anchor).unwrap_or(h) } else { h };
                    let state = TableState { table: t, cell, range: None, cell_sel: Sel { anchor: a, head: h } };
                    let mode = Mode::Table(state, Live::default());
                    self.active = Some(Active { region, kind: BlockKind::Table, mode });
                    self.sync_cell_sel();
                } else if let Some(b) = block.filter(|&b| live::editable(&self.doc, b)) {
                    let kind = self.doc.blocks[b].kind.clone();
                    self.active = Some(Active { region: region.clone(), kind, mode: Mode::Live(Live::default()) });
                    let within = |o: usize| o.clamp(region.start, region.end);
                    self.sel = Sel { anchor: within(sel.anchor), head: within(sel.head) };
                    self.refresh_live();
                    self.snap_to_shown();
                } else if let Some((b, code)) = block.and_then(|b| Some((b, CodeBody::of(&self.text, &self.doc, b)?))) {
                    // A code block: its code, without the fences.
                    let local = Sel { anchor: code.to_body(sel.anchor), head: code.to_body(sel.head) };
                    let mut content = Content::with_text(code.text());
                    move_content(&mut content, code.text(), local);
                    self.sel = Sel { anchor: code.to_page(local.anchor), head: code.to_page(local.head) };
                    let kind = self.doc.blocks[b].kind.clone();
                    self.active = Some(Active { region, kind, mode: Mode::Code(code, content) });
                } else {
                    // Another code-like block: its source.
                    let body = CodeBody::source(&self.text, region.clone(), kinds);
                    let local = Sel { anchor: body.to_body(sel.anchor), head: body.to_body(sel.head) };
                    let mut content = Content::with_text(body.text());
                    move_content(&mut content, body.text(), local);
                    self.sel = Sel { anchor: body.to_page(local.anchor), head: body.to_page(local.head) };
                    self.active = Some(Active { region, kind, mode: Mode::Source(body, content) });
                }
            }
            None => self.start_pending(edit::gap_pending(&self.text, &self.doc, head, None)),
        }
    }

    /// The region of the block rendered text ends right before `head` with a
    /// line break: the cursor on a new line of it (after Shift+Enter at its end).
    fn with_break(&self, head: usize) -> Option<Range<usize>> {
        let b = self.doc.blocks.iter().rposition(|b| b.range.end < head)?;
        let start = self.doc.blocks[b].range.start;
        let gap = &self.text[self.doc.blocks[b].range.end..head];
        let (before, after) = gap.split_once('\n')?;
        let one_break = before.trim_matches([' ', '\t']).is_empty()
            && after.chars().all(|c| matches!(c, ' ' | '\t' | '>'))
            && (after.is_empty() || !self.doc.blocks[b].outer.is_empty());
        (one_break && live::editable(&self.doc, b)).then_some(start..head)
    }

    /// Makes the active region a new empty paragraph.
    fn start_pending(&mut self, pending: Pending) {
        let at = pending.at;
        self.active = Some(Active {
            region: at..at,
            kind: BlockKind::Paragraph,
            mode: Mode::Live(Live { display: Display::empty(at), sel: Sel::default() }),
        });
        self.pending = Some(pending);
        self.sel = Sel::caret(at);
    }

    /// Moves an empty new paragraph in a quote or list item out of it.
    pub fn leave_pending_container(&mut self) {
        let Some(p) = &self.pending else { return };
        if p.outer.is_empty() {
            return;
        }
        let left = edit::gap_pending(&self.text, &self.doc, p.at, Some(p.outer.len() - 1));
        self.active = None;
        self.start_pending(left);
    }

    /// What the live region shows, after the text or the cursor changed.
    pub(super) fn refresh_live(&mut self) {
        self.refresh_live_at(self.sel.head);
    }

    fn refresh_live_at(&mut self, reveal_at: usize) {
        let Some(a) = &mut self.active else { return };
        let (live, cell) = match &mut a.mode {
            Mode::Live(live) => (live, None),
            Mode::Table(state, live) => (live, Some(&*state)),
            Mode::Code(..) | Mode::Source(..) => return,
        };
        let (display, sel) = if let Some(state) = cell {
            let raw = &state.table.rows[state.cell.0][state.cell.1];
            let reveal = if reveal_at == usize::MAX { usize::MAX - 1 } else { state.cell_sel.head.min(raw.len()) };
            (Display::for_cell(raw, reveal), state.cell_sel)
        } else if self.pending.is_some() || a.region.is_empty() {
            (Display::empty(a.region.start), self.sel)
        } else {
            let Some(block) = self.doc.blocks.iter().position(|b| b.range.start == a.region.start) else { return };
            (Display::new(&self.doc, self.doc.block_events(block), a.region.clone(), reveal_at), self.sel)
        };
        live.sel = Sel { anchor: display.to_shown(sel.anchor), head: display.to_shown(sel.head) };
        live.display = display;
    }

    /// The page selection of the cell selection, and what the cell shows.
    fn sync_cell_sel(&mut self) {
        let Some(a) = &self.active else { return };
        let Some(state) = a.table() else { return };
        let base = a.region.start + table::cell_offset(&self.text[a.region.clone()], state.cell);
        self.sel = Sel { anchor: base + state.cell_sel.anchor, head: base + state.cell_sel.head };
        self.refresh_live();
    }

    /// The selection the live region's motions work on: the page's, or the
    /// cell's in its Markdown.
    pub fn live_sel(&self) -> Sel {
        match self.active.as_ref().and_then(Active::table) {
            Some(state) => state.cell_sel,
            None => self.sel,
        }
    }

    fn set_live_sel(&mut self, sel: Sel) {
        if let Some(state) = self.active.as_mut().and_then(Active::table_mut) {
            state.cell_sel = sel;
            self.sync_cell_sel();
        } else {
            self.sel = sel;
            self.refresh_live();
        }
    }

    fn live(&self) -> Option<&Live> {
        self.active.as_ref()?.live()
    }

    /// Something to compare before and after a motion: whether the cursor moved.
    pub fn cursor_token(&self) -> Option<(usize, usize, usize, usize)> {
        let a = self.active.as_ref()?;
        Some(match a.content() {
            Some(content) => {
                let c = content.cursor();
                let s = c.selection.unwrap_or(c.position);
                (c.position.line, c.position.column, s.line, s.column)
            }
            None => {
                let s = self.live_sel();
                (s.anchor, s.head, 0, 0)
            }
        })
    }

    /// Whether the cursor is at the start (end) of the active region, with nothing selected.
    pub fn at_edge(&self, right: bool) -> bool {
        let Some(a) = &self.active else { return true };
        match &a.mode {
            Mode::Live(l) | Mode::Table(_, l) => {
                l.sel.is_empty() && if right { l.sel.head >= l.display.text.len() } else { l.sel.head == 0 }
            }
            Mode::Code(_, content) | Mode::Source(_, content) => {
                let c = content.cursor();
                let text = content.text();
                let at = offset_of(&text, c.position);
                c.selection.is_none() && if right { at >= text.len() } else { at == 0 }
            }
        }
    }

    /// The selection the editing rules (Enter, Backspace at the start...)
    /// work with: at the start of what a block shows, its content's start in
    /// the source (after its block syntax, before any inline Markdown).
    pub fn rule_sel(&self) -> Sel {
        if let Some(a) = &self.active
            && let Mode::Live(l) = &a.mode
            && l.sel.is_empty()
            && l.sel.head == 0
        {
            return Sel::caret(l.display.content.start);
        }
        self.sel
    }

    /// A text editor action on the live region.
    fn live_action(&mut self, action: Action) {
        match action {
            Action::Edit(Edit::Insert(c)) => self.live_insert(&c.to_string(), Some(c)),
            Action::Edit(Edit::Paste(s)) => self.live_insert(&s, None),
            Action::Edit(Edit::Enter) => self.live_insert("\n", None),
            Action::Edit(Edit::Backspace) => self.live_delete(false),
            Action::Edit(Edit::Delete) => self.live_delete(true),
            Action::Move(m) => self.live_motion(m, false),
            Action::Select(m) => self.live_motion(m, true),
            Action::SelectAll | Action::SelectLine => self.live_select_shown(None),
            Action::SelectWord => {
                let head = self.live().map_or(0, |l| l.sel.head);
                self.live_select_word(head);
            }
            _ => {}
        }
    }

    /// Pastes Markdown with block elements in it into the rendered block
    /// being edited, as blocks of their own (see `fragment::paste_blocks`);
    /// false when it goes in at the cursor like other text.
    pub fn paste_blocks(&mut self, markdown: &str) -> bool {
        let Some(Active { mode: Mode::Live(live), region, .. }) = &self.active else { return false };
        if self.pending.is_some() {
            return false;
        }
        // The selection goes first.
        let (text, at) = if live.sel.is_empty() {
            (self.text.clone(), self.sel.head)
        } else {
            replace_shown(&self.text, &live.display, live.sel.range(), self.sel.head, "", &[])
        };
        let parsed;
        let doc = if text == self.text {
            &self.doc
        } else {
            parsed = Document::parse(&text);
            &parsed
        };
        let Some(block) = doc.blocks.iter().position(|b| b.range.start == region.start) else { return false };
        // With no text after (before) the cursor, the blocks go after
        // (before) the Markdown there too: a `**`, a heading's underline.
        let range = doc.blocks[block].range.clone();
        let rendered = Display::new(doc, doc.block_events(block), range.clone(), usize::MAX);
        let at = match rendered.to_shown(at) {
            shown if shown >= rendered.text.len() => range.end,
            0 => rendered.content.start,
            _ => at,
        };
        let Some(edited) = fragment::paste_blocks(doc, at, markdown) else { return false };
        self.apply(edited);
        true
    }

    /// Inserts at the cursor of the live region, in place of the selection.
    pub fn live_insert(&mut self, text: &str, typed: Option<char>) {
        let Some(shown) = self.live().map(|l| l.sel.range()) else { return };
        self.live_replace(shown, text, typed);
    }

    /// Backspace / Delete: the selection, else the character before / after
    /// the cursor, a `<br>` tag there as a whole.
    fn live_delete(&mut self, forward: bool) {
        let cursor = match self.active.as_ref().map(|a| &a.mode) {
            Some(Mode::Table(state, _)) => state.cell_sel.head,
            _ => self.sel.head,
        };
        let Some(l) = self.live() else { return };
        let shown = if !l.sel.is_empty() {
            Some(l.sel.range())
        } else if let Some(tag) = l.display.tag_beside(cursor, forward) {
            Some(tag)
        } else if forward {
            l.display.grapheme_after(l.sel.head)
        } else {
            l.display.grapheme_before(l.sel.head)
        };
        if let Some(shown) = shown {
            self.live_replace(shown, "", None);
        }
    }

    fn live_replace(&mut self, shown: Range<usize>, insert: &str, typed: Option<char>) {
        let before = self.snapshot();
        let shape = self.shape();
        // A new paragraph gets its source.
        if let Some(pending) = &self.pending {
            if insert.is_empty() {
                return;
            }
            let (text, start, cursor) = if let Some(line) = self.active_blank_line() {
                line.write(&self.doc, insert)
            } else {
                let (text, start) = pending.materialize(&self.text, insert);
                (text, start, start + pending.prefixed(insert).len())
            };
            self.pending = None;
            self.text = text;
            self.settle(cursor, start, &shape, insert);
            self.active = None;
            self.hold_break = true;
            self.place(Sel::caret(cursor));
            self.record(before, typed);
            return;
        }
        let segment = self.segment();
        let block = self.active_block();
        let Some(a) = &mut self.active else { return };
        let live = match &mut a.mode {
            Mode::Live(live) => &*live,
            Mode::Table(state, live) => {
                let raw = state.table.rows[state.cell.0][state.cell.1].clone();
                let (new, cursor) =
                    replace_shown(&raw, &live.display, shown, state.cell_sel.head, &cell_text(insert), &[]);
                state.table.rows[state.cell.0][state.cell.1] = new;
                state.cell_sel = Sel::caret(cursor);
                self.apply_table_source();
                self.record(before, typed);
                return;
            }
            Mode::Code(..) | Mode::Source(..) => return,
        };
        // Lines added stay in the containers of the paragraph.
        let kinds = match block.filter(|_| !a.region.is_empty()) {
            Some(b) => fragment::line_kinds(&self.doc, b),
            None => edit::gap_pending(&self.text, &self.doc, a.region.start, None).outer,
        };
        let (text, cursor) = replace_shown(&self.text, &live.display, shown, self.sel.head, insert, &kinds);
        let start = a.region.start;
        let end = (a.region.end + text.len()).saturating_sub(self.text.len()).max(start);
        let emptied = if insert.is_empty()
            && let Some(i) = block
            && self.doc.blocks[i].kind == BlockKind::Paragraph
        {
            let kinds = self.doc.outer_kinds(i);
            text[start..end]
                .split('\n')
                .all(|line| line[prefix_len(line, kinds.iter().copied())..].trim_matches([' ', '\t']).is_empty())
                .then_some(i)
        } else {
            None
        };
        self.vacated = emptied.map_or_else(Vec::new, |i| blanks::vacated_lines(&self.doc, i, &text));
        if end == start || emptied.is_some() {
            // All the paragraph's text was deleted. Keep its row active until it is left.
            a.region = cursor..cursor;
        }
        self.text = text;
        self.settle(cursor, segment.min(cursor), &shape, insert);
        if end == start || emptied.is_some() {
            self.sel = Sel::caret(cursor);
            self.refresh_live();
        } else {
            self.active = None;
            self.hold_break = true;
            self.place(Sel::caret(cursor));
        }
        self.record(before, typed);
    }

    fn record(&mut self, before: Snapshot, typed: Option<char>) {
        self.untidy = true;
        let at = self.sel.head;
        self.history.record(before, typed.map(|c| (c, at.saturating_sub(c.len_utf8()))), Instant::now());
    }

    /// Moves the live region's cursor (`select`: its head only).
    fn live_motion(&mut self, motion: Motion, select: bool) {
        let Some(l) = self.live() else { return };
        let d = &l.display;
        let s = self.live_sel();
        let target = match motion {
            Motion::Left if !select && !s.is_empty() => Some(s.range().start),
            Motion::Right if !select && !s.is_empty() => Some(s.range().end),
            Motion::Left => d.left(s.head),
            Motion::Right => d.right(s.head),
            Motion::WordLeft => d.word_left(s.head),
            Motion::WordRight => d.word_right(s.head),
            Motion::Home | Motion::DocumentStart | Motion::PageUp => Some(d.to_source(0)),
            Motion::End | Motion::DocumentEnd | Motion::PageDown => Some(d.to_source(d.text.len())),
            // Lines are the widget's: here there is no line above or below.
            Motion::Up | Motion::Down => None,
        };
        if let Some(t) = target {
            self.set_live_sel(if select { Sel { anchor: s.anchor, head: t } } else { Sel::caret(t) });
        }
        self.history.break_typing();
    }

    /// The cursor to a shown offset of the live region (`extend`: the head only).
    pub fn live_move_to(&mut self, at: usize, extend: bool) {
        let Some(l) = self.live() else { return };
        let s = l.display.to_source(at.min(l.display.text.len()));
        let anchor = self.live_sel().anchor;
        self.set_live_sel(if extend { Sel { anchor, head: s } } else { Sel::caret(s) });
        self.history.break_typing();
    }

    /// A right click at a shown offset of the region: the cursor goes there,
    /// unless that is inside the selection, which stays.
    pub fn live_right_click(&mut self, at: usize) {
        let Some(l) = self.live() else { return };
        let s = l.display.to_source(at.min(l.display.text.len()));
        let sel = self.live_sel();
        if sel.is_empty() || s < sel.range().start || s > sel.range().end {
            self.live_move_to(at, false);
        }
    }

    /// Puts a cursor placed in a block's hidden source (before a heading's
    /// `#`, say) where it shows: typing goes into the block's content.
    pub fn snap_to_shown(&mut self) {
        let Some(l) = self.live() else { return };
        if l.sel.is_empty() {
            // Not a break of the typing: this also runs after each typed character.
            let s = l.display.to_source(l.sel.head.min(l.display.text.len()));
            self.set_live_sel(Sel::caret(s));
        }
    }

    /// Selects the shown range (all of it when None).
    pub fn live_select_shown(&mut self, range: Option<Range<usize>>) {
        let Some(l) = self.live() else { return };
        let r = range.unwrap_or(0..l.display.text.len());
        let sel = Sel { anchor: l.display.to_source(r.start), head: l.display.to_source(r.end) };
        self.set_live_sel(sel);
        self.history.break_typing();
    }

    /// Selects the word at a shown offset.
    pub fn live_select_word(&mut self, at: usize) {
        let Some(range) = self.live().and_then(|l| l.display.word_at(at)) else { return };
        self.live_select_shown(Some(range));
    }

    /// Leaves the active region (see `deactivate`), the cursor at `sel` in no
    /// block: a key or typing places it.
    pub fn leave_at(&mut self, sel: Sel) {
        let shift = self.leave();
        self.sel = Sel { anchor: shift.map(sel.anchor), head: shift.map(sel.head) };
    }

    /// Drops the active region as it is, without leaving it: the source mode
    /// edits the text instead.
    pub fn forget_active(&mut self) {
        self.active = None;
        self.pending = None;
        self.untidy = false;
        self.deferred = None;
    }

    /// The selection of the source mode's text editor, as page offsets.
    pub fn set_source_sel(&mut self, sel: Sel) {
        self.sel = sel;
    }

    /// The range of cells selected in the table being edited.
    pub fn cell_range_mut(&mut self) -> Option<&mut Option<CellRange>> {
        Some(&mut self.active.as_mut()?.table_mut()?.range)
    }

    /// Leaves the active region: an empty new paragraph disappears, and so do
    /// the blank lines of a block whose text was all deleted. The lists at a
    /// block edited there are written in their form by the next `place`.
    pub fn deactivate(&mut self) {
        self.leave_block(false);
    }

    /// `deactivate`, the lists at the block edited written in their form; and
    /// where the offsets of the text went.
    fn leave(&mut self) -> Shift {
        self.leave_block(true)
    }

    fn leave_block(&mut self, tidy: bool) -> Shift {
        let Some(active) = self.active.take() else {
            return match self.deferred.take() {
                Some(at) if tidy => self.tidy_lists(at),
                at => {
                    self.deferred = at;
                    Shift::default()
                }
            };
        };
        // A marker left undetermined is what the text says it is.
        if self.tentative.take().is_some() {
            self.reparse();
        }
        let mut shift = Shift::default();
        let mut at = active.region.clone();
        if let Some(p) = self.pending.take() {
            at = p.at..p.at;
        } else if !self.vacated.is_empty() {
            for range in self.vacated.drain(..).rev() {
                shift = shift.then(Shift::removing(range.clone()));
                self.text.replace_range(range, "");
            }
            self.reparse();
            self.sel = Sel::caret(shift.map(active.region.start));
            at = self.sel.range();
        } else if active.region.is_empty() && !self.text.is_empty() {
            let (text, to) = edit::collapse_blank_lines(&self.text, active.region.start);
            if text != self.text {
                shift = Shift::of_change(&self.text, &text);
                self.text = text;
                self.reparse();
            }
            self.sel = Sel::caret(to);
            at = to..to;
        }
        if std::mem::take(&mut self.untidy) {
            if tidy {
                shift = shift.then(self.tidy_lists(at));
            } else {
                self.deferred = Some(at);
            }
        }
        shift
    }

    /// Writes the lists overlapping or touching `at` in their form.
    fn tidy_lists(&mut self, at: Range<usize>) -> Shift {
        let len = self.text.len();
        let at = at.start.min(len)..at.end.min(len);
        // Tidied from the page's parse - not from a parse of the whole page
        // again - unless a marker is left out of it. With no list there, it
        // comes back as it was.
        let masked = self.tentative.is_some();
        let doc = if masked { Document::parse(&self.text) } else { std::mem::take(&mut self.doc) };
        debug_assert!(doc.text == self.text);
        let (doc, shift) = lists::tidy_from(doc, at);
        if shift.is_empty() {
            if !masked {
                self.doc = doc;
            }
            return shift;
        }
        self.sel = Sel { anchor: shift.map(self.sel.anchor), head: shift.map(self.sel.head) };
        self.text = doc.text.clone();
        if masked {
            self.reparse()
        } else {
            self.parsed(doc)
        }
        shift
    }

    /// Applies an action of the text editor to the active region.
    pub fn perform(&mut self, action: Action) {
        let Some(active) = &mut self.active else { return };
        let (body, content, is_code) = match &mut active.mode {
            Mode::Code(body, content) => (body, content, true),
            Mode::Source(body, content) => (body, content, false),
            Mode::Live(_) | Mode::Table(..) => return self.live_action(action),
        };
        let is_edit = action.is_edit();
        let typed = match &action {
            Action::Edit(Edit::Insert(c)) => Some(*c),
            _ => None,
        };
        content.perform(action);
        let new = content.text();
        let local = content_sel(content, &new);
        if !is_edit {
            self.sel = Sel { anchor: body.to_page(local.anchor), head: body.to_page(local.head) };
            self.history.break_typing();
            return;
        }

        let before = Snapshot { text: self.text.clone(), sel: self.sel };
        self.tentative = None;
        let (text, map) = body.replace(&self.text, &new);
        let start = active.region.start;
        self.sel = Sel { anchor: map(local.anchor), head: map(local.head) };
        self.text = text;
        if is_code {
            self.reparse();
            self.refresh_code_block(start, &new);
        } else {
            active.region.end = map(new.len());
            *body = CodeBody::source(&self.text, active.region.clone(), body.kinds().to_vec());
            active.kind = own_kind(&new);
            self.reparse();
        }
        self.record(before, typed);
    }

    /// Keep editing the same code block unless the edit changed its boundaries (e.g. a closing fence).
    fn refresh_code_block(&mut self, start: usize, new: &str) {
        let block = self.doc.blocks.iter().position(|b| b.range.start == start);
        let code = block.and_then(|b| CodeBody::of(&self.text, &self.doc, b)).filter(|c| c.text() == new);
        match (code, edit::region_at(&self.doc, start), &mut self.active) {
            (Some(code), Some(region), Some(active)) => {
                active.region = region;
                if let Mode::Code(body, _) = &mut active.mode {
                    *body = code;
                }
            }
            _ => {
                self.active = None;
                self.place(self.sel);
            }
        }
    }

    /// Changes the language (the info string) of the code block being edited.
    pub fn set_code_language(&mut self, language: &str) {
        let Some(code) = self.active.as_ref().and_then(Active::code) else { return };
        let language: String = language.chars().filter(|c| *c != '`' && *c != '\n' && *c != '\r').collect();
        let range = code.info_range.clone();
        let text = edit::splice(&self.text, range.clone(), language.trim());
        let shift = |o: usize| if o >= range.end { o + language.trim().len() - range.len() } else { o };
        let sel = Sel { anchor: shift(self.sel.anchor), head: shift(self.sel.head) };
        self.set_text(text, sel);
    }

    /// The formula of the math block being edited (see `edit::math_formula`), in page offsets.
    pub fn math_formula(&self) -> Option<Range<usize>> {
        let body = self.active.as_ref().filter(|a| a.kind == BlockKind::Math)?.source_body()?;
        let formula = edit::math_formula(body.text());
        Some(body.to_page(formula.start)..body.to_page(formula.end))
    }

    /// The code block, or math block, being edited, holding no code (formula),
    /// replaced by a new paragraph.
    pub fn remove_empty_code(&mut self) {
        let Some(a) = &self.active else { return };
        if !a.code().is_some_and(|c| c.text().is_empty()) && !self.math_formula().is_some_and(|f| f.is_empty()) {
            return;
        }
        let start = edit::line_range(&self.text, a.region.start).start;
        let removed = edit::splice(&self.text, start..a.region.end, "");
        let (text, at) = edit::collapse_blank_lines(&removed, start);
        let doc = Document::parse(&text);
        let pending = edit::gap_pending(&text, &doc, at, None);
        self.apply(Edited { sel: Sel::caret(at), text, pending: Some(pending) });
    }

    /// Whether the block being edited (shown as source or code) is the last
    /// block of the quote or list item it is in.
    pub fn ends_container(&self) -> bool {
        if !self.active.as_ref().is_some_and(|a| matches!(a.mode, Mode::Code(..) | Mode::Source(..))) {
            return false;
        }
        let Some(&innermost) = self.active_block().and_then(|b| self.doc.blocks[b].outer.last()) else { return false };
        !self.neighbor(true).is_some_and(|n| self.doc.blocks[n].outer.contains(&innermost))
    }

    /// An unwritten paragraph after a table, code block or block edited as source.
    pub fn new_paragraph_after(&mut self) {
        let Some(a) = &self.active else { return };
        if matches!(a.mode, Mode::Live(_)) {
            return;
        }
        let at = a.region.end;
        let at = self.leave().map(at);
        let pending = edit::gap_pending(&self.text, &self.doc, at, None);
        self.start_pending(pending);
    }

    /// Changes the table being edited by `change`, as one undoable change;
    /// the cursor goes to the cell `change` returns.
    pub fn change_table(&mut self, change: impl FnOnce(&mut Table, (usize, usize)) -> (usize, usize)) {
        let before = self.snapshot();
        self.tentative = None;
        let Some(active) = &mut self.active else { return };
        let Mode::Table(state, _) = &mut active.mode else { return };
        let old = state.cell;
        let cell = change(&mut state.table, state.cell);
        let rows = state.table.rows.len();
        let columns = state.table.columns();
        state.cell = (cell.0.min(rows - 1), cell.1.min(columns - 1));
        state.range = None;
        // In the same cell the cursor stays (where the text still reaches); else at the start.
        let raw = &state.table.rows[state.cell.0][state.cell.1];
        let clamp = |o: usize| (0..=o.min(raw.len())).rev().find(|&i| raw.is_char_boundary(i)).unwrap_or(0);
        state.cell_sel = if state.cell == old {
            Sel { anchor: clamp(state.cell_sel.anchor), head: clamp(state.cell_sel.head) }
        } else {
            Sel::default()
        };
        self.apply_table_source();
        self.history.record(before, None, Instant::now());
    }

    /// Writes the edited table back to the page and maps its cell selection to the new source.
    fn apply_table_source(&mut self) {
        let Some(Active { mode: Mode::Table(state, _), region, .. }) = &mut self.active else { return };
        let source = table_source(&state.table, &self.doc, region.start);
        self.text = edit::splice(&self.text, region.clone(), &source);
        region.end = region.start + source.len();
        self.reparse();
        self.sync_cell_sel();
    }

    /// Moves to another cell of the table being edited, selecting its text.
    pub fn go_to_cell(&mut self, cell: (usize, usize)) {
        self.move_to_cell(cell, |end| Sel { anchor: 0, head: end });
    }

    /// Moves to another cell with the cursor at the start (or end) of its text.
    pub fn go_to_cell_at(&mut self, cell: (usize, usize), at_end: bool) {
        self.move_to_cell(cell, |end| Sel::caret(if at_end { end } else { 0 }));
    }

    fn move_to_cell(&mut self, cell: (usize, usize), selection: impl FnOnce(usize) -> Sel) {
        let Some(state) = self.active.as_mut().and_then(Active::table_mut) else { return };
        let cell = (cell.0.min(state.table.rows.len() - 1), cell.1.min(state.table.columns() - 1));
        state.cell = cell;
        state.range = None;
        state.cell_sel = selection(state.table.rows[cell.0][cell.1].len());
        self.sync_cell_sel();
        self.history.break_typing();
    }

    /// Applies the outcome of an editing rule as one undoable change, the
    /// lists it changed written in their form (see `lists::tidy`) - unless it
    /// leaves a new empty paragraph, whose place is between blocks: then
    /// when the paragraph is left.
    pub fn apply(&mut self, edited: Edited) {
        self.apply_edit(edited, true, None);
    }

    /// Applies a structural edit whose mapped selection endpoints identify
    /// the blocks that stay selected.
    pub fn apply_to_blocks(&mut self, edited: Edited) {
        let sel = self.apply_edit(edited, true, None);
        if let (Some(anchor), Some(head)) = (self.doc.block_at(sel.anchor), self.doc.block_at(sel.head)) {
            self.select_blocks(anchor, head);
        }
    }

    fn apply_edit(&mut self, mut edited: Edited, tidy: bool, rename: Option<AssetRename>) -> Sel {
        let before = self.snapshot();
        let changed = edited.text != self.text;
        // The parse of the text, when tidying it gave one.
        let mut parsed = None;
        if !changed {
            // A block typed in that the rule leaves as it is: tidied by the `place` below.
            if std::mem::take(&mut self.untidy) {
                let at = self.pending.as_ref().map(|p| p.at..p.at);
                self.deferred = at.or_else(|| self.active.as_ref().map(|a| a.region.clone()));
            }
        } else if !tidy {
            (self.untidy, self.deferred) = (false, None);
        } else if edited.pending.is_none() {
            let changed = lists::changed(&self.text, &edited.text);
            // The edited text parsed in part, from the parse before the edit.
            let edited_doc = std::mem::take(&mut self.doc).reparse(&edited.text, None);
            let (doc, shift) = lists::tidy_from(edited_doc, changed);
            edited.sel = Sel { anchor: shift.map(edited.sel.anchor), head: shift.map(edited.sel.head) };
            edited.text = doc.text.clone();
            parsed = Some(doc);
            (self.untidy, self.deferred) = (false, None);
        } else {
            // Tidied when the new paragraph is left.
            (self.untidy, self.deferred) = (true, None);
        }
        self.active = None;
        self.pending = None;
        self.vacated.clear();
        self.tentative = None;
        self.text = edited.text;
        match parsed {
            Some(doc) => self.parsed(doc),
            None => self.reparse(),
        }
        match edited.pending {
            Some(p) => self.start_pending(p),
            None => {
                self.hold_break = tidy;
                self.place(edited.sel)
            }
        }
        if let Some(rename) = rename {
            self.history.record_asset_rename(before, rename);
        } else if changed {
            self.history.record(before, None, Instant::now());
        }
        self.history.break_typing();
        edited.sel
    }

    /// Applies an edit made by typing `typed` in the live region (auto-pairing):
    /// as `apply`, leaving out a marker whose element it does not determine yet.
    pub fn apply_typed(&mut self, edited: Edited, typed: char) {
        if self.live().is_none()
            || self.active.as_ref().is_some_and(|a| a.table().is_some())
            || edited.pending.is_some()
        {
            return self.apply(edited);
        }
        let before = self.snapshot();
        let (shape, segment) = (self.shape(), self.segment());
        let changed = edited.text != self.text;
        self.active = None;
        self.pending = None;
        self.text = edited.text;
        self.settle(edited.sel.head, segment.min(edited.sel.head), &shape, &typed.to_string());
        self.hold_break = true;
        self.place(edited.sel);
        if changed {
            self.history.record(before, None, Instant::now());
            self.untidy = true;
        }
        self.history.break_typing();
    }

    /// Replaces the text (one undoable change) and puts the cursor at `sel`,
    /// as it is: no list is tidied (find and replace, the source mode).
    pub fn set_text(&mut self, text: String, sel: Sel) {
        self.apply_edit(Edited { text, sel, pending: None }, false, None);
    }

    pub(super) fn record_asset_rename(&mut self, rename: AssetRename, text: String, sel: Sel) {
        if text == self.text {
            self.history.record_asset_rename(self.snapshot(), rename);
        } else {
            self.apply_edit(Edited { text, sel, pending: None }, false, Some(rename));
        }
    }

    pub(super) fn next_asset_rename(&self, back: bool) -> Option<&AssetRename> {
        self.history.next_asset_rename(back)
    }

    /// Takes the source mode's text as the page's.
    pub fn set_source_text(&mut self, text: String, sel: Sel) {
        if text != self.text {
            self.set_text(text, sel);
            self.forget_active();
        }
        self.sel = sel;
    }

    /// Applies a history step after any associated asset has been moved.
    pub(super) fn restore_history(&mut self, back: bool) -> bool {
        let current = self.snapshot();
        let step = if back { self.history.undo(current) } else { self.history.redo(current) };
        let Some(s) = step else { return false };
        self.active = None;
        self.pending = None;
        self.vacated.clear();
        self.tentative = None;
        self.blocks = None;
        self.untidy = false;
        self.deferred = None;
        self.text = s.text;
        self.reparse();
        self.place(s.sel);
        true
    }

    /// The text of the selection (in the region, or the selected blocks).
    pub fn selected_source(&self) -> String {
        if let Some((a, b)) = self.blocks {
            let (first, last) = (a.min(b), a.max(b));
            let r = self.doc.blocks[first].range.start..self.doc.blocks[last].range.end;
            return self.text[r].to_string();
        }
        if let Some(state) = self.active.as_ref().and_then(Active::table) {
            let raw = &state.table.rows[state.cell.0][state.cell.1];
            return raw.get(state.cell_sel.range()).unwrap_or_default().to_string();
        }
        self.text[self.sel.range()].to_string()
    }

    /// What copying the selection takes: without the prefixes of the quotes
    /// and list items it is only a part of.
    pub fn copied_source(&self) -> String {
        if let Some((first, last)) = self.selected_range() {
            return fragment::copy_blocks(&self.doc, first, last);
        }
        if self.active.as_ref().is_some_and(|a| a.table().is_some()) {
            return self.selected_source();
        }
        fragment::copy_text(&self.doc, self.sel.range())
    }

    /// The first and last of the selected blocks.
    pub fn selected_range(&self) -> Option<(usize, usize)> {
        let (a, b) = self.blocks?;
        let (first, last) = (a.min(b), a.max(b));
        (last < self.doc.blocks.len()).then_some((first, last))
    }

    /// The range of the selected blocks.
    pub fn blocks_range(&self) -> Option<Range<usize>> {
        let (a, b) = self.blocks?;
        let (first, last) = (a.min(b), a.max(b));
        Some(self.doc.blocks.get(first)?.range.start..self.doc.blocks.get(last)?.range.end)
    }

    /// The index of the first block the active region covers (or that follows a new paragraph).
    pub fn active_block(&self) -> Option<usize> {
        let a = self.active.as_ref()?;
        if self.pending.is_some() {
            return None;
        }
        self.doc.blocks.iter().position(|b| b.range.end >= a.region.start && b.range.start <= a.region.end)
    }

    /// The block before / after the active region (or a new paragraph).
    pub fn neighbor(&self, after: bool) -> Option<usize> {
        let (start, end) = match &self.active {
            Some(a) => (a.region.start, a.region.end),
            None => (self.sel.head, self.sel.head),
        };
        if after {
            self.doc.blocks.iter().position(|b| b.range.start > end || (b.range.start >= end && b.range.end > end))
        } else {
            self.doc.blocks.iter().rposition(|b| b.range.end < start || (b.range.end <= start && b.range.start < start))
        }
    }

    /// Moves to a blank source row before reaching the next block.
    pub fn enter_blank_paragraph(&mut self, after: bool, stay_inside: bool) -> bool {
        let Some(at) = self.blank_row_beside(after, stay_inside).map(|row| row.at) else { return false };
        self.place(Sel::caret(at));
        true
    }

    /// Backspace at the start (Delete at the end) of the active block: removes
    /// the nearest blank row above (below) it, the cursor staying in the block.
    pub fn delete_blank_row_beside(&mut self, after: bool) -> bool {
        if self.pending.is_some() {
            return false;
        }
        let Some(range) = self.blank_row_beside(after, false).map(|row| row.range.clone()) else { return false };
        let head = self.sel.head;
        let head = if head > range.start { head - range.len() } else { head };
        self.set_text(edit::splice(&self.text, range, ""), Sel::caret(head));
        true
    }

    /// The shown blank row next to the active region, before reaching the
    /// block before / after it (inside the active block's containers when
    /// `stay_inside`).
    fn blank_row_beside(&self, after: bool, stay_inside: bool) -> Option<&BlankLine> {
        let active = self.active.as_ref()?;
        let index = self.blank_lines().partition_point(|line| line.at < active.region.start);
        let edge = if after { active.region.end } else { active.region.start };
        let row = if after {
            let rows = &self.blank_lines()[index..];
            let start = rows.partition_point(|line| line.at <= edge);
            rows[start..].iter().find(|line| self.shows_blank_line(line))
        } else {
            self.blank_lines()[..index].iter().rev().find(|line| self.shows_blank_line(line))
        };
        let target = self.neighbor(after).map(|i| &self.doc.blocks[i]);
        row.filter(|r| {
            (!stay_inside || self.active_block().is_some_and(|i| r.outer.starts_with(&self.doc.blocks[i].outer)))
                && target.is_none_or(|block| if after { r.at < block.range.start } else { r.at > block.range.end })
        })
    }

    /// Handles Enter in editable whitespace and next to rendered text.
    pub fn enter_blank_line(&mut self, region: &Range<usize>, sel: Sel) -> bool {
        if let Some(line) = self.active_blank_line() {
            let (text, at) = line.insert_after(&self.doc);
            self.set_text(text, Sel::caret(at));
            return true;
        }
        if let Some(pending) = self.pending() {
            if !pending.outer.is_empty() {
                self.leave_pending_container();
            } else if let Some(before) = self.neighbor(true) {
                self.add_blank_beside(before, true, false);
            } else if let Some(after) = self.neighbor(false) {
                self.add_blank_beside(after, false, false);
            } else if self.doc.blocks.is_empty() {
                let at = pending.at;
                self.set_text(edit::splice(&self.text, at..at, "\n"), Sel::caret(at));
            }
            return true;
        }
        let Some(index) = self.active_block() else { return false };
        let block = &self.doc.blocks[index];
        if edit::enter_above(&self.text, &self.doc, region, sel).is_some() {
            return self.add_blank_beside(index, true, true);
        }
        if sel.is_empty() && sel.head == region.end {
            if matches!(block.kind, BlockKind::ListItem(_))
                && let Some((text, at)) = blanks::insert_before_item_child(&self.doc, index)
            {
                // Inserting a blank row preserves the rest of the list's source.
                self.set_text(text, Sel::caret(at));
                return true;
            }
            if block.outer.is_empty()
                && matches!(block.kind, BlockKind::Paragraph | BlockKind::Heading(_))
                && !edit::is_table_header(self.doc.source(index))
            {
                return self.add_blank_beside(index, false, false);
            }
        }
        false
    }

    fn add_blank_beside(&mut self, index: usize, before: bool, keep_text_caret: bool) -> bool {
        let Some((text, at)) = blanks::insert_beside(&self.doc, index, before) else { return false };
        let caret = if keep_text_caret { self.sel.head + text.len() - self.text.len() } else { at };
        self.set_text(text, Sel::caret(caret));
        true
    }

    /// Removes one editable source line and keeps the neighboring blocks. The
    /// cursor goes to the blank row above (Backspace) or below (Delete), else
    /// to the block there.
    pub fn delete_blank_paragraph(&mut self, forward: bool) -> bool {
        let Some(blank) = self.active_blank_line() else { return false };
        let range = blank.range.clone();
        let rows = self.blank_lines();
        let index = rows.partition_point(|line| line.at < blank.at);
        let beside = if forward { rows.get(index + 1) } else { index.checked_sub(1).map(|i| &rows[i]) };
        // A row below moves up by the removed length.
        let row = beside
            .filter(|row| row.before == blank.before)
            .map(|row| if forward { row.at - range.len() } else { row.at });
        let previous = blank.before.checked_sub(1).map(|i| self.doc.blocks[i].range.end);
        let next = self.doc.blocks.get(blank.before).map(|b| b.range.start - range.len());
        let at = row
            .or(if forward { next.or(previous) } else { previous.or(next) })
            .unwrap_or(range.start.min(self.text.len() - range.len()));
        self.set_text(edit::splice(&self.text, range, ""), Sel::caret(at));
        true
    }

    /// The column in the editor's text, for navigation without widget geometry.
    pub fn column(&self) -> usize {
        if let Some(live) = self.live() {
            let before = &live.display.text[..live.sel.head];
            before.rsplit('\n').next().unwrap_or_default().graphemes(true).count()
        } else if let Some(content) = self.active.as_ref().and_then(Active::content) {
            let p = content.cursor().position;
            content.line(p.line).map_or(0, |line| line.text[..p.column].graphemes(true).count())
        } else {
            0
        }
    }

    /// Moves into block `index`: at its first line (`at_start`) or last line,
    /// at `column` displayed graphemes where the line is long enough.
    pub fn enter_block(&mut self, index: usize, at_start: bool, column: Option<usize>) {
        let Some(b) = self.doc.blocks.get(index) else { return };
        let r = b.range.clone();
        let edge = if at_start { r.start } else { r.end };
        let at = if let Some(col) = column {
            let line_at = |text: &str| {
                let line = edit::line_range(text, if at_start { 0 } else { text.len() });
                let shown = &text[line.clone()];
                line.start + shown.grapheme_indices(true).nth(col).map_or(shown.len(), |(i, _)| i)
            };
            if live::editable(&self.doc, index) {
                let shown = Display::new(&self.doc, self.doc.block_events(index), r.clone(), usize::MAX);
                shown.to_source(line_at(&shown.text))
            } else if let Some(code) = CodeBody::of(&self.text, &self.doc, index) {
                code.to_page(line_at(code.text()))
            } else if b.kind == BlockKind::Table {
                edge
            } else {
                r.start + line_at(&self.text[r])
            }
        } else {
            edge
        };
        self.place(Sel::caret(at));
    }

    /// Measures the destination as it was rendered before moving the caret
    /// into it. Inline Markdown at the destination is revealed after the hit.
    pub fn hide_inline_for_navigation(&mut self) {
        self.refresh_live_at(usize::MAX);
    }

    /// Moves the head of the selected blocks.
    pub fn set_blocks_head(&mut self, head: usize) {
        if let Some((anchor, _)) = self.blocks {
            self.blocks = Some((anchor, head));
        }
    }

    pub fn deselect_blocks(&mut self) {
        self.blocks = None;
    }

    /// Selects whole blocks from `anchor` to `head`, leaving the active region.
    pub fn select_blocks(&mut self, anchor: usize, head: usize) {
        self.deactivate();
        let last = self.doc.blocks.len().saturating_sub(1);
        self.blocks = (!self.doc.blocks.is_empty()).then_some((anchor.min(last), head.min(last)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(text: &str) -> Page {
        Page::new(PathBuf::from("p.md"), text.to_string(), false)
    }

    fn typing(p: &mut Page, s: &str) {
        for c in s.chars() {
            p.perform(Action::Edit(Edit::Insert(c)));
        }
    }

    #[test]
    fn positions_and_offsets() {
        let t = "ab\ncde\n";
        assert_eq!(offset_of(t, Position { line: 1, column: 2 }), 5);
        assert_eq!(position_of(t, 5), Position { line: 1, column: 2 });
        assert_eq!(position_of(t, 7), Position { line: 2, column: 0 });
    }

    #[test]
    fn typing_goes_into_the_text_of_the_active_block() {
        let mut p = page("one\n\ntwo\n");
        p.place(Sel::caret(8));
        assert_eq!(p.region_text(), Some("two"));
        typing(&mut p, "!!");
        assert_eq!(p.text, "one\n\ntwo!!\n");
        assert_eq!(p.sel, Sel::caret(10));
        assert!(p.is_dirty());
        assert!(p.restore_history(true));
        assert_eq!(p.text, "one\n\ntwo\n");
        assert!(!p.is_dirty());
    }

    #[test]
    fn cursor_motion_breaks_grouped_typing_in_code_and_source_blocks() {
        for source in ["```\nx\n```\n", "---\ntitle: x\n---\n"] {
            let mut p = page(source);
            let start = source.find('x').unwrap() + 1;
            p.place(Sel::caret(start));
            typing(&mut p, "日本");
            p.perform(Action::Move(Motion::Left));
            p.perform(Action::Move(Motion::Right));
            typing(&mut p, "語");
            assert_eq!(p.text(), source.replace('x', "x日本語"));
            assert!(p.restore_history(true));
            assert_eq!(p.text(), source.replace('x', "x日本"));
            assert_eq!(p.sel(), Sel::caret(start + "日本".len()));
            assert!(p.restore_history(true));
            assert_eq!(p.text(), source);
            assert_eq!(p.sel(), Sel::caret(start));
        }
    }

    #[test]
    fn a_new_paragraph_gets_text_when_typed_into() {
        let mut p = page("one");
        let e = edit::enter(&p.text.clone(), &p.doc.clone(), 0..3, Sel::caret(3)).unwrap();
        p.apply(e);
        assert!(p.pending.is_some());
        assert_eq!(p.text, "one");
        typing(&mut p, "x");
        assert_eq!(p.text, "one\n\nx");
        assert!(p.pending.is_none());
        assert_eq!(p.region_text(), Some("x"));
        // Leaving an empty new paragraph changes nothing.
        let mut q = page("one");
        let e = edit::enter(&q.text.clone(), &q.doc.clone(), 0..3, Sel::caret(3)).unwrap();
        q.apply(e);
        q.place(Sel::caret(0));
        assert_eq!(q.text, "one");
    }

    #[test]
    fn leaving_an_edited_block_tidies_its_lists_from_the_page_parse() {
        // A list item: its list written tight, and parsed as a whole parse would.
        let mut p = page("* a\n\n* b\n\npara\n");
        p.place(Sel::caret(3));
        typing(&mut p, "!");
        let at = p.text.find("para").unwrap();
        p.place(Sel::caret(at));
        assert_eq!(p.text, "* a!\n* b\n\npara\n");
        assert_eq!(p.region_text(), Some("para"));
        assert_eq!(p.doc, Document::parse(&p.text));
        // A paragraph, no list there: the text and its parse stay as they are.
        typing(&mut p, "x");
        p.place(Sel::caret(0));
        assert_eq!(p.text, "* a!\n* b\n\nxpara\n");
        assert_eq!(p.doc, Document::parse(&p.text));
    }

    #[test]
    fn a_block_typed_empty_leaves_no_blank_lines() {
        let mut p = page("a\n\nb\n\nc");
        p.place(Sel::caret(4));
        p.perform(Action::Edit(Edit::Backspace));
        assert_eq!(p.text, "a\n\n\n\nc");
        p.place(Sel::caret(0));
        assert_eq!(p.text, "a\n\nc");
    }

    #[test]
    fn tables_are_edited_cell_by_cell() {
        let mut p = page("x\n\n| a | b |\n|---|---|\n| 1 | 2 |\n");
        let at = p.text.find('2').unwrap();
        p.place(Sel::caret(at));
        let state = p.active.as_ref().unwrap().table().cloned().unwrap();
        assert_eq!(state.cell, (1, 1));
        p.perform(Action::Edit(Edit::Insert('|')));
        assert!(p.text.contains("| 2\\| |") || p.text.contains("| \\|2 |"), "{}", p.text);
        p.go_to_cell((0, 0));
        assert_eq!(p.selected_source(), "a");
        p.change_table(|t, (r, _)| {
            t.insert_row(r + 1);
            (r + 1, 0)
        });
        assert_eq!(p.active.as_ref().unwrap().table().unwrap().table.rows.len(), 3);
        assert!(p.restore_history(true));
        assert!(p.restore_history(true));
        assert_eq!(p.text, "x\n\n| a | b |\n|---|---|\n| 1 | 2 |\n");
    }
}
