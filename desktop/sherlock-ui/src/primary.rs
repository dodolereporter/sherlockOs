//! The primary selection of the text fields (lot E-17), as on every Linux desktop: selecting
//! text copies it, the middle button pastes it where it is pressed. iced's fields know neither:
//! `primary(content)` wraps a whole window and adds both to the fields inside it.
//!
//! - After a release of the left button or of a key, the field that has the focus is read
//!   from the tree of widgets: a selection that is not empty, and changed, is written to the
//!   clipboard as `Kind::Primary`.
//! - A press of the middle button over a field reads `Kind::Primary`; when it holds text, the
//!   field receives a click there (it takes the focus, its cursor goes under the pointer) and
//!   the text as an input method's commit, which it inserts at its cursor as typed text.
//!
//! The clipboard is the runtime's: on Wayland, Evidence and Control Room serve it themselves
//! (`zwp_primary_selection_v1`, on the thread of their text clipboard).

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{self, Id, Operation, Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget, clipboard::Kind, mouse, overlay};
use iced::widget::text_input::{self, Value};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector};

type Paragraph = <Renderer as iced::advanced::text::Renderer>::Paragraph;

/// What a field shows for each character of a password: never copied.
const SECRET: char = '•';

/// Adds the primary selection to the fields of `content`.
pub fn primary<'a, Message: 'a>(content: impl Into<Element<'a, Message>>) -> Primary<'a, Message> {
    Primary {
        content: content.into(),
    }
}

pub struct Primary<'a, Message> {
    content: Element<'a, Message>,
}

/// The last text written, not to write it again on each release.
#[derive(Debug, Default)]
struct State {
    written: Option<String>,
}

/// The selected text of the focused field in `tree`, if any.
pub fn selected(tree: &Tree) -> Option<String> {
    if tree.tag == tree::Tag::of::<text_input::State<Paragraph>>() {
        let state = tree.state.downcast_ref::<text_input::State<Paragraph>>();
        if !state.is_focused() {
            return None;
        }
        let value = Value::new(widget::operation::TextInput::text(state));
        let (start, end) = state.cursor().selection(&value)?;
        let text = value.select(start, end).to_string();
        return (!text.is_empty() && !text.chars().all(|c| c == SECRET)).then_some(text);
    }
    tree.children.iter().find_map(selected)
}

/// Whether a field of `content` lies under `point`.
fn field_at(
    content: &mut Element<'_, impl Sized>,
    tree: &mut Tree,
    layout: Layout<'_>,
    renderer: &Renderer,
    point: iced::Point,
) -> bool {
    struct Fields(Vec<Rectangle>);
    impl<T> Operation<T> for Fields {
        fn text_input(
            &mut self,
            _id: Option<&Id>,
            bounds: Rectangle,
            _state: &mut dyn widget::operation::TextInput,
        ) {
            self.0.push(bounds);
        }
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
            operate(self);
        }
    }
    let mut fields = Fields(Vec::new());
    content
        .as_widget_mut()
        .operate(tree, layout, renderer, &mut fields);
    fields.0.iter().any(|b| b.contains(point))
}

impl<Message> Widget<Message, Theme, Renderer> for Primary<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let content = &mut self.content;
        let child = &mut tree.children[0];
        if let Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Middle)) = event
            && let Some(at) = cursor.position()
            && field_at(content, child, layout, renderer, at)
            && let Some(text) = clipboard.read(Kind::Primary)
        {
            // A click puts the field's cursor under the pointer; the text comes as typed.
            let events = [
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
                Event::InputMethod(iced::advanced::input_method::Event::Commit(text)),
            ];
            // Each in a shell of its own: a widget skips an event already captured.
            for event in &events {
                let mut messages = Vec::new();
                let mut own = Shell::new(&mut messages);
                content.as_widget_mut().update(
                    child, event, layout, cursor, renderer, clipboard, &mut own, viewport,
                );
                shell.merge(own, |m| m);
            }
            shell.capture_event();
            return;
        }
        content.as_widget_mut().update(
            child, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
        let released = matches!(
            event,
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                | Event::Keyboard(iced::keyboard::Event::KeyReleased { .. })
        );
        if !released {
            return;
        }
        let text = selected(&tree.children[0]);
        let state = tree.state.downcast_mut::<State>();
        if let Some(text) = text
            && state.written.as_ref() != Some(&text)
        {
            clipboard.write(Kind::Primary, text.clone());
            state.written = Some(text);
        }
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
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message: 'a> From<Primary<'a, Message>> for Element<'a, Message> {
    fn from(primary: Primary<'a, Message>) -> Self {
        Element::new(primary)
    }
}
