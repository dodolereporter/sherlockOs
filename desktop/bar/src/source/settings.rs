//! The bar's own settings (lot D-26s): `[Bar]` of `$XDG_CONFIG_HOME/bar/bar.conf`
//! (`dock_config::bar`), which Control Room's « Barre » page writes. Followed live: the file's
//! modification time and length are looked at every `PACE`, and it is read again when they
//! change. An absent or unreadable file gives the defaults: the bar as it always was.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use dock_config::bar::BarConfig;

use super::{Source, SourceError};

/// How often the file is looked at: a switch in Control Room shows in the bar within it.
pub const PACE: Duration = Duration::from_millis(500);

/// The file, and what it was when last read.
#[derive(Debug, Clone)]
pub struct SettingsFile {
    path: Option<PathBuf>,
    stamp: Option<(SystemTime, u64)>,
}

impl SettingsFile {
    /// The file at `path`, `None` without a configuration folder.
    pub fn at(path: Option<PathBuf>) -> Self {
        Self { path, stamp: None }
    }

    fn stamp(&self) -> Option<(SystemTime, u64)> {
        let meta = std::fs::metadata(self.path.as_ref()?).ok()?;
        Some((meta.modified().ok()?, meta.len()))
    }
}

impl Default for SettingsFile {
    /// The session's: `$XDG_CONFIG_HOME/bar/bar.conf`.
    fn default() -> Self {
        Self::at(dock_config::bar::path())
    }
}

impl Source for SettingsFile {
    type State = BarConfig;

    fn read(&mut self) -> Result<BarConfig, SourceError> {
        self.stamp = self.stamp();
        let Some(path) = &self.path else {
            return Ok(BarConfig::default());
        };
        let text = match mime_apps::read_bounded(path, mime_apps::MAX_SETTINGS_SIZE) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(error) => {
                return Err(SourceError::Parse {
                    command: "bar.conf",
                    detail: error.to_string(),
                });
            }
        };
        let (config, problems) = BarConfig::parse(&text);
        for problem in problems {
            tracing::warn!(%problem, "bar setting left aside");
        }
        Ok(config)
    }

    fn wait(&mut self) -> bool {
        while self.stamp() == self.stamp {
            std::thread::sleep(PACE);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_are_read_again_once_the_file_changes() {
        let dir = std::env::temp_dir().join(format!("bar-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("bar/bar.conf");
        let mut file = SettingsFile::at(Some(path.clone()));
        assert_eq!(file.read().unwrap(), BarConfig::default());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "[Tray]\nPinned=vpn\n[Bar]\nShowSeconds=true\n").unwrap();
        // The file appeared: the wait ends at once, and the new settings are read.
        assert!(file.wait());
        let read = file.read().unwrap();
        assert!(read.show_seconds && read.show_date);
        assert_eq!(SettingsFile::at(None).read().unwrap(), BarConfig::default());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
