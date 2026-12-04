//! The Quick Access menu of the game mode (lot J-29), opened over the game by the guide button
//! of a controller, or Super + G: the sound, the brightness, the Wi-Fi and its networks,
//! Bluetooth, the battery, the frame limit, the power profile, a screenshot, Discord, a terminal,
//! « Revenir au bureau » and « Quitter le jeu ». It is a surface of the overlay layer, in front
//! of a game in full screen; the keyboard is its own only while it is open.
//!
//! Every setting goes through `system-services`, as the bar's quick settings do: the mixer
//! (`pactl` or `wpctl`), logind for the brightness, NetworkManager, BlueZ, power-profiles-daemon.

use std::path::{Path, PathBuf};

use system_services::audio::{Device, Mixer, Sound};
use system_services::battery::{self, Battery};
use system_services::network::{self, Network, Outcome, Wifi};
use system_services::power::{self, Power, Profile};
use system_services::{backlight, bluetooth};

use crate::focus::{Direction, Focus, Rows};

/// The frame limits offered, 0 for none.
pub const FPS: [u32; 6] = [0, 30, 40, 60, 90, 120];
/// Steps of the sound and the brightness, in percent.
const STEP: u16 = 5;
/// Networks listed at most.
const MAX_NETWORKS: usize = 8;

/// A part of the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Volume,
    Brightness,
    Wifi,
    /// A network of the list, by its place.
    Network(usize),
    Bluetooth,
    Fps,
    Power,
    Screenshot,
    Discord,
    Terminal,
    Desktop,
    /// Ends the game running: held.
    Quit,
}

/// What the machine is, as last read.
#[derive(Debug, Clone, Default)]
pub struct Status {
    pub sound: Option<Sound>,
    pub brightness: Option<u8>,
    pub wifi: Option<Wifi>,
    pub bluetooth: Option<bool>,
    pub battery: Option<Battery>,
    pub power: Option<Power>,
    /// MangoHud is installed: the frame limit can be set.
    pub limiter: bool,
    pub fps: u32,
    pub discord: Discord,
}

/// Discord, as the session has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Discord {
    #[default]
    Absent,
    /// Its Flatpak, which Flathub can install.
    Flatpak,
    /// The program `discord` of the distribution.
    Native,
}

/// The menu: what it shows and where its focus is.
#[derive(Debug, Clone, Default)]
pub struct Quick {
    pub status: Status,
    pub focus: Focus,
    /// The list of the Wi-Fi networks is open under the Wi-Fi row.
    pub networks: bool,
}

/// What a press in the menu asks the interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    Nothing,
    Volume(u16),
    Brightness(u8),
    Wifi(bool),
    Bluetooth(bool),
    Fps(u32),
    Power(Profile),
    /// Joins a network; `true` when a password must be typed first.
    Join(Network, bool),
    Screenshot,
    Discord,
    Terminal,
    Desktop,
    /// Ends the game: held, never pressed.
    HoldQuit,
    Close,
}

impl Quick {
    /// The rows of parts, as the view draws them. « Quitter le jeu » only while one runs.
    pub fn rows(&self, playing: bool) -> Vec<Vec<Item>> {
        let mut rows = vec![vec![Item::Volume]];
        if self.status.brightness.is_some() {
            rows.push(vec![Item::Brightness]);
        }
        if self
            .status
            .wifi
            .as_ref()
            .is_some_and(|w| w.device.is_some())
        {
            rows.push(vec![Item::Wifi]);
            if self.networks {
                for i in 0..self.networks().len() {
                    rows.push(vec![Item::Network(i)]);
                }
            }
        }
        if self.status.bluetooth.is_some() {
            rows.push(vec![Item::Bluetooth]);
        }
        rows.push(vec![Item::Fps]);
        if self.status.power.is_some() {
            rows.push(vec![Item::Power]);
        }
        rows.push(vec![Item::Screenshot, Item::Discord, Item::Terminal]);
        let mut leave = vec![Item::Desktop];
        if playing {
            leave.push(Item::Quit);
        }
        rows.push(leave);
        rows
    }

    /// The networks listed, the one connected first.
    pub fn networks(&self) -> &[Network] {
        self.status.wifi.as_ref().map_or(&[][..], |w| {
            &w.networks[..w.networks.len().min(MAX_NETWORKS)]
        })
    }

