//! What one frame of the installer costs, measured without a screen, as the window draws in
//! software (tiny-skia, what the key falls back to without a usable graphics chip): for each
//! page, the view built and laid out (what each frame of a page's slide redoes), and the whole
//! frame drawn at 1920 × 1080 over the blurred wallpaper. The times are printed (`--nocapture`);
//! the bounds asserted are far above them, to catch a page that becomes heavy, not to time the
//! machine of the CI.

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    use iced::{Size, mouse};
    use iced_test::core::renderer::Headless;
    use iced_test::renderer::Renderer;
    use iced_test::runtime::UserInterface;
    use iced_test::runtime::user_interface::Cache;
    use install_engine::disks::{Disk, Kind, Partition};
    use installer::app::{Installer, Message};
    use installer::model::Page;
    use sherlock_ui::{i18n, theme};

    const GIB: u64 = 1 << 30;
    const SIZE: Size = Size::new(1920.0, 1080.0);
    const RUNS: usize = 12;

    fn installer() -> Installer {
        let part = |path: &str, bytes, kind| Partition {
            path: PathBuf::from(path),
            bytes,
            fstype: Some("ntfs".into()),
            label: None,
            kind,
        };
        let disks = vec![Disk {
            path: PathBuf::from("/dev/nvme0n1"),
            model: "SSD NVMe".into(),
            bytes: 1000 * GIB,
            removable: false,
            partitions: vec![
                part("/dev/nvme0n1p1", GIB / 10, Kind::Efi),
                part("/dev/nvme0n1p3", 600 * GIB, Kind::Windows),
            ],
        }];
        let mut installer = Installer::new(disks, 10 * GIB, installer::model::Link::Offline);
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/lock");
        let blurred = |name| lock::background::blurred(&assets.join(name)).unwrap();
        let _ = installer.update(Message::Background(lock::background::Pictures {
            dark: blurred(lock::background::DARK),
            light: blurred(lock::background::LIGHT),
        }));
        let _ = installer.update(Message::Disk(0));
        let _ = installer.update(Message::FullName("Alex Martin".into()));
        installer
    }

    fn median(mut times: Vec<Duration>) -> Duration {
        times.sort();
        times[times.len() / 2]
    }

    /// « Installer » shows the installation at once: the password is hashed off the
    /// interface's thread, and a hash that fails stops there, said on the page.
    #[test]
    fn the_install_button_answers_at_once() {
        let mut installer = installer();
        installer.show(Page::Summary);
        let start = Instant::now();
        let _ = installer.update(Message::Install);
        assert!(start.elapsed() < Duration::from_millis(50));
        assert_eq!(installer.page(), Page::Installing);
        assert!(installer.progress().failed.is_none());
        let _ = installer.update(Message::Hashed(Err("openssl".into())));
        assert_eq!(installer.progress().failed.as_deref(), Some("openssl"));
    }

    #[test]
    fn a_frame_of_each_page() {
        i18n::set_thread_language(Some(i18n::Language::French));
        // The fonts, loaded once for the process.
        let _ = iced_test::Simulator::<'_, Message, iced::Theme, Renderer>::with_size(
            lock::settings(),
            Size::new(10.0, 10.0),
            iced::widget::Space::new(),
        );
        let mut renderer = iced::futures::executor::block_on(Renderer::new(
            sherlock_ui::typography::UI,
            iced::Pixels(sherlock_ui::typography::UI_SIZE),
            Some("tiny-skia"),
        ))
        .unwrap();
        let theme = theme::theme();
        let style = iced::advanced::renderer::Style {
            text_color: theme.palette().text,
        };
        let mut installer = installer();
        for page in [
            Page::Welcome,
            Page::Keyboard,
            Page::Network,
            Page::Modules,
            Page::Disk,
            Page::Account,
            Page::Summary,
            Page::Done,
        ] {
            installer.show(page);
            let mut cache = Cache::default();
            let (mut layouts, mut frames) = (Vec::new(), Vec::new());
            for _ in 0..RUNS {
                let start = Instant::now();
                let mut ui = UserInterface::build(installer.view(), SIZE, cache, &mut renderer);
                layouts.push(start.elapsed());
                ui.draw(&mut renderer, &theme, &style, mouse::Cursor::Unavailable);
                let _ = renderer.screenshot(
                    Size::new(SIZE.width as u32, SIZE.height as u32),
                    1.0,
                    iced::Color::BLACK,
                );
                frames.push(start.elapsed());
                cache = ui.into_cache();
            }
            let (layout, frame) = (median(layouts), median(frames));
            eprintln!("{page:?}: view and layout {layout:.2?}, whole frame {frame:.2?}");
            assert!(layout < Duration::from_millis(250), "{page:?}: {layout:?}");
            assert!(frame < Duration::from_secs(3), "{page:?}: {frame:?}");
        }
        i18n::set_thread_language(None);
    }
}
