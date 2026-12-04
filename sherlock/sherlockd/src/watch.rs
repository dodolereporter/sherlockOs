//! Sherlock's watchers (lot A-22): `sherlockd --watch`, started by the session, looks every
//! `Settings::every` at what only a few alerts are worth: a disk almost full, a systemd unit
//! that failed (the system's or the user's), a worn battery, updates waiting for the user (read
//! in the state `sherlockos-update` leaves). Which watchers alert, and from which thresholds, is
//! `alerts.conf`, read again at each round (Control Room's Sherlock page). Each alert is a notification with
//! one action, « Sherlock peut s'en occuper », which opens Sherlock's panel with a request
//! written in it, through the launcher's service (`ask`); nothing is done without the plan the
//! user accepts there. An alert is not shown again for `Settings::repeat` while its cause lasts,
//! and is forgotten once it is gone (`Seen`, in `$XDG_STATE_HOME/sherlock/alerts.json`).

use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use sherlock_ui::texts::{self, alerts as text};
use zbus::blocking::Connection;

/// The key of the action of the alerts that are not errors, and of « Réparer » for the others.
pub const ACTION: &str = "sherlock";
/// The keys of the two actions of an error (lot A-32).
pub const EXPLAIN: &str = "explain";
pub const REPAIR: &str = "repair";
/// Longest wait for the launcher's service.
const LAUNCHER_TIMEOUT: Duration = Duration::from_secs(1);

/// What can stop the watchers.
#[derive(Debug, thiserror::Error)]
pub enum WatchError {
    #[error("session bus: {0}")]
    Bus(#[from] zbus::Error),
    #[error("{0}")]
    Io(#[from] std::io::Error),
}

/// An alert: its notification, and the request its action writes in Sherlock's panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alert {
    /// What it is about, the same as long as its cause lasts: `disk:/home`, `unit:system:cups.service`.
    pub key: String,
    pub title: String,
    pub body: String,
    /// What the action « Réparer » (or « Sherlock peut s'en occuper ») writes in his panel.
    pub request: String,
    /// What the action « Expliquer » writes, for an error (a disk full, a failed unit): the
    /// alert then has both actions (lot A-32). `None`: the one action of the other alerts.
    pub explain: Option<String>,
}

/// The thresholds and paces of the watchers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// Which watchers alert.
    pub disk: bool,
    pub units: bool,
    pub battery: bool,
    pub updates: bool,
    /// A disk is almost full below this share of free room, in percent.
    pub disk_percent: u8,
    /// A battery is worn below this share of its design capacity, in percent.
    pub battery_percent: u32,
    /// An alert whose cause lasts is shown again after this long.
    pub repeat: Duration,
    /// How often the watchers look.
    pub every: Duration,
}

impl Default for Settings {
    fn default() -> Self {
        Self::from_config(&desktop_config::alerts::Config::default())
    }
}

impl Settings {
    /// From the settings file.
    pub fn from_config(config: &desktop_config::alerts::Config) -> Self {
        Self {
            disk: config.disk,
            units: config.units,
            battery: config.battery,
            updates: config.updates,
            disk_percent: config.disk_percent,
            battery_percent: u32::from(config.battery_percent),
            repeat: Duration::from_secs(24 * 3600),
            every: Duration::from_secs(10 * 60),
        }
    }
}

/// Where the watchers look and talk: the session's by default, private ones in the tests.
#[derive(Debug, Clone, Default)]
pub struct Places {
    /// The folders whose disks are watched: `/` and the home folder.
    pub disks: Vec<PathBuf>,
    /// `/sys/class/power_supply`.
    pub power_supply: PathBuf,
    /// The anti-repetition file.
    pub seen: PathBuf,
    /// The launcher's service socket.
    pub launcher: PathBuf,
    /// `alerts.conf`; none: the default settings.
    pub config: Option<PathBuf>,
    /// Bus addresses instead of the session's and the system's (the tests).
    pub session_bus: Option<String>,
    pub system_bus: Option<String>,
    /// Sherlock's single state, which an alert shown makes `alert` (lot A-24c).
    pub state: Option<PathBuf>,
}

impl Places {
    /// The session's.
    pub fn of_session() -> Self {
        let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
        let home = var("HOME").unwrap_or_else(|| PathBuf::from("/"));
        let state = var("XDG_STATE_HOME").unwrap_or_else(|| home.join(".local/state"));
        let runtime = var("XDG_RUNTIME_DIR").unwrap_or_else(std::env::temp_dir);
        Self {
            disks: vec![PathBuf::from("/"), home],
            power_supply: PathBuf::from("/sys/class/power_supply"),
            seen: state.join("sherlock/alerts.json"),
            launcher: runtime.join("launcher.sock"),
            config: desktop_config::alerts::config_file(|key| std::env::var_os(key)),
            session_bus: None,
            system_bus: None,
            state: sherlock_state::session_path(),
        }
    }
}

