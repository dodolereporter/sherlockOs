//! The marks a shell with our integration writes around each prompt and command (OSC 133, as
//! FinalTerm named them, and OSC 7 for the folder), found in the bytes the shell writes before
//! the engine reads them. The engine ignores these sequences; the reading thread parses up to the
//! end of each mark, then notes it where the cursor stands (`reader`). A sequence may be split
//! across two reads: the scanner keeps its state between them.

use std::path::PathBuf;

/// Longest mark kept: a command line of 16 KiB. A longer sequence is skipped whole.
const MAX_MARK: usize = 16 * 1024;

/// One mark of the shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mark {
    /// `133;A`: a prompt starts.
    PromptStart,
    /// `133;B`: the prompt ends, the user's input starts.
    InputStart,
    /// `133;C`: the command runs; its line when the shell gives it (`cmdline_url=`, as kitty).
    Executed(Option<String>),
    /// `133;D`: the command ended, with its code when the shell gives it.
    Finished(Option<i32>),
    /// `7;file://host/path`: the shell's folder.
    Directory(PathBuf),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum State {
    #[default]
    Ground,
    /// After an escape.
    Escape,
    /// Inside an OSC, its body collected.
    Osc,
    /// An escape inside an OSC: `\` ends it.
    OscEscape,
}

/// The scanner of a stream of bytes.
#[derive(Debug, Default)]
pub struct Scanner {
    state: State,
    body: Vec<u8>,
    /// The body passed `MAX_MARK`: the sequence is skipped up to its end.
    overflow: bool,
}

impl Scanner {
    /// The marks that end in `bytes`, each with the offset just past its last byte.
    pub fn scan(&mut self, bytes: &[u8]) -> Vec<(usize, Mark)> {
        let mut found = Vec::new();
        for (at, &byte) in bytes.iter().enumerate() {
            match (self.state, byte) {
                (State::Ground, 0x1b) => self.state = State::Escape,
                (State::Ground, _) => {}
                (State::Escape, b']') => {
                    self.state = State::Osc;
                    self.body.clear();
                    self.overflow = false;
                }
                (State::Escape, 0x1b) => {}
                (State::Escape, _) => self.state = State::Ground,
                // BEL, or the C1 string terminator, ends the OSC.
                (State::Osc, 0x07) => {
                    self.state = State::Ground;
                    if let Some(mark) = self.finish() {
                        found.push((at + 1, mark));
                    }
                }
                (State::Osc, 0x1b) => self.state = State::OscEscape,
                // A control character other than those cancels the sequence, as in the engine.
                (State::Osc, 0x18 | 0x1a) => self.state = State::Ground,
                (State::Osc, _) => self.push(byte),
                (State::OscEscape, b'\\') => {
                    self.state = State::Ground;
                    if let Some(mark) = self.finish() {
                        found.push((at + 1, mark));
                    }
                }
                // Another escape: the OSC is over without a mark, a new sequence may start.
                (State::OscEscape, b']') => {
                    self.state = State::Osc;
                    self.body.clear();
                    self.overflow = false;
                }
                (State::OscEscape, _) => self.state = State::Ground,
            }
        }
        found
    }

    fn push(&mut self, byte: u8) {
        if self.overflow {
            return;
        }
        self.body.push(byte);
        // Only our two kinds are kept: the others (titles, colors, links) are left at once.
        let ours = [b"133;".as_slice(), b"7;"]
            .iter()
            .any(|kind| kind.starts_with(&self.body) || self.body.starts_with(kind));
        if !ours || self.body.len() > MAX_MARK {
            self.overflow = true;
            self.body.clear();
        }
    }

    fn finish(&mut self) -> Option<Mark> {
        if self.overflow {
            return None;
        }
        let body = String::from_utf8_lossy(&self.body).into_owned();
        self.body.clear();
        parse(&body)
    }
}

/// The mark an OSC body says, without its `ESC ]` and terminator.
pub fn parse(body: &str) -> Option<Mark> {
    if let Some(url) = body.strip_prefix("7;") {
        return directory(url).map(Mark::Directory);
    }
    let rest = body.strip_prefix("133;")?;
    let mut fields = rest.split(';');
    let kind = fields.next()?;
    Some(match kind {
        "A" => Mark::PromptStart,
        "B" => Mark::InputStart,
        "C" => Mark::Executed(
            fields
                .find_map(|f| f.strip_prefix("cmdline_url="))
                .map(decoded),
        ),
        "D" => Mark::Finished(fields.next().and_then(|code| code.trim().parse().ok())),
        _ => return None,
    })
}

