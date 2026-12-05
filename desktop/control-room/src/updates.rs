//! The « Mises à jour » page's view of `sherlockos-update` (lots D-26g, D-26k, `docs/updates.md`):
//! its settings in `/etc/sherlockos/update.conf`, read with the rules the script reads them with
//! and changed through `pkexec sherlockos-update-settings` (polkit asks the administrator's
//! password); the state it leaves in `/var/lib/sherlockos-update/state`; « Rechercher » and
//! « Installer maintenant », the units `sherlockos-update-check.service` and
//! `sherlockos-update-now.service` started through `systemctl` (their polkit rule lets the
//! active user); « Redémarrer », `systemctl reboot`. Every read, write and call runs off the
//! interface thread.

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use iced::Task;
use sherlock_ui::texts::LocalTime;

/// Where the settings and the state are, and the programs that change them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    pub conf: PathBuf,
    pub state: PathBuf,
    /// The step a run is at, while it runs (`sherlockos-update`'s `step`).
    pub progress: PathBuf,
    /// Where a process's folder is: a progress whose process is gone is over.
    pub proc: PathBuf,
    /// The identifier of this boot: a restart asked from another boot is done.
    pub boot_id: PathBuf,
    /// pacman's own log, where the history is read.
    pub pacman_log: PathBuf,
    pub pkexec: OsString,
    pub helper: OsString,
    pub systemctl: OsString,
    /// What this machine lacks of its drivers (`--missing`), and what installs them as root.
    pub hardware_packages: OsString,
    pub hardware_install: OsString,
    pub fwupdmgr: OsString,
    /// `sherlockos-secure-boot`: it installs the firmware when the disk opens with the TPM2.
    pub secure_boot: OsString,
    pub flatpak: OsString,
}

impl Default for Paths {
    fn default() -> Self {
        Self {
            conf: PathBuf::from("/etc/sherlockos/update.conf"),
            state: PathBuf::from("/var/lib/sherlockos-update/state"),
            progress: PathBuf::from("/var/lib/sherlockos-update/progress"),
            proc: PathBuf::from("/proc"),
            boot_id: PathBuf::from("/proc/sys/kernel/random/boot_id"),
            pacman_log: PathBuf::from("/var/log/pacman.log"),
            pkexec: OsString::from("pkexec"),
            helper: OsString::from("/usr/lib/sherlockos/sherlockos-update-settings"),
            systemctl: OsString::from("systemctl"),
            hardware_packages: OsString::from("sherlockos-hardware-packages"),
            hardware_install: OsString::from("/usr/lib/sherlockos/sherlockos-hardware-install"),
            fwupdmgr: OsString::from("fwupdmgr"),
            secure_boot: OsString::from("/usr/bin/sherlockos-secure-boot"),
            flatpak: OsString::from("flatpak"),
        }
    }
}

/// What the page asks of the service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// « Rechercher des mises à jour »: `sherlockos-update check`.
    Check,
    /// « Installer maintenant »: `sherlockos-update run --now`.
    Install,
}

impl Action {
    pub fn unit(self) -> &'static str {
        match self {
            Self::Check => CHECK_UNIT,
            Self::Install => NOW_UNIT,
        }
    }
}

/// An action started: the time of the state then, to see when it is done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Started {
    pub action: Action,
    pub before: Option<i64>,
}

/// What the page shows: the settings and the state read, the change on its way to pkexec, the
/// last one refused, the action under way and what was refused of the service or the restart.
#[derive(Debug, Default)]
pub struct View {
    pub paths: Paths,
    pub read: Option<(Settings, Option<Status>)>,
    pub writing: Option<Pair>,
    pub refused: Option<(Pair, Refusal)>,
    pub started: Option<Started>,
    /// systemd or polkit refused the last action or the restart.
    pub start_refused: bool,
    /// The drivers and the applications, read when the page opens and after an installation.
    pub extras: Option<Extras>,
    /// An installation of the drivers or of the firmware under way, or how the last one ended.
    pub drivers: Install,
    pub firmware: Install,
    /// « Installer » of the firmware pressed once: the second press confirms.
    pub firmware_armed: bool,
}

