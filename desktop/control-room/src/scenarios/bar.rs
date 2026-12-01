//! « Barre » (lot D-26s): the date, the seconds and the battery's percentage written in
//! `[Bar]` of `bar.conf`, where the bar reads them, the icons kept in the bar left as they were.
//! Captures: `bar-<size>-<theme>`, `bar-en-wide-light`.

use dock_config::bar::BarConfig;

use super::*;

#[test]
fn the_bar_page_writes_what_the_bar_shows_beside_its_icons() {
    let (_tmp, mut app) = bench_with("bar", &[("bar/bar.conf", "[Tray]\nPinned=vpn;discord\n")]);
    let _ = app.update(Message::Go(Page::Bar));
    assert_eq!(app.settings.bar, BarConfig::default());
    for change in [
        Change::BarDate(false),
        Change::BarSeconds(true),
        Change::BarPercent(false),
    ] {
        let _ = app.update(Message::Set(change));
    }
    app.finish_writes();
    let text = fs::read_to_string(&app.paths.bar).expect("bar.conf");
    assert!(text.starts_with("[Tray]\nPinned=vpn;discord\n"), "{text}");
    assert_eq!(
        BarConfig::parse(&text).0,
        BarConfig {
            show_date: false,
            show_seconds: true,
            battery_percent: false,
        }
    );
    // Back as it was: only the keys that change are written.
    let _ = app.update(Message::Set(Change::BarDate(true)));
    app.finish_writes();
    let text = fs::read_to_string(&app.paths.bar).expect("bar.conf");
    assert!(text.contains("ShowDate=true\nShowSeconds=true\nBatteryPercent=false\n"));
    assert_eq!(
        crate::search::search("secondes")[0].setting,
        Setting::BarSeconds
    );
    assert_eq!(Page::from_id("bar"), Some(Page::Bar));

    for (which, theme_name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let _theme = in_theme(which);
        app.settle();
        for &(size, size_name) in &SIZES {
            if which == Theme::Light && size_name == "narrow" {
                continue;
            }
            let path = capture(&app, &format!("bar-{size_name}-{theme_name}"), size);
            assert!(path.exists(), "{}", path.display());
        }
    }
    use sherlock_ui::i18n::{Language, set_thread_language};
    let _theme = in_theme(Theme::Light);
    set_thread_language(Some(Language::English));
    capture(&app, "bar-en-wide-light", SIZES[0].0);
    set_thread_language(None);
}
