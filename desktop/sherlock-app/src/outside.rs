//! What leaves the window (lot A-28d2): a link of Sherlock's words, opened by the session's
//! browser on a click only, and a code block copied. Never through a shell.

use std::io::Write;
use std::process::{Command, Stdio};

/// Whether `url` may be opened: the web and mail only, never a file nor a program.
pub fn openable(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    ["https://", "http://", "mailto:"]
        .iter()
        .any(|scheme| lower.starts_with(scheme))
        && !url.chars().any(char::is_control)
}

/// Opens `url` with `xdg-open`, when it is openable.
pub fn open_link(url: &str) {
    if !openable(url) {
        tracing::info!("a link that is not of the web left closed");
        return;
    }
    // In a systemd scope of its own, its output in the user's journal (lot D-53).
    let started = mime_apps::launch::command("xdg-open", "xdg-open")
        .arg(url)
        .stdin(Stdio::null())
        .spawn();
    match started {
        Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
        Err(error) => tracing::warn!(%error, "the link cannot be opened"),
    }
}

/// Copies `text` with `wl-copy`, which keeps offering it once the window is closed, as the
/// launcher does.
pub fn copy(text: &str) {
    let started = Command::new("wl-copy")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let mut child = match started {
        Ok(child) => child,
        Err(error) => {
            tracing::warn!(%error, "nothing copied: wl-copy is missing");
            return;
        }
    };
    let text = text.to_owned();
    drop(std::thread::spawn(move || {
        if let Some(mut input) = child.stdin.take() {
            let _ = input.write_all(text.as_bytes());
        }
        child.wait()
    }));
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_the_web_and_mail_open() {
        for yes in ["https://archlinux.org", "HTTP://x.y", "mailto:a@b.c"] {
            assert!(super::openable(yes), "{yes}");
        }
        for no in [
            "file:///etc/passwd",
            "javascript:x",
            "/usr/bin/x",
            "https://a\nb",
        ] {
            assert!(!super::openable(no), "{no}");
        }
    }
}
