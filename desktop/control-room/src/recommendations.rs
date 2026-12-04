//! The « Recommandations » page (lot D-60): the health of the system in a few checks, each read
//! off the interface thread by the program that knows it: the state of `sherlockos-update`, the
//! `status` of `sherlockos-secure-boot`, `snapper`, the free room of the disk, the battery in
//! sysfs, `sherlockos-hardware-packages --missing`, `systemctl --failed` and `flatpak remotes`.
//! A check that cannot run (a tool missing, no battery) says nothing and is left out. Each
//! answers on its own, so that the page fills in as they come; the sidebar counts those that ask
//! for something.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use iced::Task;
use system_services::battery;

use crate::search::{Page, Setting};
use crate::{security, updates};

/// A system snapshot older than this is not recent: snapper's timeline takes one a day.
pub const RECENT_DAYS: u32 = 14;
/// Less free room than this share of the disk is worth a word; half of it is a warning.
pub const LOW_PERCENT: u64 = 15;
pub const CRITICAL_PERCENT: u64 = 5;
/// Below this share of its design capacity, a battery is worn; far below, very worn.
pub const WORN_PERCENT: u8 = 80;
pub const VERY_WORN_PERCENT: u8 = 60;
/// Most names listed in a sentence, and read from a command's output.
pub const MOST_NAMES: usize = 4;
const MOST_LINES: usize = 64;
const GIB: u64 = 1 << 30;
/// Where Flathub's remote is added from (the address its own page gives).
pub const FLATHUB_URL: &str = "https://dl.flathub.org/repo/flathub.flatpakrepo";

/// A check, in the order the page lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    Updates,
    Boot,
    Snapshot,
    Disk,
    Battery,
    Drivers,
    Services,
    Flathub,
}

impl Check {
    pub const ALL: [Self; 8] = [
        Self::Updates,
        Self::Boot,
        Self::Snapshot,
        Self::Disk,
        Self::Battery,
        Self::Drivers,
        Self::Services,
        Self::Flathub,
    ];

    /// The setting that names its row, and that the search finds.
    pub fn setting(self) -> Setting {
        match self {
            Self::Updates => Setting::CheckUpdates,
            Self::Boot => Setting::CheckBoot,
            Self::Snapshot => Setting::CheckSnapshot,
            Self::Disk => Setting::CheckDisk,
            Self::Battery => Setting::CheckBattery,
            Self::Drivers => Setting::CheckDrivers,
            Self::Services => Setting::CheckServices,
            Self::Flathub => Setting::CheckFlathub,
        }
    }
}

/// How a check ended: nothing to do, something to do, or something wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Ok,
    Todo,
    Attention,
}

/// A unit of systemd that failed, and whether it is the user's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unit {
    pub name: String,
    pub user: bool,
}

/// What a check found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    /// `sherlockos-update` has not written its state yet.
    UpdatesNever,
    /// Its last run failed, was rolled back or left problems.
    UpdatesFailed,
    /// Updates, firmware and a restart waiting; all nothing is up to date.
    Updates {
        available: u32,
        firmware: u32,
        restart: bool,
    },
    SecureBootOff,
    /// Secure Boot on with our keys, an encrypted disk a TPM could open.
    TpmNotSealed,
    BootOk,
    SnapshotNone,
    Snapshot {
        days: u32,
    },
    Disk {
        free: u64,
        total: u64,
    },
    Battery {
        health: Option<u8>,
        /// The charge limit, when the machine has one below 100.
        limit: Option<u8>,
    },
    Drivers(Vec<String>),
    NoDrivers,
    Services(Vec<Unit>),
    NoServices,
    FlathubMissing,
    FlathubOk,
}

impl Found {
    pub fn level(&self) -> Level {
        match self {
            Self::UpdatesFailed | Self::Services(_) => Level::Attention,
            Self::UpdatesNever
            | Self::SecureBootOff
            | Self::TpmNotSealed
            | Self::SnapshotNone
            | Self::Drivers(_)
            | Self::FlathubMissing => Level::Todo,
            Self::Updates {
                available,
                firmware,
                restart,
            } => match *available > 0 || *firmware > 0 || *restart {
                true => Level::Todo,
                false => Level::Ok,
            },
            Self::Snapshot { days } => match *days > RECENT_DAYS {
                true => Level::Todo,
                false => Level::Ok,
            },
            Self::Disk { free, total } => disk_level(*free, *total),
            Self::Battery { health, .. } => match health {
                Some(h) if *h < VERY_WORN_PERCENT => Level::Attention,
                Some(h) if *h < WORN_PERCENT => Level::Todo,
                _ => Level::Ok,
            },
            Self::BootOk | Self::NoDrivers | Self::NoServices | Self::FlathubOk => Level::Ok,
        }
    }

