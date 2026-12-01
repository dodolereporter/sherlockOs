//! What the window asks of the machine, each time through a program of the system and never a
//! shell: the disks (`lsblk`), the password hashed (`openssl passwd`), the engine run as root
//! (`pkexec sherlockos-install run -`), the restart; and the network through NetworkManager on
//! the system bus, with the calls the bar and Control Room make (`system_services::network`).

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::time::Duration;

use iced::futures::channel::mpsc;
use install_engine::disks::{self, Disk};
use install_engine::{Plan, Step};
use serde::Deserialize;
use system_services::network::{self as nm, Credentials, Network, Outcome, Wifi};
use system_services::{Problem, bus};

use crate::model::Link;

/// The engine, as the package installs it.
pub const ENGINE: &str = "/usr/lib/sherlockos/sherlockos-install";

/// The disks the installer may offer; none when `lsblk` fails.
pub fn disks() -> Vec<Disk> {
    let output = Command::new("lsblk")
        .args(["--json", "--bytes", "--output", disks::LSBLK_COLUMNS])
        .stdin(Stdio::null())
        .output();
    match output {
        Ok(output) if output.status.success() => {
            disks::parse(&String::from_utf8_lossy(&output.stdout)).unwrap_or_else(|err| {
                tracing::warn!("lsblk: {err}");
                Vec::new()
            })
        }
        Ok(output) => {
            tracing::warn!(status = %output.status, "lsblk failed");
            Vec::new()
        }
        Err(err) => {
            tracing::warn!("lsblk: {err}");
            Vec::new()
        }
    }
}

/// Whether one of Intel's disk controllers is in RAID mode or VMD, which may hide the NVMe disk
/// (`install_engine::controllers`).
/// Whether the machine has a dedicated graphics card, Gaming's default (ADR 0060).
pub fn dedicated_card() -> bool {
    install_engine::controllers::dedicated_card(std::path::Path::new("/sys"))
}

pub fn intel_raid() -> bool {
    install_engine::controllers::intel_raid(std::path::Path::new("/sys"))
}

/// The picture behind the card: the lock screen's, blurred and darkened as the login screen
/// shows the wallpaper, so that the card reads over it.
pub fn backdrop() -> Option<lock::background::Pictures> {
    use lock::background::{self as bg, Source};
    let blur = |path: &std::path::Path| {
        bg::blurred(path)
            .inspect_err(|err| tracing::warn!(path = %path.display(), "backdrop: {err}"))
            .ok()
    };
    match bg::source(|key| std::env::var_os(key))? {
        Source::Themed { dark, light } => Some(bg::Pictures {
            dark: blur(&dark)?,
            light: blur(&light)?,
        }),
        Source::Single(path) => {
            let picture = blur(&path)?;
            Some(bg::Pictures {
                dark: picture.clone(),
                light: picture,
            })
        }
        source @ Source::Blurred(_) => bg::pictures(&source, (1920, 1080)).ok(),
    }
}

/// Where the stage's camera stands: the whole body, farther back than `Camera::FULL_BODY`, so
/// that the pompom and a raised hand keep a margin to the edges of the stage.
pub const STAGE_CAMERA: sherlock_3d::Camera = sherlock_3d::Camera {
    distance: 14.8,
    ..sherlock_3d::Camera::FULL_BODY
};

/// A still: its mood, width, height and straight-alpha RGBA pixels.
pub type Still = (sherlock_3d::Mood, u32, u32, Vec<u8>);

