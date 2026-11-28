//! The primary selection of the fields (lot E-17): a selection made in a field is written to
//! the clipboard as `Kind::Primary`, and a press of the middle button over a field pastes it
//! where it is pressed.

use iced::advanced::clipboard::{Clipboard, Kind};
use iced::advanced::renderer::Headless as _;
use iced::keyboard::{self, Key, Modifiers, key::Named};
use iced::widget::{column, text_input};
use iced::{Event, Point, Size, mouse};
use iced_runtime::user_interface::{Cache, UserInterface};
use sherlock_ui::primary::primary;
use sherlock_ui::typography;

const SIZE: Size = Size::new(300.0, 80.0);

/// A clipboard that keeps what is written, by kind.
#[derive(Default)]
struct Kept {
    standard: Option<String>,
    primary: Option<String>,
}

impl Clipboard for Kept {
    fn read(&self, kind: Kind) -> Option<String> {
        match kind {
            Kind::Standard => self.standard.clone(),
            Kind::Primary => self.primary.clone(),
        }
    }

    fn write(&mut self, kind: Kind, contents: String) {
        match kind {
            Kind::Standard => self.standard = Some(contents),
            Kind::Primary => self.primary = Some(contents),
        }
    }
}

/// A field of `value`, 40 high at the top, and nothing under it.
fn run(value: &str, events: &[Event], at: Point, clipboard: &mut Kept) -> Vec<String> {
    let Some(mut renderer) = iced::futures::executor::block_on(iced::Renderer::new(
        typography::UI,
        iced::Pixels(typography::UI_SIZE),
        Some("tiny-skia"),
    )) else {
        panic!("tiny-skia starts without a screen");
    };
    let field = text_input("", value)
        .on_input(|v| v)
        .padding(10)
        .size(typography::UI_SIZE);
    let view = primary(column![field]);
    let mut ui = UserInterface::build(view, SIZE, Cache::default(), &mut renderer);
    let mut messages = Vec::new();
    for event in events {
        let _ = ui.update(
            std::slice::from_ref(event),
            mouse::Cursor::Available(at),
            &mut renderer,
            clipboard,
            &mut messages,
        );
    }
    messages
}

fn left(pressed: bool) -> Event {
    Event::Mouse(if pressed {
        mouse::Event::ButtonPressed(mouse::Button::Left)
    } else {
        mouse::Event::ButtonReleased(mouse::Button::Left)
    })
}

fn key(named: Named, modifiers: Modifiers, pressed: bool) -> Event {
    let key = Key::Named(named);
    Event::Keyboard(if pressed {
        keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key.clone(),
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        }
    } else {
        keyboard::Event::KeyReleased {
            key: key.clone(),
            modified_key: key,
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            modifiers,
        }
    })
}

#[test]
fn a_selection_is_copied_to_the_primary_selection() {
    let mut clipboard = Kept::default();
    let inside = Point::new(150.0, 18.0);
    // A click puts the cursor in the field; Shift+Home selects back to the start.
    let events = [
        left(true),
        left(false),
        key(Named::End, Modifiers::empty(), true),
        key(Named::End, Modifiers::empty(), false),
        Event::Keyboard(keyboard::Event::ModifiersChanged(Modifiers::SHIFT)),
        key(Named::Home, Modifiers::SHIFT, true),
        key(Named::Home, Modifiers::SHIFT, false),
    ];
    let _ = run("bonjour", &events, inside, &mut clipboard);
    assert_eq!(clipboard.primary.as_deref(), Some("bonjour"));
    assert_eq!(clipboard.standard, None, "the clipboard is left alone");
}

#[test]
fn the_middle_button_pastes_where_it_is_pressed() {
    let mut clipboard = Kept {
        primary: Some(String::from("monde")),
        ..Kept::default()
    };
    let middle = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Middle));
    // Over the field: the text comes in, as typed.
    let messages = run(
        "",
        std::slice::from_ref(&middle),
        Point::new(150.0, 18.0),
        &mut clipboard,
    );
    assert_eq!(messages.last().map(String::as_str), Some("monde"));
    // Under it: nothing.
    let messages = run("", &[middle], Point::new(150.0, 70.0), &mut clipboard);
    assert!(messages.is_empty(), "{messages:?}");
}
