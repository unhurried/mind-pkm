//! Drawing the Tasks view: the tabs of the window, the choice of the list,
//! and the list with its sections.

use super::{FOCUSED_ROW_ID, TASKS_SCROLL_ID, TaskMsg};
use crate::app::arrow_cursor::hand_cursor;
use crate::app::command::Command;
use crate::app::ctrl_wheel::ctrl_wheel;
use crate::app::keyed_column::keyed_column;
use crate::app::one_line::one_line;
use crate::app::scroll_watch::scroll_watch;
use crate::app::view::{
    BAR_BG, BAR_BORDER, LINK_COLOR, MAP_BG, MENU_OPEN_BG, MUTED, RED, SELECTED_BG, SELECTED_BORDER,
};
use crate::app::{App, MapMsg};
use crate::pkm::taskpage::Status;
use crate::pkm::tasks::{Heading, MoveTo, Section, Task, TaskId};
use chrono::{Local, NaiveDate};
use iced::advanced::text::{Shaping, Wrapping};
use iced::widget::{button, center, checkbox, column, container, mouse_area, row, scrollable, space, text, tooltip};
use iced::{Alignment, Background, Color, Element, Fill, Theme, border};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

const TAB_FONT_SIZE: f32 = 12.0;
const TASK_FONT_SIZE: f32 = 13.0;
const SMALL_FONT_SIZE: f32 = 12.0;
const CHECK_BOX_SIZE: f32 = 15.0;
const DATE_WIDTH: f32 = 62.0;
const COLUMN_SPACING: f32 = 8.0;
/// The room above and below the content of a row.
const ROW_PADDING_Y: f32 = 2.0;
/// The lines above and below a row - between two tasks, and where dragged
/// tasks go; their room is always there.
const LINE_HEIGHT: f32 = 1.0;
/// The names of pages at the end of a row are cut to this many columns (a
/// wide character takes two), so that they stay on one line.
const PAGE_COLUMNS: usize = 28;

/// What a child of the list is: the hash of the heading or task it shows
/// (and of how many equal ones are above it).
type RowKey = u64;

fn row_key(of: impl Hash) -> RowKey {
    let mut hasher = DefaultHasher::new();
    of.hash(&mut hasher);
    hasher.finish()
}

/// One of the views to choose from, marked when it is shown.
fn tab<'a>(label: &'a str, shown: bool, on_press: MapMsg) -> Element<'a, MapMsg> {
    button(text(label).size(TAB_FONT_SIZE))
        .padding([4.0, 12.0])
        .style(move |theme: &Theme, status| {
            // The look of a menu bar label: grey behind the one shown (as for
            // the open menu) and the one hovered, no border, square corners.
            let mut style = button::text(theme, status);
            if shown || matches!(status, button::Status::Hovered) {
                style.background = Some(Background::Color(MENU_OPEN_BG));
            }
            style
        })
        .on_press(on_press)
        .into()
}

fn heading_label(heading: &Heading) -> &'static str {
    match heading {
        Heading::PastDue => "Past Due",
        Heading::DueToday => "Due Today",
        Heading::ToDo => "ToDo",
        Heading::Others => "Others",
    }
}

/// The name of a page, or the like, on one line: cut with an ellipsis when it
/// takes more than [`PAGE_COLUMNS`].
fn cut(name: &str) -> String {
    if name.width() <= PAGE_COLUMNS {
        return name.to_string();
    }
    let mut cut = String::new();
    let mut columns = 1;
    for c in name.chars() {
        columns += c.width().unwrap_or(0);
        if columns > PAGE_COLUMNS {
            break;
        }
        cut.push(c);
    }
    cut.push('…');
    cut
}

/// `content`, showing `full` while the pointer rests on it when that was cut.
fn with_full_name<'a>(
    content: impl Into<Element<'a, MapMsg>>,
    full: &str,
    shown: &str,
    zoom: f32,
) -> Element<'a, MapMsg> {
    if full == shown {
        return content.into();
    }
    tooltip(content, full_name_tip(full, zoom), tooltip::Position::Top).into()
}

/// What shows `full` over a name or text that was cut.
fn full_name_tip<'a>(full: &str, zoom: f32) -> Element<'a, MapMsg> {
    let full =
        text(full.to_string()).size(SMALL_FONT_SIZE * zoom).shaping(Shaping::Advanced).wrapping(Wrapping::WordOrGlyph);
    container(full)
        .padding([2.0 * zoom, 6.0 * zoom])
        .style(|_| container::background(Color::WHITE).border(border::color(BAR_BORDER).width(1).rounded(3)))
        .into()
}

/// The room above or below a row's content, with a line of `color` in it. It
/// stays a pixel high when zoomed out, so that no line is lost.
fn row_line<'a>(color: Option<Color>, zoom: f32) -> Element<'a, MapMsg> {
    let line = container(space()).width(Fill).height((LINE_HEIGHT * zoom).max(1.0));
    match color {
        Some(color) => line.style(move |_| container::background(color)).into(),
        None => line.into(),
    }
}

