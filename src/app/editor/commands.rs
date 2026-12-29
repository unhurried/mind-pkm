//! Running the commands of the menus and shortcuts (`EditorCommand`), with
//! the file dialogs and the export some of them start.

use super::keys::EditorCommand;
use super::page::Mode;
use super::{Editor, EditorDialog, EditorMsg, EditorPrefs, Effect};
use crate::app::file::file_name;
use crate::app::ui::zoom_step;
use crate::app::{blocking, settings};
use crate::markdown::edit::{self, Sel};
use crate::markdown::export::{Selection, SelectionSnapshot};
use crate::markdown::format::{self, InlineStyle};
use crate::markdown::{export, html, images};
use iced::{Task, window};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The zoom levels Zoom In and Zoom Out step through.
const ZOOM_STEPS: &[f32] = &[0.7, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0];

impl Editor {
    pub(super) fn run(
        &mut self,
        cmd: EditorCommand,
        prefs: &EditorPrefs,
        effects: &mut Vec<Effect>,
    ) -> Task<EditorMsg> {
        use EditorCommand as C;
        self.select_all_again &= cmd == C::SelectAll;
        self.table_ui.menu = None;
        if self.source.is_none() && self.table_command(cmd) {
            return self.focus();
        }
        match cmd {
            C::Licenses => {
                if let Err(error) = crate::app::licenses::open() {
                    self.dialogs.push_back(EditorDialog::Message(format!("Could not open licenses: {error}")));
                }
                Task::none()
            }
            C::Open => self.ask_file_to_open(),
            C::Save => self.save(),
            C::OpenAssetsDirectory => {
                let dir = self.assets_dir();
                if dir.is_dir() {
                    effects.push(Effect::OpenExternalPath(dir));
                } else {
                    self.dialogs.push_back(EditorDialog::Message("page assets directory is missing.".into()));
                }
                Task::none()
            }
            C::ExportHtml | C::ExportPdf | C::ExportSelectionHtml | C::ExportSelectionPdf => {
                let pdf = matches!(cmd, C::ExportPdf | C::ExportSelectionPdf);
                let selection = if matches!(cmd, C::ExportSelectionHtml | C::ExportSelectionPdf) {
                    let Some(snapshot) = self.capture_export_selection() else { return Task::none() };
                    Some(Arc::new(snapshot))
                } else {
                    None
                };
                if pdf && export::find_browser().is_none() {
                    self.dialogs.push_back(EditorDialog::Message(export::NO_BROWSER.to_string()));
                    return Task::none();
                }
                self.ask_export_file(pdf, selection)
            }
            C::Close => self.close_requested(effects),
            C::Undo | C::Redo => {
                self.leave_source_for_history();
                let back = cmd == C::Undo;
                if let Some(rename) = self.page.next_asset_rename(back) {
                    let dir = self.assets_dir();
                    let (from, to) = if back { (&rename.new, &rename.old) } else { (&rename.old, &rename.new) };
                    effects.push(Effect::MoveAssetInHistory { from: dir.join(from), to: dir.join(to), back });
                    Task::none()
                } else {
                    self.restore_history(back)
                }
            }
            C::SelectAll => self.select_all(),
            C::SelectWord => self.with_active(|p| {
                if let Some(w) = format::word_at(p.text(), p.sel().head) {
                    p.place(Sel { anchor: w.start, head: w.end });
                }
            }),
            C::SelectLine => self.with_active(|p| {
                let line = edit::line_range(p.text(), p.sel().head);
                p.place(Sel { anchor: line.start, head: line.end });
            }),
            C::SelectSpan => self.with_active(|p| {
                if let Some(r) = format::styled_span_at(p.text(), p.doc(), p.sel().head) {
                    p.place(Sel { anchor: r.start, head: r.end });
                }
            }),
            C::ClearFormatting => {
                self.edit_selection_or_region(|text, doc, range, _| Some(format::clear_formatting(text, doc, range)))
            }
            C::ToggleAutoPair => {
                effects.push(Effect::SetPrefs(EditorPrefs { auto_pair: !prefs.auto_pair, ..prefs.clone() }));
                Task::none()
            }
            C::Heading(n) => self.edit_region(|text, doc, region, sel| format::set_heading(text, doc, region, sel, n)),
            C::Paragraph => self.edit_region(|text, doc, region, sel| format::set_heading(text, doc, region, sel, 0)),
            C::HeadingUp => {
                self.edit_region(|text, doc, region, sel| format::step_heading(text, doc, region, sel, true))
            }
            C::HeadingDown => {
                self.edit_region(|text, doc, region, sel| format::step_heading(text, doc, region, sel, false))
            }
            C::Quote => self.edit_blocks(false, |text, _doc, range, sel| Some(format::toggle_quote(text, range, sel))),
            C::OrderedList | C::BulletList | C::TaskList => {
                let kind = match cmd {
                    C::OrderedList => format::ListKind::Ordered,
                    C::BulletList => format::ListKind::Bullet,
                    _ => format::ListKind::Task,
                };
                self.edit_blocks(false, |text, doc, range, sel| Some(format::toggle_list(text, doc, range, sel, kind)))
            }
            C::CodeBlock => self.insert_block("```\n", "\n```"),
            C::MathBlock => self.insert_block("$$\n", "\n$$"),
            C::HorizontalRule => self.insert_block("---", ""),
            C::MoveItemUp | C::MoveItemDown => self.move_item(cmd == C::MoveItemDown),
            // The cursor in the first header cell, between the spaces of `|  |`.
            C::InsertTable => self.insert_block_with_cursor("|  |  |\n| --- | --- |\n|  |  |\n|  |  |", 2),
            C::Bold => self.toggle(InlineStyle::Bold),
            C::Italic => self.toggle(InlineStyle::Italic),
            C::Underline => self.toggle(InlineStyle::Underline),
            C::Code => self.toggle(InlineStyle::Code),
            C::Strikethrough => self.toggle(InlineStyle::Strike),
            C::Highlight => self.toggle(InlineStyle::Highlight),
            C::InlineMath => self.toggle(InlineStyle::Math),
            // Inserted when the clipboard's text arrives (`LinkClipboard`).
            C::Link => {
                effects.push(Effect::ReadClipboardForLink);
                Task::none()
            }
            C::Copy | C::CopyMarkdown => {
                self.copy(cmd == C::CopyMarkdown, effects);
                Task::none()
            }
            C::Cut => {
                if self.copy(false, effects) {
                    self.delete_selection();
                }
                self.focus()
            }
            C::Paste | C::PastePlain => {
                effects.push(Effect::ReadClipboard(cmd == C::PastePlain));
                Task::none()
            }
            C::Image => {
                let dir = self.page.path().parent().map(Path::to_path_buf);
                Task::perform(
                    async move {
                        let mut dialog = rfd::AsyncFileDialog::new().add_filter("Images", images::IMAGE_EXTENSIONS);
                        if let Some(dir) = dir {
                            dialog = dialog.set_directory(dir);
                        }
                        dialog.pick_files().await.map(|files| files.iter().map(|f| f.path().to_path_buf()).collect())
                    },
                    EditorMsg::ImagesChosen,
                )
            }
            C::Find => self.open_find(false),
            C::Replace => self.open_find(true),
            C::FindNext => self.find_next(false),
            C::FindPrevious => self.find_next(true),
            C::SourceMode => self.toggle_source_mode(),
            C::Outline => {
                self.outline = !self.outline;
                effects.push(Effect::SetPrefs(EditorPrefs { outline: self.outline, ..prefs.clone() }));
                Task::none()
            }
            C::Assets => {
                self.toggle_assets();
                effects.push(Effect::SetPrefs(EditorPrefs { assets: self.assets.is_some(), ..prefs.clone() }));
                Task::none()
            }
            C::FullScreen => {
                self.fullscreen = !self.fullscreen;
                let mode = if self.fullscreen { window::Mode::Fullscreen } else { window::Mode::Windowed };
                self.window.map_or(Task::none(), |id| window::set_mode(id, mode))
            }
            C::ZoomIn | C::ZoomOut | C::ZoomReset => {
                let zoom = match cmd {
                    C::ZoomIn => zoom_step(ZOOM_STEPS, prefs.zoom, 1),
                    C::ZoomOut => zoom_step(ZOOM_STEPS, prefs.zoom, -1),
                    _ => 1.0,
                };
                effects.push(Effect::SetPrefs(EditorPrefs { zoom, ..prefs.clone() }));
                Task::none()
            }
            C::DarkTheme => {
                effects.push(Effect::SetPrefs(EditorPrefs { dark: !prefs.dark, ..prefs.clone() }));
                Task::none()
            }
            // The table's commands do nothing outside a table and in the
            // source mode; in a table, `table_command` ran them above.
            C::RowAbove
            | C::RowBelow
            | C::DeleteRow
            | C::ColumnLeft
            | C::ColumnRight
            | C::DeleteColumn
            | C::MoveRowUp
            | C::MoveRowDown
            | C::MoveColumnLeft
            | C::MoveColumnRight
            | C::AlignLeft
            | C::AlignCenter
            | C::AlignRight
            | C::DeleteTable => Task::none(),
        }
    }

