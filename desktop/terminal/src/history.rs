//! The shell's history, for the autosuggestion and the searchable list.

use std::collections::HashSet;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;

/// Entries kept: the oldest ones are of no use to a suggestion.
const MAX_ENTRIES: usize = 10_000;
/// Bytes read from the end of the history file: it can grow to many megabytes.
const MAX_READ: u64 = 4 * 1024 * 1024;

/// The shell whose history file is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// One command per line, with optional `#timestamp` lines.
    Bash,
    /// Plain or extended (`: time:duration;command`) lines, with metafied bytes.
    Zsh,
    /// The `- cmd:` entries of a YAML-like file.
    Fish,
}

/// Commands from the oldest to the newest, each kept once at its newest position.
#[derive(Debug, Clone, Default)]
pub struct History {
    entries: Vec<String>,
}

impl History {
    /// Reads the history of a shell from the bytes of its file.
    pub fn parse(kind: Kind, bytes: &[u8]) -> Self {
        let commands = match kind {
            Kind::Bash => parse_bash(bytes),
            Kind::Zsh => parse_zsh(bytes),
            Kind::Fish => parse_fish(bytes),
        };
        let mut seen = HashSet::new();
        let mut entries: Vec<String> = commands
            .into_iter()
            .rev()
            .map(|c| c.trim().to_owned())
            .filter(|c| !c.is_empty() && seen.insert(c.clone()))
            .take(MAX_ENTRIES)
            .collect();
        entries.reverse();
        Self { entries }
    }

    /// Reads the history file of the shell, empty when there is none or it cannot be read.
    pub fn load(kind: Kind) -> Self {
        let Some(path) = history_path(kind) else {
            return Self::default();
        };
        read_tail(&path)
            .map(|bytes| Self::parse(kind, &bytes))
            .unwrap_or_default()
    }

    /// Adds a command as the newest, moving an equal older one.
    pub fn push(&mut self, command: &str) {
        let command = command.trim();
        if command.is_empty() {
            return;
        }
        self.entries.retain(|e| e != command);
        self.entries.push(command.to_owned());
        if self.entries.len() > MAX_ENTRIES {
            self.entries.remove(0);
        }
    }

    /// How many commands are kept.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether no command is kept.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The newest command that starts with `prefix` and goes on after it.
    pub fn suggest(&self, prefix: &str) -> Option<&str> {
        if prefix.trim().is_empty() {
            return None;
        }
        self.entries
            .iter()
            .rev()
            .find(|e| e.starts_with(prefix) && e.len() > prefix.len())
            .map(String::as_str)
    }

    /// Up to `limit` commands, newest first, that contain `query` (case-insensitive); the
    /// newest ones when the query is empty.
    pub fn search(&self, query: &str, limit: usize) -> Vec<&str> {
        let query = query.to_lowercase();
        self.entries
            .iter()
            .rev()
            .filter(|e| query.is_empty() || e.to_lowercase().contains(&query))
            .take(limit)
            .map(String::as_str)
            .collect()
    }
}

fn history_path(kind: Kind) -> Option<PathBuf> {
    let var = |name: &str| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let home = || var("HOME");
    match kind {
        Kind::Bash => var("HISTFILE").or_else(|| Some(home()?.join(".bash_history"))),
        Kind::Zsh => {
            var("HISTFILE").or_else(|| Some(var("ZDOTDIR").or_else(home)?.join(".zsh_history")))
        }
        Kind::Fish => {
            let data = var("XDG_DATA_HOME").or_else(|| Some(home()?.join(".local/share")))?;
            Some(data.join("fish/fish_history"))
        }
    }
}

/// The last `MAX_READ` bytes of a file, starting at a line boundary.
fn read_tail(path: &std::path::Path) -> Option<Vec<u8>> {
    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let mut bytes = Vec::new();
    if len > MAX_READ {
        file.seek(SeekFrom::Start(len - MAX_READ)).ok()?;
        file.read_to_end(&mut bytes).ok()?;
        // The first line is probably cut: drop it.
        let start = bytes
            .iter()
            .position(|&b| b == b'\n')
            .map_or(bytes.len(), |i| i + 1);
        bytes.drain(..start);
    } else {
        file.read_to_end(&mut bytes).ok()?;
    }
    Some(bytes)
}

fn parse_bash(bytes: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(bytes)
        .lines()
        .filter(|line| {
            let stamp = line.strip_prefix('#');
            !stamp.is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        })
        .map(str::to_owned)
        .collect()
}

/// Undoes zsh's "metafication": a 0x83 byte marks that the next byte was xor-ed with 0x20.
fn unmetafy(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut iter = bytes.iter();
    while let Some(&b) = iter.next() {
        match (b, iter.as_slice().first()) {
            (0x83, Some(&next)) => {
                out.push(next ^ 0x20);
                iter.next();
            }
            _ => out.push(b),
        }
    }
    out
}

