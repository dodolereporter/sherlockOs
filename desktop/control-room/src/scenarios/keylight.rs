//! « Éclairage du clavier » (lot H-10) with stand-ins for `asusctl` (the laptop's keyboard, at
//! medium) and `openrgb` (a Wooting keyboard, a Razer mouse, and the laptop's own « Aura » that
//! is asusd's and not shown twice): the page is hidden until a device is found, then in the
//! sidebar; a colour, an effect and a strength reach the programs as they take them. Captures:
//! `keylight-<size>-<theme>`, `keylight-en-wide-light`.

use super::*;
use crate::keylight::{self, Msg, Programs};

const OPENRGB_LISTING: &str = "\
0: Wooting One
  Type:           Keyboard
  Modes:          Direct [Static] Breathing
1: Razer Basilisk
  Type:           Mouse
  Modes:          [Static] Spectrum
2: ASUS Aura Core
  Type:           Keyboard
  Modes:          [Static]
";

/// A stand-in that logs its arguments in `<name>.log` and answers `answer` to `answered`.
fn stand_in(path: &Path, answered: &str, answer: &str) {
    use std::os::unix::fs::PermissionsExt;
    let script = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >>'{0}.log'\n[ -f '{0}.code' ] && exit \"$(cat '{0}.code')\"\n[ \"$*\" = '{answered}' ] && cat <<'EOF'\n{answer}EOF\nexit 0\n",
        path.display()
    );
    fs::write(path, script).expect("stand-in");
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("executable");
}

fn sidebar_pages(app: &App) -> Vec<Page> {
    app.sections().into_iter().flat_map(|(_, p)| p).collect()
}