/// What the service does not list: the drivers this machine lacks, the applications of Flatpak
/// with a new version.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Extras {
    pub drivers: Vec<String>,
    /// Their names, then their versions when Flatpak says them.
    pub applications: Vec<String>,
}

/// An installation asked from the page.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Install {
    #[default]
    Idle,
    Running,
    /// Done: a restart makes it count.
    Done,
    /// polkit said no, or its window was dismissed.
    Refused,
    /// The drivers would bring a kernel: the system's update comes first.
    UpdateFirst,
    Failed,
}

/// The page's messages.
#[derive(Debug, Clone)]
pub enum Msg {
    /// Read again: the page opens, or a few seconds passed.
    Tick,
    Read(Box<(Settings, Option<Status>)>),
    Set(Pair),
    Written(Pair, Result<(), Refusal>),
    Start(Action),
    Started(Action, bool),
    Restart,
    Restarted(bool),
    /// The drivers and the applications, read off the interface thread.
    ReadExtras,
    Extras(Box<Extras>),
    InstallDrivers,
    DriversInstalled(Install),
    /// The firmware: the first press arms, the second installs.
    InstallFirmware,
    FirmwareInstalled(Install),
}

impl View {
    pub fn update(&mut self, message: Msg) -> Task<Msg> {
        match message {
            // A change on its way shows itself once written.
            Msg::Tick if self.writing.is_none() => {
                let paths = self.paths.clone();
                return Task::perform(async move { read(&paths) }, |read| {
                    Msg::Read(Box::new(read))
                });
            }
            Msg::Tick => {}
            Msg::Read(read) => {
                if self.writing.is_some() {
                    return Task::none();
                }
                if let Some(started) = self.started
                    && done(started, read.1.as_ref())
                {
                    self.started = None;
                }
                self.read = Some(*read);
            }
            Msg::Set(pair) => {
                if self.writing.is_some() {
                    return Task::none();
                }
                if let Some((settings, _)) = &mut self.read {
                    pair.apply(settings);
                }
                self.writing = Some(pair);
                self.refused = None;
                let paths = self.paths.clone();
                return Task::perform(async move { write(&paths, pair) }, move |done| {
                    Msg::Written(pair, done)
                });
            }
            Msg::Written(pair, done) => {
                self.writing = None;
                self.refused = done.err().map(|refusal| (pair, refusal));
                return self.update(Msg::Tick);
            }
            Msg::Start(action) => {
                if self.started.is_some() {
                    return Task::none();
                }
                let before = self.read.as_ref().and_then(|(_, s)| s.as_ref()?.checked);
                self.started = Some(Started { action, before });
                self.start_refused = false;
                let paths = self.paths.clone();
                return Task::perform(async move { start(&paths, action) }, move |ok| {
                    Msg::Started(action, ok)
                });
            }
            Msg::Started(_, ok) => {
                if !ok {
                    self.started = None;
                    self.start_refused = true;
                }
                return self.update(Msg::Tick);
            }
            Msg::Restart => {
                self.start_refused = false;
                let paths = self.paths.clone();
                return Task::perform(async move { restart(&paths) }, Msg::Restarted);
            }
            Msg::Restarted(ok) => self.start_refused = !ok,
            Msg::ReadExtras => {
                let paths = self.paths.clone();
                return Task::perform(async move { read_extras(&paths) }, |extras| {
                    Msg::Extras(Box::new(extras))
                });
            }
            Msg::Extras(extras) => self.extras = Some(*extras),
            Msg::InstallDrivers => {
                if self.drivers == Install::Running {
                    return Task::none();
                }
                self.drivers = Install::Running;
                let paths = self.paths.clone();
                return Task::perform(
                    async move { install_drivers(&paths) },
                    Msg::DriversInstalled,
                );
            }
            Msg::DriversInstalled(how) => {
                self.drivers = how;
                return self.update(Msg::ReadExtras);
            }
            Msg::InstallFirmware => {
                if self.firmware == Install::Running {
                    return Task::none();
                }
                if !self.firmware_armed {
                    self.firmware_armed = true;
                    return Task::none();
                }
                self.firmware_armed = false;
                self.firmware = Install::Running;
                let paths = self.paths.clone();
                return Task::perform(
                    async move { install_firmware(&paths) },
                    Msg::FirmwareInstalled,
                );
            }
            Msg::FirmwareInstalled(how) => self.firmware = how,
        }
        Task::none()
    }
}