    /// What the button of the row does: none when there is nothing to do.
    pub fn action(&self) -> Option<Action> {
        if self.level() == Level::Ok {
            return None;
        }
        Some(match self {
            Self::UpdatesNever | Self::UpdatesFailed | Self::Updates { .. } => {
                Action::Open(Page::Updates)
            }
            Self::SecureBootOff | Self::TpmNotSealed => Action::Open(Page::Security),
            Self::SnapshotNone | Self::Snapshot { .. } => Action::Run(Run::Snapshot),
            Self::Disk { .. } => Action::Open(Page::About),
            Self::Battery { .. } => Action::Open(Page::Energy),
            Self::Drivers(_) => Action::Open(Page::Updates),
            Self::Services(_) => Action::Run(Run::Services),
            Self::FlathubMissing => Action::Run(Run::Flathub),
            Self::BootOk | Self::NoDrivers | Self::NoServices | Self::FlathubOk => return None,
        })
    }
}

/// The level of `free` bytes left of `total`.
pub fn disk_level(free: u64, total: u64) -> Level {
    let percent = free.saturating_mul(100) / total.max(1);
    match () {
        () if percent < CRITICAL_PERCENT || free < GIB => Level::Attention,
        () if percent < LOW_PERCENT => Level::Todo,
        () => Level::Ok,
    }
}

/// What a row's button does: opens the page that holds the matter, or does it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Open(Page),
    Run(Run),
}

/// What the page does itself, with the program that knows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Run {
    /// `pkexec snapper create`.
    Snapshot,
    /// `systemctl restart` of the units that failed.
    Services,
    /// `flatpak remote-add --user flathub`.
    Flathub,
}

/// Where a check is: read, or being read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Slot {
    Checking,
    /// `None`: the check cannot run on this machine, and is left out.
    Done(Option<Found>),
}

/// The programs and folders the checks read.
#[derive(Debug, Clone)]
pub struct Tools {
    pub updates: updates::Paths,
    pub secure_boot: security::Paths,
    pub systemctl: OsString,
    pub snapper: OsString,
    pub pkexec: OsString,
    pub flatpak: OsString,
    pub power_supply: PathBuf,
    /// The disk that holds it is the system's.
    pub root: PathBuf,
    /// The time of the checks, in seconds since 1970; the clock's when none (a test sets it).
    pub now: Option<i64>,
    /// The free and total bytes of the disk, instead of reading it (a test sets them: the
    /// disk of a machine that runs the tests is any size).
    pub disk: Option<(u64, u64)>,
}

impl Default for Tools {
    fn default() -> Self {
        Self {
            updates: updates::Paths::default(),
            secure_boot: security::Paths::default(),
            systemctl: OsString::from("systemctl"),
            snapper: OsString::from("snapper"),
            pkexec: OsString::from("pkexec"),
            flatpak: OsString::from("flatpak"),
            power_supply: PathBuf::from(battery::SYSFS),
            root: PathBuf::from("/"),
            now: None,
            disk: None,
        }
    }
}

/// The page's messages.
#[derive(Debug, Clone)]
pub enum Msg {
    /// Read everything again: the page opens, or « Vérifier à nouveau » is pressed.
    Refresh,
    /// A check read, of the round `generation`.
    Checked(u32, Check, Option<Found>),
    /// The button of a row that does something itself.
    Act(Check),
    /// What was done ended, well or not.
    Acted(Check, bool),
}

/// What the page shows.
#[derive(Debug)]
pub struct Recommendations {
    pub tools: Tools,
    pub slots: Vec<(Check, Slot)>,
    /// The round of reads: an answer of an older one is dropped.
    generation: u32,
    /// The row whose action runs, and the one whose action did not work.
    pub acting: Option<Check>,
    pub failed: Option<Check>,
}

impl Default for Recommendations {
    fn default() -> Self {
        Self {
            tools: Tools::default(),
            slots: Check::ALL.map(|check| (check, Slot::Checking)).to_vec(),
            generation: 0,
            acting: None,
            failed: None,
        }
    }
}

