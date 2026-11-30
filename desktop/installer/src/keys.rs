//! The installer at the keyboard: Tab and Shift + Tab move the focus through the page's
//! controls in their visual order (`sherlock_ui::focus`), the focused control scrolled into view;
//! Enter answers the page when no control takes it; Escape goes back when it is safe.

use iced::advanced::widget::operation::{self, Operation, Outcome, Scrollable};
use iced::advanced::widget::{self, Id};
use iced::keyboard::{self, Key, key::Named};
use iced::widget::scrollable::AbsoluteOffset;
use iced::{Rectangle, Task, Vector};
use sherlock_ui::focus::{self, Direction};

/// The page's scroller, and the list of the keyboards, scrolled to the focused control.
pub const PAGE: &str = "installer-page";
pub const LIST: &str = "installer-list";

/// What a key no control took asks of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Focus(Direction),
    /// Enter: the page's answer.
    Enter,
    /// Escape: back.
    Escape,
}

/// For `keyboard::listen().filter_map`: only the keys the focused control left (iced gives
/// them as ignored), so that Enter on a button or a card is that control's.
pub fn press(event: keyboard::Event) -> Option<Press> {
    if let Some(direction) = focus::tab(event.clone()) {
        return Some(Press::Focus(direction));
    }
    match event {
        keyboard::Event::KeyPressed {
            key: Key::Named(Named::Enter),
            repeat: false,
            ..
        } => Some(Press::Enter),
        keyboard::Event::KeyPressed {
            key: Key::Named(Named::Escape),
            ..
        } => Some(Press::Escape),
        _ => None,
    }
}

/// Moves the focus, then scrolls the control into view.
pub fn advance<T: Send + 'static>(direction: Direction) -> Task<T> {
    focus::advance::<T>(direction).chain(widget::operate(reveal()).discard())
}

/// A scroller with an id: its id, viewport, content and scroll.
type Scroller = (Id, Rectangle, Rectangle, Vector);

/// Where the focused control is, and the scrollers around.
#[derive(Default)]
struct Found {
    scrollers: Vec<Scroller>,
    focused: Option<Rectangle>,
}

impl Operation<Found> for Found {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Found>)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        if let Some(id) = id {
            self.scrollers
                .push((id.clone(), bounds, content, translation));
        }
    }

    fn focusable(
        &mut self,
        _id: Option<&Id>,
        bounds: Rectangle,
        state: &mut dyn operation::Focusable,
    ) {
        if state.is_focused() {
            self.focused = Some(bounds);
        }
    }

    fn finish(&self) -> Outcome<Found> {
        Outcome::Some(Found {
            scrollers: self.scrollers.clone(),
            focused: self.focused,
        })
    }
}

/// The scroll each scroller needs for `focused` to be seen whole, the innermost first; the
/// margin keeps the focus ring in view.
pub fn offsets(scrollers: &[Scroller], focused: Rectangle, margin: f32) -> Vec<(Id, f32)> {
    let mut seen = focused;
    let mut moves = Vec::new();
    for (id, bounds, content, translation) in scrollers.iter().rev() {
        let inside = seen.y >= content.y && seen.y + seen.height <= content.y + content.height;
        if !inside {
            continue;
        }
        let top = seen.y - margin - bounds.y;
        let bottom = seen.y + seen.height + margin - (bounds.y + bounds.height);
        let max = (content.height - bounds.height).max(0.0);
        let offset = if top < translation.y {
            top
        } else if bottom > translation.y {
            bottom
        } else {
            translation.y
        }
        .clamp(0.0, max);
        if offset != translation.y {
            moves.push((id.clone(), offset));
        }
        // As the scroller around sees it: moved, and cut to the viewport.
        seen = Rectangle {
            y: seen.y - offset,
            ..seen
        }
        .intersection(bounds)
        .unwrap_or(*bounds);
    }
    moves
}

struct Scroll(Vec<(Id, f32)>);

impl Operation<()> for Scroll {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<()>)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        _bounds: Rectangle,
        _content: Rectangle,
        _translation: Vector,
        state: &mut dyn Scrollable,
    ) {
        if let Some((_, y)) = self.0.iter().find(|(target, _)| Some(target) == id) {
            state.scroll_to(AbsoluteOffset {
                x: None,
                y: Some(*y),
            });
        }
    }
}

/// Scrolls the page and the list so that the focused control shows whole.
pub fn reveal() -> impl Operation<()> {
    operation::then(Found::default(), |found| {
        let margin = sherlock_ui::metrics::FOCUS_RING_GAP + sherlock_ui::metrics::FOCUS_RING_WIDTH;
        Scroll(match found.focused {
            Some(focused) => offsets(&found.scrollers, focused, 2.0 * margin),
            None => Vec::new(),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(y: f32, height: f32) -> Rectangle {
        Rectangle {
            x: 0.0,
            y,
            width: 100.0,
            height,
        }
    }

    #[test]
    fn a_control_below_the_viewport_is_scrolled_up_to() {
        let page = (
            Id::new(PAGE),
            rect(0.0, 300.0),
            rect(0.0, 900.0),
            Vector::ZERO,
        );
        // Below: its bottom at the viewport's.
        let moves = offsets(std::slice::from_ref(&page), rect(500.0, 60.0), 0.0);
        assert_eq!(moves, vec![(Id::new(PAGE), 260.0)]);
        // In view: nothing moves.
        assert!(offsets(std::slice::from_ref(&page), rect(100.0, 60.0), 0.0).is_empty());
        // Above the scroll: its top at the viewport's.
        let scrolled = (page.0.clone(), page.1, page.2, Vector::new(0.0, 400.0));
        let moves = offsets(&[scrolled], rect(100.0, 60.0), 0.0);
        assert_eq!(moves, vec![(Id::new(PAGE), 100.0)]);
    }

    #[test]
    fn the_keys_no_control_took_are_read() {
        let pressed = |key, modifiers| keyboard::Event::KeyPressed {
            key,
            modified_key: Key::Unidentified,
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        };
        let none = keyboard::Modifiers::empty();
        let tab = Key::Named(Named::Tab);
        assert_eq!(
            press(pressed(tab.clone(), none)),
            Some(Press::Focus(Direction::Next))
        );
        assert_eq!(
            press(pressed(tab, keyboard::Modifiers::SHIFT)),
            Some(Press::Focus(Direction::Previous))
        );
        assert_eq!(
            press(pressed(Key::Named(Named::Enter), none)),
            Some(Press::Enter)
        );
        assert_eq!(
            press(pressed(Key::Named(Named::Escape), none)),
            Some(Press::Escape)
        );
        assert_eq!(press(pressed(Key::Character("a".into()), none)), None);
    }
}
