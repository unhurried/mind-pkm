//! A text on one line that is cut with an ellipsis when it is wider than its
//! room, and then shown in full while the pointer rests on it (iced has no
//! ellipsis of its own). The text is measured when it, its size or its room
//! changes.

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::text::{self, LineHeight, Paragraph as _, Renderer as _, Shaping, Wrapping};
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget};
use iced::widget::{space, tooltip};
use iced::{Color, Element, Event, Fill, Length, Pixels, Rectangle, Renderer, Size, Theme, Vector, alignment, mouse};
use std::borrow::Cow;
use unicode_segmentation::UnicodeSegmentation;

type Paragraph = <Renderer as text::Renderer>::Paragraph;

/// No grapheme is taken to be narrower than this share of the text's size.
const NARROWEST: f32 = 0.1;

/// `text` with each line break and tab as a space.
fn without_breaks(text: &str) -> Cow<'_, str> {
    const BREAKS: [char; 5] = ['\n', '\r', '\t', '\u{2028}', '\u{2029}'];
    if !text.contains(BREAKS) {
        return Cow::Borrowed(text);
    }
    Cow::Owned(text.replace("\r\n", " ").replace(BREAKS, " "))
}

/// What to show of `text` in `width`, as `measure` tells the width of a text:
/// None when all of it fits, or the longest start of it that fits with an
/// ellipsis. No more than `most` (at least one) graphemes can fit, so no more
/// are measured.
fn cut_to(text: &str, width: f32, most: usize, mut measure: impl FnMut(&str) -> f32) -> Option<String> {
    // Where each grapheme ends.
    let ends: Vec<usize> = text.grapheme_indices(true).take(most).map(|(i, g)| i + g.len()).collect();
    let end = |graphemes: usize| if graphemes == 0 { 0 } else { ends[graphemes - 1] };
    let whole = end(ends.len()) == text.len();
    let start_width = measure(&text[..end(ends.len())]);
    if whole && start_width <= width {
        return None;
    }
    let with_ellipsis = |graphemes: usize| format!("{}…", &text[..end(graphemes)]);
    // `fits` graphemes fit, `over` do not. The search starts at the share of
    // the width and goes from there in growing steps.
    let (mut fits, mut over) = (0, ends.len());
    let mut probe = (ends.len() as f32 * width / start_width) as usize;
    let mut step = 1;
    while over - fits > 1 {
        let graphemes = if probe > fits && probe < over { probe } else { fits + (over - fits) / 2 };
        if measure(&with_ellipsis(graphemes)) <= width {
            fits = graphemes;
            probe = graphemes + step;
        } else {
            over = graphemes;
            probe = graphemes.saturating_sub(step);
        }
        step *= 2;
    }
    Some(with_ellipsis(fits))
}

pub struct OneLine<'a, M> {
    text: &'a str,
    size: f32,
    color: Color,
    /// An empty room over the text, with the tooltip.
    hover: Element<'a, M>,
}

/// `text` in `size` and `color` on one line, as wide as its room; `tip` is
/// shown above it while the pointer rests on it, when it is cut.
pub fn one_line<'a, M: 'a>(text: &'a str, size: f32, color: Color, tip: impl Into<Element<'a, M>>) -> OneLine<'a, M> {
    let hover = tooltip(space().width(Fill).height(Fill), tip, tooltip::Position::Top).into();
    OneLine { text, size, color, hover }
}

/// The text as last measured.
#[derive(Default)]
struct State {
    /// The text, its size and its room.
    of: Option<(String, f32, f32)>,
    paragraph: Paragraph,
    shown: String,
    cut: bool,
}

impl State {
    fn measure(&mut self, text: &str, size: f32, width: f32, renderer: &Renderer) {
        if self.of.as_ref().is_some_and(|(t, s, w)| t == text && *s == size && *w == width) {
            return;
        }
        let line = without_breaks(text);
        let paragraph = |content: &str| {
            Paragraph::with_text(text::Text {
                content,
                bounds: Size::INFINITE,
                size: Pixels(size),
                line_height: LineHeight::default(),
                font: renderer.default_font(),
                align_x: text::Alignment::Default,
                align_y: alignment::Vertical::Top,
                shaping: Shaping::Advanced,
                wrapping: Wrapping::None,
            })
        };
        let most = (width / (size * NARROWEST)) as usize + 1;
        let cut = cut_to(&line, width, most, |content| paragraph(content).min_width());
        self.cut = cut.is_some();
        self.shown = cut.unwrap_or_else(|| line.into_owned());
        self.paragraph = paragraph(&self.shown);
        self.of = Some((text.to_string(), size, width));
    }
}

impl<M> Widget<M, Theme, Renderer> for OneLine<'_, M> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.hover)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.hover));
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let height = f32::from(LineHeight::default().to_absolute(Pixels(self.size)));
        let size = limits.resolve(Length::Fill, Length::Shrink, Size::new(0.0, height));
        tree.state.downcast_mut::<State>().measure(self.text, self.size, size.width, renderer);
        let limits = layout::Limits::new(Size::ZERO, size);
        let hover = self.hover.as_widget_mut().layout(&mut tree.children[0], renderer, &limits);
        layout::Node::with_children(size, vec![hover])
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, _renderer: &Renderer, operation: &mut dyn Operation) {
        operation.text(None, layout.bounds(), &tree.state.downcast_ref::<State>().shown);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        if !tree.state.downcast_ref::<State>().cut {
            return;
        }
        let (child, layout) = (&mut tree.children[0], layout.children().next().expect("the tooltip's room"));
        self.hover.as_widget_mut().update(child, event, layout, cursor, renderer, clipboard, shell, viewport)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let paragraph = &tree.state.downcast_ref::<State>().paragraph;
        if let Some(clip) = layout.bounds().intersection(viewport) {
            text::Renderer::fill_paragraph(renderer, paragraph, layout.position(), self.color, clip);
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        if !tree.state.downcast_ref::<State>().cut {
            return None;
        }
        let (child, layout) = (&mut tree.children[0], layout.children().next()?);
        self.hover.as_widget_mut().overlay(child, layout, renderer, viewport, translation)
    }
}