/// The path of a `file://host/path` URL. Another host's folder is not ours to open: none.
fn directory(url: &str) -> Option<PathBuf> {
    let rest = url.strip_prefix("file://")?;
    let slash = rest.find('/')?;
    let host = &rest[..slash];
    let local = host.is_empty()
        || host == "localhost"
        || std::fs::read_to_string("/etc/hostname").is_ok_and(|h| h.trim() == host)
        || std::env::var("HOSTNAME").is_ok_and(|h| h == host);
    local.then(|| PathBuf::from(decoded(&rest[slash..])))
}

/// `text` with its `%XX` escapes decoded; an invalid escape stays as written.
pub fn decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = |b: u8| char::from(b).to_digit(16);
        if bytes[at] == b'%'
            && at + 2 < bytes.len()
            && let (Some(high), Some(low)) = (hex(bytes[at + 1]), hex(bytes[at + 2]))
        {
            out.push((high * 16 + low) as u8);
            at += 3;
            continue;
        }
        out.push(bytes[at]);
        at += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_four_marks_and_the_folder() {
        let mut scanner = Scanner::default();
        let bytes = b"\x1b]133;D;1\x07\x1b]7;file:///home/lea/mes%20projets\x07\x1b]133;A\x07$ \
                      \x1b]133;B\x1b\\ls\r\n\x1b]133;C;cmdline_url=ls%20-l\x07out";
        let marks: Vec<Mark> = scanner.scan(bytes).into_iter().map(|(_, m)| m).collect();
        assert_eq!(
            marks,
            [
                Mark::Finished(Some(1)),
                Mark::Directory(PathBuf::from("/home/lea/mes projets")),
                Mark::PromptStart,
                Mark::InputStart,
                Mark::Executed(Some("ls -l".into())),
            ]
        );
    }

    #[test]
    fn the_offset_is_just_past_the_mark() {
        let mut scanner = Scanner::default();
        let bytes = b"ab\x1b]133;A\x07cd";
        assert_eq!(scanner.scan(bytes), [(10, Mark::PromptStart)]);
        assert_eq!(&bytes[10..], b"cd");
    }

    #[test]
    fn a_mark_split_across_two_reads() {
        let mut scanner = Scanner::default();
        assert!(scanner.scan(b"out\x1b]13").is_empty());
        assert!(scanner.scan(b"3;D;").is_empty());
        assert_eq!(scanner.scan(b"127\x1b"), []);
        assert_eq!(scanner.scan(b"\\next"), [(1, Mark::Finished(Some(127)))]);
    }

    #[test]
    fn other_sequences_are_left_alone() {
        let mut scanner = Scanner::default();
        // A title, a hyperlink, colors, a CSI: no mark, whatever their length.
        let long = format!("\x1b]0;{}\x07", "x".repeat(40_000));
        assert!(scanner.scan(long.as_bytes()).is_empty());
        assert!(
            scanner
                .scan(b"\x1b]8;;https://e.org\x07l\x1b]8;;\x07")
                .is_empty()
        );
        assert!(
            scanner
                .scan(b"\x1b[31mred\x1b[0m\x1b]1337;A\x07")
                .is_empty()
        );
        // Then a mark is still found.
        assert_eq!(scanner.scan(b"\x1b]133;A\x07").len(), 1);
    }

    #[test]
    fn a_mark_without_code_or_line_and_unknown_kinds() {
        assert_eq!(parse("133;D"), Some(Mark::Finished(None)));
        assert_eq!(parse("133;C"), Some(Mark::Executed(None)));
        assert_eq!(parse("133;A;click_events=1"), Some(Mark::PromptStart));
        assert_eq!(parse("133;P;k=i"), None);
        assert_eq!(parse("7;file://elsewhere.example/tmp"), None);
        assert_eq!(decoded("a%2Fb%zz%"), "a/b%zz%");
    }
}
