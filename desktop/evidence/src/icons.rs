//! Application icons for the « Ouvrir avec » submenu and the chooser: found as the rest of the
//! session finds them (`icon_theme::session_lookup`: SherlockOS's theme, then the user's, then
//! hicolor and the pixmaps folder, lot UI-13), or at an absolute path, and decoded off the
//! interface thread.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use iced::widget::{image, svg};
use mime_apps::Catalog;

/// Pixel size icons are decoded to: twice the 16 px they are shown at.
const DECODED: u32 = 32;
/// Largest icon file read, and largest icon picture decoded (a theme's icons are 512 at most).
const MAX_ICON_FILE: u64 = 1024 * 1024;
const MAX_ICON_SIDE: u32 = 1024;
const MAX_ICON_ALLOC: u64 = 16 * 1024 * 1024;
/// The size icons are looked up for: 16 px, at scale 2.
const SIZE: u32 = 16;
const SCALE: u32 = 2;

/// An icon ready to draw.
#[derive(Debug, Clone)]
pub enum AppIcon {
    Raster(image::Handle),
    Vector(svg::Handle),
}

/// The lookup of the session, in `data_dirs`, with the theme the user chose in `config_home`.
pub fn lookup(data_dirs: &[PathBuf], config_home: &Path) -> icon_theme::Lookup {
    let theme = icon_theme::user_theme(config_home);
    icon_theme::session_lookup(data_dirs, None, theme.as_deref()).context("Applications")
}

/// The file of an icon name, if one can be found.
pub fn find(name: &str, lookup: &icon_theme::Lookup) -> Option<PathBuf> {
    lookup.find(name, SIZE, SCALE)
}

fn load(path: &Path) -> Option<AppIcon> {
    if path.extension().is_some_and(|e| e == "svg") {
        // Read here, off the interface thread; the 16 px rendering is left to the renderer.
        let bytes = crate::ops::read_small(path, MAX_ICON_FILE).ok()?;
        return Some(AppIcon::Vector(svg::Handle::from_memory(bytes)));
    }
    // An icon is small: its file and its picture are bounded (audit F-8).
    let bytes = crate::ops::read_small(path, MAX_ICON_FILE).ok()?;
    let mut reader = ::image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = ::image::Limits::default();
    limits.max_image_width = Some(MAX_ICON_SIDE);
    limits.max_image_height = Some(MAX_ICON_SIDE);
    limits.max_alloc = Some(MAX_ICON_ALLOC);
    reader.limits(limits);
    let picture = reader.decode().ok()?.thumbnail(DECODED, DECODED).to_rgba8();
    let (width, height) = picture.dimensions();
    Some(AppIcon::Raster(image::Handle::from_rgba(
        width,
        height,
        picture.into_raw(),
    )))
}

/// The icon of every application of the catalog that has one, by desktop id.
pub fn load_all(catalog: &Catalog) -> HashMap<String, AppIcon> {
    let data_dirs: Vec<PathBuf> = catalog.dirs.data().cloned().collect();
    let lookup = lookup(&data_dirs, &catalog.dirs.config_home);
    catalog
        .applications
        .iter()
        .filter_map(|app| {
            let path = find(app.icon.as_deref()?, &lookup)?;
            Some((app.id.clone(), load(&path)?))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;

    #[test]
    fn icons_are_found_in_hicolor_pixmaps_or_by_path() {
        let tmp = TempDir::new("icons");
        let data = tmp.path().join("share");
        let svg_icon = data.join("icons/hicolor/scalable/apps/kate.svg");
        std::fs::create_dir_all(svg_icon.parent().expect("parent")).expect("folder");
        std::fs::write(&svg_icon, "<svg xmlns='http://www.w3.org/2000/svg'/>").expect("write");
        let png = data.join("pixmaps/code.png");
        std::fs::create_dir_all(png.parent().expect("parent")).expect("folder");
        ::image::RgbaImage::new(64, 64).save(&png).expect("png");
        std::fs::write(
            data.join("icons/hicolor/index.theme"),
            "[Icon Theme]\nName=Hicolor\nDirectories=scalable/apps\n\n\
             [scalable/apps]\nSize=128\nMinSize=8\nMaxSize=512\nContext=Applications\n\
             Type=Scalable\n",
        )
        .expect("index");
        // SherlockOS's theme first (lot UI-13): its Evidence wins over hicolor's.
        let ours = data.join("icons/SherlockOS/scalable/apps/kate.svg");
        let dirs = [data.clone()];
        let config = tmp.path().join("config");
        assert_eq!(find("kate", &lookup(&dirs, &config)), Some(svg_icon));
        std::fs::create_dir_all(ours.parent().expect("parent")).expect("folder");
        std::fs::write(&ours, "<svg xmlns='http://www.w3.org/2000/svg'/>").expect("write");
        std::fs::write(
            data.join("icons/SherlockOS/index.theme"),
            icon_theme::sherlockos::index_theme(),
        )
        .expect("index");
        let lookup = lookup(&dirs, &config);
        assert_eq!(find("kate", &lookup), Some(ours));
        assert_eq!(find("code", &lookup), Some(png.clone()));
        assert_eq!(find(&png.to_string_lossy(), &lookup), Some(png.clone()));
        assert_eq!(find("absent", &lookup), None);
        assert!(matches!(load(&png), Some(AppIcon::Raster(_))));
    }
}