impl App {
    /// The tabs at the right end of the menu bar.
    pub(in crate::app) fn view_tabs(&self) -> Option<Element<'_, MapMsg>> {
        self.doc.as_ref()?;
        let shown = self.tasks.shown;
        Some(
            row![
                tab("Map", !shown, MapMsg::Command(Command::ShowMap)),
                tab("Tasks", shown, MapMsg::Command(Command::ShowTasks)),
            ]
            .into(),
        )
    }

    pub(in crate::app) fn tasks_view(&self) -> Element<'_, MapMsg> {
        let zoom = self.tasks.zoom();
        let note = |note: &'static str| -> Element<'_, MapMsg> {
            center(text(note).size(TASK_FONT_SIZE * zoom).color(MUTED)).into()
        };
        let body = match self.tasks.sections() {
            [] if !self.tasks.pages_read() => note("Reading the pages..."),
            [] => note("No tasks."),
            sections => self.task_list(sections),
        };
        let body = container(body).width(Fill).height(Fill).style(|_| container::background(MAP_BG));
        mouse_area(body).on_right_press(MapMsg::Tasks(TaskMsg::SpaceRightClicked)).into()
    }

    fn task_list<'a>(&'a self, sections: &'a [Section]) -> Element<'a, MapMsg> {
        let today = Local::now().date_naive();
        let zoom = self.tasks.zoom();
        let mut seen: HashMap<&TaskId, usize> = HashMap::new();
        let mut list = keyed_column::<RowKey, _>().width(Fill);
        for section in sections {
            let folded = self.tasks.folded.contains(&section.heading);
            list = list.push(row_key(&section.heading), heading_row(section, folded, zoom));
            if folded {
                continue;
            }
            let dated = section.tasks.iter().any(|t| t.due.is_some());
            for (index, task) in section.tasks.iter().enumerate() {
                let nth = seen.entry(&task.id).or_default();
                // A line separates it from the task above.
                let row = self.task_row(task, today, dated, index > 0, zoom);
                list = list.push(row_key((&task.id, *nth)), row);
                *nth += 1;
            }
        }
        // A release here ends a drag even if it comes before the subscription
        // is in place (a quick click).
        let mut list =
            mouse_area(container(list).padding([4.0 * zoom, 12.0 * zoom])).on_release(MapMsg::Tasks(TaskMsg::DragEnd));
        if self.tasks.drag.as_ref().is_some_and(|d| !d.dragging) {
            list = list.on_move(|at| MapMsg::Tasks(TaskMsg::DragMove(at)));
        }
        // The scroll bar takes room of its own while it is shown, not the
        // list's right margin.
        let bar = scrollable::Scrollbar::default().spacing(0);
        let list = scrollable(list)
            .direction(scrollable::Direction::Vertical(bar))
            .id(TASKS_SCROLL_ID)
            .width(Fill)
            .height(Fill);
        // Where the list is scrolled is only remembered: no part of it is
        // left out, so there is nothing to be told.
        let everywhere = (f32::NEG_INFINITY, f32::INFINITY);
        let list = scroll_watch(list, TASKS_SCROLL_ID.into(), everywhere, |_| MapMsg::Tasks(TaskMsg::DragCancel))
            .tracking(|visible| self.tasks.place().scroll.set(visible.top));
        // Ctrl+wheel zooms instead of scrolling.
        ctrl_wheel(list, |delta, at| MapMsg::Tasks(TaskMsg::ZoomWheel(delta, at))).into()
    }

    fn task_row<'a>(
        &'a self,
        task: &'a Task,
        today: NaiveDate,
        dated: bool,
        separated: bool,
        zoom: f32,
    ) -> Element<'a, MapMsg> {
        let message = |msg: fn(TaskId) -> TaskMsg| MapMsg::Tasks(msg(task.id.clone()));
        let place = self.tasks.place();
        let (selected, focused) = (place.selection.contains(&task.id), place.focus.as_ref() == Some(&task.id));
        let color = if task.checked { MUTED } else { Color::BLACK };
        let on_check = message(TaskMsg::CheckClicked);
        let mut cells = row![checkbox(task.checked).size(CHECK_BOX_SIZE * zoom).on_toggle(move |_| on_check.clone())]
            .spacing(COLUMN_SPACING * zoom);
        if dated {
            let date = match &task.due {
                Some((written, date)) => {
                    let color = if *date < today { RED } else { MUTED };
                    text(written).size(TASK_FONT_SIZE * zoom).color(color)
                }
                None => text("").size(TASK_FONT_SIZE * zoom),
            };
            cells = cells.push(date.width(DATE_WIDTH * zoom));
        }
        // Not while tasks are dragged: it would hide where they go.
        let dragging = self.tasks.drag.as_ref().is_some_and(|d| d.dragging);
        let tip = if dragging { space().into() } else { full_name_tip(&task.text, zoom) };
        cells = cells.push(one_line(&task.text, TASK_FONT_SIZE * zoom, color, tip));
        let small = |content: &str| -> Element<'a, MapMsg> {
            let shown = cut(content);
            let label = text(shown.clone())
                .size(SMALL_FONT_SIZE * zoom)
                .color(MUTED)
                .wrapping(Wrapping::None)
                .shaping(Shaping::Advanced);
            with_full_name(label, content, &shown, zoom)
        };
        let at_the_end: Option<Element<MapMsg>> = match (&task.origin, &task.task_page) {
            // A task page: below which page, what it is, and its state.
            (None, Some(page)) => {
                let state = match page.status {
                    Status::Open => None,
                    other => Some(other.as_str().to_string()),
                };
                let parts: Vec<String> =
                    page.parent.clone().into_iter().chain(["page".to_string()]).chain(state).collect();
                Some(small(&parts.join(" · ")))
            }
            // An item of a page: the page, to open with a click.
            (Some(origin), _) => {
                let shown = cut(&origin.page);
                let link = button(
                    text(shown.clone())
                        .size(SMALL_FONT_SIZE * zoom)
                        .wrapping(Wrapping::None)
                        .shaping(Shaping::Advanced),
                )
                .padding(0)
                .style(|_, status| button::Style {
                    text_color: if matches!(status, button::Status::Hovered) { SELECTED_BORDER } else { LINK_COLOR },
                    ..Default::default()
                })
                .on_press(message(TaskMsg::PageClicked));
                Some(with_full_name(hand_cursor(link), &origin.page, &shown, zoom))
            }
            (None, None) => None,
        };
        if let Some(element) = at_the_end {
            cells = cells.push(container(element).align_x(Alignment::End));
        }

        let mut row = container(cells).padding([ROW_PADDING_Y * zoom, 8.0 * zoom]).width(Fill).style(move |_| {
            let frame = border::color(if focused { SELECTED_BORDER } else { Color::TRANSPARENT }).width(1).rounded(4);
            let style = if selected { container::background(SELECTED_BG) } else { container::Style::default() };
            style.border(frame)
        });
        if focused {
            row = row.id(FOCUSED_ROW_ID);
        }
        let node = match task.id {
            TaskId::Node(id) => Some(id),
            TaskId::Item(_) | TaskId::Page(_) => None,
        };
        let (before, after) = match self.tasks.drop_place() {
            Some(MoveTo::Before(n)) => (Some(n) == node, false),
            Some(MoveTo::After(n)) => (false, Some(n) == node),
            _ => (false, false),
        };
        let above = if before { Some(SELECTED_BORDER) } else { separated.then_some(BAR_BORDER) };
        let below = after.then_some(SELECTED_BORDER);
        let mut area = mouse_area(column![row_line(above, zoom), row, row_line(below, zoom)])
            .on_press(message(TaskMsg::Clicked))
            .on_double_click(message(TaskMsg::DoubleClicked))
            .on_right_press(message(TaskMsg::RightClicked));
        if self.tasks.drag.is_some() {
            area = area.on_enter(message(TaskMsg::DragOver));
        }
        area.into()
    }
}

