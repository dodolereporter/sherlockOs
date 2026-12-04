//! Opening Sherlock from the other programs (lot A-32): a request written in the field of his
//! panel, with the context of where it comes from (paths, a page, an error), never sent.
//!
//! The panel is the launcher's resident service: `ask <request>` on
//! `$XDG_RUNTIME_DIR/launcher.sock` (`docs/launcher.md`, « Resident service »). Nothing runs
//! from here: the user reads the request, sends it, and every step Sherlock plans then goes
//! through the consent window as always. The programs that ask (Evidence, Control Room, the
//! watchers, the update notifier) depend on this module alone, not on the launcher.

use std::io::{self, Read as _, Write as _};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::t;

/// The longest request, in bytes: the service refuses a longer line.
pub const MAX_ASK: usize = 1024;

/// The service's socket, in the runtime folder.
pub const SOCKET: &str = "launcher.sock";

/// How long a client waits for the service.
const TIMEOUT: Duration = Duration::from_secs(1);

/// What Sherlock is asked about a selection of files (Evidence's « Demander à Sherlock »).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum About {
    Explain,
    Summarize,
    Tidy,
    Rename,
    Convert,
    Duplicates,
}

impl About {
    /// The request for `paths`, written for the panel: the paths are named between quotes, as
    /// many as fit, the others counted. `None` without a path.
    pub fn request(self, paths: &[PathBuf]) -> Option<String> {
        let count = paths.len();
        if count == 0 {
            return None;
        }
        let key = match self {
            Self::Explain => "sherlock-ask-explain",
            Self::Summarize => "sherlock-ask-summarize",
            Self::Tidy => "sherlock-ask-tidy",
            Self::Rename => "sherlock-ask-rename",
            Self::Convert => "sherlock-ask-convert",
            Self::Duplicates => "sherlock-ask-duplicates",
        };
        // The text around the paths is measured first: they take the room that is left.
        let bare = crate::i18n::translate(
            key,
            &[
                ("count", crate::i18n::Value::from(count)),
                ("paths", crate::i18n::Value::from("")),
            ],
        );
        let room = MAX_ASK.saturating_sub(bare.len());
        let named = name_paths(paths, room);
        let request = crate::i18n::translate(
            key,
            &[
                ("count", crate::i18n::Value::from(count)),
                ("paths", crate::i18n::Value::from(named)),
            ],
        );
        line(&request)
    }
}

/// `paths` between quotes, separated by commas, in `room` bytes at most: the first ones, then
/// « et N autres » for those left out. At least the first one is always named.
pub fn name_paths(paths: &[PathBuf], room: usize) -> String {
    let mut named = String::new();
    for (index, path) in paths.iter().enumerate() {
        let one = format!("« {} »", path.display());
        let left = paths.len() - index - 1;
        let more = if left > 0 {
            t!("sherlock-ask-more", count = left)
        } else {
            String::new()
        };
        let separator = if named.is_empty() { "" } else { ", " };
        let fits = named.len() + separator.len() + one.len() + 1 + more.len() <= room;
        if !fits && index > 0 {
            let left = paths.len() - index;
            named.push(' ');
            named.push_str(&t!("sherlock-ask-more", count = left));
            return named;
        }
        named.push_str(separator);
        named.push_str(&one);
    }
    named
}

/// `request` as the service takes it: one plain line, the control characters (a new line in a
/// file's name) turned into spaces, at most `MAX_ASK` bytes. `None` when nothing is left.
pub fn line(request: &str) -> Option<String> {
    let plain: String = request
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let plain = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut end = plain.len().min(MAX_ASK);
    while !plain.is_char_boundary(end) {
        end -= 1;
    }
    let plain = plain[..end].trim_end();
    (!plain.is_empty()).then(|| plain.to_owned())
}

/// The socket of the session's service: `$XDG_RUNTIME_DIR/launcher.sock`.
pub fn session_socket() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
    dir.is_absolute().then(|| dir.join(SOCKET))
}