#[test]
fn the_keyboard_light_page_shows_only_with_a_device_and_drives_it() {
    let (tmp, mut app) = bench("keylight", Vec::new());
    // No device found yet: not in the sidebar, none of its settings found by the search.
    let all_but_light: Vec<Page> = Page::ALL
        .into_iter()
        .filter(|page| *page != Page::KeyLight)
        .collect();
    assert_eq!(sidebar_pages(&app), all_but_light);
    let _ = app.update(Message::Search(String::from("éclairage")));
    assert!(app.hits.iter().all(|h| h.setting.page() != Page::KeyLight));
    let _ = app.update(Message::Search(String::new()));
    // Even opened by its name, it says there is nothing.
    let _ = app.update(Message::Go(Page::KeyLight));
    app.settle();
    {
        let mut ui = simulator(&app, SIZES[0].0);
        ui.find(t::KEYLIGHT_NONE.get()).expect("nothing found said");
    }
    let _ = app.update(Message::Go(Page::Displays));

    // Nothing installed: the programs are not there.
    let nowhere = Programs {
        asusctl: tmp.0.join("none").into_os_string(),
        openrgb: tmp.0.join("none").into_os_string(),
    };
    assert!(keylight::detect(&nowhere).is_empty());
    // asusd does not answer: asusctl fails.
    let bin = tmp.0.join("bin");
    fs::create_dir_all(&bin).expect("bin");
    let (asusctl, openrgb) = (bin.join("asusctl"), bin.join("openrgb"));
    fake_program(&asusctl);
    fs::write(bin.join("asusctl.code"), "1").expect("code");
    assert!(
        keylight::detect(&Programs {
            asusctl: asusctl.clone().into_os_string(),
            openrgb: nowhere.openrgb.clone(),
        })
        .is_empty()
    );

    // asusd answers, OpenRGB lists three devices.
    let _ = fs::remove_file(bin.join("asusctl.code"));
    let _ = fs::remove_file(bin.join("asusctl.log"));
    stand_in(
        &asusctl,
        "leds get",
        "Current keyboard led brightness: Med\n",
    );
    stand_in(&openrgb, "--list-devices", OPENRGB_LISTING);
    app.keylight.programs = Programs {
        asusctl: asusctl.clone().into_os_string(),
        openrgb: openrgb.clone().into_os_string(),
    };
    let task = app.keylight.update(Msg::Detect).map(Message::KeyLight);
    super::users::drain(&mut app, task);
    let names: Vec<_> = app
        .keylight
        .devices
        .iter()
        .map(|d| d.name.as_str())
        .collect();
    assert_eq!(
        names,
        [t::KEYLIGHT_LAPTOP.get(), "Wooting One", "Razer Basilisk"],
        "the laptop's Aura is asusd's, not shown twice"
    );
    assert_eq!(sidebar_pages(&app), Page::ALL, "the page is in the sidebar");
    assert_eq!(
        app.keylight.devices[0].strength,
        keylight::Strength::Steps(2)
    );

    // The page: the colour, then the effect and the strength of each device.
    let _ = app.update(Message::Go(Page::KeyLight));
    app.settle();
    // A dot of colour, the hue, an effect, a strength.
    let task = app
        .keylight
        .update(Msg::Colour([0xFF, 0x30, 0x30]))
        .map(Message::KeyLight);
    super::users::drain(&mut app, task);
    let task = app
        .keylight
        .update(Msg::Effect(0, 1))
        .map(Message::KeyLight);
    super::users::drain(&mut app, task);
    let task = app
        .keylight
        .update(Msg::Strength(0, 3))
        .map(Message::KeyLight);
    super::users::drain(&mut app, task);
    let task = app
        .keylight
        .update(Msg::Effect(1, 2))
        .map(Message::KeyLight);
    super::users::drain(&mut app, task);
    let task = app
        .keylight
        .update(Msg::Strength(1, 33))
        .map(Message::KeyLight);
    super::users::drain(&mut app, task);
    assert!(!app.keylight.refused);
    let asked = fs::read_to_string(bin.join("asusctl.log")).expect("asusctl ran");
    // The detection, then each change (the colour reaches every device first).
    assert!(asked.starts_with("leds get\n"), "{asked}");
    for line in [
        "aura effect static -c FF3030",
        "aura effect breathe --colour FF3030 --colour2 000000 --speed med",
        "leds set high",
    ] {
        assert!(asked.contains(line), "{line} in {asked}");
    }
    let asked = fs::read_to_string(bin.join("openrgb.log")).expect("openrgb ran");
    // OpenRGB's own numbers: the Wooting is 0, the Razer 1.
    for line in [
        "--device 0 --mode Static --color FF3030",
        "--device 1 --mode Static --color FF3030",
        "--device 0 --mode Breathing --color FF3030",
        "--device 0 --brightness 33",
    ] {
        assert!(asked.contains(line), "{line} in {asked}");
    }
    // A program that fails is said under the colour.
    fs::write(bin.join("asusctl.code"), "1").expect("code");
    let task = app.keylight.update(Msg::Hue(50)).map(Message::KeyLight);
    super::users::drain(&mut app, task);
    assert_eq!(app.keylight.colour, [0, 255, 255]);
    assert!(app.keylight.refused);
    app.settle();
    {
        let mut ui = simulator(&app, SIZES[0].0);
        ui.find(t::KEYLIGHT_REFUSED.get())
            .expect("the refusal said");
    }
    let _ = fs::remove_file(bin.join("asusctl.code"));
    let task = app
        .keylight
        .update(Msg::Colour([0x30, 0x60, 0xFF]))
        .map(Message::KeyLight);
    super::users::drain(&mut app, task);
    assert!(!app.keylight.refused);

    for (which, theme_name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let _theme = in_theme(which);
        app.settle();
        for &(size, size_name) in &SIZES {
            let path = capture(&app, &format!("keylight-{size_name}-{theme_name}"), size);
            assert!(path.exists(), "{}", path.display());
        }
    }
    use sherlock_ui::i18n::{Language, set_thread_language};
    let _theme = in_theme(Theme::Light);
    set_thread_language(Some(Language::English));
    capture(&app, "keylight-en-wide-light", SIZES[0].0);
    set_thread_language(None);
}
