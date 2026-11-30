//! Evidence's own log (lot E-21): `$XDG_STATE_HOME/sherlockos/evidence.log`, beside the
//! session's `session.log`. Started from the dock or the launcher, Evidence has its standard
//! error thrown away, and what it said never reached the session's log: a drag that did not
//! start left no trace on the author's laptop. Its lines go to this file as well as to the
//! standard error, at `info` for Evidence and `warn` for the rest when `RUST_LOG` says nothing.
//! The file is kept from one start to the next; beyond `MAX` bytes it moves to
//! `evidence.log.old` and starts again, at a start as along the way. It names files: readable by
//! its owner only.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

/// The size past which the log starts again, the previous one kept in `.old`.
pub const MAX: u64 = 2 * 1024 * 1024;

/// What is logged when `RUST_LOG` is not set.
pub const DEFAULT_FILTER: &str = "warn,evidence=info";

/// `<state dir>/evidence.log`, or `None` without a home. `var` reads the environment.
pub fn path(var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    desktop_config::session::state_dir(var).map(|dir| dir.join("evidence.log"))
}

/// The log file, appended to, moved aside past `max` bytes.
pub struct LogFile {
    path: PathBuf,
    file: File,
    size: u64,
    max: u64,
}

impl LogFile {
    /// Opens `path` (and its folder) for appending; a file already past `max` is moved aside
    /// first.
    pub fn open(path: &Path, max: u64) -> io::Result<Self> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let file = append(path)?;
        let size = file.metadata()?.len();
        let mut log = Self {
            path: path.to_path_buf(),
            file,
            size,
            max,
        };
        if size >= max {
            log.rotate()?;
        }
        Ok(log)
    }

    /// The file moves to `<name>.old`, replacing the previous one, and a new one starts.
    fn rotate(&mut self) -> io::Result<()> {
        let mut old = self.path.clone().into_os_string();
        old.push(".old");
        fs::rename(&self.path, old)?;
        self.file = append(&self.path)?;
        self.size = 0;
        Ok(())
    }
}

/// `path` opened for appending, created readable by its owner only.
fn append(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)
}

impl Write for LogFile {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        // A line is written whole, then the file moves aside if it went past the limit.
        let written = self.file.write(buf)?;
        self.size += written as u64;
        if self.size >= self.max {
            self.rotate()?;
        }
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

/// Starts the log: on the standard error, and in the file when it opens; a panic is logged.
pub fn init() {
    use tracing_subscriber::fmt::writer::MakeWriterExt;
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(DEFAULT_FILTER));
    let opened = path(|name| std::env::var_os(name)).map(|path| (LogFile::open(&path, MAX), path));
    match opened {
        Some((Ok(file), path)) => {
            tracing_subscriber::fmt()
                .with_env_filter(filter)
                .with_ansi(false)
                .with_writer(io::stderr.and(std::sync::Mutex::new(file)))
                .init();
            tracing::info!(log = %path.display(), "Evidence starts");
        }
        Some((Err(error), path)) => {
            tracing_subscriber::fmt()
                .with_env_filter(filter)
                .with_writer(io::stderr)
                .init();
            tracing::warn!(log = %path.display(), %error, "log file not opened");
        }
        None => {
            tracing_subscriber::fmt()
                .with_env_filter(filter)
                .with_writer(io::stderr)
                .init();
        }
    }
    // A panic is written to the log too, before the standard message.
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!(%info, "Evidence stopped on a panic");
        previous(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_is_in_the_state_folder() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(k, _)| *k == name)
                    .map(|(_, v)| OsString::from(v))
            }
        };
        assert_eq!(
            path(env(&[("XDG_STATE_HOME", "/s"), ("HOME", "/h")])),
            Some(PathBuf::from("/s/sherlockos/evidence.log"))
        );
        assert_eq!(
            path(env(&[("HOME", "/h")])),
            Some(PathBuf::from("/h/.local/state/sherlockos/evidence.log"))
        );
        assert_eq!(path(env(&[])), None);
    }

    #[test]
    fn the_log_is_kept_then_moved_aside_past_its_size() {
        let dir = std::env::temp_dir().join(format!("evidence-log-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("state/evidence.log");
        let old = dir.join("state/evidence.log.old");
        {
            let mut log = LogFile::open(&path, 64).unwrap();
            log.write_all(b"first start\n").unwrap();
        }
        // Kept from one start to the next, readable by its owner only.
        let mut log = LogFile::open(&path, 64).unwrap();
        log.write_all(b"second start\n").unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "first start\nsecond start\n"
        );
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        // Past its size, it moves aside and starts again.
        log.write_all(&[b'x'; 60]).unwrap();
        assert!(old.exists());
        assert_eq!(fs::metadata(&path).unwrap().len(), 0);
        log.write_all(b"after\n").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "after\n");
        drop(log);
        // A file already too big at the start moves aside first.
        fs::write(&path, [b'y'; 100]).unwrap();
        let mut log = LogFile::open(&path, 64).unwrap();
        log.write_all(b"fresh\n").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "fresh\n");
        assert_eq!(fs::metadata(&old).unwrap().len(), 100);
        let _ = fs::remove_dir_all(&dir);
    }
}