/// Whether `started` is over, by the state read since: a check once the state was written
/// again; an installation once it says how it ended (it first writes what it found).
pub fn done(started: Started, status: Option<&Status>) -> bool {
    let Some(status) = status else {
        return false;
    };
    if status.checked == started.before || status.step.is_some() {
        return false;
    }
    match started.action {
        Action::Check => true,
        Action::Install => !matches!(
            status.outcome,
            Some(Outcome::Available | Outcome::Ready) | None
        ),
    }
}

/// The kind of a change, to say a refusal under its own row.
pub fn same_kind(a: Pair, b: Pair) -> bool {
    std::mem::discriminant(&a) == std::mem::discriminant(&b)
}

/// The unit « Installer maintenant » starts.
pub const NOW_UNIT: &str = "sherlockos-update-now.service";
/// The unit « Rechercher des mises à jour » starts.
pub const CHECK_UNIT: &str = "sherlockos-update-check.service";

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
    /// Why it is held, waiting or failed, as the script says it (English, for the journal).
    pub reason: Option<String>,
    /// The boot the restart was asked from.
    pub boot: Option<String>,
    /// The step of the run under way, if one runs (`progress` beside the state).
    pub step: Option<Step>,
    /// What the last check planned (`plan` beside the state), ours told from Arch's (`ours`).
    pub plan: Vec<Planned>,
    /// The advisories of Arch's security tracker the plan fixes (`security`).
    pub advisories: Vec<Advisory>,
    /// The devices with a new firmware, as fwupd names them (`firmware`): never installed by
    /// the service.
    pub firmware: Vec<String>,
    /// The last transactions of pacman, the latest first.
    pub history: Vec<Transaction>,
}

/// A transaction of pacman, as its log tells it: when it started, what it changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transaction {
    /// On the clock of the machine then, as the log writes it.
    pub when: LocalTime,
    /// `name old new`.
    pub upgraded: Vec<(String, String, String)>,
    pub installed: Vec<String>,
    pub removed: Vec<String>,
}

/// The end of pacman's log read: its last transactions are there.
pub const PACMAN_LOG_TAIL: u64 = 256 * 1024;
/// The transactions kept, the latest.
pub const HISTORY: usize = 5;

/// The transactions of `log` that changed something, the latest first, `HISTORY` at most.
/// `[2026-11-30T03:05:12+0100] [ALPM] upgraded openssl (3.4.0-1 -> 3.4.1-1)`, between
/// `transaction started` and `transaction completed`; one never completed is left out.
pub fn parse_history(log: &str) -> Vec<Transaction> {
    let mut done = Vec::new();
    let mut open: Option<Transaction> = None;
    for line in log.lines() {
        let Some((when, rest)) = line
            .strip_prefix('[')
            .and_then(|l| l.split_once("] [ALPM] "))
        else {
            continue;
        };
        match rest.trim_end() {
            "transaction started" => {
                open = log_time(when).map(|when| Transaction {
                    when,
                    upgraded: Vec::new(),
                    installed: Vec::new(),
                    removed: Vec::new(),
                });
            }
            "transaction completed" => {
                if let Some(t) = open.take()
                    && !(t.upgraded.is_empty() && t.installed.is_empty() && t.removed.is_empty())
                {
                    done.push(t);
                }
            }
            change => {
                let Some(t) = &mut open else { continue };
                let Some((verb, what)) = change.split_once(' ') else {
                    continue;
                };
                let Some((name, versions)) = what.split_once(" (") else {
                    continue;
                };
                let versions = versions.trim_end_matches(')');
                match verb {
                    "upgraded" | "downgraded" => {
                        if let Some((old, new)) = versions.split_once(" -> ") {
                            t.upgraded.push((name.into(), old.into(), new.into()));
                        }
                    }
                    "installed" => t.installed.push(name.into()),
                    "removed" => t.removed.push(name.into()),
                    _ => {}
                }
            }
        }
    }
    done.into_iter().rev().take(HISTORY).collect()
}

