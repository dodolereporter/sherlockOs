//! The « Mises à jour » page's view of `sherlockos-update` (lot D-26g, `docs/updates.md`): its
//! settings in `/etc/sherlockos/update.conf`, read with the rules the script reads them with
//! and changed through `pkexec sherlockos-update-settings` (polkit asks the administrator's
//! password); the state it leaves in `/var/lib/sherlockos-update/state`; « Installer
//! maintenant », the unit `sherlockos-update-now.service` started through systemd (its polkit
//! rule lets the active user). Every read, write and call runs off the interface thread.

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::Command;

use sherlock_ui::texts::LocalTime;

/// Where the settings and the state are, and the programs that change them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    pub conf: PathBuf,
    pub state: PathBuf,
    pub pkexec: OsString,
    pub helper: OsString,
}

impl Default for Paths {
    fn default() -> Self {
        Self {
            conf: PathBuf::from("/etc/sherlockos/update.conf"),
            state: PathBuf::from("/var/lib/sherlockos-update/state"),
            pkexec: OsString::from("pkexec"),
            helper: OsString::from("/usr/lib/sherlockos/sherlockos-update-settings"),
        }
    }
}

/// What the page shows: the settings and the state read, the change on its way to pkexec, the
/// last one refused, and whether « Installer maintenant » started the update.
#[derive(Debug, Default)]
pub struct View {
    pub paths: Paths,
    pub read: Option<(Settings, Option<Status>)>,
    pub writing: Option<Pair>,
    pub refused: Option<(Pair, Refusal)>,
    pub started: Option<bool>,
}

/// The page's messages.
#[derive(Debug, Clone)]
pub enum Msg {
    /// Read again: the page opens, or a few seconds passed.
    Tick,
    Read(Box<(Settings, Option<Status>)>),
    Set(Pair),
    Written(Pair, Result<(), Refusal>),
    InstallNow,
    Started(bool),
}

/// The kind of a change, to say a refusal under its own row.
pub fn same_kind(a: Pair, b: Pair) -> bool {
    std::mem::discriminant(&a) == std::mem::discriminant(&b)
}

/// The unit « Installer maintenant » starts.
pub const NOW_UNIT: &str = "sherlockos-update-now.service";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Auto,
    Notify,
    Never,
}

impl Mode {
    pub const ALL: [Self; 3] = [Self::Auto, Self::Notify, Self::Never];

    pub fn key(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Notify => "notify",
            Self::Never => "never",
        }
    }
}

/// The settings, with the defaults of `update.schema.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub mode: Mode,
    /// Minutes since midnight, local time.
    pub time: u32,
    /// On battery, the least charge left to install, in percent.
    pub min_battery: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: Mode::Auto,
            time: 3 * 60,
            min_battery: 40,
        }
    }
}

/// One setting changed: the `key=value` the helper takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pair {
    Mode(Mode),
    Time(u32),
    MinBattery(u8),
}

impl Pair {
    pub fn arg(self) -> String {
        match self {
            Self::Mode(mode) => format!("mode={}", mode.key()),
            Self::Time(m) => format!("time={:02}:{:02}", m / 60 % 24, m % 60),
            Self::MinBattery(p) => format!("min_battery={}", p.min(100)),
        }
    }

    /// The settings with this change made.
    pub fn apply(self, settings: &mut Settings) {
        match self {
            Self::Mode(mode) => settings.mode = mode,
            Self::Time(m) => settings.time = m % (24 * 60),
            Self::MinBattery(p) => settings.min_battery = p.min(100),
        }
    }
}

/// Reads `update.conf` as `sherlockos-update` does: `#` starts a comment, `key = value` with
/// or without spaces, a value out of bounds is left at its default; the last line counts.
pub fn parse_settings(text: &str) -> Settings {
    let mut settings = Settings::default();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or_default().trim();
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "mode" => {
                if let Some(mode) = Mode::ALL.into_iter().find(|m| m.key() == value) {
                    settings.mode = mode;
                }
            }
            "time" => {
                let hour_minute = value.split_once(':').and_then(|(h, m)| {
                    let two = |t: &str| (t.len() == 2).then(|| t.parse::<u32>().ok()).flatten();
                    Some((two(h)?, two(m)?))
                });
                if let Some((h, m)) = hour_minute.filter(|(h, m)| *h < 24 && *m < 60) {
                    settings.time = h * 60 + m;
                }
            }
            "min_battery" => {
                if let Some(p) = value.parse::<u8>().ok().filter(|p| *p <= 100)
                    && (1..=3).contains(&value.len())
                {
                    settings.min_battery = p;
                }
            }
            _ => {}
        }
    }
    settings
}

/// What the last run of `sherlockos-update` found or did (`result` of its state).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    NoRelease,
    UpToDate,
    Available,
    Held,
    Ready,
    Waiting,
    Installed,
    Problems,
    RolledBack,
    Error,
}

/// The state, as `sherlockos-update` writes it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Status {
    /// When it was last written, UTC, in seconds since 1970.
    pub checked: Option<i64>,
    pub outcome: Option<Outcome>,
    pub available: u32,
    pub restart: bool,
    /// The snapshot taken before the last update.
    pub snapshot: Option<u32>,
}