/// Sherlock in each mood the installer shows, whole, rendered from his model once at the start
/// on a device without a window (`sherlock_3d::headless`): what the stage shows when the window
/// draws in software, sharp at `size` physical pixels, instead of the boards' small picture.
/// `None` without a Vulkan device (lavapipe included).
pub fn render_stills(
    model: &std::sync::Arc<sherlock_3d::Model>,
    moods: &[sherlock_3d::Mood],
    size: (u32, u32),
) -> Option<Vec<Still>> {
    use sherlock_3d::{Animator, Cut, Frame, Renderer, headless};
    let (device, queue, info) = headless::device()
        .inspect_err(|err| tracing::info!("no still of Sherlock: {err}"))
        .ok()?;
    tracing::info!(adapter = %info.name, "Sherlock's stills");
    let mut renderer = Renderer::new(&device, &queue, model, wgpu::TextureFormat::Rgba8Unorm);
    let mut stills = Vec::new();
    for &mood in moods {
        let mut animator = Animator::new(model.clone());
        animator.set_mood(mood);
        // Mid-gesture, as the captures of the lock screen: the hand up for the wave.
        for _ in 0..21 {
            animator.advance(1.0 / 30.0);
        }
        let joints = animator.joints();
        let frame = Frame {
            size: [size.0, size.1],
            joints: &joints,
            camera: STAGE_CAMERA,
            cut: Cut::None,
            background: [0.0; 4],
        };
        let picture = renderer
            .capture(&device, &queue, &frame, [0.0; 4])
            .inspect_err(|err| tracing::warn!("still of Sherlock: {err}"))
            .ok()?;
        let (width, height) = picture.dimensions();
        stills.push((mood, width, height, picture.into_raw()));
    }
    Some(stills)
}

/// `render_stills`, as pictures for the window.
pub fn stills(
    model: &std::sync::Arc<sherlock_3d::Model>,
    moods: &[sherlock_3d::Mood],
    size: (u32, u32),
) -> Option<Vec<(sherlock_3d::Mood, iced::widget::image::Handle)>> {
    let stills = render_stills(model, moods, size)?;
    Some(
        stills
            .into_iter()
            .map(|(mood, width, height, rgba)| {
                (
                    mood,
                    iced::widget::image::Handle::from_rgba(width, height, rgba),
                )
            })
            .collect(),
    )
}

/// What the network page shows: how the machine is linked, and the Wi-Fi around.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetState {
    pub link: Link,
    pub wifi: Wifi,
}

/// How often the network page reads NetworkManager again while it is shown: the networks
/// around change, and a cable may be plugged in.
pub const NETWORK_READ_EVERY: Duration = Duration::from_secs(3);

/// Reads the link and the Wi-Fi from NetworkManager on the system bus, after asking the Wi-Fi
/// device for a new scan when `scan` (the scan's answer comes later, in a next read).
pub async fn network(scan: bool) -> Result<NetState, Problem> {
    let bus = bus::system().await?;
    let state: u32 = bus::get(&bus, nm::SERVICE, nm::PATH, nm::MANAGER, "State").await?;
    let primary: String = bus::get(
        &bus,
        nm::SERVICE,
        nm::PATH,
        nm::MANAGER,
        "PrimaryConnectionType",
    )
    .await?;
    let mut wifi = nm::read(&bus).await?;
    if let (true, Some(device)) = (scan && wifi.enabled, wifi.device.clone()) {
        // Refused when a scan is under way already: nothing to say.
        if let Err(problem) = nm::scan(&bus, &device).await {
            tracing::debug!(%problem, "no new scan");
        } else {
            wifi = nm::read(&bus).await?;
        }
    }
    Ok(NetState {
        link: Link::from_manager(state, &primary),
        wifi,
    })
}

/// Switches the Wi-Fi on.
pub async fn enable_wifi() -> Result<(), Problem> {
    nm::enable(&bus::system_for_actions().await?, true).await
}

/// Joins a network of the list, with its saved connection or `password` (`nm::join`); polkit
/// lets the key's account do it (`docs/installer.md`).
pub async fn join(
    device: String,
    network: Network,
    password: Option<String>,
) -> Result<Outcome, Problem> {
    let bus = bus::system_for_actions().await?;
    nm::join(&bus, &device, &network, password.as_deref()).await
}

/// Joins a hidden network by its name: open without a password, WPA with one.
pub async fn join_hidden(
    device: String,
    ssid: String,
    password: String,
) -> Result<Outcome, Problem> {
    let bus = bus::system_for_actions().await?;
    let credentials = match password.is_empty() {
        true => Credentials::None,
        false => Credentials::Password(password),
    };
    nm::join_with(&bus, &device, &ssid, None, &credentials).await
}