/// The alert of a disk with `free` bytes left of `total`, under `percent` percent free.
pub fn disk_alert(place: &Path, free: u64, total: u64, percent: u8) -> Option<Alert> {
    let low = total > 0 && free.saturating_mul(100) < total.saturating_mul(u64::from(percent));
    let shown = place.display().to_string();
    low.then(|| Alert {
        key: format!("disk:{shown}"),
        title: text::DISK_TITLE.to_owned(),
        body: text::disk_body(&shown, &texts::size(free), &texts::size(total)),
        request: text::disk_request(&shown),
        explain: Some(text::disk_explain(&shown)),
    })
}

/// The disks of `places` almost full, each disk once.
pub fn disk_alerts(places: &[PathBuf], percent: u8) -> Vec<Alert> {
    let mut seen = Vec::new();
    places
        .iter()
        .filter_map(|place| {
            let stat = rustix::fs::statvfs(place).ok()?;
            if seen.contains(&stat.f_fsid) {
                return None;
            }
            seen.push(stat.f_fsid);
            let free = stat.f_bavail.saturating_mul(stat.f_frsize);
            let total = stat.f_blocks.saturating_mul(stat.f_frsize);
            disk_alert(place, free, total, percent)
        })
        .collect()
}

/// The alert of the failed unit `name`, the system's or the user's (`scope`).
pub fn unit_alert(scope: &str, name: &str) -> Alert {
    Alert {
        key: format!("unit:{scope}:{name}"),
        title: text::UNIT_TITLE.to_owned(),
        body: text::unit_body(name),
        request: text::unit_request(name),
        explain: Some(text::unit_explain(name)),
    }
}

/// A unit as `ListUnitsFiltered` lists it.
type Unit = (
    String,
    String,
    String,
    String,
    String,
    String,
    zbus::zvariant::OwnedObjectPath,
    u32,
    String,
    zbus::zvariant::OwnedObjectPath,
);

/// The units that failed, on the systemd of `bus`.
pub fn failed_units(bus: &Connection) -> zbus::Result<Vec<String>> {
    let units: Vec<Unit> = bus
        .call_method(
            Some("org.freedesktop.systemd1"),
            "/org/freedesktop/systemd1",
            Some("org.freedesktop.systemd1.Manager"),
            "ListUnitsFiltered",
            &(vec!["failed"],),
        )?
        .body()
        .deserialize()?;
    Ok(units.into_iter().map(|unit| unit.0).collect())
}

/// The batteries of `power_supply` worn under `percent` percent of their design capacity.
pub fn battery_alerts(power_supply: &Path, percent: u32) -> Vec<Alert> {
    let Ok(entries) = std::fs::read_dir(power_supply) else {
        return Vec::new();
    };
    let read = |dir: &Path, name: &str| -> Option<u64> {
        let mut text = String::new();
        std::fs::File::open(dir.join(name))
            .ok()?
            .take(64)
            .read_to_string(&mut text)
            .ok()?;
        text.trim().parse().ok()
    };
    let mut alerts: Vec<Alert> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|dir| read_kind(dir).as_deref() == Some("Battery"))
        .filter_map(|dir| {
            let (full, design) = read(&dir, "energy_full")
                .zip(read(&dir, "energy_full_design"))
                .or_else(|| read(&dir, "charge_full").zip(read(&dir, "charge_full_design")))?;
            let left = u32::try_from(full.saturating_mul(100) / design.max(1)).ok()?;
            let name = dir.file_name()?.to_string_lossy().into_owned();
            (left < percent).then(|| Alert {
                key: format!("battery:{name}"),
                title: text::BATTERY_TITLE.to_owned(),
                body: text::battery_body(left),
                request: text::battery_request(left),
                explain: None,
            })
        })
        .collect();
    alerts.sort_by(|a, b| a.key.cmp(&b.key));
    alerts
}

/// The `type` of a power supply.
fn read_kind(dir: &Path) -> Option<String> {
    let mut text = String::new();
    std::fs::File::open(dir.join("type"))
        .ok()?
        .take(32)
        .read_to_string(&mut text)
        .ok()?;
    Some(text.trim().to_owned())
}

/// When each alert was last shown, in seconds since the epoch: the anti-repetition.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Seen(BTreeMap<String, u64>);

