//! An image enlarged over the editor window: zoomed with the wheel around
//! the pointer, moved by dragging, closed by the × button or a press beside
//! it (Escape too).

use super::picture::Picture;
use super::{EditorMsg, ImageMsg, page_image};
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse};
use iced::widget::{button, column, container, row, space, stack, text};
use iced::{Color, Element, Event, Fill, Length, Point, Rectangle, Renderer, Size, Theme, Vector};

/// The room left around an image fitted into the window.
const MARGIN: f32 = 48.0;
/// The factor of one notch of the wheel.
const STEP: f32 = 1.2;

#[derive(Debug, Clone)]
pub struct Viewer {
    pub picture: Picture,
    /// The image's size in its own pixels.
    pub natural: Size,
    /// The file name shown in the caption.
    pub name: String,
    /// The zoom chosen; None: fitted to the window.
    scale: Option<f32>,
    /// Where the image's middle is from the window's.
    offset: Vector,
}

impl Viewer {
    pub fn new(picture: Picture, natural: Size, name: String) -> Viewer {
        Viewer { picture, natural, name, scale: None, offset: Vector::new(0.0, 0.0) }
    }

    /// The scale that shows the whole image, never larger than its pixels.
    fn fit(&self, window: Size) -> f32 {
        let room = |length: f32| (length - 2.0 * MARGIN).max(1.0);
        (room(window.width) / self.natural.width).min(room(window.height) / self.natural.height).min(1.0)
    }

    pub fn scale(&self, window: Size) -> f32 {
        self.scale.unwrap_or_else(|| self.fit(window))
    }

    /// Where the image is shown in a window of `window` size.
    pub fn rect(&self, window: Size) -> Rectangle {
        let scale = self.scale(window);
        let size = Size::new(self.natural.width * scale, self.natural.height * scale);
        let at = Point::new((window.width - size.width) / 2.0, (window.height - size.height) / 2.0) + self.offset;
        Rectangle::new(at, size)
    }

    /// Zooms by `steps` notches of the wheel, the point of the image at `at`
    /// staying there.
    pub fn zoom(&mut self, steps: f32, at: Point, window: Size) {
        let (old, fit) = (self.scale(window), self.fit(window));
        let new = (old * STEP.powf(steps)).clamp(fit.min(0.1), fit.max(10.0));
        let from_middle = at - Point::new(window.width / 2.0, window.height / 2.0);
        self.offset = from_middle - (from_middle - self.offset) * (new / old);
        self.scale = Some(new);
    }

    pub fn pan(&mut self, by: Vector) {
        self.offset += by;
    }

    pub fn view(&self, window: Size, backing: Color) -> Element<'_, EditorMsg> {
        let rect = self.rect(window);
        let stage = Stage { picture: self.picture.clone(), rect, backing };
        let caption = format!(
            "{}  {}×{}  {:.0}%",
            self.name,
            self.natural.width,
            self.natural.height,
            self.scale(window) * 100.0
        );
        let close = button(text("×").size(22).color(Color::WHITE))
            .padding([2, 12])
            .style(|_, status| {
                let mut style = button::Style::default();
                if matches!(status, button::Status::Hovered) {
                    style.background = Some(Color::from_rgba(1.0, 1.0, 1.0, 0.2).into());
                }
                style
            })
            .on_press(EditorMsg::Image(ImageMsg::CloseViewer));
        let caption = container(text(caption).size(12).color(Color::WHITE))
            .padding([3, 10])
            .style(|_| container::background(Color::from_rgba(0.0, 0.0, 0.0, 0.7)));
        let chrome =
            column![row![space().width(Fill), close], space().height(Fill), container(caption).center_x(Fill),]
                .padding(8);
        stack![Element::from(stage), chrome].into()
    }
}

/// The shade over the window with the image on it.
struct Stage {
    picture: Picture,
    rect: Rectangle,
    /// Behind the image, for a transparent one.
    backing: Color,
}

/// Where the pointer was last while the image is dragged.
#[derive(Default)]
struct Drag(Option<Point>);

