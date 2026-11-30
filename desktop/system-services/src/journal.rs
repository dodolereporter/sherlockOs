//! The system journal, for programs whose standard error goes nowhere (lot D-24i).
//!
//! greetd starts the login screen with its standard error on the console it runs on, behind the
//! picture: nothing of the compositor of the login screen nor of `sherlockos-greeter` reached a
//! file or the journal. Those two programs connect their standard error to journald's stream
//! socket themselves, as `systemd-cat` would: one connection each, both under the identifier
//! `sherlockos-greeter` (`journalctl -b -t sherlockos-greeter`, `-b -1` for the boot before),
//! each line with the priority of its level. What else writes to the standard error (Mesa, a
//! panic) goes there too. journald keeps, rotates and bounds it: nothing to write to disk here.
//!
//! The protocol of the stream (`sd_journal_stream_fd(3)`): seven lines first, the identifier,
//! the unit (empty), the default priority, whether lines start with `<N>`, then three zeros (no
//! copy to syslog, to the kernel log nor to the console); then the text, one entry per line.

use std::{
    fs::File,
    io::{self, Write},
    os::{
        fd::{AsFd, AsRawFd, BorrowedFd},
        unix::{
            fs::{FileTypeExt, MetadataExt},
            net::UnixStream,
        },
    },
    path::Path,
};

use tracing::Level;
use tracing_subscriber::fmt::MakeWriter;

/// journald's stream socket.
pub const SOCKET: &str = "/run/systemd/journal/stdout";
/// The identifier of the login screen's two programs in the journal.
pub const GREETER: &str = "sherlockos-greeter";
/// Set by systemd, and by the compositor of the login screen for its greeter, to the device
/// and inode (`<dev>:<ino>`) of the stream a program's standard error is connected to.
pub const STREAM_VAR: &str = "JOURNAL_STREAM";

/// The syslog priority of a level: `err`, `warning`, `info`, `debug`.
pub fn priority(level: &Level) -> u8 {
    match *level {
        Level::ERROR => 3,
        Level::WARN => 4,
        Level::INFO => 6,
        Level::DEBUG | Level::TRACE => 7,
    }
}

/// The first lines of a stream: `identifier`, lines prefixed with their priority, info by
/// default, nothing copied elsewhere.
pub fn header(identifier: &str) -> String {
    // A line break in the identifier would shift the header.
    let identifier: String = identifier.chars().filter(|c| *c != '\n').collect();
    format!("{identifier}\n\n6\n1\n0\n0\n0\n")
}

/// Connects to journald's stream socket at `socket` as `identifier`.
pub fn connect(socket: &Path, identifier: &str) -> io::Result<UnixStream> {
    let mut stream = UnixStream::connect(socket)?;
    stream.write_all(header(identifier).as_bytes())?;
    // journald never writes back.
    stream.shutdown(std::net::Shutdown::Read)?;
    Ok(stream)
}

/// `<dev>:<ino>` of what `fd` is, as `JOURNAL_STREAM` gives it.
pub fn stream_id(fd: BorrowedFd<'_>) -> Option<String> {
    let metadata = File::from(fd.try_clone_to_owned().ok()?).metadata().ok()?;
    Some(format!("{}:{}", metadata.dev(), metadata.ino()))
}

/// `fd` is the journal stream `var` (the value of `JOURNAL_STREAM`) names.
pub fn is_journal(fd: BorrowedFd<'_>, var: Option<&str>) -> bool {
    var.is_some_and(|var| stream_id(fd).as_deref() == Some(var))
}

/// What `fd` writes to is lost: a terminal (the console greetd gives its greeter), the null
/// device, or nothing at all.
pub fn is_lost(fd: BorrowedFd<'_>) -> bool {
    let Ok(metadata) = fd
        .try_clone_to_owned()
        .and_then(|f| File::from(f).metadata())
    else {
        return true;
    };
    if !metadata.file_type().is_char_device() {
        return false;
    }
    let null = std::fs::metadata("/dev/null").ok().map(|m| m.rdev());
    null == Some(metadata.rdev()) || std::io::IsTerminal::is_terminal(&fd)
}

/// When `take_stderr` connects the standard error to the journal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// When it is lost (`is_lost`), or already the journal through another program's stream:
    /// the compositor of the login screen, on greetd's console.
    LostOrJournal,
    /// Only when it is already the journal through another program's stream: the greeter, whose
    /// compositor gave it its own. Run in a terminal, it keeps the terminal.
    Journal,
}

/// Connects the standard error of this process to the journal as `identifier`, `when` it
/// should; `var` is the value of `JOURNAL_STREAM`. Otherwise (a file, a pipe, the session's
/// log) it is left alone. Returns whether the standard error is now the journal; without
/// journald, it stays as it was.
pub fn take_stderr(identifier: &str, var: Option<&str>, when: When) -> bool {
    let stderr = io::stderr();
    let fd = stderr.as_fd();
    let lost = when == When::LostOrJournal && is_lost(fd);
    if !lost && !is_journal(fd, var) {
        return false;
    }
    redirect(fd, Path::new(SOCKET), identifier).is_ok()
}