    pub(super) fn restore_history(&mut self, back: bool) -> Task<EditorMsg> {
        if self.page.restore_history(back) {
            self.refresh_source();
        }
        self.focus()
    }

    /// The file dialog of File → Open...: a Markdown file, from the page's folder on.
    fn ask_file_to_open(&self) -> Task<EditorMsg> {
        let dir = self.page.path().parent().map(Path::to_path_buf);
        Task::perform(
            async move {
                let mut dialog = rfd::AsyncFileDialog::new().add_filter("Markdown", &["md"]);
                if let Some(dir) = dir {
                    dialog = dialog.set_directory(dir);
                }
                dialog.pick_file().await.map(|f| f.path().to_path_buf())
            },
            EditorMsg::OpenChosen,
        )
    }

    pub(super) fn can_export_selection(&self) -> bool {
        self.source.is_none()
            && (self.page.selected_blocks().is_some()
                || self.page.active().and_then(|a| a.table()).is_some_and(|t| t.range.is_some())
                || !self.page.sel().is_empty())
    }

    fn capture_export_selection(&self) -> Option<SelectionSnapshot> {
        if !self.can_export_selection() {
            return None;
        }
        let selection = if let Some(range) = self.page.blocks_range() {
            Selection::Blocks(range)
        } else {
            match self.page.active().map(|a| (a.region.start, &a.mode)) {
                Some((table, Mode::Table(state, _))) => match state.range {
                    Some(range) => Selection::Cells { table, range },
                    None => Selection::CellText { table, cell: state.cell, range: state.cell_sel.range() },
                },
                Some((_, Mode::Code(_, content))) => Selection::Code(content.selection()?),
                _ => Selection::Text(self.page.sel().range()),
            }
        };
        Some(SelectionSnapshot { page: self.page.path().to_path_buf(), text: self.page.text().to_string(), selection })
    }

