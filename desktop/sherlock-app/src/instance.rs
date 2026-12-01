//! One application at a time (ADR 0058, section 6): the first one listens on
//! `$XDG_RUNTIME_DIR/sherlock-app.sock`; a second `sherlock-app` (the dock's icon, the
//! launcher handing a conversation over) sends it one line and leaves: `show`, `new`, or
//! `open <id>`. Anything else is ignored. The runtime folder is the user's alone.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Duration;

use iced::futures::Stream;
use iced::futures::channel::mpsc;
use sherlock_conversations::Id;

/// Name of the socket in the runtime folder.
pub const SOCKET: &str = "sherlock-app.sock";
/// The longest line read: `attach` and a path.
const MAX_LINE: u64 = 4200;

/// `path` to attach: absolute, plain, 4096 bytes at most.
fn attach(path: &str) -> Option<Asked> {
    let plain = path.starts_with('/') && path.len() <= 4096 && !path.chars().any(char::is_control);
    plain.then(|| Asked::Attach(std::path::PathBuf::from(path)))
}
const TIMEOUT: Duration = Duration::from_secs(2);

/// What another start asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    Show,
    New,
    Open(Id),
    /// A file to attach to the next request (lot A-28f): from Evidence's « Ouvrir avec », or a
    /// file dropped on Sherlock in the dock. An absolute path.
    Attach(std::path::PathBuf),
}

impl Asked {
    pub fn line(&self) -> String {
        match self {
            Self::Show => "show".into(),
            Self::New => "new".into(),
            Self::Open(id) => format!("open {id}"),
            Self::Attach(path) => format!("attach {}", path.display()),
        }
    }

    pub fn parse(line: &str) -> Option<Self> {
        match line.trim() {
            "show" => Some(Self::Show),
            "new" => Some(Self::New),
            other if other.starts_with("attach ") => attach(&other["attach ".len()..]),
            other => Id::parse(other.strip_prefix("open ")?).map(Self::Open),
        }
    }

    /// What the command line asks: `--new`, `--open <id>`, `--attach <path>`, or nothing (show);
    /// `--attach` alone shows the window too.
    pub fn from_args(mut args: impl Iterator<Item = String>) -> Option<Self> {
        match args.next().as_deref() {
            None => Some(Self::Show),
            Some("--new") => Some(Self::New),
            Some("--open") => args.next().as_deref().and_then(Id::parse).map(Self::Open),
            // The desktop entry's `--attach %f`: started from the menu, without a file, `%f` is
            // dropped and the window shows itself.
            Some("--attach") => match args.next() {
                None => Some(Self::Show),
                Some(path) => attach(&path),
            },
            Some(_) => None,
        }
    }
}

/// The asks of later starts, until the window takes them.
static ASKED: OnceLock<Mutex<Option<mpsc::UnboundedReceiver<Asked>>>> = OnceLock::new();

/// `$XDG_RUNTIME_DIR/sherlock-app.sock`, if the runtime folder is known.
pub fn socket_path() -> Option<PathBuf> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from)?;
    dir.is_absolute().then(|| dir.join(SOCKET))
}

/// Hands `asked` to an application already running at `path` (`true`: this one leaves), or
/// becomes the one that listens there.
pub fn hand_over(path: Option<&Path>, asked: &Asked) -> bool {
    let Some(path) = path else {
        return false;
    };
    if let Ok(mut stream) = UnixStream::connect(path) {
        let _ = stream.set_write_timeout(Some(TIMEOUT));
        if stream
            .write_all(format!("{}\n", asked.line()).as_bytes())
            .is_ok()
        {
            return true;
        }
    }
    // Nobody answers: a socket left by an application that died.
    let _ = std::fs::remove_file(path);
    match UnixListener::bind(path) {
        Ok(listener) => listen(listener),
        Err(error) => tracing::warn!(%error, "another start cannot reach this application"),
    }
    false
}

fn listen(listener: UnixListener) {
    let (sender, receiver) = mpsc::unbounded();
    let _ = ASKED.set(Mutex::new(Some(receiver)));
    let started = std::thread::Builder::new()
        .name("instance".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = stream.set_read_timeout(Some(TIMEOUT));
                let mut line = String::new();
                let read = BufReader::new(stream.take(MAX_LINE)).read_line(&mut line);
                if let (Ok(_), Some(asked)) = (read, Asked::parse(&line))
                    && sender.unbounded_send(asked).is_err()
                {
                    return;
                }
            }
        });
    if let Err(error) = started {
        tracing::warn!(%error, "another start cannot reach this application");
    }
}

/// The asks, for the subscription: the first call takes them.
pub fn asked() -> impl Stream<Item = Asked> {
    use iced::futures::StreamExt;
    let taken = ASKED
        .get()
        .and_then(|m| m.lock().unwrap_or_else(PoisonError::into_inner).take());
    match taken {
        Some(receiver) => receiver.boxed(),
        None => iced::futures::stream::empty().boxed(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_show_new_or_open_with_an_id() {
        let id = Id::new().unwrap();
        for asked in [Asked::Show, Asked::New, Asked::Open(id.clone())] {
            assert_eq!(Asked::parse(&format!("{}\n", asked.line())), Some(asked));
        }
        assert_eq!(Asked::parse("open ../../x"), None);
        assert_eq!(Asked::parse("quit"), None);
        let args = |a: &[&str]| Asked::from_args(a.iter().map(|s| s.to_string()));
        assert_eq!(args(&[]), Some(Asked::Show));
        assert_eq!(args(&["--new"]), Some(Asked::New));
        assert_eq!(args(&["--open", id.as_str()]), Some(Asked::Open(id)));
        assert_eq!(args(&["--open", "nope"]), None);
        let notes = Asked::Attach("/home/camille/notes.txt".into());
        assert_eq!(
            args(&["--attach", "/home/camille/notes.txt"]),
            Some(notes.clone())
        );
        assert_eq!(Asked::parse(&notes.line()), Some(notes));
        assert_eq!(args(&["--attach", "relatif.txt"]), None);
        // The menu's start of `Exec=sherlock-app --attach %f`, without a file.
        assert_eq!(args(&["--attach"]), Some(Asked::Show));
        assert_eq!(Asked::parse("attach /a\u{1b}b"), None);
    }
}
