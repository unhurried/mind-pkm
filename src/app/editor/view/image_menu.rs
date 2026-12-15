//! An image's right-click menu: its commands, then the display sizes in rows.

use super::theme::Palette;
use crate::app::editor::{Editor, EditorMsg, ImageMsg};
use crate::app::ui;
use crate::markdown::image_tag::{self, ImageChange, SIZES};
use iced::widget::{Column, Row, button, container, mouse_area, pin, space, stack, text};
use iced::{Background, Element, Fill, Point, Size};

/// The sizes beside each other.
const PER_ROW: usize = 4;
const SIZE_HEIGHT: f32 = 24.0;

impl Editor {
    /// The menu of the image written from `image`, opened at `at` in the window.
    pub(super) fn image_menu_view(&self, at: Point, image: usize, p: Palette) -> Element<'_, EditorMsg> {
        let style = p.context_menu();
        let written = image_tag::image_at(self.page.doc(), image);
        let border = written.as_ref().is_some_and(|i| i.border);
        let percent = written.as_ref().and_then(|i| i.percent());
        let items = [
            ("Enlarge Image", ImageMsg::Enlarge(image)),
            ("Copy Image", ImageMsg::Copy(image)),
            ("Edit Source", ImageMsg::EditSource(image)),
            (
                if border { "Remove Border" } else { "Add Border" },
                ImageMsg::Change(image, ImageChange::Border(!border)),
            ),
        ];
        let count = items.len();
        let mut list = Column::new().width(style.width);
        for (label, msg) in items {
            list = list.push(ui::menu_item(label, "", false, style, Some(EditorMsg::Image(msg))));
        }
        list = list.push(ui::menu_separator(style));
        list = list.push(
            container(text("Display Size").size(11).color(style.shortcut))
                .padding([2.0, style.item_padding[1]])
                .height(SIZE_HEIGHT),
        );
        for row in SIZES.chunks(PER_ROW) {
            let mut sizes = Row::new();
            for &size in row {
                let chosen = percent == Some(size);
                let label = if chosen { format!("✓{size}%") } else { format!("{size}%") };
                sizes = sizes.push(
                    button(text(label).size(12).center().width(Fill))
                        .width(Fill)
                        .height(SIZE_HEIGHT)
                        .padding([4, 0])
                        .style(move |theme, status| {
                            let mut s = button::text(theme, status);
                            s.text_color = style.item_text;
                            if chosen || matches!(status, button::Status::Hovered) {
                                s.background = Some(Background::Color(style.item_hover));
                            }
                            s
                        })
                        .on_press(EditorMsg::Image(ImageMsg::Change(image, ImageChange::Size(size)))),
                );
            }
            list = list.push(sizes);
        }
        // The commands and the separator as in any menu, then the rows of sizes.
        let mut entries: Vec<ui::ContextEntry<()>> = vec![Some(("", "", ())); count];
        entries.push(None);
        let rows = 1 + SIZES.len().div_ceil(PER_ROW);
        let height = ui::context_menu_height(&entries, style) + rows as f32 * SIZE_HEIGHT;
        let size = Size::new(style.width + 2.0 * ui::MENU_BOX_PADDING + 2.0, height);
        let close = EditorMsg::Image(ImageMsg::CloseMenu);
        stack![
            mouse_area(container(space()).width(Fill).height(Fill)).on_press(close.clone()).on_right_press(close),
            pin(ui::menu_box(list, style)).position(ui::context_menu_position(at, size, self.window_size)),
        ]
        .into()
    }
}
