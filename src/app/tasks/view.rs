//! Drawing the Tasks view: the tabs of the window, the choice of the list,
//! and the list with its sections.

use super::{FOCUSED_ROW_ID, TASKS_SCROLL_ID, TaskList, TaskMsg};
use crate::app::arrow_cursor::hand_cursor;
use crate::app::command::Command;
use crate::app::keyed_column::keyed_column;
use crate::app::scroll_watch::scroll_watch;
use crate::app::view::{BAR_BG, BAR_BORDER, LINK_COLOR, MAP_BG, MUTED, RED, SELECTED_BG, SELECTED_BORDER};
use crate::app::{App, MapMsg};
use crate::pkm::taskpage::Status;
use crate::pkm::tasks::{Heading, MoveTo, Section, Task, TaskId};
use chrono::{Local, NaiveDate};
use iced::advanced::text::{Shaping, Wrapping};
use iced::widget::{button, center, checkbox, column, container, mouse_area, row, scrollable, space, text};
use iced::{Alignment, Background, Color, Element, Fill, FillPortion, Theme, border};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

const TAB_FONT_SIZE: f32 = 12.0;
const TASK_FONT_SIZE: f32 = 13.0;
const SMALL_FONT_SIZE: f32 = 12.0;
const CHECK_BOX_SIZE: f32 = 15.0;
const DATE_WIDTH: f32 = 62.0;
const COLUMN_SPACING: f32 = 8.0;
/// How far the notes below a task are indented, per level.
const NOTE_INDENT: f32 = 16.0;
/// The line showing where dragged tasks go; its room is always there.
const DROP_LINE_HEIGHT: f32 = 2.0;
/// The names of pages take up to this part of a row, against the text's.
const PAGE_PORTION: u16 = 1;
const TEXT_PORTION: u16 = 4;

/// What a child of the list is: the hash of the heading or task it shows
/// (and of how many equal ones are above it).
type RowKey = u64;

fn row_key(of: impl Hash) -> RowKey {
    let mut hasher = DefaultHasher::new();
    of.hash(&mut hasher);
    hasher.finish()
}

/// One of a few views or lists to choose from, marked when it is shown.
fn tab<'a>(label: &'a str, shown: bool, on_press: MapMsg) -> Element<'a, MapMsg> {
    button(text(label).size(TAB_FONT_SIZE))
        .padding([4.0, 12.0])
        .style(move |theme: &Theme, status| {
            let mut style = button::text(theme, status);
            style.text_color = if shown { Color::BLACK } else { MUTED };
            if shown {
                style.background = Some(Background::Color(Color::WHITE));
                style.border = border::color(SELECTED_BORDER).width(1).rounded(4);
            } else if matches!(status, button::Status::Hovered) {
                style.background = Some(Background::Color(SELECTED_BG));
            }
            style
        })
        .on_press(on_press)
        .into()
}

fn heading_label(heading: &Heading) -> &str {
    match heading {
        Heading::PastDue => "Past Due",
        Heading::DueToday => "Due Today",
        Heading::ToDo => "ToDo",
        Heading::Page(page) => page,
        Heading::Others => "Others",
    }
}