impl Seen {
    /// Read from `path`; empty when it is missing or unreadable.
    pub fn load(path: &Path) -> Self {
        let read = std::fs::read(path).ok();
        Self(
            read.and_then(|bytes| serde_json::from_slice(&bytes).ok())
                .unwrap_or_default(),
        )
    }

    /// Written to `path`, readable by the user alone.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let new = path.with_extension("json.new");
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&new)?;
        file.write_all(&serde_json::to_vec(&self.0).map_err(std::io::Error::other)?)?;
        file.sync_all()?;
        std::fs::rename(&new, path)
    }

    /// Of `alerts`, those to show at `now`: never shown, or not for `repeat`. The causes that
    /// are gone are forgotten, so that they alert again when they come back.
    pub fn fresh<'a>(&mut self, alerts: &'a [Alert], now: u64, repeat: Duration) -> Vec<&'a Alert> {
        self.0.retain(|key, _| alerts.iter().any(|a| &a.key == key));
        alerts
            .iter()
            .filter(|alert| {
                let due = self
                    .0
                    .get(&alert.key)
                    .is_none_or(|shown| now.saturating_sub(*shown) >= repeat.as_secs());
                if due {
                    self.0.insert(alert.key.clone(), now);
                }
                due
            })
            .collect()
    }
}

/// Asks the launcher's service at `socket` to open Sherlock's panel with `request` written in
/// it (`ask`, lot A-22).
pub fn ask_launcher(socket: &Path, request: &str) -> std::io::Result<()> {
    let line: String = request
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let mut stream = std::os::unix::net::UnixStream::connect(socket)?;
    stream.set_read_timeout(Some(LAUNCHER_TIMEOUT))?;
    stream.set_write_timeout(Some(LAUNCHER_TIMEOUT))?;
    stream.write_all(format!("ask {}\n", line.trim()).as_bytes())?;
    let mut reply = String::new();
    BufReader::new(stream.take(16)).read_line(&mut reply)?;
    match reply.trim() {
        "ok" => Ok(()),
        other => Err(std::io::Error::other(format!(
            "the launcher answered {other:?}"
        ))),
    }
}

/// The requests the actions of a notification write in Sherlock's panel.
#[derive(Debug, Clone)]
struct Requests {
    repair: String,
    explain: Option<String>,
}

impl Requests {
    /// The request of the action `key`, if it is one of the alert's.
    fn of(&self, key: &str) -> Option<&str> {
        match key {
            ACTION | REPAIR => Some(&self.repair),
            EXPLAIN => self.explain.as_deref(),
            _ => None,
        }
    }
}

/// The notifications of the alerts shown, and the requests of their actions.
#[derive(Debug, Clone)]
pub struct Notifier {
    bus: Connection,
    pending: Arc<Mutex<HashMap<u32, Requests>>>,
    /// Where Sherlock's state is published: an alert shown makes it `alert`.
    state: Option<PathBuf>,
}

impl Notifier {
    /// On `bus`; the actions invoked go to the launcher's service at `launcher`, on a thread.
    pub fn new(bus: Connection, launcher: PathBuf) -> zbus::Result<Self> {
        let pending: Arc<Mutex<HashMap<u32, Requests>>> = Arc::default();
        let rule = zbus::MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface("org.freedesktop.Notifications")?
            .build();
        let messages = zbus::blocking::MessageIterator::for_match_rule(rule, &bus, None)?;
        let waiting = Arc::clone(&pending);
        std::thread::Builder::new()
            .name("alert-actions".into())
            .spawn(move || {
                for message in messages.flatten() {
                    let header = message.header();
                    let member = header.member().map(|m| m.to_string());
                    match member.as_deref() {
                        Some("ActionInvoked") => {
                            let Ok((id, key)) = message.body().deserialize::<(u32, String)>()
                            else {
                                continue;
                            };
                            // Another action (the click on the bubble) leaves it waiting.
                            let request = waiting.lock().ok().and_then(|mut p| {
                                let request = p.get(&id)?.of(&key)?.to_owned();
                                p.remove(&id);
                                Some(request)
                            });
                            if let Some(request) = request
                                && let Err(error) = ask_launcher(&launcher, &request)
                            {
                                tracing::warn!(%error, "the launcher does not take the request");
                            }
                        }
                        Some("NotificationClosed") => {
                            if let Ok((id, _)) = message.body().deserialize::<(u32, u32)>()
                                && let Ok(mut pending) = waiting.lock()
                            {
                                pending.remove(&id);
                            }
                        }
                        _ => {}
                    }
                }
            })
            .map_err(|error| zbus::Error::Failure(error.to_string()))?;
        Ok(Self {
            bus,
            pending,
            state: None,
        })
    }