    /// Opens the export save dialog, with the current selection already captured.
    fn ask_export_file(&self, pdf: bool, selection: Option<Arc<SelectionSnapshot>>) -> Task<EditorMsg> {
        let (ext, filter) = if pdf { ("pdf", "PDF") } else { ("html", "HTML") };
        let page = selection.as_ref().map_or(self.page.path(), |snapshot| snapshot.page.as_path());
        let stem = crate::paths::file_stem(page);
        let suffix = if selection.is_some() { "-selection" } else { "" };
        let dir = page.parent().map(Path::to_path_buf);
        Task::perform(
            async move {
                let mut dialog = rfd::AsyncFileDialog::new()
                    .add_filter(filter, &[ext])
                    .set_file_name(format!("{stem}{suffix}.{ext}"));
                if let Some(dir) = dir {
                    dialog = dialog.set_directory(dir);
                }
                dialog.save_file().await.map(|f| f.path().to_path_buf())
            },
            move |out| EditorMsg::ExportTo(pdf, out, selection.clone()),
        )
    }

    /// Exports the page in the background.
    pub(super) fn export_to(
        &mut self,
        pdf: bool,
        out: Option<PathBuf>,
        selection: Option<Arc<SelectionSnapshot>>,
    ) -> Task<EditorMsg> {
        let Some(out) = out else { return Task::none() };
        let whole_page = selection.is_none().then(|| (self.page.path().to_path_buf(), self.page.text().to_string()));
        self.status.set(format!("exporting {}", file_name(&out)));
        Task::perform(
            blocking(move || {
                let css = settings::export_css().unwrap_or_else(|| html::DEFAULT_CSS.to_string());
                let (page, text, excerpt) = match &selection {
                    Some(s) => (s.page.as_path(), s.text.as_str(), Some(&s.selection)),
                    None => {
                        let (page, text) = whole_page.as_ref().expect("whole page export");
                        (page.as_path(), text.as_str(), None)
                    }
                };
                if pdf {
                    let browser = export::find_browser().ok_or_else(|| export::NO_BROWSER.to_string())?;
                    export::write_pdf(&browser, page, text, excerpt, &out, &css)?;
                } else {
                    export::write_html(page, text, excerpt, &out, &css)?;
                }
                Ok(out)
            }),
            EditorMsg::Exported,
        )
    }
}
