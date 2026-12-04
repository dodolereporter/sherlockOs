//! « Recommandations » (lot D-60) against fake programs and a fake `/sys`: `sherlockos-update`'s
//! state, `sherlockos-secure-boot`, `snapper`, `sherlockos-hardware-packages`, `systemctl`,
//! `flatpak` and `pkexec` (which log what they are asked), a battery of the reference laptop.
//! The checks answer one by one, a count shows in the sidebar, each button opens the page of
//! the matter or does the thing, and every green says one calm sentence. Captures:
//! `recommendations-<size>-<theme>`, `recommendations-en-wide-light`,
//! `recommendations-checking-wide-dark`, `recommendations-good-wide-dark`.

use super::users::drain;
use super::*;
use crate::recommendations::{self, Check, Found, Level, Msg, Slot, Tools};
use crate::{security, updates};

const GIB: u64 = 1 << 30;

fn script(path: &Path, text: &str) {
    use std::os::unix::fs::PermissionsExt;
    fs::write(path, text).expect("script");
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("executable");
}

/// The fakes under `root`, in the state of a machine with things to do.
fn machine(root: &Path) -> Tools {
    let bin = root.join("bin");
    fs::create_dir_all(&bin).expect("bin");
    let b = bin.display();
    fs::write(
        root.join("state"),
        "result=available\navailable=3\nrestart=no\nchecked=2026-12-03T03:00:12Z\n",
    )
    .expect("state");
    fs::write(root.join("firmware"), "System Firmware: 1.20 -> 1.22\n").expect("firmware");
    script(
        &bin.join("secure-boot"),
        "#!/bin/sh\nprintf 'secure_boot=off\\nsetup_mode=no\\nchain=no\\nkeys_enrolled=no\\ntpm2=yes\\nencrypted=yes\\n'\n",
    );
    // The last restore point is from the 10th of November.
    script(
        &bin.join("snapper"),
        "#!/bin/sh\nprintf '{\"root\":[{\"number\":0,\"date\":null},{\"number\":7,\"date\":\"2026-11-10 08:30:00\"}]}'\n",
    );
    script(
        &bin.join("hardware-packages"),
        "#!/bin/sh\nprintf 'nvidia-open\\nnvidia-open-lts\\n'\n",
    );
    // `--user` lists none; the system's list holds one unit. A restart is logged.
    script(
        &bin.join("systemctl"),
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >>'{b}/systemctl.log'\n\
             [ \"$1\" = --user ] && exit 0\n\
             printf 'cups.service loaded failed failed CUPS Scheduler\\n'\n"
        ),
    );
    // Flathub is missing until `remote-add` runs.
    script(
        &bin.join("flatpak"),
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >>'{b}/flatpak.log'\n\
             [ \"$1\" = remote-add ] && touch '{b}/added'\n\
             [ \"$1\" = remotes ] && [ -f '{b}/added' ] && echo flathub\nexit 0\n"
        ),
    );
    fake_program(&bin.join("pkexec"));
    let supply = root.join("power_supply/BAT0");
    fs::create_dir_all(&supply).expect("battery");
    for (file, text) in [
        ("type", "Battery"),
        ("status", "Discharging"),
        ("capacity", "64"),
        ("energy_full", "37000000"),
        ("energy_full_design", "50000000"),
        ("charge_control_end_threshold", "100"),
    ] {
        fs::write(supply.join(file), format!("{text}\n")).expect(file);
    }
    Tools {
        updates: updates::Paths {
            conf: root.join("update.conf"),
            state: root.join("state"),
            progress: root.join("progress"),
            proc: root.join("proc"),
            boot_id: root.join("boot_id"),
            pacman_log: root.join("pacman.log"),
            hardware_packages: bin.join("hardware-packages").into_os_string(),
            ..updates::Paths::default()
        },
        secure_boot: security::Paths {
            tool: bin.join("secure-boot").into_os_string(),
            ..security::Paths::default()
        },
        systemctl: bin.join("systemctl").into_os_string(),
        snapper: bin.join("snapper").into_os_string(),
        pkexec: bin.join("pkexec").into_os_string(),
        flatpak: bin.join("flatpak").into_os_string(),
        power_supply: root.join("power_supply"),
        root: root.to_path_buf(),
        now: updates::utc("2026-12-04T10:00:00Z"),
        disk: Some((180 * GIB, 500 * GIB)),
    }
}

