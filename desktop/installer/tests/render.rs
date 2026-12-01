//! The installer drawn without a screen: every page, in French and in English, in the dark and
//! the light theme, on 1920 × 1080 (and three states on 1366 × 768 too), with made-up disks,
//! over the lock screen's blurred wallpapers.
//! Nothing runs the engine: the installation's page is fed its events by hand. The screenshots
//! go to `target/tmp/installer/`. In software, Sherlock is his still picture.

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::{Arc, OnceLock};

    use iced::Size;
    use iced_test::simulator::Simulator;
    use install_engine::Step;
    use install_engine::disks::{Disk, Kind, Partition};
    use installer::app::{self, Installer, Message};
    use installer::model::{Link, Page};
    use installer::network::{JoinProblem, Net};
    use installer::system::{Event, NetState};
    use sherlock_ui::{color, i18n, theme};
    use system_services::Problem;
    use system_services::network::{Network, Outcome, Security, Wifi};

    const GIB: u64 = 1 << 30;

    fn disks() -> Vec<Disk> {
        let part =
            |path: &str, bytes: u64, fstype: &str, label: Option<&str>, kind: Kind| Partition {
                path: PathBuf::from(path),
                bytes,
                fstype: Some(fstype.into()),
                label: label.map(Into::into),
                kind,
            };
        vec![
            Disk {
                path: PathBuf::from("/dev/nvme0n1"),
                model: "SSD NVMe".into(),
                bytes: 1000 * GIB,
                removable: false,
                partitions: vec![
                    part("/dev/nvme0n1p1", GIB / 10, "vfat", None, Kind::Efi),
                    part(
                        "/dev/nvme0n1p3",
                        600 * GIB,
                        "ntfs",
                        Some("Windows"),
                        Kind::Windows,
                    ),
                    part("/dev/nvme0n1p4", GIB, "ntfs", None, Kind::WindowsSystem),
                ],
            },
            Disk {
                path: PathBuf::from("/dev/sda"),
                model: "USB".into(),
                bytes: 64 * GIB,
                removable: true,
                partitions: Vec::new(),
            },
        ]
    }

    /// Wi-Fi networks around, every one made up: the strongest first, as NetworkManager's
    /// list is read.
    fn wifi() -> Wifi {
        let network = |ssid: &str, strength, security| Network {
            ssid: ssid.into(),
            strength,
            security,
            active: false,
            saved: false,
            path: format!("/ap/{strength}"),
        };
        Wifi {
            enabled: true,
            hardware_off: false,
            device: Some("/dev/wifi".into()),
            networks: vec![
                network("Box-Exemple", 88, Security::Psk),
                network("Cafe-du-Coin", 64, Security::Open),
                network("Atelier-Test", 40, Security::Sae),
                network("Entreprise-Demo", 20, Security::Other),
            ],
        }
    }

    fn offline_with(wifi: Wifi) -> Message {
        Message::Net(Net::Read(Ok(NetState {
            link: Link::Offline,
            wifi,
        })))
    }

    /// The blurred wallpapers of the lock screen behind the card, as on the key.
    fn show_pictures(installer: &mut Installer) {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/lock");
        let blurred = |name| lock::background::blurred(&assets.join(name)).unwrap();
        let pictures = lock::background::Pictures {
            dark: blurred(lock::background::DARK),
            light: blurred(lock::background::LIGHT),
        };
        let _ = installer.update(Message::Background(pictures));
    }

    /// Sherlock's sharp stills, rendered once from his model (`just mascot`, or
    /// `SHERLOCKOS_MASCOT`) on the Vulkan driver of the machine (lavapipe in the CI); none
    /// without them, and the stage shows the widget's own picture.
    fn stills() -> Option<Vec<(sherlock_3d::Mood, iced::widget::image::Handle)>> {
        static STILLS: OnceLock<Option<Vec<(sherlock_3d::Mood, iced::widget::image::Handle)>>> =
            OnceLock::new();
        STILLS
            .get_or_init(|| {
                let model = sherlock_3d::Model::open(&sherlock_3d::locate::find()?).ok()?;
                installer::system::stills(&Arc::new(model), &app::MOODS, app::still_pixels())
            })
            .clone()
    }

    /// Sherlock whole in every still: nothing of him on the edges of the stage, and a tenth of
    /// its height free above his pompom.
    #[test]
    fn the_stills_keep_a_margin() {
        let Some(model) =
            sherlock_3d::locate::find().and_then(|p| sherlock_3d::Model::open(&p).ok())
        else {
            return;
        };
        let Some(stills) =
            installer::system::render_stills(&Arc::new(model), &app::MOODS, app::still_pixels())
        else {
            return;
        };
        for (mood, width, height, rgba) in stills {
            let alpha = |x: u32, y: u32| rgba[((y * width + x) * 4 + 3) as usize];
            let top = (0..height)
                .find(|&y| (0..width).any(|x| alpha(x, y) > 8))
                .unwrap();
            assert!(
                top >= height / 10,
                "{mood:?}: the top of his cap at row {top} of {height}"
            );
            for x in 0..width {
                assert!(
                    alpha(x, height - 1) <= 8,
                    "{mood:?}: his feet touch the bottom"
                );
            }
            for y in 0..height {
                assert!(
                    alpha(0, y) <= 8 && alpha(width - 1, y) <= 8,
                    "{mood:?}: a side"
                );
            }
        }
    }

    fn installer() -> Installer {
        let mut installer = Installer::new(disks(), 10 * GIB, Link::Offline);
        show_pictures(&mut installer);
        if let Some(stills) = stills() {
            let _ = installer.update(Message::Stills(stills));
        }
        let _ = installer.update(offline_with(wifi()));
        let _ = installer.update(Message::Disk(0));
        let _ = installer.update(Message::Model("Portable Exemple 15_PE15".into()));
        let _ = installer.update(Message::FullName("Alex Martin".into()));
        let _ = installer.update(Message::Password("motdepasse".into()));
        let _ = installer.update(Message::Confirm("motdepasse".into()));
        installer
    }

    fn snapshot(installer: &Installer, size: (f32, f32), name: &str) {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("installer");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{name}.png"));
        let written = dir.join(format!("{name}-tiny-skia.png"));
        let _ = std::fs::remove_file(&written);
        let mut ui = Simulator::with_size(lock::settings(), Size::from(size), installer.view());
        let snapshot = ui.snapshot(&theme::theme()).unwrap();
        assert!(snapshot.matches_image(&path).unwrap());
        assert!(
            std::fs::metadata(&written).unwrap().len() > 10_000,
            "{name}"
        );
    }

    /// Each page as the CI shows it, in both languages and both themes.
    #[test]
    fn screenshots_of_each_page() {
        for (theme_now, theme_name) in
            [(color::Theme::Dark, "dark"), (color::Theme::Light, "light")]
        {
            color::set_active(theme_now);
            for (language, code) in [
                (i18n::Language::French, "fr"),
                (i18n::Language::English, "en"),
            ] {
                i18n::set_thread_language(Some(language));
                let mut installer = installer();
                for page in [
                    Page::Welcome,
                    Page::Keyboard,
                    Page::Network,
                    Page::Modules,
                    Page::Disk,
                    Page::Account,
                    Page::Summary,
                ] {
                    installer.show(page);
                    let name = format!("{page:?}-{code}-{theme_name}").to_lowercase();
                    snapshot(&installer, (1920.0, 1080.0), &name);
                }
                installer.show(Page::Installing);
                let _ = installer.update(Message::Engine(Event::Step {
                    step: Step::WriteSystem,
                    index: 3,
                    count: 12,
                }));
                let _ = installer.update(Message::Engine(Event::Progress {
                    step: Step::WriteSystem,
                    fraction: 0.6,
                }));
                snapshot(
                    &installer,
                    (1920.0, 1080.0),
                    &format!("installing-{code}-{theme_name}"),
                );
                installer.show(Page::Done);
                snapshot(
                    &installer,
                    (1920.0, 1080.0),
                    &format!("done-{code}-{theme_name}"),
                );
            }
        }
        color::set_active(color::Theme::Dark);
        i18n::set_thread_language(None);
    }

    /// Lot S-30d: « Modules » from the network, on a machine with a dedicated card: Office and
    /// Gaming checked, then WPS Office checked with its module, Creation added; the summary lists
    /// them.
    #[test]
    fn the_modules_page_has_its_defaults_and_the_summary_lists_them() {
        use sherlock_ui::modules::Module;
        i18n::set_thread_language(Some(i18n::Language::French));
        let mut installer = installer();
        installer.require_network(true);
        let _ = installer.update(Message::DedicatedCard(true));
        assert_eq!(installer.choices.modules, [Module::Office, Module::Gaming]);
        installer.show(Page::Modules);
        snapshot(&installer, (1920.0, 1080.0), "modules-dedicated-fr-dark");
        let _ = installer.update(Message::Module(Module::Office));
        let _ = installer.update(Message::Wps(true));
        let _ = installer.update(Message::Module(Module::Creation));
        assert_eq!(
            installer.choices.modules,
            [
                Module::Office,
                Module::OfficeWps,
                Module::Gaming,
                Module::Creation
            ]
        );
        snapshot(
            &installer,
            (1366.0, 768.0),
            "modules-chosen-fr-dark-1366x768",
        );
        installer.show(Page::Summary);
        snapshot(&installer, (1920.0, 1080.0), "summary-modules-fr-dark");
        i18n::set_thread_language(None);
    }

    /// Beside Windows: the slider at the advised size, then each refusal of the engine's probe.
    #[test]
    fn beside_windows() {
        use install_engine::probe::{Probe, Windows};
        use install_engine::steps::WindowsState;
        use installer::model::DiskMode;
        i18n::set_thread_language(Some(i18n::Language::French));
        let probe = |state| Probe {
            device: PathBuf::from("/dev/nvme0n1"),
            windows: vec![Windows {
                partition: PathBuf::from("/dev/nvme0n1p3"),
                bytes: 600 * GIB,
                state,
                minimum: (state == WindowsState::Ready).then_some(180 * GIB),
            }],
        };
        let mut installer = installer();
        installer.show(Page::Disk);
        let _ = installer.update(Message::Mode(DiskMode::Beside));
        let _ = installer.update(Message::Probed(Ok(probe(WindowsState::Ready))));
        assert!(installer.choices.windows.is_some());
        assert!(installer.can_go_forward());
        snapshot(&installer, (1920.0, 1080.0), "disk-beside-fr-dark");
        installer.show(Page::Summary);
        snapshot(&installer, (1920.0, 1080.0), "summary-beside-fr-dark");
        for (state, name) in [
            (WindowsState::Hibernated, "hibernated"),
            (WindowsState::BitLocker, "bitlocker"),
            (WindowsState::Unclean, "unclean"),
        ] {
            installer.show(Page::Disk);
            let _ = installer.update(Message::Probed(Ok(probe(state))));
            assert!(installer.choices.windows.is_none());
            // Nothing to choose: « Suivant » does not act.
            assert!(!installer.can_go_forward());
            snapshot(
                &installer,
                (1920.0, 1080.0),
                &format!("disk-beside-{name}-fr-dark"),
            );
        }
        i18n::set_thread_language(None);
    }

    /// The Wi-Fi: a network picked asks its password, a wrong one is said, a short one never
    /// sent, an enterprise network refused; joined, the page goes on; a cable lets it go on too.
    /// With the network required (ADR 0055), « Continuer sans réseau » is gone.
    #[test]
    fn the_wifi_page() {
        i18n::set_thread_language(Some(i18n::Language::French));
        let mut installer = installer();
        installer.show(Page::Network);
        assert!(installer.can_go_forward());
        let networks = wifi().networks;
        let _ = installer.update(Message::Net(Net::Pick(networks[0].clone())));
        assert_eq!(installer.net().picked.as_ref(), Some(&networks[0]));
        let _ = installer.update(Message::Net(Net::Password("court".into())));
        let _ = installer.update(Message::Net(Net::Join));
        assert_eq!(installer.net().problem, Some(JoinProblem::ShortPassword));
        assert_eq!(installer.net().joining, None);
        let _ = installer.update(Message::Net(Net::Password("mauvais-mot".into())));
        let _ = installer.update(Message::Net(Net::Join));
        assert_eq!(installer.net().joining.as_deref(), Some("Box-Exemple"));
        snapshot(&installer, (1920.0, 1080.0), "network-joining-fr-dark");
        let _ = installer.update(Message::Net(Net::Joined(
            Some(networks[0].clone()),
            Ok(Outcome::WrongPassword),
        )));
        assert_eq!(installer.net().problem, Some(JoinProblem::WrongPassword));
        assert!(installer.net().picked.is_some());
        let _ = installer.update(Message::Net(Net::Reveal));
        snapshot(
            &installer,
            (1920.0, 1080.0),
            "network-wrong-password-fr-dark",
        );
        let _ = installer.update(Message::Net(Net::Pick(networks[3].clone())));
        assert_eq!(installer.net().problem, Some(JoinProblem::Enterprise));
        // A hidden network, by its name; polkit saying no is said too.
        let _ = installer.update(Message::Net(Net::Hidden));
        let _ = installer.update(Message::Net(Net::HiddenName("Reseau-Cache".into())));
        snapshot(&installer, (1920.0, 1080.0), "network-hidden-fr-dark");
        let _ = installer.update(Message::Net(Net::Join));
        assert_eq!(installer.net().joining.as_deref(), Some("Reseau-Cache"));
        let _ = installer.update(Message::Net(Net::Joined(
            None,
            Err(Problem::Refused("polkit".into())),
        )));
        assert_eq!(installer.net().problem, Some(JoinProblem::Refused));
        // Joined: the list says so, « Suivant » goes on.
        let mut joined = wifi();
        joined.networks[0].active = true;
        let _ = installer.update(Message::Net(Net::Joined(
            Some(networks[0].clone()),
            Ok(Outcome::Joined),
        )));
        assert_eq!(installer.net().problem, None);
        let _ = installer.update(Message::Net(Net::Read(Ok(NetState {
            link: Link::Wireless,
            wifi: joined,
        }))));
        snapshot(&installer, (1920.0, 1080.0), "network-joined-fr-dark");
        let _ = installer.update(Message::Next);
        assert_eq!(installer.page(), Page::Disk);
        // Back on it: the Wi-Fi page stays reachable to change the network.
        let _ = installer.update(Message::Back);
        assert_eq!(installer.page(), Page::Network);
        // Required: offline, « Suivant » does not act and nothing skips it.
        installer.require_network(true);
        let _ = installer.update(offline_with(wifi()));
        assert!(!installer.can_go_forward());
        let _ = installer.update(Message::Next);
        assert_eq!(installer.page(), Page::Network);
        snapshot(&installer, (1920.0, 1080.0), "network-required-fr-dark");
        // A cable: the page may be left, and is skipped from then on.
        let _ = installer.update(Message::Net(Net::Read(Ok(NetState {
            link: Link::Wired,
            wifi: wifi(),
        }))));
        assert!(installer.can_go_forward());
        let _ = installer.update(Message::Back);
        let _ = installer.update(Message::Next);
        // From the network, « Modules » comes before the disk (lot S-30d).
        assert_eq!(installer.page(), Page::Modules);
        // NetworkManager absent, and no Wi-Fi card: the page says to plug a cable.
        installer.show(Page::Network);
        let _ = installer.update(Message::Net(Net::Read(Err(Problem::Absent("nm".into())))));
        snapshot(
            &installer,
            (1366.0, 768.0),
            "network-unavailable-fr-dark-1366x768",
        );
        i18n::set_thread_language(None);
    }

    /// A small laptop's screen, and a page that refuses to be left.
    #[test]
    fn small_screen_and_problems() {
        i18n::set_thread_language(Some(i18n::Language::French));
        let mut installer = Installer::new(disks(), 10 * GIB, Link::Wired);
        show_pictures(&mut installer);
        if let Some(stills) = stills() {
            let _ = installer.update(Message::Stills(stills));
        }
        installer.show(Page::Account);
        let _ = installer.update(Message::Next);
        assert_eq!(installer.page(), Page::Account);
        snapshot(
            &installer,
            (1366.0, 768.0),
            "account-problem-fr-dark-1366x768",
        );
        // The computer's name proposed, then one that is no host name.
        let _ = installer.update(Message::FullName("Zoé".into()));
        let _ = installer.update(Message::Password("motdepasse".into()));
        let _ = installer.update(Message::Confirm("motdepasse".into()));
        assert_eq!(installer.choices.hostname, "zoe-sherlockos");
        let _ = installer.update(Message::Hostname("PC de Zoé".into()));
        let _ = installer.update(Message::Next);
        assert_eq!(installer.page(), Page::Account);
        snapshot(&installer, (1920.0, 1080.0), "account-bad-hostname-fr-dark");
        installer.show(Page::Disk);
        let _ = installer.update(Message::Disk(0));
        snapshot(&installer, (1366.0, 768.0), "disk-fr-dark-1366x768");
        let _ = installer.update(Message::Engine(Event::Failed {
            step: Step::Partition,
            message: "sfdisk".into(),
        }));
        installer.show(Page::Installing);
        snapshot(&installer, (1366.0, 768.0), "failed-fr-dark-1366x768");
        let _ = installer.update(Message::Engine(Event::RecoveryKey {
            key: "123456-234567-345678-456789-567890-678901-789012-890123".into(),
        }));
        assert!(installer.recovery().is_some());
        installer.show(Page::Done);
        snapshot(
            &installer,
            (1366.0, 768.0),
            "done-recovery-fr-dark-1366x768",
        );
        i18n::set_thread_language(None);
    }
}
