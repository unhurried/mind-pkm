//! An image in a rendered block: measured to the size its attributes give,
//! framed when bordered, and pressed, released over (a click) and
//! right-pressed.

use super::picture::{ImageLook, Picture};
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{Tree, Widget};
use iced::advanced::{Clipboard, Renderer as _, Shell, image as core_image, mouse, svg as core_svg};
use iced::{Color, Element, Event, Length, Rectangle, Renderer, Size, Theme, border};

/// The frame's color, in either theme.
pub const FRAME: Color = Color::BLACK;

pub struct PageImage<Message> {
    picture: Picture,
    look: ImageLook,
    on_press: Message,
    on_release: Message,
    on_right_press: Message,
}

pub fn page_image<Message>(
    picture: Picture,
    look: ImageLook,
    on_press: Message,
    on_release: Message,
    on_right_press: Message,
) -> PageImage<Message> {
    PageImage { picture, look, on_press, on_release, on_right_press }
}

/// The picture's own size, as the renderer reads it.
pub fn measure(renderer: &Renderer, picture: &Picture) -> Size {
    match picture {
        Picture::Raster(handle) => core_image::Renderer::measure_image(renderer, handle)
            .map_or(Size::ZERO, |s| Size::new(s.width as f32, s.height as f32)),
        Picture::Svg(handle) => {
            let s = core_svg::Renderer::measure_svg(renderer, handle);
            Size::new(s.width as f32, s.height as f32)
        }
    }
}

/// Draws the picture inside `bounds`, its frame taking the outer `frame`.
pub fn draw(renderer: &mut Renderer, picture: &Picture, bounds: Rectangle, frame: f32, clip: Rectangle) {
    let inner = Rectangle {
        x: bounds.x + frame,
        y: bounds.y + frame,
        width: bounds.width - 2.0 * frame,
        height: bounds.height - 2.0 * frame,
    };
    match picture {
        Picture::Raster(handle) => {
            core_image::Renderer::draw_image(renderer, core_image::Image::new(handle.clone()), inner, clip)
        }
        Picture::Svg(handle) => core_svg::Renderer::draw_svg(renderer, core_svg::Svg::new(handle.clone()), inner, clip),
    }
    if frame > 0.0
        && let Some(bounds) = bounds.intersection(&clip)
    {
        renderer.fill_quad(
            Quad { bounds, border: border::color(FRAME).width(frame), ..Quad::default() },
            Color::TRANSPARENT,
        );
    }
}

impl<Message: Clone> Widget<Message, Theme, Renderer> for PageImage<Message> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn layout(&mut self, _tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let size = self.look.size(measure(renderer, &self.picture), limits.max().width);
        let frame = 2.0 * self.look.frame();
        layout::Node::new(Size::new(size.width + frame, size.height + frame))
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
        draw(renderer, &self.picture, layout.bounds(), self.look.frame(), *viewport);
    }

    fn update(
        &mut self,
        _tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        if shell.is_event_captured() || !cursor.is_over(layout.bounds()) {
            return;
        }
        let message = match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => &self.on_press,
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => &self.on_release,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => &self.on_right_press,
            _ => return,
        };
        shell.publish(message.clone());
        shell.capture_event();
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) { mouse::Interaction::Pointer } else { mouse::Interaction::None }
    }
}

impl<'a, Message: Clone + 'a> From<PageImage<Message>> for Element<'a, Message> {
    fn from(image: PageImage<Message>) -> Self {
        Element::new(image)
    }
}