impl Widget<EditorMsg, Theme, Renderer> for Stage {
    fn size(&self) -> Size<Length> {
        Size::new(Fill, Fill)
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Drag>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Drag::default())
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        renderer.with_layer(*viewport, |renderer| {
            renderer.fill_quad(Quad { bounds, ..Quad::default() }, Color::from_rgba(0.0, 0.0, 0.0, 0.85));
            let image = self.rect + Vector::new(bounds.x, bounds.y);
            if let Some(shown) = image.intersection(&bounds) {
                renderer.fill_quad(Quad { bounds: shown, ..Quad::default() }, self.backing);
                page_image::draw(renderer, &self.picture, image, 0.0, shown);
            }
        });
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, EditorMsg>,
        _viewport: &Rectangle,
    ) {
        let drag = tree.state.downcast_mut::<Drag>();
        let Event::Mouse(event) = event else { return };
        if shell.is_event_captured() {
            return;
        }
        let bounds = layout.bounds();
        let at = cursor.position().map(|p| p - Vector::new(bounds.x, bounds.y));
        match event {
            mouse::Event::ButtonPressed(mouse::Button::Left) => match at {
                Some(at) if self.rect.contains(at) => drag.0 = Some(at),
                Some(_) => shell.publish(EditorMsg::Image(ImageMsg::CloseViewer)),
                None => {}
            },
            mouse::Event::ButtonReleased(mouse::Button::Left) => drag.0 = None,
            mouse::Event::CursorMoved { .. } => {
                if let (Some(from), Some(at)) = (drag.0, at) {
                    drag.0 = Some(at);
                    shell.publish(EditorMsg::Image(ImageMsg::Pan(at - from)));
                }
            }
            mouse::Event::WheelScrolled { delta } => {
                let steps = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y,
                    mouse::ScrollDelta::Pixels { y, .. } => *y / 60.0,
                };
                if let Some(at) = at {
                    shell.publish(EditorMsg::Image(ImageMsg::Zoom { steps, at }));
                }
            }
            _ => {}
        }
        // Nothing under the shade gets the mouse.
        shell.capture_event();
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        let bounds = layout.bounds();
        if tree.state.downcast_ref::<Drag>().0.is_some() {
            mouse::Interaction::Grabbing
        } else if cursor.position_in(bounds).is_some_and(|p| self.rect.contains(p)) {
            mouse::Interaction::Grab
        } else {
            mouse::Interaction::Idle
        }
    }
}

impl<'a> From<Stage> for Element<'a, EditorMsg> {
    fn from(stage: Stage) -> Self {
        Element::new(stage)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn viewer(width: f32, height: f32) -> Viewer {
        let picture = Picture::Raster(iced::widget::image::Handle::from_rgba(1, 1, vec![0; 4]));
        Viewer::new(picture, Size::new(width, height), "a.png".into())
    }

    const WINDOW: Size = Size::new(1096.0, 896.0);

    #[test]
    fn a_large_image_fits_the_window_and_a_small_one_keeps_its_pixels() {
        let large = viewer(2000.0, 1000.0);
        assert_eq!(large.scale(WINDOW), 0.5);
        assert_eq!(large.rect(WINDOW), Rectangle::new(Point::new(48.0, 198.0), Size::new(1000.0, 500.0)));
        let small = viewer(100.0, 50.0);
        assert_eq!(small.scale(WINDOW), 1.0);
        assert_eq!(small.rect(WINDOW), Rectangle::new(Point::new(498.0, 423.0), Size::new(100.0, 50.0)));
    }

    #[test]
    fn zooming_stops_at_its_limits() {
        let mut viewer = viewer(2000.0, 1000.0);
        viewer.zoom(100.0, Point::ORIGIN, WINDOW);
        assert_eq!(viewer.scale(WINDOW), 10.0);
        viewer.zoom(-100.0, Point::ORIGIN, WINDOW);
        assert_eq!(viewer.scale(WINDOW), 0.1);
    }
}