/// `2026-11-30T03:05:12+0100`, on the clock it was written with.
fn log_time(text: &str) -> Option<LocalTime> {
    let (date, time) = text.split_once('T')?;
    let mut date = date.split('-').map(str::parse::<u16>);
    let mut time = time.get(..8)?.split(':').map(str::parse::<u8>);
    Some(LocalTime {
        year: i32::from(date.next()?.ok()?),
        month: u8::try_from(date.next()?.ok()?).ok()?,
        day: u8::try_from(date.next()?.ok()?).ok()?,
        hour: time.next()?.ok()?,
        minute: time.next()?.ok()?,
        second: time.next()?.ok()?,
    })
}

/// The last `max` bytes of `path`, from the first whole line.
fn read_tail(path: &std::path::Path, max: u64) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path).ok()?;
    let size = file.metadata().ok()?.len();
    let from = size.saturating_sub(max);
    file.seek(SeekFrom::Start(from)).ok()?;
    let mut bytes = Vec::new();
    file.take(max).read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    match from {
        0 => Some(text),
        _ => text.split_once('\n').map(|(_, rest)| rest.to_owned()),
    }
}

/// A package the update brings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    pub name: String,
    pub old: String,
    pub new: String,
    /// Of our repository, `[sherlockos]`; Arch's otherwise.
    pub ours: bool,
}

/// An advisory of Arch's security tracker that the update fixes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Advisory {
    pub package: String,
    /// `AVG-2847`.
    pub id: String,
    pub severity: Severity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Critical,
    High,
    Medium,
    Low,
    Unknown,
}

/// Most lines of the plan, of the advisories and of the firmware read: a bounded file anyway.
const MOST_LINES: usize = 4096;

/// `name old new` per line, ours being the names of `ours`.
pub fn parse_plan(plan: &str, ours: &str) -> Vec<Planned> {
    let ours: std::collections::HashSet<&str> = ours.lines().map(str::trim).collect();
    plan.lines()
        .take(MOST_LINES)
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let (name, old, new) = (words.next()?, words.next()?, words.next()?);
            Some(Planned {
                name: name.to_owned(),
                old: old.to_owned(),
                new: new.to_owned(),
                ours: ours.contains(name),
            })
        })
        .collect()
}

/// `package advisory severity type…` per line, the gravest first.
pub fn parse_advisories(text: &str) -> Vec<Advisory> {
    let mut found: Vec<Advisory> = text
        .lines()
        .take(MOST_LINES)
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let (package, id) = (words.next()?, words.next()?);
            let severity = match words.next()? {
                "Critical" => Severity::Critical,
                "High" => Severity::High,
                "Medium" => Severity::Medium,
                "Low" => Severity::Low,
                _ => Severity::Unknown,
            };
            Some(Advisory {
                package: package.to_owned(),
                id: id.to_owned(),
                severity,
            })
        })
        .collect();
    found.sort_by(|a, b| a.severity.cmp(&b.severity).then(a.package.cmp(&b.package)));
    found
}

/// The steps of a run, in their order (`step` of `sherlockos-update`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Check,
    Download,
    Snapshot,
    Install,
    Migrations,
    Checks,
    Applications,
}

