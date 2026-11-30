//! A measure of the icons of the file types (lot E-20), on the headless bench, with the themes
//! of a real session. `EVIDENCE_ICON_BENCH` names a data folder holding `mime/` and `icons/`
//! (SherlockOS, Adwaita, breeze, hicolor); the user's theme is breeze, as Plasma writes it in
//! GTK's settings. `EVIDENCE_ICON_BENCH_OUT`, when set, receives a capture of a folder of common
//! and rare types, or of the files `EVIDENCE_ICON_BENCH_NAMES` names (comma-separated, lot
//! E-20b). Ignored by default:
//! `EVIDENCE_ICON_BENCH=… cargo test -p evidence --lib icon_bench -- --ignored --nocapture`.

use std::borrow::Cow;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use iced::{Pixels, Settings};
use iced_test::simulator;
use sherlock_ui::color::Theme;
use sherlock_ui::{theme, typography};

use crate::app::{App, Config, Location, Message, ViewMode};
use crate::places;
use crate::scenarios::drain;
use crate::testing::TempDir;

/// Extensions of a varied folder: common types, then rarer ones.
const EXTENSIONS: [&str; 80] = [
    "txt", "md", "pdf", "png", "jpg", "gif", "webp", "svg", "mp3", "flac", "ogg", "wav", "mp4",
    "mkv", "webm", "mov", "zip", "tar", "gz", "xz", "zst", "7z", "deb", "iso", "AppImage", "sh",
    "py", "rs", "c", "h", "cpp", "go", "java", "kt", "js", "ts", "css", "html", "xml", "json",
    "yaml", "toml", "ini", "log", "csv", "sql", "sqlite", "odt", "ods", "odp", "docx", "xlsx",
    "pptx", "rtf", "epub", "ttf", "otf", "woff2", "ics", "vcf", "eml", "patch", "lock", "pem",
    "torrent", "blend", "psd", "xcf", "stl", "wasm", "class", "jar", "apk", "msi", "qcow2", "lua",
    "rb", "php", "tex", "srt",
];

fn session(tmp: &TempDir, data: &Path, start: PathBuf) -> App {
    let config_home = tmp.path().join("config");
    fs::create_dir_all(config_home.join("gtk-3.0")).expect("config");
    fs::write(
        config_home.join("gtk-3.0/settings.ini"),
        "[Settings]\ngtk-icon-theme-name=breeze\n",
    )
    .expect("settings");
    let config = Config {
        home: tmp.path().to_path_buf(),
        start,
        start_trash: false,
        favorites: places::favorites(tmp.path(), None),
        faces: places::faces(tmp.path(), None),
        trash: None,
        measure: None,
        maximized: false,
        devices: None,
        watch_devices: false,
        xdg: Some(mime_apps::Dirs {
            config_home,
            config_dirs: Vec::new(),
            data_home: data.to_path_buf(),
            data_dirs: Vec::new(),
        }),
        desktops: Vec::new(),
        locales: Vec::new(),
        thumbnails: None,
    };
    let (mut app, task) = App::new(config);
    drain(&mut app, task);
    app
}

/// Where each icon shown comes from: the theme's folder name, `none` without one.
fn origins(app: &App) -> Vec<(String, usize)> {
    let mut counts: std::collections::BTreeMap<String, usize> = Default::default();
    for entry in &app.entries {
        let theme = app.type_icons.found(entry).map_or_else(
            || String::from("none"),
            |(path, _)| {
                path.iter()
                    .skip_while(|c| *c != "icons")
                    .nth(1)
                    .map_or_else(|| String::from("other"), |c| c.to_string_lossy().into())
            },
        );
        *counts.entry(theme).or_default() += 1;
    }
    counts.into_iter().collect()
}

#[test]
#[ignore = "a measure: needs EVIDENCE_ICON_BENCH"]
fn measure_type_icons() {
    let Some(data) = std::env::var_os("EVIDENCE_ICON_BENCH").map(PathBuf::from) else {
        return;
    };
    for count in [200, 2000] {
        let tmp = TempDir::new("icon-bench");
        let folder = tmp.path().join("dossier");
        fs::create_dir_all(&folder).expect("folder");
        for i in 0..count {
            let ext = EXTENSIONS[i % EXTENSIONS.len()];
            fs::write(folder.join(format!("fichier-{i:04}.{ext}")), "").expect("file");
        }
        let started = Instant::now();
        let mut app = session(&tmp, &data, tmp.path().to_path_buf());
        let opened = started.elapsed();
        let shown = Instant::now();
        let task = app.update(Message::Go(Location::Folder(folder)));
        drain(&mut app, task);
        let shown = shown.elapsed();
        println!(
            "{count} files: window {opened:?}, folder with its icons {shown:?}, {:?}",
            origins(&app)
        );
    }
    let Some(out) = std::env::var_os("EVIDENCE_ICON_BENCH_OUT").map(PathBuf::from) else {
        return;
    };
    let _theme = crate::testing::in_theme(Theme::Dark);
    let tmp = TempDir::new("icon-bench-capture");
    let folder = tmp.path().join("dossier");
    fs::create_dir_all(&folder).expect("folder");
    let names: Vec<String> = match std::env::var("EVIDENCE_ICON_BENCH_NAMES") {
        Ok(names) => names.split(',').map(String::from).collect(),
        Err(_) => EXTENSIONS
            .iter()
            .step_by(2)
            .map(|ext| format!("fichier.{ext}"))
            .collect(),
    };
    for name in names {
        fs::write(folder.join(name), "").expect("file");
    }
    let mut app = session(&tmp, &data, folder);
    let task = app.update(Message::SetView(ViewMode::Icons));
    drain(&mut app, task);
    app.settle();
    let settings = Settings {
        fonts: typography::FONTS.map(Cow::Borrowed).to_vec(),
        default_font: typography::UI,
        default_text_size: Pixels(typography::UI_SIZE),
        ..Settings::default()
    };
    let mut ui = simulator::Simulator::with_size(settings, (1366.0, 768.0), app.view());
    let snapshot = ui.snapshot(&theme::window_theme()).expect("capture");
    fs::create_dir_all(&out).expect("output");
    let _ = snapshot.matches_image(out.join("evidence-types.png"));
    println!("capture in {}, {:?}", out.display(), origins(&app));
}