/// A unit every `NETWORK_READ_EVERY`, on a thread that ends once nobody listens.
pub fn ticks(_: &()) -> impl iced::futures::Stream<Item = ()> + use<> {
    let (sender, receiver) = mpsc::unbounded();
    let started = std::thread::Builder::new()
        .name("network-ticks".into())
        .spawn(move || {
            while !sender.is_closed() {
                std::thread::sleep(NETWORK_READ_EVERY);
                if sender.unbounded_send(()).is_err() {
                    return;
                }
            }
        });
    if let Err(err) = started {
        tracing::warn!("network-ticks: {err}");
    }
    receiver
}

/// The room the system takes, the image the key carries or its packages installed from the
/// network, to tell which disks are large enough.
pub fn image_bytes() -> u64 {
    install_engine::run::Paths::default().system_bytes()
}

/// Whether the system comes from the network: the key carries no image of it (ADR 0055).
pub fn network_required() -> bool {
    install_engine::run::Paths::default().payload() == install_engine::Payload::Network
}

/// What the engine says, one JSON object per line (`install_engine::Event`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "event", rename_all = "kebab-case")]
pub enum Event {
    Step {
        step: Step,
        index: usize,
        count: usize,
    },
    Progress {
        step: Step,
        fraction: f64,
    },
    Done,
    Failed {
        step: Step,
        message: String,
    },
    /// The encrypted disk's recovery key, shown once at the end (ADR 0050).
    RecoveryKey {
        key: String,
    },
    /// Not from the engine: it could not be started, or stopped without saying why.
    #[serde(skip)]
    Stopped(String),
}