pub fn parse_state(text: &str) -> Status {
    let mut status = Status::default();
    for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
        match key {
            "checked" => status.checked = utc(value),
            "result" => {
                status.outcome = Some(match value {
                    "no-release" => Outcome::NoRelease,
                    "up-to-date" => Outcome::UpToDate,
                    "available" => Outcome::Available,
                    "held" => Outcome::Held,
                    "ready" => Outcome::Ready,
                    "waiting" => Outcome::Waiting,
                    "installed" => Outcome::Installed,
                    "problems" => Outcome::Problems,
                    "rolled-back" => Outcome::RolledBack,
                    _ => Outcome::Error,
                });
            }
            "available" => status.available = value.parse().unwrap_or(0),
            "restart" => status.restart = value == "yes",
            "snapshot" => status.snapshot = value.parse().ok(),
            _ => {}
        }
    }
    status
}

/// `2026-11-30T03:00:12Z` in seconds since 1970.
fn utc(text: &str) -> Option<i64> {
    let text = text.strip_suffix('Z')?;
    let (date, time) = text.split_once('T')?;
    let date: Vec<u16> = date
        .split('-')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let time: Vec<u8> = time
        .split(':')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let ([year, month, day], [hour, minute, second]) = (date.as_slice(), time.as_slice()) else {
        return None;
    };
    let when = LocalTime {
        year: i32::from(*year),
        month: u8::try_from(*month).ok()?,
        day: u8::try_from(*day).ok()?,
        hour: *hour,
        minute: *minute,
        second: *second,
    };
    let seconds = i64::from(when.hour) * 3600 + i64::from(when.minute) * 60;
    Some(when.days() * 86_400 + seconds + i64::from(when.second))
}

/// `epoch` on the local clock.
pub fn local(epoch: i64) -> Option<LocalTime> {
    let tm = appearance_config::local(epoch).ok()?;
    Some(LocalTime {
        year: tm.tm_year + 1900,
        month: u8::try_from(tm.tm_mon + 1).ok()?,
        day: u8::try_from(tm.tm_mday).ok()?,
        hour: u8::try_from(tm.tm_hour).ok()?,
        minute: u8::try_from(tm.tm_min).ok()?,
        second: u8::try_from(tm.tm_sec).ok()?,
    })
}

/// The settings and the state as they are on the disk; the state `None` before any run.
pub fn read(paths: &Paths) -> (Settings, Option<Status>) {
    let text = |path: &PathBuf| mime_apps::read_bounded(path, mime_apps::MAX_SETTINGS_SIZE).ok();
    let settings = text(&paths.conf)
        .map(|t| parse_settings(&t))
        .unwrap_or_default();
    (settings, text(&paths.state).map(|t| parse_state(&t)))
}

/// Why a change was not made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// polkit said no, or its window was dismissed (pkexec's 126 and 127).
    Refused,
    /// pkexec or the helper is missing, or the helper refused the value.
    Failed,
}

/// Changes one setting through `pkexec <helper> key=value`, waiting for polkit.
pub fn write(paths: &Paths, pair: Pair) -> Result<(), Refusal> {
    let status = Command::new(&paths.pkexec)
        .arg(&paths.helper)
        .arg(pair.arg())
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .status()
        .map_err(|error| {
            tracing::warn!(%error, "pkexec did not start");
            Refusal::Failed
        })?;
    match status.code() {
        Some(0) => Ok(()),
        Some(126 | 127) => Err(Refusal::Refused),
        code => {
            tracing::warn!(?code, "the update settings were not written");
            Err(Refusal::Failed)
        }
    }
}

/// Starts the update now: `sherlockos-update-now.service`, through systemd on the system bus.
pub async fn install_now() -> system_services::Result<()> {
    let bus = system_services::bus::system_for_actions().await?;
    bus.call_method(
        Some("org.freedesktop.systemd1"),
        "/org/freedesktop/systemd1",
        Some("org.freedesktop.systemd1.Manager"),
        "StartUnit",
        &(NOW_UNIT, "replace"),
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_are_read_by_the_script_s_rules() {
        let text = include_str!("../../../distro/update/update.conf");
        assert_eq!(parse_settings(text), Settings::default());
        let read = parse_settings("mode = notify # mine\ntime=04:30\nmin_battery=25\nmode=never\n");
        assert_eq!(
            read,
            Settings {
                mode: Mode::Never,
                time: 4 * 60 + 30,
                min_battery: 25
            }
        );
        // Out of bounds: the default stays, as sherlockos-update keeps it.
        let wrong = parse_settings("mode=sometimes\ntime=24:00\ntime=3:00\nmin_battery=101\n");
        assert_eq!(wrong, Settings::default());
        for pair in [
            Pair::Mode(Mode::Notify),
            Pair::Time(22 * 60 + 30),
            Pair::MinBattery(0),
        ] {
            let mut expected = Settings::default();
            pair.apply(&mut expected);
            assert_eq!(parse_settings(&pair.arg()), expected, "{}", pair.arg());
        }
    }

    #[test]
    fn the_state_is_read_as_the_script_writes_it() {
        let state = "result=installed\ninstalled=12\nrestart=yes\nsnapshot=42\navailable=0\n\
                     checked=2026-11-30T03:00:12Z\nflatpak=updated\n";
        let status = parse_state(state);
        assert_eq!(status.outcome, Some(Outcome::Installed));
        assert!(status.restart);
        assert_eq!(status.snapshot, Some(42));
        assert_eq!(status.checked, Some(1_796_007_612));
        assert_eq!(utc("2026-11-30 03:00:12"), None);
        assert_eq!(parse_state("result=what\n").outcome, Some(Outcome::Error));
    }
}