impl<'a, M: 'a> From<OneLine<'a, M>> for Element<'a, M> {
    fn from(widget: OneLine<'a, M>) -> Self {
        Element::new(widget)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::test_support::headless_renderer;
    use iced::Point;
    use iced::advanced::widget;

    /// Every grapheme 10 wide.
    fn tens(text: &str) -> f32 {
        text.graphemes(true).count() as f32 * 10.0
    }

    #[test]
    fn a_text_that_fits_is_not_cut() {
        assert_eq!(cut_to("abcde", 50.0, 100, tens), None);
        assert_eq!(cut_to("", 0.0, 100, tens), None);
    }

    #[test]
    fn a_text_too_wide_keeps_what_fits_with_the_ellipsis() {
        assert_eq!(cut_to("abcdefghij", 55.0, 100, tens).as_deref(), Some("abcd…"));
        assert_eq!(cut_to("abcdef", 50.0, 100, tens).as_deref(), Some("abcd…"));
        assert_eq!(cut_to("abcdef", 5.0, 100, tens).as_deref(), Some("…"));
    }

    #[test]
    fn characters_that_belong_together_are_cut_together() {
        let text = "e\u{301}e\u{301}e\u{301}";
        assert_eq!(cut_to(text, 25.0, 100, tens).as_deref(), Some("e\u{301}…"));
    }

    #[test]
    fn the_cut_is_found_with_few_measurements_and_no_longer_than_can_fit() {
        // Narrow and wide characters, so that the share of the width is off.
        let text = "iiiiiiiiiiWWWWWWWWWW".repeat(5000);
        let width = |t: &str| t.chars().map(|c| if c == 'W' { 14.0 } else { 4.0 }).sum::<f32>();
        let (mut calls, mut longest) = (0, 0);
        let cut = cut_to(&text, 600.0, 200, |t| {
            calls += 1;
            longest = longest.max(t.chars().count());
            width(t)
        })
        .unwrap();
        assert!(width(&cut) <= 600.0 && width(&cut) > 600.0 - 14.0, "{}", width(&cut));
        assert!(longest <= 201 && calls <= 16, "{calls} measurements, {longest} characters");
    }

    /// The texts a widget tells operations of.
    #[derive(Default)]
    struct Texts(Vec<String>);

    impl Operation for Texts {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }

        fn text(&mut self, _id: Option<&widget::Id>, _bounds: Rectangle, text: &str) {
            self.0.push(text.into());
        }
    }

    /// Lays `element` out `width` wide with the pointer on it: the text it
    /// shows, its height, and whether it has a tooltip up.
    fn hovered(element: &mut Element<'_, ()>, tree: &mut Tree, width: f32) -> (String, f32, bool) {
        let renderer = headless_renderer();
        let limits = layout::Limits::new(Size::ZERO, Size::new(width, f32::INFINITY));
        let node = element.as_widget_mut().layout(tree, &renderer, &limits);
        let layout = Layout::new(&node);
        let mut texts = Texts::default();
        element.as_widget_mut().operate(tree, layout, &renderer, &mut texts);
        let at = layout.bounds().center();
        let viewport = Rectangle::new(Point::ORIGIN, Size::new(width, 600.0));
        let mut messages = Vec::new();
        element.as_widget_mut().update(
            tree,
            &Event::Mouse(mouse::Event::CursorMoved { position: at }),
            layout,
            mouse::Cursor::Available(at),
            &renderer,
            &mut iced::advanced::clipboard::Null,
            &mut Shell::new(&mut messages),
            &viewport,
        );
        let tip = element.as_widget_mut().overlay(tree, layout, &renderer, &viewport, Vector::ZERO).is_some();
        (texts.0.concat(), node.size().height, tip)
    }

    #[test]
    fn a_line_shows_what_fits_its_width_and_the_rest_while_hovered() {
        let text = "長いタスクの文を書いて、幅に入りきらないようにする。".repeat(3);
        let mut element: Element<'_, ()> = one_line(&text, 13.0, Color::BLACK, iced::widget::space()).into();
        let mut tree = Tree::new(&element);
        let (shown, height, tip) = hovered(&mut element, &mut tree, 200.0);
        assert!(shown.ends_with('…') && text.starts_with(shown.trim_end_matches('…')), "{shown}");
        assert!(shown.chars().count() > 5 && (height - 13.0 * 1.3).abs() < 0.5, "{shown}, {height}");
        assert!(tip);
        let (shown, _, tip) = hovered(&mut element, &mut tree, 3000.0);
        assert_eq!(shown, text);
        assert!(!tip);
    }

    #[test]
    fn line_breaks_and_tabs_become_spaces() {
        assert_eq!(without_breaks("a\nb\r\nc\td\u{2028}e"), "a b c d e");
        assert_eq!(without_breaks("plain"), "plain");
    }
}
