//! The light mode chosen by itself (lot D-26q): when the real session starts, the machine is
//! judged once its first frames are drawn. A software renderer (llvmpipe, lavapipe), less than
//! 4 GB of memory, fewer than four threads, or first frames slower than three quarters of a
//! frame make it slow. Then « Effets visuels » becomes « Réduits » (the setting of Control
//! Room's Accessibility page, `Effects` in `appearance.conf`), unless the user chose it: a key
//! already written is never changed, and the one written here counts as a choice the next time.
//! A notification says so; clicked, it opens the Accessibility page.

use std::path::PathBuf;
use std::time::Duration;

use appearance_config::{AppearanceConfig, Effects};
use sherlock_ui::light::{self as ui, text};
use smithay::reexports::calloop::channel::{self, Sender};

use crate::State;

/// What is judged of the machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Machine {
    pub memory_kib: Option<u64>,
    pub threads: usize,
    pub software: bool,
    /// The median time of the first frames drawn.
    pub frame: Duration,
}

/// Why a machine is slow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    Software,
    Memory,
    Threads,
    Frames,
}

/// Why `machine` is slow; empty when it is not.
pub fn reasons(machine: &Machine) -> Vec<Reason> {
    let mut reasons = Vec::new();
    if machine.software {
        reasons.push(Reason::Software);
    }
    if machine
        .memory_kib
        .is_some_and(|kib| kib < ui::MIN_MEMORY_KIB)
    {
        reasons.push(Reason::Memory);
    }
    if machine.threads < ui::MIN_THREADS {
        reasons.push(Reason::Threads);
    }
    if machine.frame > ui::SLOW_FRAME {
        reasons.push(Reason::Frames);
    }
    reasons
}

/// `MemTotal` of `/proc/meminfo`, in KiB.
pub fn memory_kib(meminfo: &str) -> Option<u64> {
    let line = meminfo.lines().find(|l| l.starts_with("MemTotal:"))?;
    line.split_whitespace().nth(1)?.parse().ok()
}

/// Whether `text`, an `appearance.conf`, says « Effets visuels » itself: a choice to keep.
pub fn chose_effects(text: &str) -> bool {
    text.lines().any(|line| {
        line.split_once('=')
            .is_some_and(|(key, _)| key.trim() == "Effects" && !line.trim_start().starts_with('#'))
    })
}

/// `text` with « Effets visuels » set to « Réduits », unless it chose them: `None` then.
pub fn lightened(text: &str) -> Option<String> {
    if chose_effects(text) {
        return None;
    }
    let (mut config, _) = AppearanceConfig::parse(text);
    config.accessibility.effects = Effects::Reduced;
    Some(config.write_into(text))
}

/// The probe, in the real session: the frames measured, where the setting is, and how the
/// notification's click comes back.
#[derive(Default)]
pub struct Probe {
    active: bool,
    software: bool,
    frames: Vec<Duration>,
    appearance: Option<PathBuf>,
    clicked: Option<Sender<()>>,
    /// Whether the notification goes to the session bus: not in the tests.
    notify: bool,
}

impl State {
    /// Judges the machine once its first frames are drawn (the real session): `software` when
    /// the renderer is the processor's, the setting in `appearance`, and the notification sent
    /// when `notify`.
    pub fn enable_light_probe(
        &mut self,
        software: bool,
        appearance: Option<PathBuf>,
        notify: bool,
    ) {
        let (sender, clicked) = channel::channel::<()>();
        let inserted = self.loop_handle.insert_source(clicked, |event, _, state| {
            if let channel::Event::Msg(()) = event {
                state.start_settings_page("accessibility");
            }
        });
        if let Err(err) = inserted {
            tracing::warn!("light mode: {}", err.error);
        }
        self.light = Probe {
            active: true,
            software,
            frames: Vec::with_capacity(ui::FRAMES),
            appearance,
            clicked: Some(sender),
            notify,
        };
    }