    /// Publishes `alert` at `path` for each alert shown (lot A-24c): the three presences of
    /// Sherlock show it, for a minute (`sherlock_state::ALERT`).
    pub fn publishing(mut self, path: Option<PathBuf>) -> Self {
        self.state = path;
        self
    }

    /// Shows `alert`, with its action; returns its id.
    pub fn show(&self, alert: &Alert) -> zbus::Result<u32> {
        // An error says what it is or has it repaired (lot A-32); the others have one action.
        let actions = if alert.explain.is_some() {
            vec![
                EXPLAIN.to_owned(),
                sherlock_ui::t!("sherlock-alert-explain"),
                REPAIR.to_owned(),
                sherlock_ui::t!("sherlock-alert-repair"),
            ]
        } else {
            vec![ACTION.to_owned(), text::TAKE_CARE.to_owned()]
        };
        let hints: HashMap<&str, zbus::zvariant::Value<'_>> =
            HashMap::from([("desktop-entry", "sherlock".into())]);
        let id: u32 = self
            .bus
            .call_method(
                Some("org.freedesktop.Notifications"),
                "/org/freedesktop/Notifications",
                Some("org.freedesktop.Notifications"),
                "Notify",
                &(
                    text::APP,
                    0u32,
                    "sherlock",
                    alert.title.as_str(),
                    alert.body.as_str(),
                    actions,
                    hints,
                    -1i32,
                ),
            )?
            .body()
            .deserialize()?;
        if let Ok(mut pending) = self.pending.lock() {
            pending.insert(
                id,
                Requests {
                    repair: alert.request.clone(),
                    explain: alert.explain.clone(),
                },
            );
        }
        if let Some(path) = &self.state
            && let Err(error) = sherlock_state::publish(path, sherlock_state::State::Alert)
        {
            tracing::warn!(%error, "Sherlock's state not written");
        }
        Ok(id)
    }
}

/// Every alert now, the units of the buses that answer.
pub fn look(places: &Places, settings: &Settings, buses: &[(&str, &Connection)]) -> Vec<Alert> {
    let mut alerts = Vec::new();
    if settings.disk {
        alerts.extend(disk_alerts(&places.disks, settings.disk_percent));
    }
    for (scope, bus) in buses.iter().filter(|_| settings.units) {
        match failed_units(bus) {
            Ok(units) => alerts.extend(units.iter().map(|unit| unit_alert(scope, unit))),
            Err(error) => tracing::debug!(%error, scope, "units not read"),
        }
    }
    if settings.battery {
        alerts.extend(battery_alerts(
            &places.power_supply,
            settings.battery_percent,
        ));
    }
    alerts
}

/// The alert of `count` updates waiting for the user, when there are some.
pub fn updates_alert(count: usize) -> Option<Alert> {
    (count > 0).then(|| Alert {
        key: String::from("updates:waiting"),
        title: text::UPDATES_TITLE.to_owned(),
        body: text::updates_body(count),
        request: text::UPDATES_REQUEST.to_owned(),
        explain: None,
    })
}

/// The settings of `places`, read again; the defaults without a file.
pub fn settings(places: &Places) -> Settings {
    let config = places
        .config
        .as_deref()
        .map(desktop_config::alerts::Config::read);
    match config {
        Some(Ok(config)) => Settings::from_config(&config),
        Some(Err(error)) => {
            tracing::warn!(%error, "alerts.conf");
            Settings::default()
        }
        None => Settings::default(),
    }
}