impl Step {
    pub const ALL: [Self; 7] = [
        Self::Check,
        Self::Download,
        Self::Snapshot,
        Self::Install,
        Self::Migrations,
        Self::Checks,
        Self::Applications,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Check => "check",
            Self::Download => "download",
            Self::Snapshot => "snapshot",
            Self::Install => "install",
            Self::Migrations => "migrations",
            Self::Checks => "checks",
            Self::Applications => "applications",
        }
    }

    /// Its place, from 1.
    pub fn number(self) -> usize {
        Self::ALL
            .iter()
            .position(|s| *s == self)
            .map_or(1, |at| at + 1)
    }
}

/// The step of `progress`, when the process that wrote it still runs.
pub fn parse_progress(text: &str, proc: &std::path::Path) -> Option<Step> {
    let mut pid = None;
    let mut step = None;
    for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
        match key {
            "pid" => pid = value.parse::<u32>().ok().filter(|p| *p > 0),
            "step" => step = Step::ALL.into_iter().find(|s| s.key() == value),
            _ => {}
        }
    }
    proc.join(pid?.to_string()).is_dir().then_some(step?)
}

/// What an update waits for (`reason` of `waiting`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wait {
    Battery,
    Game,
    Screen,
}

impl Status {
    pub fn waits_for(&self) -> Option<Wait> {
        let reason = self.reason.as_deref()?;
        if reason.starts_with("on battery") {
            Some(Wait::Battery)
        } else if reason.ends_with("is running") {
            Some(Wait::Game)
        } else if reason.contains("screen awake") {
            Some(Wait::Screen)
        } else {
            None
        }
    }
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
            "reason" => status.reason = Some(value.to_owned()),
            "boot" => status.boot = Some(value.trim().to_owned()),
            _ => {}
        }
    }
    status
}