/// Drops the `: 1700000000:0;` prefix of an extended-history line.
fn strip_zsh_stamp(line: &str) -> &str {
    let Some(rest) = line.strip_prefix(": ") else {
        return line;
    };
    let Some((stamp, command)) = rest.split_once(';') else {
        return line;
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    match stamp.split_once(':') {
        Some((time, took)) if digits(time) && digits(took) => command,
        _ => line,
    }
}

fn parse_zsh(bytes: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(&unmetafy(bytes)).into_owned();
    let mut commands = Vec::new();
    let mut current: Option<String> = None;
    for line in text.lines() {
        // A continuation line is part of the command, so its own text is never a stamp.
        let line = if current.is_some() {
            line
        } else {
            strip_zsh_stamp(line)
        };
        let (body, more) = match line.strip_suffix('\\') {
            Some(body) => (body, true),
            None => (line, false),
        };
        let joined = match current.take() {
            Some(mut previous) => {
                previous.push('\n');
                previous.push_str(body);
                previous
            }
            None => body.to_owned(),
        };
        if more {
            current = Some(joined);
        } else {
            commands.push(joined);
        }
    }
    commands.extend(current);
    commands
}

fn parse_fish(bytes: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(bytes)
        .lines()
        .filter_map(|line| line.strip_prefix("- cmd: "))
        .map(fish_unescape)
        .collect()
}

fn fish_unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('\\') => out.push('\\'),
            Some('n') => out.push('\n'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(history: &History) -> Vec<&str> {
        history.entries.iter().map(String::as_str).collect()
    }

    #[test]
    fn bash_skips_timestamps_and_keeps_the_newest_duplicate() {
        let bytes = b"#1700000000\nls -la\n#1700000001\ncd /tmp\n\nls -la\n#not-a-stamp\n";
        let history = History::parse(Kind::Bash, bytes);
        assert_eq!(entries(&history), ["cd /tmp", "ls -la", "#not-a-stamp"]);
    }

    #[test]
    fn bash_tolerates_invalid_utf8() {
        let history = History::parse(Kind::Bash, b"echo \xff\xfe ok\n");
        assert_eq!(history.len(), 1);
        assert!(history.entries[0].starts_with("echo "));
    }

    #[test]
    fn zsh_plain_extended_and_multiline() {
        let bytes =
            b": 1700000000:0;git status\nplain command\n: 1700000005:2;echo one \\\ntwo\n: 1:0;x\n";
        let history = History::parse(Kind::Zsh, bytes);
        assert_eq!(
            entries(&history),
            ["git status", "plain command", "echo one \ntwo", "x"]
        );
    }

    #[test]
    fn zsh_metafied_bytes_are_decoded() {
        // An accented letter is C3 A9 in UTF-8; zsh stores A9 as 83 89 (A9 ^ 20) in its file.
        let history = History::parse(Kind::Zsh, b": 1:0;echo caf\xc3\x83\x89\n");
        assert_eq!(entries(&history), ["echo café"]);
    }

    #[test]
    fn fish_entries_are_unescaped() {
        let text = "- cmd: ls\n  when: 1700000000\n- cmd: echo a\\nb\\\\c\n  when: 1700000001\n  paths:\n    - /tmp\n";
        let history = History::parse(Kind::Fish, text.as_bytes());
        assert_eq!(entries(&history), ["ls", "echo a\nb\\c"]);
    }

    #[test]
    fn push_moves_an_existing_entry_and_ignores_blanks() {
        let mut history = History::parse(Kind::Bash, b"a\nb\nc\n");
        history.push("  a  ");
        history.push("   ");
        assert_eq!(entries(&history), ["b", "c", "a"]);
        assert!(!history.is_empty());
    }

    #[test]
    fn only_the_newest_entries_are_kept() {
        let text: String = (0..MAX_ENTRIES + 5).map(|i| format!("cmd {i}\n")).collect();
        let mut history = History::parse(Kind::Bash, text.as_bytes());
        assert_eq!(history.len(), MAX_ENTRIES);
        assert_eq!(history.entries[0], "cmd 5");
        history.push("extra");
        assert_eq!(history.len(), MAX_ENTRIES);
        assert_eq!(history.entries[0], "cmd 6");
    }

    #[test]
    fn suggest_takes_the_newest_longer_match() {
        let history = History::parse(Kind::Bash, b"git commit -m a\ngit status\ngit\nls\n");
        assert_eq!(history.suggest("git"), Some("git status"));
        assert_eq!(history.suggest("git status"), None);
        assert_eq!(history.suggest("git c"), Some("git commit -m a"));
        assert_eq!(history.suggest(""), None);
        assert_eq!(history.suggest("   "), None);
        assert_eq!(history.suggest("zz"), None);
    }

    #[test]
    fn search_is_newest_first_and_case_insensitive() {
        let history = History::parse(
            Kind::Bash,
            "Echo One\nls\necho two\nÉcho trois\n".as_bytes(),
        );
        assert_eq!(history.search("echo", 10), ["echo two", "Echo One"]);
        assert_eq!(history.search("écho", 10), ["Écho trois"]);
        assert_eq!(history.search("", 2), ["Écho trois", "echo two"]);
        assert_eq!(history.search("echo", 1), ["echo two"]);
        assert!(history.search("nothing", 5).is_empty());
    }
}