    pub fn focused(&self, playing: bool) -> Option<Item> {
        let rows = self.rows(playing);
        let focus = self.focus.clamp(&Rows(rows.iter().map(Vec::len).collect()));
        rows.get(focus.row)?.get(focus.column).cloned()
    }

    /// A move: up and down between the rows; left and right change the value of a slider or a
    /// choice, or move along the row of the tools.
    pub fn moved(&mut self, direction: Direction, playing: bool) -> Ask {
        let sideways = matches!(direction, Direction::Left | Direction::Right);
        let up = direction == Direction::Right;
        match self.focused(playing) {
            Some(Item::Volume) if sideways => {
                let now = self.status.sound.map_or(0, |s| s.volume);
                return Ask::Volume(step(now, up).min(100));
            }
            Some(Item::Brightness) if sideways => {
                let now = u16::from(self.status.brightness.unwrap_or(0));
                return Ask::Brightness(step(now, up).clamp(5, 100) as u8);
            }
            Some(Item::Fps) if sideways && self.status.limiter => {
                let at = FPS.iter().position(|f| *f == self.status.fps).unwrap_or(0);
                let next = if up {
                    (at + 1).min(FPS.len() - 1)
                } else {
                    at.saturating_sub(1)
                };
                return Ask::Fps(FPS[next]);
            }
            Some(Item::Power) if sideways => {
                if let Some(power) = &self.status.power {
                    let at = power
                        .active
                        .and_then(|a| power.available.iter().position(|p| *p == a))
                        .unwrap_or(0);
                    let next = if up {
                        (at + 1).min(power.available.len().saturating_sub(1))
                    } else {
                        at.saturating_sub(1)
                    };
                    if let Some(profile) = power.available.get(next) {
                        return Ask::Power(*profile);
                    }
                }
                return Ask::Nothing;
            }
            _ => {}
        }
        let rows = Rows(self.rows(playing).iter().map(Vec::len).collect());
        self.focus = self.focus.moved(&rows, direction);
        Ask::Nothing
    }

    /// The bottom button on the focused part.
    pub fn select(&mut self, playing: bool) -> Ask {
        match self.focused(playing) {
            Some(Item::Volume) => {
                let muted = self.status.sound.is_some_and(|s| s.muted);
                // Unmuted at once by a volume; muted by its button.
                if muted {
                    Ask::Volume(self.status.sound.map_or(50, |s| s.volume))
                } else {
                    Ask::Volume(0)
                }
            }
            Some(Item::Wifi) => {
                let on = self.status.wifi.as_ref().is_some_and(|w| w.enabled);
                if on && !self.networks {
                    self.networks = true;
                    Ask::Nothing
                } else if on {
                    self.networks = false;
                    Ask::Wifi(false)
                } else {
                    Ask::Wifi(true)
                }
            }
            Some(Item::Network(i)) => match self.networks().get(i) {
                Some(network) if network.active => Ask::Nothing,
                Some(network) => {
                    let password =
                        !network.saved && !matches!(network.security, network::Security::Open);
                    Ask::Join(network.clone(), password)
                }
                None => Ask::Nothing,
            },
            Some(Item::Bluetooth) => Ask::Bluetooth(!self.status.bluetooth.unwrap_or(false)),
            Some(Item::Screenshot) => Ask::Screenshot,
            Some(Item::Discord) => Ask::Discord,
            Some(Item::Terminal) => Ask::Terminal,
            Some(Item::Desktop) => Ask::Desktop,
            Some(Item::Quit) => Ask::HoldQuit,
            Some(Item::Brightness | Item::Fps | Item::Power) | None => Ask::Nothing,
        }
    }
}

fn step(now: u16, up: bool) -> u16 {
    if up {
        now.saturating_add(STEP)
    } else {
        now.saturating_sub(STEP)
    }
}

/// Where the session's things are: the frame limit's file, the programs looked for.
#[derive(Debug, Clone)]
pub struct Places {
    /// `$XDG_RUNTIME_DIR`.
    pub runtime: PathBuf,
    pub home: PathBuf,
    pub path: Vec<PathBuf>,
}

impl Places {
    pub fn of_session() -> Option<Self> {
        Some(Self {
            runtime: PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?),
            home: PathBuf::from(std::env::var_os("HOME")?),
            path: std::env::var_os("PATH")
                .map(|p| std::env::split_paths(&p).collect())
                .unwrap_or_default(),
        })
    }

    pub fn program(&self, name: &str) -> Option<PathBuf> {
        self.path.iter().map(|d| d.join(name)).find(|p| p.is_file())
    }

    /// The configuration MangoHud reads, and reads again when it changes: the frame limit.
    pub fn mangohud(&self) -> PathBuf {
        self.runtime.join(MANGOHUD_FILE)
    }
}