/// A row below the task's text, where the line showing the drop place goes.
fn drop_line<'a>(shown: bool) -> Element<'a, MapMsg> {
    let line = container(space()).width(Fill).height(DROP_LINE_HEIGHT);
    if shown { line.style(|_| container::background(SELECTED_BORDER)).into() } else { line.into() }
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
        let list = self.tasks.list;
        let choose = |label, of| tab(label, list == of, MapMsg::Tasks(TaskMsg::List(of)));
        let lists = container(row![choose("ToDo", TaskList::ToDo), choose("All Tasks", TaskList::All)].spacing(4))
            .padding([6, 8])
            .width(Fill)
            .style(|_| container::background(BAR_BG).border(border::color(BAR_BORDER).width(1)));
        let note =
            |note: &'static str| -> Element<'_, MapMsg> { center(text(note).size(TASK_FONT_SIZE).color(MUTED)).into() };
        let body = match (self.tasks.sections(), list) {
            (None, TaskList::ToDo) => note("ToDo node is missing."),
            (None, TaskList::All) => note("Reading the pages..."),
            (Some([]), _) => note("No tasks."),
            (Some(sections), _) => self.task_list(sections),
        };
        let body = container(body).width(Fill).height(Fill).style(|_| container::background(MAP_BG));
        let body = mouse_area(body).on_right_press(MapMsg::Tasks(TaskMsg::SpaceRightClicked));
        column![lists, body].into()
    }

    fn task_list<'a>(&'a self, sections: &'a [Section]) -> Element<'a, MapMsg> {
        let today = Local::now().date_naive();
        let place = self.tasks.place();
        let mut seen: HashMap<&TaskId, usize> = HashMap::new();
        let mut list = keyed_column::<RowKey, _>().width(Fill);
        for section in sections {
            let folded = self.tasks.folded.contains(&section.heading);
            let selected = place.heading.as_ref() == Some(&section.heading);
            list = list.push(row_key(&section.heading), heading_row(section, folded, selected));
            if folded {
                continue;
            }
            let dated = section.tasks.iter().any(|t| t.due.is_some());
            for task in &section.tasks {
                let nth = seen.entry(&task.id).or_default();
                list = list.push(row_key((&task.id, *nth)), self.task_row(task, &section.heading, today, dated));
                *nth += 1;
            }
        }
        // A release here ends a drag even if it comes before the subscription
        // is in place (a quick click).
        let mut list = mouse_area(container(list).padding([4, 12])).on_release(MapMsg::Tasks(TaskMsg::DragEnd));
        if self.tasks.drag.as_ref().is_some_and(|d| !d.dragging) {
            list = list.on_move(|at| MapMsg::Tasks(TaskMsg::DragMove(at)));
        }
        let list = scrollable(list).id(TASKS_SCROLL_ID).width(Fill).height(Fill);
        // Where the list is scrolled is only remembered: no part of it is
        // left out, so there is nothing to be told.
        let everywhere = (f32::NEG_INFINITY, f32::INFINITY);
        scroll_watch(list, TASKS_SCROLL_ID.into(), everywhere, |_| MapMsg::Tasks(TaskMsg::DragCancel))
            .tracking(|visible| place.scroll.set(visible.top))
            .into()
    }

    fn task_row<'a>(&'a self, task: &'a Task, heading: &Heading, today: NaiveDate, dated: bool) -> Element<'a, MapMsg> {
        let message = |msg: fn(TaskId) -> TaskMsg| MapMsg::Tasks(msg(task.id.clone()));
        let place = self.tasks.place();
        let (selected, focused) = (place.selection.contains(&task.id), place.focus.as_ref() == Some(&task.id));
        let color = if task.checked { MUTED } else { Color::BLACK };
        let line = |content: &'a str| {
            text(content).size(TASK_FONT_SIZE).shaping(Shaping::Advanced).wrapping(Wrapping::WordOrGlyph)
        };

        let on_check = message(TaskMsg::CheckClicked);
        let mut cells = row![checkbox(task.checked).size(CHECK_BOX_SIZE).on_toggle(move |_| on_check.clone())]
            .spacing(COLUMN_SPACING);
        if dated {
            let date = match &task.due {
                Some((written, date)) => {
                    let color = if *date < today { RED } else { MUTED };
                    text(written).size(TASK_FONT_SIZE).color(color)
                }
                None => text("").size(TASK_FONT_SIZE),
            };
            cells = cells.push(date.width(DATE_WIDTH));
        }
        let mut body = column![line(&task.text).color(color)].width(FillPortion(TEXT_PORTION)).spacing(2);
        for (depth, note) in &task.children {
            let note = line(note).size(SMALL_FONT_SIZE).color(MUTED);
            let left = NOTE_INDENT * (*depth as f32 + 1.0);
            body = body.push(container(note).padding(iced::Padding::default().left(left)));
        }
        cells = cells.push(body);
        let small = |content: String| -> Element<'a, MapMsg> {
            text(content).size(SMALL_FONT_SIZE).color(MUTED).wrapping(Wrapping::None).shaping(Shaping::Advanced).into()
        };
        let at_the_end: Option<Element<MapMsg>> = match (&task.id, &task.origin) {
            // A task page: what it is, below which page (unless the heading says so), and its state.
            (TaskId::Page(_) | TaskId::Node(_), None) if task.task_page.is_some() => {
                let page = task.task_page.as_ref().expect("checked");
                let parent = page.parent.as_ref().filter(|p| *heading != Heading::Page((*p).clone()));
                let state = match page.status {
                    Status::Open => None,
                    other => Some(other.as_str().to_string()),
                };
                let todo = (task.in_todo && matches!(task.id, TaskId::Page(_))).then(|| "in ToDo".to_string());
                let parts: Vec<String> =
                    parent.cloned().into_iter().chain(["page".to_string()]).chain(state).chain(todo).collect();
                Some(small(parts.join(" · ")))
            }
            // The page is in the heading there.
            (TaskId::Item(_), _) => {
                task.in_todo.then(|| text("in ToDo").size(SMALL_FONT_SIZE).color(MUTED).wrapping(Wrapping::None).into())
            }
            (TaskId::Node(_), Some(origin)) => Some(Element::from(hand_cursor(
                button(text(&origin.page).size(SMALL_FONT_SIZE).shaping(Shaping::Advanced))
                    .padding(0)
                    .style(|_, status| button::Style {
                        text_color: if matches!(status, button::Status::Hovered) {
                            SELECTED_BORDER
                        } else {
                            LINK_COLOR
                        },
                        ..Default::default()
                    })
                    .on_press(message(TaskMsg::PageClicked)),
            ))),
            (TaskId::Node(_), None) | (TaskId::Page(_), _) => None,
        };
        if let Some(element) = at_the_end {
            cells = cells.push(container(element).width(FillPortion(PAGE_PORTION)).align_x(Alignment::End));
        }

        let mut row = container(cells).padding([2, 8]).width(Fill).style(move |_| {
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
        let mut area = mouse_area(column![drop_line(before), row, drop_line(after)])
            .on_press(message(TaskMsg::Clicked))
            .on_double_click(message(TaskMsg::DoubleClicked))
            .on_right_press(message(TaskMsg::RightClicked));
        if self.tasks.drag.is_some() {
            area = area.on_enter(message(TaskMsg::DragOver));
        }
        area.into()
    }
}

fn heading_row(section: &Section, folded: bool, selected: bool) -> Element<'_, MapMsg> {
    let message = |msg: fn(Heading) -> TaskMsg| MapMsg::Tasks(msg(section.heading.clone()));
    let label = row![
        text(if folded { "▸" } else { "▾" }).size(TASK_FONT_SIZE).color(MUTED).width(CHECK_BOX_SIZE),
        text(heading_label(&section.heading)).size(TASK_FONT_SIZE).shaping(Shaping::Advanced),
        text(format!("({})", section.tasks.len())).size(SMALL_FONT_SIZE).color(MUTED),
    ]
    .spacing(COLUMN_SPACING)
    .align_y(Alignment::Center);
    let heading = container(label).padding([4, 8]).width(Fill).style(move |_| {
        let style = container::background(if selected { SELECTED_BG } else { BAR_BG });
        style.border(border::color(BAR_BORDER).width(1).rounded(4))
    });
    container(
        mouse_area(heading)
            .on_press(message(TaskMsg::HeadingClicked))
            .on_right_press(message(TaskMsg::HeadingRightClicked)),
    )
    .padding(iced::Padding::default().top(8).bottom(2))
    .into()
}