/// Hashes the password with `openssl passwd -6`, the password on its standard input only.
pub fn hash(password: &str) -> Result<String, String> {
    let mut child = Command::new("openssl")
        .args(["passwd", "-6", "-stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|err| format!("openssl: {err}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(format!("{password}\n").as_bytes())
            .map_err(|err| format!("openssl: {err}"))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|err| format!("openssl: {err}"))?;
    let hash = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if output.status.success() && hash.starts_with("$6$") {
        Ok(hash)
    } else {
        Err("openssl did not hash the password".to_owned())
    }
}

/// Starts the engine as root with the plan on its standard input, on a thread of its own; its
/// events come through the returned channel, until it stops.
pub fn install(plan: &Plan) -> mpsc::UnboundedReceiver<Event> {
    let (sender, receiver) = mpsc::unbounded();
    let text = serde_json::to_string(plan);
    let spawned = std::thread::Builder::new()
        .name("engine".into())
        .spawn(move || {
            let stop = |message: String| {
                let _ = sender.unbounded_send(Event::Stopped(message));
            };
            let text = match text {
                Ok(text) => text,
                Err(err) => return stop(err.to_string()),
            };
            let child = Command::new("pkexec")
                .args([ENGINE, "run", "-"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn();
            let mut child = match child {
                Ok(child) => child,
                Err(err) => return stop(format!("pkexec: {err}")),
            };
            if let Some(mut stdin) = child.stdin.take() {
                // Dropped at the end of this block: the engine reads up to the end of the plan.
                if let Err(err) = stdin.write_all(text.as_bytes()) {
                    return stop(format!("pkexec: {err}"));
                }
            }
            let mut finished = false;
            if let Some(stdout) = child.stdout.take() {
                for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                    match serde_json::from_str::<Event>(&line) {
                        Ok(event) => {
                            finished |= matches!(event, Event::Done | Event::Failed { .. });
                            let _ = sender.unbounded_send(event);
                        }
                        Err(err) => tracing::warn!(line, "engine: {err}"),
                    }
                }
            }
            match child.wait() {
                Ok(status) if !finished => stop(format!("{status}")),
                Err(err) if !finished => stop(err.to_string()),
                _ => {}
            }
        });
    if let Err(err) = spawned {
        tracing::error!("engine: {err}");
    }
    receiver
}

/// Reads Windows on `device` as root, writing nothing (`sherlockos-install probe`, ADR 0049).
pub fn probe(device: &std::path::Path) -> Result<install_engine::probe::Probe, String> {
    let output = Command::new("pkexec")
        .arg(ENGINE)
        .arg("probe")
        .arg(device)
        .stdin(Stdio::null())
        .output()
        .map_err(|err| format!("pkexec: {err}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    serde_json::from_slice(&output.stdout).map_err(|err| err.to_string())
}

/// Whether the machine is a laptop, which the window encrypts by default (ADR 0050): its
/// chassis as the firmware says it, or a battery.
pub fn is_laptop() -> bool {
    let chassis = std::fs::read_to_string("/sys/class/dmi/id/chassis_type").unwrap_or_default();
    let portable = matches!(chassis.trim(), "8" | "9" | "10" | "14" | "31" | "32");
    let battery = std::fs::read_dir("/sys/class/power_supply").is_ok_and(|entries| {
        entries
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with("BAT"))
    });
    portable || battery
}

/// The machine's model as its firmware names it, for the computer's name: its family
/// (« ROG Strix G17 »), else its product; empty when the firmware says nothing usable.
pub fn machine_model() -> String {
    let read = |name: &str| {
        std::fs::read_to_string(format!("/sys/class/dmi/id/{name}")).unwrap_or_default()
    };
    usable_model(&read("product_family"))
        .or_else(|| usable_model(&read("product_name")))
        .unwrap_or_default()
}

/// A model, unless it is one of the firmware's placeholders.
pub fn usable_model(text: &str) -> Option<String> {
    const PLACEHOLDERS: [&str; 6] = [
        "to be filled",
        "system product name",
        "default string",
        "not applicable",
        "none",
        "o.e.m.",
    ];
    let text = text.trim();
    let lower = text.to_lowercase();
    let placeholder = PLACEHOLDERS.iter().any(|p| lower.contains(p));
    (!text.is_empty() && !placeholder).then(|| text.to_owned())
}

/// The password as GRUB's superuser checks it, by `grub-mkpasswd-pbkdf2`, the password on its
/// standard input only (lot S-19). `None` when the tool is missing or says nothing usable.
pub fn grub_hash(password: &str) -> Option<String> {
    let mut child = Command::new("grub-mkpasswd-pbkdf2")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .inspect_err(|err| tracing::warn!("grub-mkpasswd-pbkdf2: {err}"))
        .ok()?;
    if let Some(mut stdin) = child.stdin.take() {
        // Asked twice, as a typed password is.
        stdin
            .write_all(format!("{password}\n{password}\n").as_bytes())
            .ok()?;
    }
    let output = child.wait_with_output().ok()?;
    String::from_utf8_lossy(&output.stdout)
        .split_whitespace()
        .find(|word| word.starts_with("grub.pbkdf2.sha512."))
        .map(str::to_owned)
}

/// Restarts the machine, at the end.
pub fn restart() {
    if let Err(err) = Command::new("systemctl")
        .arg("reboot")
        .stdin(Stdio::null())
        .spawn()
    {
        tracing::error!("systemctl reboot: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_firmwares_placeholders_are_no_model() {
        assert_eq!(
            usable_model(" ROG Strix G17\n").as_deref(),
            Some("ROG Strix G17")
        );
        assert_eq!(usable_model("To Be Filled By O.E.M."), None);
        assert_eq!(usable_model("System Product Name"), None);
        assert_eq!(usable_model(""), None);
    }

    #[test]
    fn the_engines_events_are_read() {
        let step = r#"{"event":"step","step":"write-system","index":3,"count":12,"detail":"x"}"#;
        assert_eq!(
            serde_json::from_str::<Event>(step).unwrap(),
            Event::Step {
                step: Step::WriteSystem,
                index: 3,
                count: 12
            }
        );
        let progress = r#"{"event":"progress","step":"write-system","fraction":0.5}"#;
        assert!(matches!(
            serde_json::from_str::<Event>(progress).unwrap(),
            Event::Progress { fraction, .. } if (fraction - 0.5).abs() < 1e-9
        ));
        assert_eq!(
            serde_json::from_str::<Event>(r#"{"event":"done"}"#).unwrap(),
            Event::Done
        );
    }
}
