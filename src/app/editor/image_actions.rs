//! What the page's images do: a click enlarges one (the viewer), a right
//! click opens its menu - copy, edit the source, frame it, choose its size.

use super::picture::{self, ImageData, Picture};
use super::viewer::Viewer;
use super::{DataHandle, Editor, EditorDialog, EditorMsg, Effect, RightClick};
use crate::markdown::edit::Sel;
use crate::markdown::image_tag::{self, ImageChange, PageImage};
use crate::markdown::images;
use iced::{Point, Task, Vector};

#[derive(Debug, Clone)]
pub enum ImageMsg {
    /// A press on the image written from `at`: its link, if it has one.
    Pressed {
        at: usize,
        link: Option<String>,
    },
    /// The button was released over it.
    Released(usize),
    RightClicked(usize),
    Enlarge(usize),
    Copy(usize),
    EditSource(usize),
    Change(usize, ImageChange),
    CloseMenu,
    /// The wheel turned in the viewer, the pointer `at` in the window.
    Zoom {
        steps: f32,
        at: Point,
    },
    Pan(Vector),
    CloseViewer,
    /// The image went on the clipboard, or why not.
    Copied(Result<(), String>),
}

impl Editor {
    /// What the image source `src` is drawn from: None for one that is not a
    /// local file (a URL), an error saying why one cannot be shown.
    pub(super) fn picture(&self, src: &str) -> Option<Result<Picture, String>> {
        match self.data_image(src) {
            Some(DataHandle::Svg(handle)) => return Some(Ok(Picture::Svg(handle))),
            Some(DataHandle::Raster(handle)) => return Some(Ok(Picture::Raster(handle))),
            Some(DataHandle::Invalid(e)) => return Some(Err(format!("invalid data URL: {e}"))),
            None => {}
        }
        let path = images::image_path(self.page.path(), self.page.text(), src)?;
        if !self.is_image_file(&path) {
            return Some(Err(format!("missing or unavailable: {src}")));
        }
        Some(if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")) {
            self.svg_file(&path).map(Picture::Svg).ok_or_else(|| format!("invalid SVG: {src}"))
        } else {
            Ok(Picture::Raster(iced::widget::image::Handle::from_path(&path)))
        })
    }

    /// The image written from `at`, with its data when it can be shown.
    fn shown_image(&self, at: usize) -> Option<(PageImage, Picture, ImageData)> {
        let image = image_tag::image_at(self.page.doc(), at)?;
        let picture = self.picture(&image.src)?.ok()?;
        let data = if images::is_data_url(&image.src) {
            let data = images::data_image(&image.src)?.ok()?;
            ImageData::Bytes { bytes: data.bytes, svg: data.svg }
        } else {
            ImageData::File(images::image_path(self.page.path(), self.page.text(), &image.src)?)
        };
        Some((image, picture, data))
    }

    fn close_menus(&mut self) {
        self.menu = None;
        self.context_menu = None;
        self.image_menu = None;
        self.table_ui.menu = None;
        if let Some(pane) = &mut self.assets {
            pane.menu = None;
        }
    }

    fn enlarge(&mut self, at: usize) {
        let Some((_, picture, data)) = self.shown_image(at) else { return };
        let Some(natural) = picture::natural_size(&data) else {
            self.dialogs.push_back(EditorDialog::Message("The image cannot be read.".into()));
            return;
        };
        let name = match &data {
            ImageData::File(path) => crate::paths::file_name(path),
            ImageData::Bytes { .. } => "Embedded image".into(),
        };
        self.viewer = Some(Viewer::new(picture, natural, name));
    }

    pub(super) fn image_message(&mut self, msg: ImageMsg, effects: &mut Vec<Effect>) -> Task<EditorMsg> {
        match msg {
            ImageMsg::Pressed { at, link } => {
                self.close_menus();
                let Some(block) = self.page.doc().block_at(at) else { return Task::none() };
                if self.shift_selects(block) {
                    return Task::none();
                }
                if let Some(link) = link.filter(|_| self.modifiers.control() || self.modifiers.command()) {
                    return self.link_clicked(&link, None, effects);
                }
                self.page.deselect_blocks();
                // A drag from here onto another block selects blocks.
                (self.image_press, self.block_drag) = (Some(at), Some(block));
            }
            ImageMsg::Released(at) => {
                if self.image_press.take() == Some(at) && self.page.selected_blocks().is_none() {
                    self.close_menus();
                    self.enlarge(at);
                }
            }
            ImageMsg::RightClicked(at) => {
                let block = self.page.doc().block_at(at);
                let selected = self.page.selected_blocks().map(|(a, b)| a.min(b)..=a.max(b));
                if block.zip(selected).is_some_and(|(block, range)| range.contains(&block)) {
                    return self.right_clicked(RightClick::At(at));
                }
                self.close_menus();
                self.image_menu = Some((self.right_pressed_at, at));
            }
            ImageMsg::Enlarge(at) => {
                self.close_menus();
                self.enlarge(at);
            }
            ImageMsg::Copy(at) => {
                self.close_menus();
                if let Some((_, _, data)) = self.shown_image(at) {
                    effects.push(Effect::CopyImage(data));
                }
            }
            ImageMsg::EditSource(at) => {
                self.close_menus();
                if image_tag::image_at(self.page.doc(), at).is_some() {
                    self.page.place(Sel::caret(at));
                    return self.focus();
                }
            }
            ImageMsg::Change(at, change) => {
                self.close_menus();
                let editing = self.page.active().is_some();
                if let Some(edited) = image_tag::change(self.page.doc(), at, change, self.page.sel()) {
                    let sel = edited.sel;
                    self.page.apply(edited);
                    if !editing {
                        self.page.leave_at(sel);
                    }
                    return self.focus();
                }
            }
            ImageMsg::CloseMenu => self.image_menu = None,
            ImageMsg::Zoom { steps, at } => {
                let window = self.window_size;
                if let Some(viewer) = &mut self.viewer {
                    viewer.zoom(steps, at, window);
                }
            }
            ImageMsg::Pan(by) => {
                if let Some(viewer) = &mut self.viewer {
                    viewer.pan(by);
                }
            }
            ImageMsg::CloseViewer => {
                self.viewer = None;
                return self.focus();
            }
            ImageMsg::Copied(result) => match result {
                Ok(()) => self.status.set("copied image"),
                Err(e) => self.dialogs.push_back(EditorDialog::Message(e)),
            },
        }
        Task::none()
    }
}