/// The file of the frame limit, in the runtime folder.
pub const MANGOHUD_FILE: &str = "sherlockos-mangohud.conf";
pub const DISCORD_FLATPAK: &str = "com.discordapp.Discord";

/// The variables that put MangoHud, hidden, under the games Steam starts, with our file: its
/// frame limit can change while a game runs. Nothing without MangoHud.
pub fn limiter_variables(places: &Places) -> Vec<(String, String)> {
    if !limiter_installed(places) {
        return Vec::new();
    }
    let file = places.mangohud();
    if !file.exists() {
        let _ = write_fps(&file, 0);
    }
    vec![
        ("MANGOHUD".into(), "1".into()),
        ("MANGOHUD_CONFIGFILE".into(), file.display().to_string()),
    ]
}

pub fn limiter_installed(places: &Places) -> bool {
    places.program("mangohud").is_some()
}

/// The frame limit of the file, 0 for none.
pub fn read_fps(file: &Path) -> u32 {
    std::fs::read_to_string(file)
        .unwrap_or_default()
        .lines()
        .find_map(|l| l.strip_prefix("fps_limit="))
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(0)
}

/// Writes the frame limit, MangoHud's overlay hidden.
pub fn write_fps(file: &Path, fps: u32) -> std::io::Result<()> {
    let tmp = file.with_extension("tmp");
    std::fs::write(&tmp, format!("no_display\nfps_limit={fps}\n"))?;
    std::fs::rename(&tmp, file)
}

/// How Discord is installed.
pub fn discord(places: &Places) -> Discord {
    if places.program("flatpak").is_some()
        && (places.home.join(".var/app").join(DISCORD_FLATPAK).is_dir()
            || Path::new("/var/lib/flatpak/app")
                .join(DISCORD_FLATPAK)
                .is_dir()
            || places
                .home
                .join(".local/share/flatpak/app")
                .join(DISCORD_FLATPAK)
                .is_dir())
    {
        Discord::Flatpak
    } else if places.program("discord").is_some() {
        Discord::Native
    } else {
        Discord::Absent
    }
}

/// Lets the games reach the Flatpak's Discord for their « Rich Presence »: its socket is under
/// `app/<id>/` of the runtime folder, where the games look for it at the top. A link is made,
/// for each of the ten sockets Discord may open, when nothing is there yet.
pub fn link_discord_sockets(places: &Places) -> usize {
    let mut made = 0;
    for n in 0..10 {
        let name = format!("discord-ipc-{n}");
        let inside = places.runtime.join("app").join(DISCORD_FLATPAK).join(&name);
        let top = places.runtime.join(&name);
        if inside.exists()
            && std::fs::symlink_metadata(&top).is_err()
            && std::os::unix::fs::symlink(&inside, &top).is_ok()
        {
            made += 1;
        }
    }
    made
}

/// The command that opens Discord, or installs its Flatpak from Flathub when it is absent.
pub fn discord_command(places: &Places, how: Discord) -> Option<(PathBuf, Vec<String>)> {
    let flatpak = || places.program("flatpak");
    match how {
        Discord::Flatpak => Some((flatpak()?, vec!["run".into(), DISCORD_FLATPAK.into()])),
        Discord::Native => Some((places.program("discord")?, Vec::new())),
        Discord::Absent => Some((
            flatpak()?,
            vec![
                "install".into(),
                "--user".into(),
                "--noninteractive".into(),
                "flathub".into(),
                DISCORD_FLATPAK.into(),
            ],
        )),
    }
}

/// The terminal opened over the game: SherlockOS's own when it is there, the session's
/// default otherwise.
pub fn terminal(places: &Places) -> Option<PathBuf> {
    places.program("sherlockos-terminal").or_else(|| {
        mime_apps::pick_terminal(std::env::var("TERMINAL").ok().as_deref())
            .and_then(|command| command.into_iter().next())
            .map(PathBuf::from)
    })
}

/// The file that asks the compositor for a screenshot of the screen, in the runtime folder.
pub const SCREENSHOT_FILE: &str = "sherlockos-screenshot-request";

