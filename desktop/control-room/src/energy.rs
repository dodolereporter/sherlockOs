//! The « Énergie » page's view of the machine (lot D-32): the battery and the backlight read
//! from sysfs, the energy profiles from power-profiles-daemon, the brightness set through
//! logind, as the bar's quick settings and the media keys do (`system_services`). Every read
//! and every call runs in a task, off the interface thread; the page reads them again every
//! `READ_EVERY` while it is open (a key may change the brightness, the battery charges).

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use iced::Task;
use system_services::backlight::{self, Backlight};
use system_services::battery::{self, Battery};
use system_services::power::{self, Power, Profile};
use system_services::{Problem, bus};

/// How often the page reads the machine again while it is open.
pub const READ_EVERY: Duration = Duration::from_secs(5);

/// Where the battery and the backlight are read: sysfs, or a folder of the tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Roots {
    pub power_supply: PathBuf,
    pub backlight: PathBuf,
    /// What sets the charge limit (lot H-10): `asusctl` where asusd answers, else the helper
    /// `sherlockos-charge-limit` through `pkexec`.
    pub asusctl: OsString,
    pub pkexec: OsString,
    pub charge_helper: OsString,
}

/// The helper that writes the charge limit, as root (polkit action `org.sherlockos.charge-limit`).
pub const CHARGE_HELPER: &str = "/usr/lib/sherlockos/sherlockos-charge-limit";
/// The limits offered: the battery kept at rest, for every day, and without a limit. The
/// firmware takes 20 to 100.
pub const CHARGE_LIMITS: [u8; 3] = [60, 80, 100];

impl Default for Roots {
    fn default() -> Self {
        Self {
            power_supply: PathBuf::from(battery::SYSFS),
            backlight: PathBuf::from(backlight::SYSFS),
            asusctl: OsString::from("asusctl"),
            pkexec: OsString::from("pkexec"),
            charge_helper: OsString::from(CHARGE_HELPER),
        }
    }
}

/// What a read finds: the battery and the backlight, `None` without one (a desktop, a
/// virtual machine); the profiles, or why the daemon does not answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Read {
    pub battery: Option<Battery>,
    pub backlight: Option<Backlight>,
    /// The percent the battery charges to at most, when the firmware has a limit to set.
    pub charge_limit: Option<u8>,
    pub profiles: Result<Power, Problem>,
}

#[derive(Debug, Clone)]
pub enum Msg {
    /// Read again: the page opens, or `READ_EVERY` passed.
    Tick,
    Read(Box<Read>),
    /// The slider moved; logind has set the brightness, or refused.
    Brightness(u8),
    BrightnessSet(bool),
    /// A profile chosen; the daemon took it, or refused.
    Profile(Profile),
    ProfileSet(bool),
    /// The battery's charge limit chosen; the program took it, or refused.
    ChargeLimit(u8),
    ChargeLimitSet(bool),
}

/// The page's state.
#[derive(Debug, Default)]
pub struct Energy {
    pub roots: Roots,
    /// Nothing read yet.
    pub read: Option<Read>,
    /// The brightness shown, in percent: the slider's, ahead of logind.
    pub brightness: u8,
    /// A brightness is on its way to logind, and the last one asked meanwhile.
    busy: bool,
    waiting: Option<u8>,
    /// What logind or the daemon refused last: its row says so until the next change.
    pub brightness_refused: bool,
    pub profile_refused: bool,
    pub charge_limit_refused: bool,
}