fn heading_row(section: &Section, folded: bool, zoom: f32) -> Element<'_, MapMsg> {
    let message = |msg: fn(Heading) -> TaskMsg| MapMsg::Tasks(msg(section.heading.clone()));
    let label = row![
        text(if folded { "▸" } else { "▾" }).size(TASK_FONT_SIZE * zoom).color(MUTED).width(CHECK_BOX_SIZE * zoom),
        text(heading_label(&section.heading)).size(TASK_FONT_SIZE * zoom).shaping(Shaping::Advanced),
        text(format!("({})", section.tasks.len())).size(SMALL_FONT_SIZE * zoom).color(MUTED),
    ]
    .spacing(COLUMN_SPACING * zoom)
    .align_y(Alignment::Center);
    let heading = container(label)
        .padding([4.0 * zoom, 8.0 * zoom])
        .width(Fill)
        .style(move |_| container::background(BAR_BG).border(border::color(BAR_BORDER).width(1).rounded(4)));
    container(
        mouse_area(heading)
            .on_press(message(TaskMsg::HeadingClicked))
            .on_right_press(MapMsg::Tasks(TaskMsg::SpaceRightClicked)),
    )
    .padding(iced::Padding::default().top(8.0 * zoom).bottom(2.0 * zoom))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_names_are_cut_to_one_line() {
        assert_eq!(cut("Sample Page"), "Sample Page");
        let long = "A Very Long Page Name For Quarterly Accounting Review";
        let shown = cut(long);
        assert!(shown.ends_with('…') && shown.width() <= PAGE_COLUMNS, "{shown}");
        assert!(long.starts_with(shown.trim_end_matches('…')));
        // A wide character takes two columns.
        let wide = "日".repeat(20);
        let shown = cut(&wide);
        assert!(shown.ends_with('…') && shown.width() <= PAGE_COLUMNS, "{shown}");
        assert_eq!(cut(&"日".repeat(14)), "日".repeat(14));
    }
}