/// Reads what the menu shows. Off the interface thread: it asks the session's services.
pub async fn read(places: Option<Places>) -> Status {
    let mixer = Mixer::find();
    let mut status = Status {
        sound: mixer.sound(Device::Output).ok(),
        brightness: backlight::find(Path::new(backlight::SYSFS))
            .ok()
            .map(|b| b.percent()),
        battery: battery::read(Path::new(battery::SYSFS)),
        ..Status::default()
    };
    if let Some(places) = &places {
        status.limiter = limiter_installed(places);
        status.fps = read_fps(&places.mangohud());
        status.discord = discord(places);
    }
    if let Ok(bus) = zbus::Connection::system().await {
        status.wifi = network::read(&bus).await.ok();
        status.bluetooth = bluetooth::read(&bus).await.ok().map(|b| b.powered);
        status.power = power::read(&bus).await.ok();
    }
    status
}

/// Applies one change; what to say when it fails.
pub async fn apply(ask: Ask, status: Status, places: Option<Places>) -> Result<(), String> {
    let failed = |e: system_services::Problem| e.to_string();
    match ask {
        Ask::Volume(0) => Mixer::find().mute(Device::Output, true).map_err(failed),
        Ask::Volume(percent) => Mixer::find().set_volume(percent).map_err(failed),
        Ask::Brightness(percent) => {
            let bus = zbus::Connection::system()
                .await
                .map_err(|e| e.to_string())?;
            let light = backlight::find(Path::new(backlight::SYSFS)).map_err(failed)?;
            backlight::set(&bus, &light, percent).await.map_err(failed)
        }
        Ask::Wifi(on) => {
            let bus = zbus::Connection::system()
                .await
                .map_err(|e| e.to_string())?;
            network::enable(&bus, on).await.map_err(failed)
        }
        Ask::Bluetooth(on) => {
            let bus = zbus::Connection::system()
                .await
                .map_err(|e| e.to_string())?;
            let adapter = bluetooth::read(&bus).await.map_err(failed)?.adapter;
            bluetooth::power(&bus, &adapter, on).await.map_err(failed)
        }
        Ask::Power(profile) => {
            let bus = zbus::Connection::system()
                .await
                .map_err(|e| e.to_string())?;
            let state = status.power.ok_or_else(|| String::from("power"))?;
            power::choose(&bus, &state, profile).await.map_err(failed)
        }
        Ask::Fps(fps) => {
            let places = places.ok_or_else(|| String::from("XDG_RUNTIME_DIR"))?;
            write_fps(&places.mangohud(), fps).map_err(|e| e.to_string())
        }
        _ => Ok(()),
    }
}