impl Recommendations {
    pub fn slot(&self, check: Check) -> Option<&Slot> {
        self.slots.iter().find(|(c, _)| *c == check).map(|(_, s)| s)
    }

    /// Whether a check is still being read.
    pub fn checking(&self) -> bool {
        self.slots.iter().any(|(_, s)| *s == Slot::Checking)
    }

    /// The findings, in the page's order.
    pub fn found(&self) -> impl Iterator<Item = (Check, &Found)> {
        self.slots.iter().filter_map(|(check, slot)| match slot {
            Slot::Done(Some(found)) => Some((*check, found)),
            _ => None,
        })
    }

    /// How many checks ask for something: the sidebar's count.
    pub fn pending(&self) -> usize {
        self.found().filter(|(_, f)| f.level() != Level::Ok).count()
    }

    /// Every check read, none asking for anything (and at least one that could run).
    pub fn all_good(&self) -> bool {
        !self.checking() && self.found().next().is_some() && self.pending() == 0
    }

    pub fn update(&mut self, message: Msg) -> Task<Msg> {
        match message {
            Msg::Refresh => {
                self.generation = self.generation.wrapping_add(1);
                self.failed = None;
                let tasks = Check::ALL.map(|check| self.read(check));
                Task::batch(tasks)
            }
            Msg::Checked(generation, check, found) => {
                if generation == self.generation
                    && let Some(slot) = self.slots.iter_mut().find(|(c, _)| *c == check)
                {
                    slot.1 = Slot::Done(found);
                }
                Task::none()
            }
            Msg::Act(check) => {
                if self.acting.is_some() {
                    return Task::none();
                }
                let Some(Action::Run(run)) = self
                    .found()
                    .find(|(c, _)| *c == check)
                    .and_then(|(_, found)| found.action())
                else {
                    return Task::none();
                };
                let units = match self.found().find(|(c, _)| *c == check) {
                    Some((_, Found::Services(units))) => units.clone(),
                    _ => Vec::new(),
                };
                self.acting = Some(check);
                self.failed = None;
                let tools = self.tools.clone();
                Task::perform(async move { act(&tools, run, &units) }, move |ok| {
                    Msg::Acted(check, ok)
                })
            }
            Msg::Acted(check, ok) => {
                self.acting = None;
                self.failed = (!ok).then_some(check);
                self.read(check)
            }
        }
    }

    /// Reads one check again: its row spins until it answers.
    fn read(&mut self, check: Check) -> Task<Msg> {
        if let Some(slot) = self.slots.iter_mut().find(|(c, _)| *c == check) {
            slot.1 = Slot::Checking;
        }
        let (tools, generation) = (self.tools.clone(), self.generation);
        Task::perform(async move { probe(&tools, check) }, move |found| {
            Msg::Checked(generation, check, found)
        })
    }
}

/// What `check` finds on this machine, `None` when it cannot be told.
pub fn probe(tools: &Tools, check: Check) -> Option<Found> {
    match check {
        Check::Updates => Some(updates_found(&updates::read(&tools.updates).1)),
        Check::Boot => boot_found(security::read(&tools.secure_boot)?),
        Check::Snapshot => snapshot_found(tools),
        Check::Disk => match tools.disk {
            Some((free, total)) => Some(Found::Disk { free, total }),
            None => disk_found(&tools.root),
        },
        Check::Battery => battery_found(&tools.power_supply),
        Check::Drivers => {
            let text = output(&tools.updates.hardware_packages, &["--missing"])?;
            let names = lines(&text);
            Some(match names.is_empty() {
                true => Found::NoDrivers,
                false => Found::Drivers(names),
            })
        }
        Check::Services => services_found(tools),
        Check::Flathub => {
            let text = output(&tools.flatpak, &["remotes", "--columns=name"])?;
            let has = lines(&text)
                .iter()
                .any(|n| n.eq_ignore_ascii_case("flathub"));
            Some(match has {
                true => Found::FlathubOk,
                false => Found::FlathubMissing,
            })
        }
    }
}

/// What the update service's state says.
pub fn updates_found(status: &Option<updates::Status>) -> Found {
    let Some(status) = status else {
        return Found::UpdatesNever;
    };
    if matches!(
        status.outcome,
        Some(updates::Outcome::Error | updates::Outcome::Problems | updates::Outcome::RolledBack)
    ) {
        return Found::UpdatesFailed;
    }
    Found::Updates {
        available: status.available,
        firmware: u32::try_from(status.firmware.len()).unwrap_or(u32::MAX),
        restart: status.restart,
    }
}

