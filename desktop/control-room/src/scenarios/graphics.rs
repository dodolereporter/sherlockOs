//! « Jeu et carte graphique » (lot D-26s) on a fake `/sys` of the reference laptop (an AMD chip
//! that drives the screen, an RTX 3060 asleep on nouveau) with fake `pacman` and
//! `sherlockos-hardware-packages`: the cards, their drivers and screens, NVIDIA's modules
//! offered then installed through `pkexec sherlockos-hardware-install` (fakes that log), the
//! card that draws the desktop, moved from « Écrans ». Captures: `graphics-<size>-<theme>`,
//! `graphics-en-wide-light`, `graphics-installed-wide-dark`.

use super::*;
use crate::graphics::{self, Msg, Nvidia, Roots};
use crate::updates::Install;

/// The reference laptop's cards: `card0` the AMD chip with the built-in screen, `card1` the
/// NVIDIA card asleep, an HDMI screen on it unplugged.
fn fake_cards(root: &Path) -> (PathBuf, PathBuf) {
    let write = |relative: &str, text: &str| {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        fs::write(path, text).expect("file");
    };
    write("drm/card0/device/vendor", "0x1002\n");
    write("drm/card0/device/device", "0x1638\n");
    write("drm/card0/device/boot_vga", "1\n");
    write("drm/card0/device/power/runtime_status", "active\n");
    write("drm/card0-eDP-1/status", "connected\n");
    write("drm/card1/device/vendor", "0x10de\n");
    write("drm/card1/device/device", "0x2520\n");
    write("drm/card1/device/boot_vga", "0\n");
    write("drm/card1/device/power/runtime_status", "suspended\n");
    write("drm/card1-HDMI-A-1/status", "disconnected\n");
    write("drm/renderD128/dev", "226:128\n");
    for (card, driver) in [("card0", "amdgpu"), ("card1", "nouveau")] {
        let drivers = root.join("drivers").join(driver);
        fs::create_dir_all(&drivers).expect("driver");
        std::os::unix::fs::symlink(&drivers, root.join("drm").join(card).join("device/driver"))
            .expect("driver link");
    }
    write(
        "pci.ids",
        "1002  Advanced Micro Devices, Inc. [AMD/ATI]\n\t1638  Cezanne [Radeon Vega Series / Radeon Vega Mobile Series]\n\
         10de  NVIDIA Corporation\n\t2520  GA106M [GeForce RTX 3060 Mobile / Max-Q]\n",
    );
    (root.join("drm"), root.join("pci.ids"))
}

#[test]
fn the_graphics_page_shows_the_cards_and_installs_nvidia_s_modules() {
    let (tmp, mut app) = bench("graphics", Vec::new());
    let (drm, pci_ids) = fake_cards(&tmp.0);
    let cards = graphics::cards(&drm, &pci_ids);
    assert_eq!(cards.len(), 2, "not the render node");
    assert_eq!(
        cards[0].name,
        "AMD/ATI Radeon Vega Series / Radeon Vega Mobile Series"
    );
    assert_eq!(cards[0].driver.as_deref(), Some("amdgpu"));
    assert_eq!(cards[0].screens, ["eDP-1"]);
    assert_eq!(cards[1].name, "NVIDIA GeForce RTX 3060 Mobile / Max-Q");
    assert_eq!((cards[1].asleep, cards[1].screens.len()), (Some(true), 0));

    // pacman knows nothing of NVIDIA's libraries; the machine's list names its modules.
    let bin = tmp.0.join("bin");
    fs::create_dir_all(&bin).expect("bin");
    let pacman = bin.join("pacman");
    fake_program(&pacman);
    fs::write(bin.join("pacman.code"), "1").expect("code");
    let packages = bin.join("sherlockos-hardware-packages");
    fs::write(
        &packages,
        "#!/bin/sh\nprintf 'sherlockos-hw-asus\\nnvidia-open\\nnvidia-open-lts\\n'\n",
    )
    .expect("packages");
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&packages, fs::Permissions::from_mode(0o755)).expect("executable");
    let pkexec = bin.join("pkexec");
    fake_program(&pkexec);
    let mut roots = Roots {
        drm,
        pci_ids,
        pacman: pacman.clone().into_os_string(),
        ..Roots::default()
    };
    roots.updates.hardware_packages = packages.into_os_string();
    roots.updates.pkexec = pkexec.clone().into_os_string();
    assert_eq!(graphics::driver(&roots, false), Nvidia::NoCard);
    app.graphics.roots = roots.clone();
    app.displays.nvidia = true;
    let task = app.update(Message::Go(Page::Graphics));
    super::users::drain(&mut app, task);
    assert_eq!(
        app.graphics.nvidia,
        Some(Nvidia::Offered(vec![
            String::from("nvidia-open"),
            String::from("nvidia-open-lts")
        ]))
    );
    // « Installer » runs the helper through pkexec; a refusal of polkit is said.
    let messages: Vec<Message> = {
        let mut ui = simulator(&app, SIZES[0].0);
        ui.click(t::INSTALL.get()).expect("Installer");
        ui.into_messages().collect()
    };
    assert!(matches!(
        messages.as_slice(),
        [Message::Graphics(Msg::Install)]
    ));
    fs::write(bin.join("pkexec.code"), "126").expect("code");
    let task = app.update(Message::Graphics(Msg::Install));
    super::users::drain(&mut app, task);
    assert_eq!(app.graphics.install, Install::Refused);
    let asked = fs::read_to_string(bin.join("pkexec.log")).expect("pkexec ran");
    assert_eq!(asked, "/usr/lib/sherlockos/sherlockos-hardware-install\n");

    // The card that draws the desktop moved here from « Écrans ».
    assert_eq!(Setting::MainCard.page(), Page::Graphics);
    let _ = app.update(Message::Set(Change::MainCard(crate::app::MainCardChoice(
        desktop_config::graphics::MainCard::Integrated,
    ))));
    app.finish_writes();
    let written = fs::read_to_string(&app.paths.graphics).expect("graphics.conf");
    assert_eq!(written, "main-card = integrated\n");
    assert_eq!(
        crate::search::search("nvidia")[0].setting.page(),
        Page::Graphics
    );

    app.graphics.install = Install::Idle;
    for (which, theme_name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let _theme = in_theme(which);
        app.settle();
        for &(size, size_name) in &SIZES {
            let path = capture(&app, &format!("graphics-{size_name}-{theme_name}"), size);
            assert!(path.exists(), "{}", path.display());
        }
    }
    use sherlock_ui::i18n::{Language, set_thread_language};
    let _theme = in_theme(Theme::Light);
    set_thread_language(Some(Language::English));
    capture(&app, "graphics-en-wide-light", SIZES[0].0);
    set_thread_language(None);
    drop(_theme);

    // Installed: pacman gives the version of NVIDIA's libraries.
    fs::write(
        &pacman,
        "#!/bin/sh\n[ \"$2\" = nvidia-utils ] && echo 'nvidia-utils 620.12-1'\n",
    )
    .expect("pacman");
    assert_eq!(
        graphics::driver(&roots, true),
        Nvidia::Installed(String::from("620.12-1"))
    );
    let _theme = in_theme(Theme::Dark);
    let _ = app.update(Message::Graphics(Msg::Driver(graphics::driver(
        &roots, true,
    ))));
    app.settle();
    capture(&app, "graphics-installed-wide-dark", SIZES[0].0);
}