/// Makes `fd` a stream of the journal at `socket`, as `identifier`.
pub fn redirect(fd: BorrowedFd<'_>, socket: &Path, identifier: &str) -> io::Result<()> {
    let stream = connect(socket, identifier)?;
    // SAFETY: both descriptors are open for the duration of the call (the stream is owned
    // here, `fd` is borrowed); dup2 replaces `fd` atomically and leaves the stream's own
    // descriptor to be closed when it drops.
    let done = unsafe { libc::dup2(stream.as_raw_fd(), fd.as_raw_fd()) };
    if done < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// The standard error for `tracing_subscriber::fmt`, each line starting with the priority of
/// its event (`<6>` for info) when it goes to the journal.
#[derive(Debug, Clone, Copy)]
pub struct Stderr {
    journal: bool,
}

impl Stderr {
    /// `journal`: the standard error is the journal (`take_stderr`).
    pub fn new(journal: bool) -> Self {
        Self { journal }
    }
}

impl<'a> MakeWriter<'a> for Stderr {
    type Writer = Lines<io::Stderr>;

    fn make_writer(&'a self) -> Self::Writer {
        Lines::new(io::stderr(), None)
    }

    fn make_writer_for(&'a self, meta: &tracing::Metadata<'_>) -> Self::Writer {
        Lines::new(io::stderr(), self.journal.then(|| priority(meta.level())))
    }
}

/// Writes to `inner`, each line starting with `<priority>` when there is one.
#[derive(Debug)]
pub struct Lines<W> {
    inner: W,
    priority: Option<u8>,
    at_start: bool,
}

impl<W: Write> Lines<W> {
    pub fn new(inner: W, priority: Option<u8>) -> Self {
        Self {
            inner,
            priority,
            at_start: true,
        }
    }

    pub fn into_inner(self) -> W {
        self.inner
    }
}

impl<W: Write> Write for Lines<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let Some(priority) = self.priority else {
            return self.inner.write(buf);
        };
        // The whole buffer, so that a prefix is never written twice for one line.
        for line in buf.split_inclusive(|b| *b == b'\n') {
            if self.at_start {
                write!(self.inner, "<{priority}>")?;
            }
            self.inner.write_all(line)?;
            self.at_start = line.ends_with(b"\n");
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

#[cfg(test)]
mod tests {
    use std::{io::Read, os::unix::net::UnixListener};

    use super::*;

    #[test]
    fn the_header_names_the_program_and_asks_for_prefixes() {
        assert_eq!(
            header("sherlockos-greeter"),
            "sherlockos-greeter\n\n6\n1\n0\n0\n0\n"
        );
        // A line break cannot shift the header.
        assert_eq!(header("a\nb"), "ab\n\n6\n1\n0\n0\n0\n");
    }

    #[test]
    fn every_line_gets_the_priority_of_its_level() {
        let mut lines = Lines::new(Vec::new(), Some(priority(&Level::WARN)));
        lines.write_all(b"first\nsecond").unwrap();
        lines.write_all(b" still second\nthird\n").unwrap();
        assert_eq!(
            String::from_utf8(lines.into_inner()).unwrap(),
            "<4>first\n<4>second still second\n<4>third\n"
        );
        let mut plain = Lines::new(Vec::new(), None);
        plain.write_all(b"as it is\n").unwrap();
        assert_eq!(plain.into_inner(), b"as it is\n");
        assert_eq!(priority(&Level::ERROR), 3);
        assert_eq!(priority(&Level::INFO), 6);
        assert_eq!(priority(&Level::DEBUG), 7);
    }

    #[test]
    fn a_descriptor_redirected_reaches_the_journal_with_its_header() {
        let dir = std::env::temp_dir().join(format!("journal-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let socket = dir.join("stdout");
        let _ = std::fs::remove_file(&socket);
        let listener = UnixListener::bind(&socket).unwrap();
        // A file stands for the standard error: it is a file, so not lost.
        let file = tempfile_in(&dir);
        assert!(!is_lost(file.as_fd()));
        redirect(file.as_fd(), &socket, GREETER).unwrap();
        // Now a stream of the journal, which JOURNAL_STREAM would name.
        let id = stream_id(file.as_fd()).unwrap();
        assert!(is_journal(file.as_fd(), Some(&id)));
        assert!(!is_journal(file.as_fd(), Some("1:2")));
        assert!(!is_journal(file.as_fd(), None));
        Lines::new(&file, Some(6))
            .write_all(b"the first frame is shown\n")
            .unwrap();
        drop(file);
        let (mut journald, _) = listener.accept().unwrap();
        let mut received = String::new();
        journald.read_to_string(&mut received).unwrap();
        assert_eq!(
            received,
            "sherlockos-greeter\n\n6\n1\n0\n0\n0\n<6>the first frame is shown\n"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_null_device_and_a_closed_descriptor_are_lost() {
        let null = File::options().write(true).open("/dev/null").unwrap();
        assert!(is_lost(null.as_fd()));
        // A pipe is someone reading: kept.
        let (reader, writer) = UnixStream::pair().unwrap();
        assert!(!is_lost(writer.as_fd()));
        drop(reader);
    }

    #[test]
    fn without_journald_the_descriptor_stays_as_it_was() {
        let dir = std::env::temp_dir().join(format!("journal-none-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = tempfile_in(&dir);
        let before = stream_id(file.as_fd());
        assert!(redirect(file.as_fd(), &dir.join("missing"), GREETER).is_err());
        assert_eq!(stream_id(file.as_fd()), before);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn tempfile_in(dir: &Path) -> File {
        let path = dir.join("stderr");
        File::create(&path).unwrap()
    }
}
