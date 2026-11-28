use std::sync::atomic::{AtomicBool, Ordering};

use exwlshellev::WindowWrapper;
use iced_core::Clipboard;
use iced_core::clipboard::Kind;

static DISABLED: AtomicBool = AtomicBool::new(false);

/// A text clipboard the application serves itself, on the runtime's own Wayland connection,
/// in place of smithay-clipboard's, which opens a second state of the protocol over the same
/// socket (SherlockOS patch, `SHERLOCKOS.md`).
pub trait TextClipboard {
    fn read(&self, kind: Kind) -> Option<String>;
    fn write(&mut self, kind: Kind, contents: String);
}

static CUSTOM: std::sync::OnceLock<fn() -> Box<dyn TextClipboard>> = std::sync::OnceLock::new();

pub(crate) fn set_custom(make: fn() -> Box<dyn TextClipboard>) {
    let _ = CUSTOM.set(make);
}

pub(crate) fn custom() -> Option<Box<dyn TextClipboard>> {
    CUSTOM.get().map(|make| make())
}

pub(crate) fn set_disabled() {
    DISABLED.store(true, Ordering::Relaxed);
}

pub(crate) fn is_disabled() -> bool {
    DISABLED.load(Ordering::Relaxed)
}

pub struct ExWlShellClipboard {
    state: State,
}

enum State {
    Connected(window_clipboard::Clipboard),
    Custom(Box<dyn TextClipboard>),
    Unavailable,
}

impl ExWlShellClipboard {
    /// Creates a new [`Clipboard`] for the given window.
    pub fn connect(window: &WindowWrapper) -> Self {
        #[allow(unsafe_code)]
        let state = unsafe { window_clipboard::Clipboard::connect(window) }
            .ok()
            .map(State::Connected)
            .unwrap_or(State::Unavailable);

        Self { state }
    }

    /// The application's own clipboard.
    pub(crate) fn custom(clipboard: Box<dyn TextClipboard>) -> Self {
        Self {
            state: State::Custom(clipboard),
        }
    }

    /// Creates a new [`Clipboard`] that isn't associated with a window.
    /// This clipboard will never contain a copied value.
    #[allow(unused)]
    pub fn unconnected() -> Self {
        Self {
            state: State::Unavailable,
        }
    }

    /// Reads the current content of the [`Clipboard`] as text.
    pub fn read(&self, kind: Kind) -> Option<String> {
        match &self.state {
            State::Connected(clipboard) => match kind {
                Kind::Standard => clipboard.read().ok(),
                Kind::Primary => clipboard.read_primary().and_then(Result::ok),
            },
            State::Custom(clipboard) => clipboard.read(kind),
            State::Unavailable => None,
        }
    }

    /// Writes the given text contents to the [`Clipboard`].
    pub fn write(&mut self, kind: Kind, contents: String) {
        match &mut self.state {
            State::Connected(clipboard) => {
                let result = match kind {
                    Kind::Standard => clipboard.write(contents),
                    Kind::Primary => clipboard.write_primary(contents).unwrap_or(Ok(())),
                };

                match result {
                    Ok(()) => {}
                    Err(error) => {
                        log::warn!("error writing to clipboard: {error}");
                    }
                }
            }
            State::Custom(clipboard) => clipboard.write(kind, contents),
            State::Unavailable => {}
        }
    }
}

impl Clipboard for ExWlShellClipboard {
    fn read(&self, kind: Kind) -> Option<String> {
        self.read(kind)
    }

    fn write(&mut self, kind: Kind, contents: String) {
        self.write(kind, contents);
    }
}
