//! Holds input while the destination of an up/down move is being laid out.
//! Each held event goes through the normal widgets after the previous event's update.

use super::{EditorMsg, LiveMsg};
use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::{self, Id, Operation, Tree, Widget, operation, tree};
use iced::advanced::{Clipboard, Shell, clipboard, input_method};
use iced::keyboard::{self, Key, key::Named};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Task, Theme, Vector, mouse};
use std::cell::Cell;

pub(super) struct DeferredInput<'a> {
    id: Id,
    content: Element<'a, EditorMsg>,
    blocked: bool,
}

#[derive(Debug, Clone)]
pub struct HeldInput {
    event: Event,
    cursor: mouse::Cursor,
}

impl<'a> DeferredInput<'a> {
    pub fn wrap(content: impl Into<Element<'a, EditorMsg>>, id: Id, blocked: bool) -> Element<'a, EditorMsg> {
        Element::new(Self { id, content: content.into(), blocked })
    }
}

impl Widget<EditorMsg, Theme, Renderer> for DeferredInput<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<DeferredInput<'static>>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(self.blocked)
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        *tree.state.downcast_mut::<bool>() = self.blocked;
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.content.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport)
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, op: &mut dyn Operation) {
        let child = self.content.as_widget_mut();
        child.operate(&mut tree.children[0], layout, renderer, op);
        let mut event = ReplayEvent(None);
        op.custom(Some(&self.id), layout.bounds(), &mut event);
        if let Some(HeldInput { event, cursor }) = event.0 {
            let mut messages = Vec::new();
            let mut shell = Shell::new(&mut messages);
            child.update(
                &mut tree.children[0],
                &event,
                layout,
                cursor,
                renderer,
                &mut clipboard::Null,
                &mut shell,
                &layout.bounds(),
            );
            // The editor handles the same uncaptured shortcuts as the window subscription.
            if !shell.is_event_captured()
                && let Event::Keyboard(key) = event
                && crate::app::keys::forwarded(&key)
            {
                shell.publish(EditorMsg::Key(key));
            }
            op.custom(Some(&self.id), layout.bounds(), &mut ReplayMessages(messages));
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, EditorMsg>,
        viewport: &Rectangle,
    ) {
        let child = self.content.as_widget_mut();
        let child_tree = &mut tree.children[0];
        let input = match event {
            Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) => *key != Key::Named(Named::Escape),
            Event::InputMethod(input_method::Event::Commit(_)) => true,
            _ => false,
        };
        let blocked = tree.state.downcast_mut::<bool>();
        // A click that follows a held key must not move the caret before that key is replayed.
        if *blocked && (input || matches!(event, Event::Mouse(_))) {
            shell.publish(EditorMsg::DeferredInput(HeldInput { event: event.clone(), cursor }));
            shell.capture_event();
            return;
        }
        if !input {
            child.update(child_tree, event, layout, cursor, renderer, clipboard, shell, viewport);
            return;
        }
        let mut messages = Vec::new();
        let mut child_shell = Shell::new(&mut messages);
        child.update(child_tree, event, layout, cursor, renderer, clipboard, &mut child_shell, viewport);
        let moves = Cell::new(false);
        shell.merge(child_shell, |msg| {
            // Iced can deliver more events against the same view before App::update.
            moves.set(moves.get() || matches!(msg, EditorMsg::Live(LiveMsg::VerticalEdge { .. })));
            msg
        });
        *blocked |= moves.get();
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, EditorMsg, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout, renderer, viewport, translation)
    }
}

struct ReplayEvent(Option<HeldInput>);
struct ReplayMessages(Vec<EditorMsg>);

struct Replay {
    target: Id,
    event: Option<HeldInput>,
    messages: Vec<EditorMsg>,
}

impl Operation<Vec<EditorMsg>> for Replay {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Vec<EditorMsg>>)) {
        operate(self);
    }

    fn custom(&mut self, id: Option<&Id>, _: Rectangle, state: &mut dyn std::any::Any) {
        if id != Some(&self.target) {
            return;
        }
        if let Some(event) = state.downcast_mut::<ReplayEvent>() {
            event.0 = self.event.take();
        } else if let Some(messages) = state.downcast_mut::<ReplayMessages>() {
            self.messages = std::mem::take(&mut messages.0);
        }
    }

    fn finish(&self) -> operation::Outcome<Vec<EditorMsg>> {
        operation::Outcome::Some(self.messages.clone())
    }
}

pub(super) fn replay(target: Id, event: HeldInput) -> Task<EditorMsg> {
    widget::operate(Replay { target, event: Some(event), messages: Vec::new() }).map(EditorMsg::ReplayedInput)
}