    /// A frame of the session took `took` to draw.
    pub fn light_frame(&mut self, took: Duration) {
        if !self.light.active {
            return;
        }
        self.light.frames.push(took);
        if self.light.frames.len() < ui::FRAMES {
            return;
        }
        self.light.active = false;
        let mut frames = std::mem::take(&mut self.light.frames);
        frames.sort();
        let machine = Machine {
            memory_kib: std::fs::read_to_string("/proc/meminfo")
                .ok()
                .and_then(|m| memory_kib(&m)),
            threads: std::thread::available_parallelism().map_or(1, usize::from),
            software: self.light.software,
            frame: frames[frames.len() / 2],
        };
        let reasons = reasons(&machine);
        if reasons.is_empty() {
            tracing::info!(?machine, "the machine is fast enough: every visual effect");
            return;
        }
        let Some(path) = self.light.appearance.clone() else {
            return;
        };
        let text = match mime_apps::read_bounded(&path, mime_apps::MAX_SETTINGS_SIZE) {
            Ok(text) => text,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(err) => {
                tracing::warn!("light mode: {err}");
                return;
            }
        };
        let Some(written) = lightened(&text) else {
            tracing::info!(
                ?machine,
                ?reasons,
                "the machine is slow, the visual effects chosen are kept"
            );
            return;
        };
        if let Err(err) = mime_apps::write_atomically(&path, &written) {
            tracing::warn!("light mode: {err}");
            return;
        }
        tracing::info!(
            ?machine,
            ?reasons,
            "the machine is slow: reduced visual effects"
        );
        if let Some(clicked) = self.light.clicked.clone().filter(|_| self.light.notify) {
            notify(clicked);
        }
    }
}

/// Says so in a notification, off the event loop; its click sends on `clicked`.
fn notify(clicked: Sender<()>) {
    let spawned = std::thread::Builder::new()
        .name(String::from("light-notify"))
        .spawn(move || {
            if let Err(err) = notify_and_wait(&clicked) {
                tracing::warn!("light mode notification: {err}");
            }
        });
    if let Err(err) = spawned {
        tracing::warn!("light mode notification: {err}");
    }
}

fn notify_and_wait(clicked: &Sender<()>) -> zbus::Result<()> {
    use std::collections::HashMap;
    use system_services::notify::{PATH, SERVICE};
    use zbus::zvariant::Value;
    let bus = zbus::blocking::connection::Builder::session()?
        .method_timeout(Duration::from_secs(5))
        .build()?;
    // Listening first: the click cannot come before.
    let rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface(SERVICE)?
        .build();
    let signals = zbus::blocking::MessageIterator::for_match_rule(rule, &bus, None)?;
    let actions = ["default", text::OPEN.get()];
    let hints: HashMap<&str, Value<'_>> = HashMap::new();
    let reply = bus.call_method(
        Some(SERVICE),
        PATH,
        Some(SERVICE),
        "Notify",
        &(
            text::APP.get(),
            0u32,
            "",
            text::TITLE.get(),
            text::BODY.get(),
            &actions[..],
            hints,
            -1i32,
        ),
    )?;
    let id: u32 = reply.body().deserialize()?;
    for message in signals {
        let message = message?;
        let header = message.header();
        match header.member().map(|m| m.as_str()) {
            Some("ActionInvoked") => {
                let (which, key): (u32, String) = message.body().deserialize()?;
                if which == id && key == "default" {
                    let _ = clicked.send(());
                    return Ok(());
                }
            }
            Some("NotificationClosed") => {
                let (which, _): (u32, u32) = message.body().deserialize()?;
                if which == id {
                    return Ok(());
                }
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fast() -> Machine {
        Machine {
            memory_kib: Some(16 * 1024 * 1024),
            threads: 12,
            software: false,
            frame: Duration::from_millis(3),
        }
    }

    #[test]
    fn a_machine_is_slow_for_each_reason_and_fast_without() {
        assert!(reasons(&fast()).is_empty());
        let slow = |change: fn(&mut Machine)| {
            let mut m = fast();
            change(&mut m);
            reasons(&m)
        };
        assert_eq!(slow(|m| m.software = true), [Reason::Software]);
        assert_eq!(slow(|m| m.memory_kib = Some(3_900_000)), [Reason::Memory]);
        assert_eq!(slow(|m| m.threads = 2), [Reason::Threads]);
        assert_eq!(
            slow(|m| m.frame = Duration::from_millis(20)),
            [Reason::Frames]
        );
        assert!(
            slow(|m| m.memory_kib = None).is_empty(),
            "unknown memory is not slow"
        );
        let meminfo = "MemTotal:       16243212 kB\nMemFree:  1 kB\n";
        assert_eq!(memory_kib(meminfo), Some(16_243_212));
    }

    #[test]
    fn a_choice_of_the_user_is_never_changed() {
        let written = lightened("[Appearance]\nTheme=dark\n").unwrap();
        assert!(written.contains("Effects=reduced"), "{written}");
        assert!(written.contains("Theme=dark"));
        assert_eq!(lightened("[Appearance]\nEffects=full\n"), None);
        assert_eq!(lightened(&written), None, "once written, it is a choice");
        assert!(
            lightened("# Effects=full\n").is_some(),
            "a comment is not a choice"
        );
        assert!(lightened("").unwrap().contains("Effects=reduced"));
    }
}