/// Watches until the session bus goes.
pub fn run(places: &Places, settings: &Settings) -> Result<(), WatchError> {
    let first = *settings;
    let connect =
        |address: &Option<String>, default: fn() -> zbus::Result<Connection>| match address {
            Some(address) => {
                zbus::blocking::connection::Builder::address(address.as_str())?.build()
            }
            None => default(),
        };
    let session = connect(&places.session_bus, Connection::session)?;
    let system = connect(&places.system_bus, Connection::system)
        .inspect_err(|error| tracing::warn!(%error, "no system bus: its units are not watched"))
        .ok();
    let notifier =
        Notifier::new(session.clone(), places.launcher.clone())?.publishing(places.state.clone());
    let mut buses: Vec<(&str, &Connection)> = vec![("user", &session)];
    if let Some(system) = &system {
        buses.insert(0, ("system", system));
    }
    let mut seen = Seen::load(&places.seen);
    loop {
        // Read again at each round: Control Room's changes count without a restart.
        let settings = match places.config {
            Some(_) => self::settings(places),
            None => first,
        };
        let mut alerts = look(places, &settings, &buses);
        if settings.updates {
            // What sherlockos-update found and did not install by itself: a file read, as the
            // user, nothing run.
            let waiting = crate::pacman::Pacman::default().update_state().waiting();
            alerts.extend(updates_alert(waiting));
        }
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        for alert in seen.fresh(&alerts, now, settings.repeat) {
            tracing::info!(key = alert.key, "alert");
            notifier.show(alert)?;
        }
        if let Err(error) = seen.save(&places.seen) {
            tracing::warn!(%error, "alerts shown not written");
        }
        std::thread::sleep(settings.every);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_disk_alerts_under_its_share_of_free_room() {
        const GIB: u64 = 1 << 30;
        let home = Path::new("/home");
        assert_eq!(disk_alert(home, 20 * GIB, 100 * GIB, 10), None);
        let alert = disk_alert(home, 9 * GIB, 100 * GIB, 10).expect("almost full");
        assert_eq!(alert.key, "disk:/home");
        assert!(
            alert.body.contains("9,7 Go") || alert.body.contains("Go"),
            "{}",
            alert.body
        );
        assert!(alert.request.len() <= 512 && !alert.request.contains('\n'));
        assert_eq!(disk_alert(home, 0, 0, 10), None, "nothing to measure");
    }

    #[test]
    fn a_worn_battery_alerts_from_its_energy_or_its_charge() {
        let dir = std::env::temp_dir().join(format!("watch-power-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let supply = |name: &str, kind: &str, files: &[(&str, &str)]| {
            let path = dir.join(name);
            std::fs::create_dir_all(&path).unwrap();
            std::fs::write(path.join("type"), kind).unwrap();
            for (file, value) in files {
                std::fs::write(path.join(file), value).unwrap();
            }
        };
        supply("AC", "Mains\n", &[]);
        supply(
            "BAT0",
            "Battery\n",
            &[
                ("energy_full", "30000000\n"),
                ("energy_full_design", "50000000\n"),
            ],
        );
        supply(
            "BAT1",
            "Battery\n",
            &[("charge_full", "4800\n"), ("charge_full_design", "5000\n")],
        );
        let alerts = battery_alerts(&dir, 70);
        assert_eq!(alerts.len(), 1);
        assert_eq!(alerts[0].key, "battery:BAT0");
        assert!(alerts[0].body.contains("60 %"), "{}", alerts[0].body);
        assert!(battery_alerts(&dir.join("absent"), 70).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_settings_file_turns_watchers_off_and_sets_their_thresholds() {
        let dir = std::env::temp_dir().join(format!("watch-settings-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("alerts.conf");
        std::fs::write(&file, "disk = off\nbattery-percent = 80\nupdates = off\n").unwrap();
        let places = Places {
            disks: vec![PathBuf::from("/")],
            config: Some(file),
            ..Places::default()
        };
        let read = settings(&places);
        assert!(!read.disk && read.units && read.battery && !read.updates);
        assert_eq!(read.battery_percent, 80);
        // A disk at 100 % would alert; turned off, nothing is looked at.
        let strict = Settings {
            disk_percent: 100,
            ..read
        };
        assert!(look(&places, &strict, &[]).is_empty());
        assert_eq!(updates_alert(0), None);
        assert!(updates_alert(3).unwrap().body.starts_with("3 mises à jour"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_alert_comes_back_after_its_delay_and_a_gone_cause_is_forgotten() {
        let repeat = Duration::from_secs(100);
        let cups = unit_alert("system", "cups.service");
        let disk = disk_alert(Path::new("/"), 1, 100, 10).unwrap();
        let mut seen = Seen::default();
        let both = [cups.clone(), disk.clone()];
        assert_eq!(seen.fresh(&both, 1000, repeat).len(), 2);
        assert!(
            seen.fresh(&both, 1050, repeat).is_empty(),
            "not again so soon"
        );
        assert_eq!(seen.fresh(&both, 1100, repeat).len(), 2, "after its delay");
        // The service works again: forgotten; when it fails again, it alerts at once.
        assert_eq!(
            seen.fresh(std::slice::from_ref(&disk), 1110, repeat).len(),
            0
        );
        assert_eq!(seen.fresh(&both, 1120, repeat), [&cups]);
        // Kept across restarts, readable by the user alone.
        let path =
            std::env::temp_dir().join(format!("watch-seen-{}/alerts.json", std::process::id()));
        seen.save(&path).unwrap();
        assert_eq!(Seen::load(&path), seen);
        use std::os::unix::fs::PermissionsExt as _;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}
