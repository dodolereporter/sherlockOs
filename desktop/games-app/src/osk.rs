//! The on-screen keyboard (lot J-28): text typed with a controller, AZERTY as the system's
//! default keyboard, French accents on their own keys. The library's search uses it, the Quick
//! Access menu's Wi-Fi password will. A physical keyboard types into it too.

use crate::focus::{Focus, Rows};

/// A key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Shift,
    Backspace,
    Space,
    Done,
}

/// The keys, by rows.
pub const LAYOUT: [&[Key]; 5] = {
    use Key::*;
    [
        &[
            Char('1'),
            Char('2'),
            Char('3'),
            Char('4'),
            Char('5'),
            Char('6'),
            Char('7'),
            Char('8'),
            Char('9'),
            Char('0'),
        ],
        &[
            Char('a'),
            Char('z'),
            Char('e'),
            Char('r'),
            Char('t'),
            Char('y'),
            Char('u'),
            Char('i'),
            Char('o'),
            Char('p'),
        ],
        &[
            Char('q'),
            Char('s'),
            Char('d'),
            Char('f'),
            Char('g'),
            Char('h'),
            Char('j'),
            Char('k'),
            Char('l'),
            Char('m'),
        ],
        &[
            Shift,
            Char('w'),
            Char('x'),
            Char('c'),
            Char('v'),
            Char('b'),
            Char('n'),
            Char('é'),
            Char('è'),
            Backspace,
        ],
        &[Char('à'), Char('ç'), Char('\''), Char('-'), Space, Done],
    ]
};

/// Characters kept at most.
const MAX: usize = 128;

/// What is being typed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Keyboard {
    pub text: String,
    /// The next letter in capitals.
    pub upper: bool,
    pub focus: Focus,
    /// Shown as dots (a password).
    pub secret: bool,
}

/// What a key did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Typed,
    Done,
}

impl Keyboard {
    pub fn new(text: &str, secret: bool) -> Self {
        Self {
            text: text.to_owned(),
            focus: Focus::at(1, 0),
            secret,
            upper: false,
        }
    }

    pub fn rows() -> Rows {
        Rows(LAYOUT.iter().map(|r| r.len()).collect())
    }

    pub fn key(&self, at: Focus) -> Option<Key> {
        LAYOUT.get(at.row).and_then(|r| r.get(at.column)).copied()
    }

    /// What `key` does to the text.
    pub fn press(&mut self, key: Key) -> Outcome {
        match key {
            Key::Char(c) => {
                if self.upper {
                    self.type_text(&c.to_uppercase().to_string());
                    self.upper = false;
                } else {
                    self.type_text(&c.to_string());
                }
            }
            Key::Shift => self.upper = !self.upper,
            Key::Backspace => {
                self.text.pop();
            }
            Key::Space => self.type_text(" "),
            Key::Done => return Outcome::Done,
        }
        Outcome::Typed
    }

    /// Types `text`, without control characters, `MAX` characters at most in all.
    pub fn type_text(&mut self, text: &str) {
        for c in text.chars().filter(|c| !c.is_control()) {
            if self.text.chars().count() >= MAX {
                return;
            }
            self.text.push(c);
        }
    }

    /// What the field shows.
    pub fn shown(&self) -> String {
        if self.secret {
            "•".repeat(self.text.chars().count())
        } else {
            self.text.clone()
        }
    }
}

/// `text` without case nor accents, to match a game's name.
pub fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            other => other,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn types_with_capitals_accents_and_erases() {
        let mut keyboard = Keyboard::new("", false);
        assert_eq!(keyboard.press(Key::Shift), Outcome::Typed);
        keyboard.press(Key::Char('h'));
        keyboard.press(Key::Char('é'));
        keyboard.press(Key::Space);
        keyboard.press(Key::Char('z'));
        assert_eq!(keyboard.text, "Hé z");
        keyboard.press(Key::Backspace);
        assert_eq!(keyboard.text, "Hé ");
        assert_eq!(keyboard.press(Key::Done), Outcome::Done);
        keyboard.type_text("a\nb\u{7}");
        assert_eq!(keyboard.text, "Hé ab", "no control character");
        keyboard.type_text(&"x".repeat(500));
        assert_eq!(keyboard.text.chars().count(), MAX);
        let secret = Keyboard::new("abc", true);
        assert_eq!(secret.shown(), "•••");
    }

    #[test]
    fn its_rows_follow_the_layout() {
        let rows = Keyboard::rows();
        assert_eq!(rows.0, [10, 10, 10, 10, 6]);
        let keyboard = Keyboard::new("", false);
        assert_eq!(keyboard.key(Focus::at(1, 0)), Some(Key::Char('a')));
        assert_eq!(keyboard.key(Focus::at(4, 5)), Some(Key::Done));
        assert_eq!(keyboard.key(Focus::at(9, 9)), None);
        assert_eq!(fold("Héliotrope Çà"), "heliotrope ca");
    }
}