/// Joins `network`, with `password` when one was typed.
pub async fn join(network: Network, password: Option<String>) -> Result<Outcome, String> {
    let bus = zbus::Connection::system()
        .await
        .map_err(|e| e.to_string())?;
    let wifi = network::read(&bus).await.map_err(|e| e.to_string())?;
    let device = wifi.device.ok_or_else(|| String::from("Wi-Fi"))?;
    network::join(&bus, &device, &network, password.as_deref())
        .await
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use system_services::network::Security;

    fn status() -> Status {
        Status {
            sound: Some(Sound {
                volume: 40,
                muted: false,
            }),
            brightness: Some(70),
            wifi: Some(Wifi {
                enabled: true,
                hardware_off: false,
                device: Some("/wlan0".into()),
                networks: vec![
                    Network {
                        ssid: "Maison".into(),
                        strength: 80,
                        security: Security::Psk,
                        active: true,
                        saved: true,
                        path: "/ap/1".into(),
                    },
                    Network {
                        ssid: "Voisin".into(),
                        strength: 40,
                        security: Security::Psk,
                        active: false,
                        saved: false,
                        path: "/ap/2".into(),
                    },
                ],
            }),
            bluetooth: Some(true),
            battery: None,
            power: Some(Power::new(
                Some(Profile::Balanced),
                vec![Profile::Saver, Profile::Balanced, Profile::Performance],
            )),
            limiter: true,
            fps: 0,
            discord: Discord::Absent,
        }
    }

    #[test]
    fn the_rows_follow_what_the_machine_has() {
        let mut quick = Quick {
            status: status(),
            ..Quick::default()
        };
        let rows = quick.rows(true);
        assert_eq!(rows.len(), 8);
        assert_eq!(rows.last().unwrap(), &[Item::Desktop, Item::Quit]);
        assert_eq!(quick.rows(false).last().unwrap(), &[Item::Desktop]);
        quick.status.brightness = None;
        quick.status.power = None;
        assert_eq!(
            quick.rows(false).len(),
            6,
            "no brightness on a desktop, no daemon"
        );
    }

    #[test]
    fn sideways_changes_the_values() {
        let mut quick = Quick {
            status: status(),
            ..Quick::default()
        };
        assert_eq!(quick.moved(Direction::Right, true), Ask::Volume(45));
        assert_eq!(quick.moved(Direction::Down, true), Ask::Nothing);
        assert_eq!(quick.moved(Direction::Left, true), Ask::Brightness(65));
        // Down to the frame limit: Wi-Fi, Bluetooth, then it.
        for _ in 0..3 {
            quick.moved(Direction::Down, true);
        }
        assert_eq!(quick.focused(true), Some(Item::Fps));
        assert_eq!(quick.moved(Direction::Right, true), Ask::Fps(30));
        quick.status.fps = 120;
        assert_eq!(quick.moved(Direction::Right, true), Ask::Fps(120));
        quick.moved(Direction::Down, true);
        assert_eq!(
            quick.moved(Direction::Right, true),
            Ask::Power(Profile::Performance)
        );
        quick.moved(Direction::Down, true);
        assert_eq!(quick.moved(Direction::Right, true), Ask::Nothing);
        assert_eq!(quick.focused(true), Some(Item::Discord));
        assert_eq!(quick.select(true), Ask::Discord);
        quick.moved(Direction::Down, true);
        quick.moved(Direction::Right, true);
        assert_eq!(quick.select(true), Ask::HoldQuit, "never at a press");
    }

    #[test]
    fn the_wifi_opens_its_networks_and_asks_a_password() {
        let mut quick = Quick {
            status: status(),
            ..Quick::default()
        };
        quick.focus = Focus::at(2, 0);
        assert_eq!(quick.focused(false), Some(Item::Wifi));
        assert_eq!(quick.select(false), Ask::Nothing);
        assert!(quick.networks);
        quick.moved(Direction::Down, false);
        assert_eq!(quick.select(false), Ask::Nothing, "the one connected");
        quick.moved(Direction::Down, false);
        let Ask::Join(network, true) = quick.select(false) else {
            panic!("a password is asked");
        };
        assert_eq!(network.ssid, "Voisin");
        quick.focus = Focus::at(2, 0);
        assert_eq!(quick.select(false), Ask::Wifi(false));
        assert!(!quick.networks);
    }

    #[test]
    fn the_frame_limit_file_and_discord_sockets() {
        let dir = std::env::temp_dir().join(format!("games-quick-{}", std::process::id()));
        let bin = dir.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let places = Places {
            runtime: dir.clone(),
            home: dir.join("home"),
            path: vec![bin.clone()],
        };
        assert!(
            limiter_variables(&places).is_empty(),
            "no MangoHud, nothing"
        );
        std::fs::write(bin.join("mangohud"), "").unwrap();
        let vars = limiter_variables(&places);
        assert_eq!(vars[0], ("MANGOHUD".into(), "1".into()));
        assert_eq!(read_fps(&places.mangohud()), 0);
        write_fps(&places.mangohud(), 60).unwrap();
        assert_eq!(read_fps(&places.mangohud()), 60);
        assert_eq!(
            std::fs::read_to_string(places.mangohud()).unwrap(),
            "no_display\nfps_limit=60\n"
        );
        assert_eq!(discord(&places), Discord::Absent);
        assert!(
            discord_command(&places, Discord::Absent).is_none(),
            "no flatpak"
        );
        std::fs::write(bin.join("flatpak"), "").unwrap();
        let (_, args) = discord_command(&places, Discord::Absent).unwrap();
        assert_eq!(args[0], "install");
        std::fs::create_dir_all(places.home.join(".var/app").join(DISCORD_FLATPAK)).unwrap();
        assert_eq!(discord(&places), Discord::Flatpak);
        let inside = dir.join("app").join(DISCORD_FLATPAK);
        std::fs::create_dir_all(&inside).unwrap();
        std::fs::write(inside.join("discord-ipc-0"), "").unwrap();
        assert_eq!(link_discord_sockets(&places), 1);
        assert_eq!(link_discord_sockets(&places), 0, "already there");
        assert!(dir.join("discord-ipc-0").is_symlink());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