/// The same machine with nothing to do.
fn healthy(root: &Path, tools: &mut Tools) {
    let bin = root.join("bin");
    fs::write(
        root.join("state"),
        "result=up-to-date\navailable=0\nrestart=no\nchecked=2026-12-03T03:00:12Z\n",
    )
    .expect("state");
    fs::remove_file(root.join("firmware")).expect("firmware");
    script(
        &bin.join("secure-boot"),
        "#!/bin/sh\nprintf 'secure_boot=on\\nchain=yes\\nkeys_enrolled=yes\\ntpm2=yes\\nencrypted=yes\\ntpm2_token=yes\\n'\n",
    );
    script(
        &bin.join("snapper"),
        "#!/bin/sh\nprintf '{\"root\":[{\"number\":9,\"date\":\"2026-12-04 03:00:00\"}]}'\n",
    );
    script(&bin.join("hardware-packages"), "#!/bin/sh\nexit 0\n");
    script(&bin.join("systemctl"), "#!/bin/sh\nexit 0\n");
    fs::write(bin.join("added"), "").expect("added");
    fs::write(root.join("power_supply/BAT0/energy_full"), "47000000\n").expect("battery");
    fs::write(
        root.join("power_supply/BAT0/charge_control_end_threshold"),
        "80\n",
    )
    .expect("limit");
    tools.disk = Some((180 * GIB, 500 * GIB));
}