impl Energy {
    pub fn update(&mut self, message: Msg) -> Task<Msg> {
        match message {
            Msg::Tick => {
                // A change of ours on its way shows itself once done.
                if self.busy {
                    return Task::none();
                }
                return read(self.roots.clone());
            }
            Msg::Read(read) => {
                if !self.busy
                    && let Some(light) = &read.backlight
                {
                    self.brightness = light.percent();
                }
                self.read = Some(*read);
            }
            Msg::Brightness(percent) => {
                self.brightness = percent.max(backlight::MIN_PERCENT);
                self.brightness_refused = false;
                if self.busy {
                    self.waiting = Some(self.brightness);
                    return Task::none();
                }
                return self.send(self.brightness);
            }
            Msg::BrightnessSet(done) => {
                self.busy = false;
                self.brightness_refused = !done;
                if let Some(next) = self.waiting.take() {
                    return self.send(next);
                }
                if !done {
                    return read(self.roots.clone());
                }
            }
            Msg::Profile(profile) => {
                let Some(Ok(state)) = self.read.as_ref().map(|r| r.profiles.clone()) else {
                    return Task::none();
                };
                self.profile_refused = false;
                if let Some(Read {
                    profiles: Ok(shown),
                    ..
                }) = &mut self.read
                {
                    shown.active = Some(profile);
                }
                return Task::perform(
                    async move {
                        let bus = bus::system_for_actions().await?;
                        power::choose(&bus, &state, profile).await
                    },
                    |done: system_services::Result<()>| Msg::ProfileSet(done.is_ok()),
                );
            }
            Msg::ProfileSet(done) => {
                self.profile_refused = !done;
                return read(self.roots.clone());
            }
            Msg::ChargeLimit(limit) => {
                self.charge_limit_refused = false;
                if let Some(read) = &mut self.read {
                    read.charge_limit = Some(limit);
                }
                let roots = self.roots.clone();
                return Task::perform(
                    async move { set_charge_limit(&roots, limit) },
                    Msg::ChargeLimitSet,
                );
            }
            Msg::ChargeLimitSet(done) => {
                self.charge_limit_refused = !done;
                return read(self.roots.clone());
            }
        }
        Task::none()
    }

    /// Asks logind for `percent` of the backlight read.
    fn send(&mut self, percent: u8) -> Task<Msg> {
        let Some(light) = self.read.as_ref().and_then(|r| r.backlight.clone()) else {
            return Task::none();
        };
        self.busy = true;
        Task::perform(
            async move {
                let bus = bus::system_for_actions().await?;
                backlight::set(&bus, &light, percent).await
            },
            |done: system_services::Result<()>| Msg::BrightnessSet(done.is_ok()),
        )
    }
}

/// Reads the battery, the backlight and the profiles, off the interface thread.
pub fn read(roots: Roots) -> Task<Msg> {
    Task::perform(
        async move {
            let profiles = match bus::system().await {
                Ok(bus) => power::read(&bus).await,
                Err(problem) => Err(problem),
            };
            Read {
                battery: battery::read(&roots.power_supply),
                backlight: backlight::find(&roots.backlight).ok(),
                charge_limit: charge_limit(&roots.power_supply),
                profiles,
            }
        },
        |read| Msg::Read(Box::new(read)),
    )
}

/// The charge limit of the first battery that has one: `charge_control_end_threshold`, 20 to 100.
/// None on a machine whose firmware has none (most desktops, many laptops).
pub fn charge_limit(power_supply: &Path) -> Option<u8> {
    let mut batteries: Vec<_> = std::fs::read_dir(power_supply)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .collect();
    batteries.sort();
    batteries.iter().find_map(|battery| {
        let text = std::fs::read_to_string(battery.join("charge_control_end_threshold")).ok()?;
        text.trim()
            .parse::<u8>()
            .ok()
            .filter(|limit| (20..=100).contains(limit))
    })
}

/// Sets the limit: through `asusctl battery limit` when asusd answers (it keeps its own and
/// writes it again at each start), else the helper as root through `pkexec`, which keeps it too.
fn set_charge_limit(roots: &Roots, limit: u8) -> bool {
    let run = |program: &OsString, args: &[&std::ffi::OsStr]| {
        Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    };
    let word = limit.to_string();
    if run(&roots.asusctl, &["battery".as_ref(), "info".as_ref()]) {
        return run(
            &roots.asusctl,
            &["battery".as_ref(), "limit".as_ref(), word.as_ref()],
        );
    }
    run(
        &roots.pkexec,
        &[roots.charge_helper.as_os_str(), word.as_ref()],
    )
}

/// A tick every `READ_EVERY`, on a thread that ends once nobody listens.
pub fn ticks(_: &()) -> impl iced::futures::Stream<Item = ()> + use<> {
    let (sender, receiver) = iced::futures::channel::mpsc::unbounded();
    let started = std::thread::Builder::new()
        .name("energy-ticks".into())
        .spawn(move || {
            while !sender.is_closed() {
                std::thread::sleep(READ_EVERY);
                if sender.unbounded_send(()).is_err() {
                    return;
                }
            }
        });
    if let Err(error) = started {
        tracing::warn!(%error, "the battery will not be read again");
    }
    receiver
}