/// What the state of Secure Boot and the TPM says; none without UEFI.
pub fn boot_found(status: security::Status) -> Option<Found> {
    Some(match status.secure_boot {
        security::SecureBoot::Unsupported => return None,
        security::SecureBoot::Off => Found::SecureBootOff,
        security::SecureBoot::On if status.encrypted && status.tpm2 && !status.token => {
            match status.ours() {
                true => Found::TpmNotSealed,
                false => Found::BootOk,
            }
        }
        security::SecureBoot::On => Found::BootOk,
    })
}

/// The trimmed, non-empty lines of `text`, bounded.
fn lines(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .take(MOST_LINES)
        .map(str::to_owned)
        .collect()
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

fn now(tools: &Tools) -> i64 {
    tools.now.unwrap_or_else(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0))
    })
}

/// The age of the last snapshot of snapper's `root` configuration, from its JSON list in UTC
/// (`snapper --jsonout --utc list`). Snapper answers an ordinary user only when its
/// configuration allows them (`ALLOW_USERS`): when it does not, the check says nothing.
fn snapshot_found(tools: &Tools) -> Option<Found> {
    let text = output(
        &tools.snapper,
        &[
            "--jsonout",
            "--utc",
            "-c",
            "root",
            "list",
            "--disable-used-space",
        ],
    )?;
    let last = last_snapshot(&text)?;
    Some(match last {
        None => Found::SnapshotNone,
        Some(taken) => {
            let days = (now(tools) - taken).max(0) / 86_400;
            Found::Snapshot {
                days: u32::try_from(days).unwrap_or(u32::MAX),
            }
        }
    })
}

/// The time of the latest snapshot in snapper's JSON (`Some(None)`: there is none), `None`
/// when the text is not what snapper prints. The entry numbered 0 is the running system, with
/// no date.
pub fn last_snapshot(json: &str) -> Option<Option<i64>> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    let list = value.as_object()?.values().find_map(|v| v.as_array())?;
    Some(
        list.iter()
            .filter_map(|entry| entry.get("date")?.as_str())
            .filter_map(utc)
            .max(),
    )
}

/// `2026-11-30 12:00:00` or `2026-11-30T12:00:00` (UTC) in seconds since 1970.
fn utc(text: &str) -> Option<i64> {
    let text = text.trim().replace(' ', "T");
    updates::utc(&format!("{}Z", text.trim_end_matches('Z')))
}

/// The room left on the disk that holds `place`.
fn disk_found(place: &Path) -> Option<Found> {
    let stat = rustix::fs::statvfs(place).ok()?;
    let total = stat.f_blocks.saturating_mul(stat.f_frsize);
    let free = stat.f_bavail.saturating_mul(stat.f_frsize);
    (total > 0).then_some(Found::Disk { free, total })
}

/// The battery's health, and the charge limit of the machine when it has one.
fn battery_found(root: &Path) -> Option<Found> {
    let battery = battery::read(root)?;
    Some(Found::Battery {
        health: battery.health,
        limit: charge_limit(root),
    })
}

/// `charge_control_end_threshold` of the machine's battery, when it is below 100.
fn charge_limit(root: &Path) -> Option<u8> {
    let mut batteries: Vec<PathBuf> = std::fs::read_dir(root)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|dir| {
            std::fs::read_to_string(dir.join("type")).is_ok_and(|t| t.trim() == "Battery")
        })
        .collect();
    batteries.sort();
    let text =
        std::fs::read_to_string(batteries.first()?.join("charge_control_end_threshold")).ok()?;
    let limit: u8 = text.trim().parse().ok()?;
    (limit < 100).then_some(limit)
}

/// The units that failed, the system's and the user's; none when `systemctl` does not run.
fn services_found(tools: &Tools) -> Option<Found> {
    let failed = |user: bool| {
        let mut args = vec!["--failed", "--plain", "--no-legend", "--no-pager"];
        if user {
            args.insert(0, "--user");
        }
        output(&tools.systemctl, &args).map(|text| {
            text.lines()
                .filter_map(|l| l.split_whitespace().next())
                .filter(|name| name.contains('.'))
                .map(|name| Unit {
                    name: name.to_owned(),
                    user,
                })
                .collect::<Vec<_>>()
        })
    };
    let (system, user) = (failed(false), failed(true));
    if system.is_none() && user.is_none() {
        return None;
    }
    let mut units: Vec<Unit> = system.into_iter().chain(user).flatten().collect();
    units.truncate(MOST_LINES);
    Some(match units.is_empty() {
        true => Found::NoServices,
        false => Found::Services(units),
    })
}