fn log(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

fn level(app: &App, check: Check) -> Option<Level> {
    match app.recommendations.slot(check) {
        Some(Slot::Done(Some(found))) => Some(found.level()),
        _ => None,
    }
}

fn clicked(app: &App, label: &str) -> Vec<Message> {
    let mut ui = simulator(app, SIZES[0].0);
    ui.click(label).expect(label);
    ui.into_messages().collect()
}

#[test]
fn the_page_reads_each_check_counts_them_and_acts() {
    let (tmp, mut app) = bench("recommendations", Vec::new());
    app.recommendations.tools = machine(&tmp.0);
    let bin = tmp.0.join("bin");

    // The first sight: every check spins, the sidebar counts nothing.
    assert!(app.recommendations.checking());
    assert_eq!(app.page_count(Page::Recommendations), None);
    let _ = app.update(Message::Go(Page::Recommendations));
    app.settle();
    {
        let _theme = in_theme(Theme::Dark);
        capture(&app, "recommendations-checking-wide-dark", SIZES[0].0);
    }
    // Opening the page read the checks: here they answer.
    let task = app.recommendations.update(Msg::Refresh);
    drain(&mut app, task.map(Message::Recommendations));
    assert!(!app.recommendations.checking());

    assert_eq!(level(&app, Check::Updates), Some(Level::Todo));
    assert_eq!(level(&app, Check::Boot), Some(Level::Todo));
    assert_eq!(level(&app, Check::Snapshot), Some(Level::Todo));
    assert_eq!(level(&app, Check::Disk), Some(Level::Ok));
    assert_eq!(level(&app, Check::Battery), Some(Level::Todo));
    assert_eq!(level(&app, Check::Drivers), Some(Level::Todo));
    assert_eq!(level(&app, Check::Services), Some(Level::Attention));
    assert_eq!(level(&app, Check::Flathub), Some(Level::Todo));
    assert_eq!(
        app.recommendations
            .found()
            .find(|(c, _)| *c == Check::Updates)
            .map(|(_, f)| f.clone()),
        Some(Found::Updates {
            available: 3,
            firmware: 1,
            restart: false
        })
    );
    assert_eq!(
        app.recommendations
            .found()
            .find(|(c, _)| *c == Check::Snapshot)
            .map(|(_, f)| f.clone()),
        Some(Found::Snapshot { days: 24 })
    );
    // Seven of the eight ask for something: that is the sidebar's count.
    assert_eq!(app.recommendations.pending(), 7);
    assert_eq!(app.page_count(Page::Recommendations).as_deref(), Some("7"));
    assert_eq!(app.page_count(Page::Updates), None);
    assert_eq!(log(&bin.join("flatpak.log")), "remotes --columns=name\n");

    app.settle();
    for (which, theme_name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let _theme = in_theme(which);
        for &(size, size_name) in &SIZES {
            let path = capture(
                &app,
                &format!("recommendations-{size_name}-{theme_name}"),
                size,
            );
            assert!(path.exists(), "{}", path.display());
        }
    }
    {
        use sherlock_ui::i18n::{Language, set_thread_language};
        let _theme = in_theme(Theme::Light);
        set_thread_language(Some(Language::English));
        capture(&app, "recommendations-en-wide-light", SIZES[0].0);
        set_thread_language(None);
    }

    // A button of a page opens that page.
    let messages = clicked(&app, t::RECO_OPEN_SECURITY.get());
    assert!(matches!(messages.as_slice(), [Message::Go(Page::Security)]));
    let messages = clicked(&app, t::RECO_OPEN_DRIVERS.get());
    assert!(matches!(messages.as_slice(), [Message::Go(Page::Updates)]));
    let messages = clicked(&app, t::RECO_OPEN_ENERGY.get());
    assert!(matches!(messages.as_slice(), [Message::Go(Page::Energy)]));

    // Flathub is added for the user alone, then the check reads again and turns green.
    let messages = clicked(&app, t::RECO_ADD_FLATHUB.get());
    assert!(matches!(
        messages.as_slice(),
        [Message::Recommendations(Msg::Act(Check::Flathub))]
    ));
    let task = app.update(Message::Recommendations(Msg::Act(Check::Flathub)));
    assert_eq!(app.recommendations.acting, Some(Check::Flathub));
    drain(&mut app, task);
    assert_eq!(app.recommendations.acting, None);
    assert!(
        log(&bin.join("flatpak.log")).contains(&format!(
            "remote-add --user --if-not-exists flathub {}\n",
            recommendations::FLATHUB_URL
        )),
        "{}",
        log(&bin.join("flatpak.log"))
    );
    assert_eq!(level(&app, Check::Flathub), Some(Level::Ok));
    assert_eq!(app.page_count(Page::Recommendations).as_deref(), Some("6"));

    // A restore point and the failed service go through pkexec (polkit asks for the password).
    let task = app.update(Message::Recommendations(Msg::Act(Check::Snapshot)));
    drain(&mut app, task);
    let asked = log(&bin.join("pkexec.log"));
    assert!(
        asked.ends_with("/snapper\ncreate\n-c\nroot\n--description\nControl Room\n"),
        "{asked}"
    );
    let task = app.update(Message::Recommendations(Msg::Act(Check::Services)));
    drain(&mut app, task);
    assert!(log(&bin.join("pkexec.log")).ends_with("/systemctl\nrestart\ncups.service\n"));
    // A refusal of polkit is said under the row, and the page stays usable.
    fs::write(bin.join("pkexec.code"), "126").expect("code");
    let task = app.update(Message::Recommendations(Msg::Act(Check::Services)));
    drain(&mut app, task);
    assert_eq!(app.recommendations.failed, Some(Check::Services));
    fs::remove_file(bin.join("pkexec.code")).expect("code");

    // Everything green: one calm sentence, no list, no count.
    let mut tools = app.recommendations.tools.clone();
    healthy(&tmp.0, &mut tools);
    app.recommendations.tools = tools;
    let task = app.update(Message::Recommendations(Msg::Refresh));
    drain(&mut app, task);
    assert!(app.recommendations.all_good());
    assert_eq!(app.page_count(Page::Recommendations), None);
    app.settle();
    {
        let mut ui = simulator(&app, SIZES[0].0);
        ui.find(t::RECO_ALL_GOOD.get().to_owned())
            .expect("the calm sentence");
        assert!(ui.find(t::CHECK_FLATHUB.get().to_owned()).is_err());
    }
    let _theme = in_theme(Theme::Dark);
    capture(&app, "recommendations-good-wide-dark", SIZES[0].0);
}

#[test]
fn a_machine_without_a_battery_nor_uefi_leaves_those_checks_out() {
    let (tmp, mut app) = bench("recommendations-bare", Vec::new());
    let mut tools = machine(&tmp.0);
    fs::remove_dir_all(tmp.0.join("power_supply")).expect("battery");
    script(
        &tmp.0.join("bin/secure-boot"),
        "#!/bin/sh\nprintf 'secure_boot=unsupported\\n'\n",
    );
    tools.now = None;
    app.recommendations.tools = tools;
    let task = app.update(Message::Recommendations(Msg::Refresh));
    drain(&mut app, task);
    assert_eq!(
        app.recommendations.slot(Check::Battery),
        Some(&Slot::Done(None))
    );
    assert_eq!(
        app.recommendations.slot(Check::Boot),
        Some(&Slot::Done(None))
    );
    assert_eq!(app.recommendations.pending(), 5);
    // The rows left out are not drawn.
    let ui = &mut simulator(&app, SIZES[0].0);
    assert!(ui.find(t::CHECK_BATTERY.get().to_owned()).is_err());
}

#[test]
fn the_checks_are_found_by_the_search_and_listed_in_the_sidebar() {
    for (query, setting) in [
        ("flathub", Setting::CheckFlathub),
        ("batterie usure", Setting::CheckBattery),
        ("snapper", Setting::CheckSnapshot),
        ("services systemd", Setting::CheckServices),
        ("espace libre", Setting::CheckDisk),
    ] {
        let found = crate::search::search(query);
        assert!(
            found.iter().any(|h| h.setting == setting),
            "{query}: {found:?}"
        );
        assert_eq!(setting.page(), Page::Recommendations);
    }
    // First of « Système », and Sherlock now has a section.
    let sections = Page::sections();
    let system = sections
        .iter()
        .find(|(s, _)| s.title() == Some(t::SECTION_SYSTEM.get()))
        .expect("Système");
    assert_eq!(system.1.first(), Some(&Page::Recommendations));
    assert!(system.1.contains(&Page::Sherlock));
    assert_eq!(
        Page::from_id("recommendations"),
        Some(Page::Recommendations)
    );
}