/// `2026-11-30T03:00:12Z` in seconds since 1970.
pub(crate) fn utc(text: &str) -> Option<i64> {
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

/// The settings and the state as they are on the disk; the state `None` before any run. A
/// restart asked from another boot is done: the state says none.
pub fn read(paths: &Paths) -> (Settings, Option<Status>) {
    let text = |path: &PathBuf| mime_apps::read_bounded(path, mime_apps::MAX_SETTINGS_SIZE).ok();
    let settings = text(&paths.conf)
        .map(|t| parse_settings(&t))
        .unwrap_or_default();
    let mut status = text(&paths.state).map(|t| parse_state(&t));
    if let Some(status) = &mut status {
        let beside = |name: &str| text(&paths.state.with_file_name(name)).unwrap_or_default();
        status.plan = parse_plan(&beside("plan"), &beside("ours"));
        status.advisories = parse_advisories(&beside("security"));
        let firmware = beside("firmware");
        let devices = firmware
            .lines()
            .take(MOST_LINES)
            .filter(|l| !l.trim().is_empty());
        // « name: version -> new version », the arrow as the page writes it.
        status.firmware = devices.map(|l| l.replace(" -> ", " → ")).collect();
    }
    if let Some(status) = &mut status {
        let log = read_tail(&paths.pacman_log, PACMAN_LOG_TAIL).unwrap_or_default();
        status.history = parse_history(&log);
    }
    let step = text(&paths.progress).and_then(|t| parse_progress(&t, &paths.proc));
    if step.is_some() {
        status.get_or_insert_with(Status::default).step = step;
    }
    if let Some(status) = &mut status
        && let Some(asked) = &status.boot
        && text(&paths.boot_id).is_some_and(|now| now.trim() != asked)
    {
        status.restart = false;
    }
    (settings, status)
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
        .stdin(Stdio::null())
        .stdout(Stdio::null())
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

/// The output of `program args`, `None` when it does not run or fails.
fn output(program: &OsString, args: &[&str]) -> Option<String> {
    let out = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Most drivers and applications listed: the commands' own output, bounded anyway.
const MOST_EXTRAS: usize = 256;

/// The drivers this machine lacks, as `sherlockos-hardware-packages --missing` says them (it
/// reads pacman's databases, no root needed), and the applications of Flatpak with a new
/// version (`flatpak remote-ls --updates --app`, the system's and the user's).
pub fn read_extras(paths: &Paths) -> Extras {
    let lines = |text: Option<String>| -> Vec<String> {
        text.unwrap_or_default()
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .take(MOST_EXTRAS)
            .map(|l| {
                l.split('\t')
                    .filter(|w| !w.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect()
    };
    Extras {
        drivers: lines(output(&paths.hardware_packages, &["--missing"])),
        applications: lines(output(
            &paths.flatpak,
            &["remote-ls", "--updates", "--app", "--columns=name,version"],
        )),
    }
}

/// Installs the drivers through `pkexec sherlockos-hardware-install`: it reads the list itself,
/// and polkit asks the administrator's password (lot S-23b).
pub fn install_drivers(paths: &Paths) -> Install {
    let status = Command::new(&paths.pkexec)
        .arg(&paths.hardware_install)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .status();
    match status.map(|s| s.code()) {
        Ok(Some(0)) => Install::Done,
        Ok(Some(3)) => Install::UpdateFirst,
        Ok(Some(126 | 127)) => Install::Refused,
        other => {
            tracing::warn!(?other, "the drivers were not installed");
            Install::Failed
        }
    }
}

/// Installs the new firmware with fwupd, once the user confirmed; a firmware of the machine is
/// applied at the next restart. When the disk opens with the TPM2, `sherlockos-secure-boot
/// firmware-update` (through pkexec, the administrator's password once) does it, with a bridge
/// that keeps the TPM2 unlocking over the PCR 7 change (ADR 0059); otherwise fwupd asks polkit
/// for the password itself.
pub fn install_firmware(paths: &Paths) -> Install {
    let sealed = Command::new(&paths.secure_boot)
        .arg("status")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .is_ok_and(|out| {
            out.status.success() && token_sealed(&String::from_utf8_lossy(&out.stdout))
        });
    let mut command = if sealed {
        let mut command = Command::new(&paths.pkexec);
        command.arg(&paths.secure_boot).arg("firmware-update");
        command
    } else {
        let mut command = Command::new(&paths.fwupdmgr);
        command.args(["update", "--assume-yes", "--no-reboot-check"]);
        command
    };
    let status = command.stdin(Stdio::null()).stdout(Stdio::null()).status();
    match status.map(|s| s.code()) {
        // 2: nothing was left to install.
        Ok(Some(0 | 2)) => Install::Done,
        other => {
            tracing::warn!(?other, "the firmware was not installed");
            Install::Failed
        }
    }
}

/// Whether the disk has a TPM2 token, as `sherlockos-secure-boot status` prints it.
fn token_sealed(status: &str) -> bool {
    status.lines().any(|line| line.trim() == "tpm2_token=yes")
}

/// Starts the unit of `action`, without waiting for it: polkit lets the active user.
pub fn start(paths: &Paths, action: Action) -> bool {
    systemctl(paths, &["start", "--no-block", action.unit()])
}

/// Restarts the machine, as the notification's « Redémarrer » does.
pub fn restart(paths: &Paths) -> bool {
    systemctl(paths, &["reboot"])
}

fn systemctl(paths: &Paths, args: &[&str]) -> bool {
    let status = Command::new(&paths.systemctl)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .status();
    match status {
        Ok(status) if status.success() => true,
        Ok(status) => {
            tracing::warn!(?args, code = ?status.code(), "systemctl refused");
            false
        }
        Err(error) => {
            tracing::warn!(%error, "systemctl did not start");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_token_is_read_from_the_status() {
        assert!(token_sealed("encrypted=yes\ntpm2_token=yes\n"));
        assert!(!token_sealed("encrypted=yes\ntpm2_token=no\n"));
        assert!(!token_sealed(""));
    }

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

    #[test]
    fn an_action_is_over_once_the_state_says_how_it_ended() {
        let state = |text: &str| parse_state(text);
        let before = state("result=available\navailable=3\nchecked=2026-11-30T03:00:12Z\n");
        let check = Started {
            action: Action::Check,
            before: before.checked,
        };
        assert!(!done(check, Some(&before)), "not written again yet");
        assert!(!done(check, None));
        let found = state("result=available\navailable=4\nchecked=2026-11-30T03:05:00Z\n");
        assert!(done(check, Some(&found)));
        // An installation first writes what it found, then how it ended.
        let install = Started {
            action: Action::Install,
            before: before.checked,
        };
        assert!(!done(install, Some(&found)));
        let installed = state("result=installed\nrestart=no\nchecked=2026-11-30T03:09:00Z\n");
        assert!(done(install, Some(&installed)));
    }

    #[test]
    fn what_a_waiting_update_waits_for_and_a_restart_from_another_boot() {
        let waits = |reason: &str| parse_state(&format!("result=waiting\nreason={reason}\n"));
        assert_eq!(waits("on battery at 12 %").waits_for(), Some(Wait::Battery));
        assert_eq!(waits("reaper is running").waits_for(), Some(Wait::Game));
        let screen = waits("a program keeps the screen awake").waits_for();
        assert_eq!(screen, Some(Wait::Screen));
        assert_eq!(waits("anything else").waits_for(), None);

        let dir = std::env::temp_dir().join(format!("control-room-updates-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("folder");
        let paths = Paths {
            conf: dir.join("update.conf"),
            state: dir.join("state"),
            boot_id: dir.join("boot_id"),
            progress: dir.join("progress"),
            pacman_log: dir.join("pacman.log"),
            ..Paths::default()
        };
        std::fs::write(&paths.state, "result=installed\nrestart=yes\nboot=1234\n").expect("state");
        std::fs::write(&paths.boot_id, "1234\n").expect("boot");
        assert!(read(&paths).1.is_some_and(|s| s.restart), "this boot");
        std::fs::write(&paths.boot_id, "5678\n").expect("boot");
        assert!(
            read(&paths).1.is_some_and(|s| !s.restart),
            "restarted since"
        );
        // A state written before the boot was kept: the restart is still asked.
        std::fs::write(&paths.state, "result=installed\nrestart=yes\n").expect("state");
        assert!(read(&paths).1.is_some_and(|s| s.restart));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_service_is_asked_through_systemctl_one_action_at_a_time() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("control-room-start-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("folder");
        let fake = dir.join("systemctl");
        let script = format!(
            "#!/bin/sh\nprintf '%s ' \"$@\" >>'{0}.log'\nexit \"$(cat '{0}.code' 2>/dev/null || echo 0)\"\n",
            fake.display()
        );
        std::fs::write(&fake, script).expect("fake systemctl");
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).expect("mode");
        let mut view = View {
            paths: Paths {
                systemctl: fake.clone().into_os_string(),
                state: dir.join("state"),
                ..Paths::default()
            },
            ..View::default()
        };
        let _ = view.update(Msg::Start(Action::Install));
        let _ = view.update(Msg::Start(Action::Check));
        let started = view.started.map(|s| s.action);
        assert_eq!(started, Some(Action::Install), "one at a time");
        assert!(start(&view.paths, Action::Install) && restart(&view.paths));
        let log = std::fs::read_to_string(dir.join("systemctl.log")).expect("asked");
        assert_eq!(
            log,
            "start --no-block sherlockos-update-now.service reboot "
        );
        // polkit refused: nothing under way, the refusal said.
        std::fs::write(dir.join("systemctl.code"), "1").expect("code");
        let refused = start(&view.paths, Action::Install);
        let _ = view.update(Msg::Started(Action::Install, refused));
        assert!(view.started.is_none() && view.start_refused);
        let _ = view.update(Msg::Restarted(restart(&view.paths)));
        assert!(view.start_refused);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_progress_counts_while_its_process_runs() {
        let proc = std::path::Path::new("/proc");
        let ours = format!("pid={}\nstep=install\n", std::process::id());
        assert_eq!(parse_progress(&ours, proc), Some(Step::Install));
        assert_eq!(Step::Install.number(), 4);
        // A process gone (killed, the machine stopped): nothing runs.
        assert_eq!(parse_progress("pid=999999999\nstep=install\n", proc), None);
        let unknown = format!("pid={}\nstep=dance\n", std::process::id());
        assert_eq!(parse_progress(&unknown, proc), None);
        let check = Started {
            action: Action::Check,
            before: None,
        };
        let running = Status {
            checked: Some(1),
            step: Some(Step::Check),
            ..Status::default()
        };
        assert!(!done(check, Some(&running)), "the run is not over");
    }

    #[test]
    fn the_plan_tells_ours_from_arch_s_and_the_gravest_advisory_comes_first() {
        let plan = parse_plan(
            "sherlockos-desktop 2027.0.0-1 2027.0.1-1\nopenssl 3.4.0-1 3.4.1-1\nbroken\n",
            "sherlockos-desktop\nsherlockos-update\n",
        );
        assert_eq!(plan.len(), 2);
        assert!(plan[0].ours && !plan[1].ours);
        assert_eq!(
            (plan[1].old.as_str(), plan[1].new.as_str()),
            ("3.4.0-1", "3.4.1-1")
        );
        let advisories = parse_advisories(
            "zlib AVG-9 Low denial of service\nopenssl AVG-2847 Critical arbitrary code execution\n",
        );
        assert_eq!(advisories[0].id, "AVG-2847");
        assert_eq!(advisories[0].severity, Severity::Critical);
        assert_eq!(advisories[1].severity, Severity::Low);
    }

    #[test]
    fn the_history_is_read_from_pacman_s_log_the_latest_first() {
        let log = "\
[2026-11-28T10:00:00+0100] [PACMAN] Running 'pacman -S foo'
[2026-11-28T10:00:01+0100] [ALPM] transaction started
[2026-11-28T10:00:02+0100] [ALPM] installed foo (1.0-1)
[2026-11-28T10:00:03+0100] [ALPM] transaction completed
[2026-11-29T09:00:00+0100] [ALPM] transaction started
[2026-11-29T09:00:01+0100] [ALPM] transaction completed
[2026-11-30T03:05:12+0100] [ALPM] transaction started
[2026-11-30T03:05:13+0100] [ALPM] upgraded openssl (3.4.0-1 -> 3.4.1-1)
[2026-11-30T03:05:14+0100] [ALPM] removed bar (2.0-1)
[2026-11-30T03:05:15+0100] [ALPM] downgraded baz (2-1 -> 1-1)
[2026-11-30T03:05:16+0100] [ALPM-SCRIPTLET] upgraded nothing (1 -> 2)
[2026-11-30T03:05:20+0100] [ALPM] transaction completed
[2026-11-30T04:00:00+0100] [ALPM] transaction started
[2026-11-30T04:00:01+0100] [ALPM] upgraded cut (1-1 -> 2-1)
";
        let history = parse_history(log);
        assert_eq!(
            history.len(),
            2,
            "the empty one and the one never completed left out"
        );
        let last = &history[0];
        assert_eq!(
            (last.when.day, last.when.hour, last.when.minute),
            (30, 3, 5)
        );
        assert_eq!(last.upgraded.len(), 2);
        assert_eq!(last.upgraded[0].0, "openssl");
        assert_eq!(last.removed, ["bar"]);
        assert_eq!(history[1].installed, ["foo"]);

        let dir = std::env::temp_dir().join(format!("control-room-log-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("folder");
        let path = dir.join("pacman.log");
        std::fs::write(&path, log).expect("log");
        let tail = read_tail(&path, 100).expect("tail");
        assert!(tail.len() < 100 && tail.starts_with('['), "{tail}");
        assert_eq!(read_tail(&path, 1 << 20).as_deref(), Some(log));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