/// Does `run`; whether it worked. A snapshot and the system's units go through `pkexec`
/// (polkit asks the administrator's password), Flathub is added for the user alone.
pub fn act(tools: &Tools, run: Run, units: &[Unit]) -> bool {
    let ok = |program: &OsString, args: &[&str]| {
        Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    };
    match run {
        Run::Snapshot => {
            let args = ["create", "-c", "root", "--description", "Control Room"];
            let mut command = Command::new(&tools.pkexec);
            command
                .arg(&tools.snapper)
                .args(args)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            command.status().is_ok_and(|s| s.success())
        }
        Run::Flathub => ok(
            &tools.flatpak,
            &[
                "remote-add",
                "--user",
                "--if-not-exists",
                "flathub",
                FLATHUB_URL,
            ],
        ),
        Run::Services => {
            let mut done = true;
            for unit in units.iter().filter(|u| u.user) {
                done &= ok(&tools.systemctl, &["--user", "restart", &unit.name]);
            }
            let system: Vec<&str> = units
                .iter()
                .filter(|u| !u.user)
                .map(|u| u.name.as_str())
                .collect();
            if !system.is_empty() {
                let mut command = Command::new(&tools.pkexec);
                command
                    .arg(&tools.systemctl)
                    .arg("restart")
                    .args(&system)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null());
                done &= command.status().is_ok_and(|s| s.success());
            }
            done
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_disk_is_low_below_a_share_and_critical_far_below() {
        let total = 100 * GIB;
        assert_eq!(disk_level(40 * GIB, total), Level::Ok);
        assert_eq!(disk_level(15 * GIB, total), Level::Ok);
        assert_eq!(disk_level(14 * GIB, total), Level::Todo);
        assert_eq!(disk_level(4 * GIB, total), Level::Attention);
        // A small disk with almost nothing left is critical whatever its share.
        assert_eq!(disk_level(GIB / 2, 10 * GIB), Level::Attention);
    }

    #[test]
    fn the_snapshot_list_is_read_as_snapper_prints_it() {
        let json = r#"{"root":[
            {"number":0,"type":"single","date":null,"description":"current"},
            {"number":3,"type":"pre","date":"2026-11-28 08:30:00","description":"pacman"},
            {"number":4,"type":"post","date":"2026-11-30 03:00:12","description":"pacman"}]}"#;
        let taken = last_snapshot(json).expect("a list").expect("a snapshot");
        assert_eq!(Some(taken), utc("2026-11-30T03:00:12Z"));
        let none = r#"{"root":[{"number":0,"date":null}]}"#;
        assert_eq!(last_snapshot(none), Some(None));
        assert_eq!(last_snapshot("not json"), None);
        assert_eq!(last_snapshot(r#"{"root":"no"}"#), None);
    }

    #[test]
    fn each_finding_has_its_level_and_its_button() {
        let updates = |available, firmware, restart| Found::Updates {
            available,
            firmware,
            restart,
        };
        assert_eq!(updates(0, 0, false).level(), Level::Ok);
        assert_eq!(updates(0, 0, false).action(), None);
        assert_eq!(updates(3, 0, false).level(), Level::Todo);
        assert_eq!(updates(0, 1, false).level(), Level::Todo);
        assert_eq!(updates(0, 0, true).level(), Level::Todo);
        assert_eq!(
            updates(3, 0, false).action(),
            Some(Action::Open(Page::Updates))
        );
        assert_eq!(Found::UpdatesFailed.level(), Level::Attention);
        assert_eq!(
            Found::SecureBootOff.action(),
            Some(Action::Open(Page::Security))
        );
        assert_eq!(Found::Snapshot { days: 3 }.level(), Level::Ok);
        assert_eq!(Found::Snapshot { days: 30 }.level(), Level::Todo);
        assert_eq!(
            Found::SnapshotNone.action(),
            Some(Action::Run(Run::Snapshot))
        );
        let battery = |health| Found::Battery {
            health,
            limit: None,
        };
        assert_eq!(battery(Some(92)).level(), Level::Ok);
        assert_eq!(battery(None).level(), Level::Ok);
        assert_eq!(battery(Some(70)).level(), Level::Todo);
        assert_eq!(battery(Some(50)).level(), Level::Attention);
        assert_eq!(battery(Some(50)).action(), Some(Action::Open(Page::Energy)));
        let unit = Unit {
            name: String::from("cups.service"),
            user: false,
        };
        assert_eq!(Found::Services(vec![unit]).level(), Level::Attention);
        assert_eq!(
            Found::FlathubMissing.action(),
            Some(Action::Run(Run::Flathub))
        );
        assert_eq!(Found::FlathubOk.action(), None);
    }

    #[test]
    fn the_update_state_says_what_waits() {
        assert_eq!(updates_found(&None), Found::UpdatesNever);
        let state = |text: &str| Some(updates::parse_state(text));
        assert_eq!(
            updates_found(&state("result=available\navailable=3\nrestart=no\n")),
            Found::Updates {
                available: 3,
                firmware: 0,
                restart: false
            }
        );
        assert_eq!(
            updates_found(&state("result=error\nreason=download\n")),
            Found::UpdatesFailed
        );
    }

    #[test]
    fn secure_boot_and_the_tpm_are_told_from_the_status() {
        let found = |text: &str| boot_found(security::parse(text));
        assert_eq!(found("secure_boot=unsupported"), None);
        assert_eq!(found("secure_boot=off"), Some(Found::SecureBootOff));
        let ours = "secure_boot=on\nchain=yes\nkeys_enrolled=yes\n";
        assert_eq!(
            found(&format!("{ours}encrypted=yes\ntpm2=yes\ntpm2_token=no")),
            Some(Found::TpmNotSealed)
        );
        assert_eq!(
            found(&format!("{ours}encrypted=yes\ntpm2=yes\ntpm2_token=yes")),
            Some(Found::BootOk)
        );
        // No encrypted disk, no chip: nothing to seal.
        assert_eq!(found(&format!("{ours}tpm2=yes")), Some(Found::BootOk));
        assert_eq!(
            found("secure_boot=on\nencrypted=yes\ntpm2=yes"),
            Some(Found::BootOk)
        );
    }

    #[test]
    fn answers_of_an_older_round_are_dropped_and_the_count_follows_the_findings() {
        let mut view = Recommendations::default();
        assert!(view.checking());
        assert_eq!(view.pending(), 0);
        assert!(!view.all_good(), "nothing is known while it reads");
        let _ = view.update(Msg::Checked(0, Check::Flathub, Some(Found::FlathubMissing)));
        let _ = view.update(Msg::Checked(0, Check::Disk, None));
        assert_eq!(view.pending(), 1);
        let _ = view.update(Msg::Refresh);
        assert!(view.checking());
        // The answer of the round before is not the page's any more.
        let _ = view.update(Msg::Checked(0, Check::Flathub, Some(Found::FlathubOk)));
        assert_eq!(view.slot(Check::Flathub), Some(&Slot::Checking));
        for check in Check::ALL {
            let _ = view.update(Msg::Checked(1, check, Some(Found::NoServices)));
        }
        assert!(view.all_good());
        let _ = view.update(Msg::Checked(1, Check::Flathub, Some(Found::FlathubMissing)));
        assert!(!view.all_good());
        assert_eq!(view.pending(), 1);
    }

    #[test]
    fn a_check_that_cannot_run_is_left_out() {
        let tools = Tools {
            updates: updates::Paths {
                hardware_packages: OsString::from("/nonexistent/hardware-packages"),
                ..updates::Paths::default()
            },
            secure_boot: security::Paths {
                tool: OsString::from("/nonexistent/secure-boot"),
                ..security::Paths::default()
            },
            systemctl: OsString::from("/nonexistent/systemctl"),
            snapper: OsString::from("/nonexistent/snapper"),
            flatpak: OsString::from("/nonexistent/flatpak"),
            power_supply: PathBuf::from("/nonexistent/power_supply"),
            ..Tools::default()
        };
        for check in [
            Check::Boot,
            Check::Snapshot,
            Check::Battery,
            Check::Drivers,
            Check::Services,
            Check::Flathub,
        ] {
            assert_eq!(probe(&tools, check), None, "{check:?}");
        }
    }
}