/// Hands `request` to the service listening at `socket`: its panel opens with the request in
/// its field. An error when nobody listens or the service refuses.
pub fn send(socket: &Path, request: &str) -> io::Result<()> {
    let line = line(request).ok_or_else(|| io::Error::other("empty request"))?;
    let mut stream = UnixStream::connect(socket)?;
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    stream.write_all(format!("ask {line}\n").as_bytes())?;
    let mut reply = String::new();
    stream.take(16).read_to_string(&mut reply)?;
    match reply.trim() {
        "ok" => Ok(()),
        other => Err(io::Error::other(format!("the launcher answered {other:?}"))),
    }
}

/// `send` to the session's service, on a thread of its own: a click never waits for it. A
/// service that does not answer is logged, nothing more.
pub fn ask_in_background(request: String) {
    ask_at(session_socket(), request);
}

/// `ask_in_background` to the service at `socket`: the tests give their own.
pub fn ask_at(socket: Option<PathBuf>, request: String) {
    let spawned = std::thread::Builder::new()
        .name(String::from("ask-sherlock"))
        .spawn(move || {
            let sent = match &socket {
                Some(socket) => send(socket, &request),
                None => Err(io::Error::other("no XDG_RUNTIME_DIR")),
            };
            if let Err(error) = sent {
                tracing::warn!(%error, "Sherlock's panel did not take the request");
            }
        });
    if let Err(error) = spawned {
        tracing::warn!(%error, "cannot ask Sherlock");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_is_one_plain_bounded_line() {
        assert_eq!(line("  a\tb\nc  ").as_deref(), Some("a b c"));
        assert_eq!(line(" \n"), None);
        let long = line(&"é".repeat(MAX_ASK)).expect("a line");
        assert!(long.len() <= MAX_ASK);
    }

    #[test]
    fn the_paths_are_named_as_far_as_they_fit() {
        let paths: Vec<PathBuf> = (0..40)
            .map(|n| PathBuf::from(format!("/home/camille/Documents/rapport-{n:02}.pdf")))
            .collect();
        let all = name_paths(&paths[..2], 400);
        assert_eq!(
            all,
            "« /home/camille/Documents/rapport-00.pdf », « /home/camille/Documents/rapport-01.pdf »"
        );
        let some = name_paths(&paths, 200);
        assert!(some.len() <= 200 + 40, "{some}");
        assert!(some.starts_with("« /home/camille/Documents/rapport-00.pdf »"));
        assert!(some.ends_with("autres"), "{some}");
        // The first path is named even when it alone is too long for the room.
        assert!(name_paths(&paths[..1], 5).contains("rapport-00"));
    }

    #[test]
    fn every_question_names_the_paths() {
        let one = vec![PathBuf::from("/home/camille/Photos")];
        let two = vec![
            PathBuf::from("/home/camille/a.txt"),
            PathBuf::from("/home/camille/b.txt"),
        ];
        for about in [
            About::Explain,
            About::Summarize,
            About::Tidy,
            About::Rename,
            About::Convert,
            About::Duplicates,
        ] {
            for paths in [&one, &two] {
                let request = about.request(paths).expect("a request");
                assert!(request.contains(&format!("« {} »", paths[0].display())));
                assert!(request.len() <= MAX_ASK);
            }
        }
        assert_eq!(About::Tidy.request(&[]), None);
    }

    #[test]
    fn the_service_gets_one_ask_line() {
        use std::io::{BufRead as _, BufReader};
        let dir = std::env::temp_dir().join(format!("ui-ask-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("folder");
        let socket = dir.join(SOCKET);
        let listener = std::os::unix::net::UnixListener::bind(&socket).expect("socket");
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().expect("client");
            let mut line = String::new();
            BufReader::new(&stream)
                .read_line(&mut line)
                .expect("a line");
            (&stream).write_all(b"ok\n").expect("reply");
            line
        });
        send(&socket, "Aide-moi avec : Wi-Fi").expect("sent");
        assert_eq!(
            server.join().expect("server"),
            "ask Aide-moi avec : Wi-Fi\n"
        );
        assert!(send(&dir.join("none.sock"), "x").is_err(), "nobody listens");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
