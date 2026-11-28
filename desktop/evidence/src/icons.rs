//! Application icons for the « Ouvrir avec » submenu and the chooser: found in the hicolor
//! theme, the pixmaps folder or at an absolute path, and decoded off the interface thread.
//! Other icon themes (Breeze…) are not searched: most applications also install a hicolor
//! icon.
//!
//! The icons of the file types (lot E-16) come from the icon theme chosen, through the shared
//! `icon-theme` crate: the names the MIME database gives (`MimeDb::icon_names`), the closest
//! type first, down to its generic family; a `.desktop` file shows its application's icon.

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
/// hicolor sizes to look in, the closest to what is shown first.
const SIZES: [&str; 8] = [
    "scalable", "32x32", "48x48", "24x24", "64x64", "16x16", "128x128", "256x256",
];

/// An icon ready to draw.
#[derive(Debug, Clone)]
pub enum AppIcon {
    Raster(image::Handle),
    Vector(svg::Handle),
}

/// The file of an icon name, if one can be found.
pub fn find(name: &str, data_dirs: &[PathBuf]) -> Option<PathBuf> {
    let direct = Path::new(name);
    if direct.is_absolute() {
        return direct.is_file().then(|| direct.to_path_buf());
    }
    for dir in data_dirs {
        for size in SIZES {
            for extension in ["svg", "png"] {
                let path = dir.join(format!("icons/hicolor/{size}/apps/{name}.{extension}"));
                if path.is_file() {
                    return Some(path);
                }
            }
        }
        for extension in ["svg", "png"] {
            let path = dir.join(format!("pixmaps/{name}.{extension}"));
            if path.is_file() {
                return Some(path);
            }
        }
    }
    None
}

fn load(path: &Path) -> Option<AppIcon> {
    load_at(path, DECODED)
}

/// Pixel size a type icon given as a picture is decoded to: the largest it is shown at, in the
/// gallery, at scale 2 would be 320; 160 keeps it sharp enough and small in memory.
const TYPE_DECODED: u32 = 160;
/// Size and scale the theme is asked for: a scalable icon wins when there is one.
const TYPE_LOOKUP: (u32, u32) = (64, 2);
/// Largest `.desktop` file read for its `Icon` key.
const MAX_DESKTOP_FILE: u64 = 64 * 1024;

/// Finds the icons of the file types in the icon theme chosen.
#[derive(Debug, Clone)]
pub struct TypeIcons {
    mime_types: icon_theme::Lookup,
    applications: icon_theme::Lookup,
}

impl TypeIcons {
    /// Looks in `data_dirs` and `home/.icons`, theme `theme` first, then `hicolor`.
    pub fn new(data_dirs: &[PathBuf], home: Option<&Path>, theme: Option<&str>) -> Self {
        let lookup = icon_theme::Lookup::new(data_dirs, home, theme);
        Self {
            mime_types: lookup.clone().context("MimeTypes"),
            applications: lookup.context("Applications"),
        }
    }

    /// What the icon of `path`, of type `mime`, depends on: the type, or for a `.desktop` file
    /// the icon of its application (`app:<name>`).
    pub fn key(path: &Path, mime: &str) -> String {
        if mime == "application/x-desktop"
            && let Some(name) = desktop_icon(path)
        {
            return format!("app:{name}");
        }
        mime.to_owned()
    }

    /// The icon for `key`, as `key` gives it: its file, and decoded.
    pub fn icon(&self, key: &str, db: &mime_apps::MimeDb) -> Option<(PathBuf, AppIcon)> {
        let (size, scale) = TYPE_LOOKUP;
        let found = match key.strip_prefix("app:") {
            Some(name) => self.applications.find(name, size, scale),
            None => db
                .icon_names(key)
                .iter()
                .find_map(|name| self.mime_types.find(name, size, scale)),
        };
        let found = found?;
        let icon = load_at(&found, TYPE_DECODED)?;
        Some((found, icon))
    }
}

/// The `Icon` key of a `.desktop` file's `[Desktop Entry]`.
fn desktop_icon(path: &Path) -> Option<String> {
    let text = crate::ops::read_small_text(path, MAX_DESKTOP_FILE)?;
    let mut in_entry = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
        } else if in_entry && let Some(value) = line.strip_prefix("Icon=") {
            let value = value.trim();
            return (!value.is_empty()).then(|| value.to_owned());
        }
    }
    None
}

fn load_at(path: &Path, decoded: u32) -> Option<AppIcon> {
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
    let picture = reader.decode().ok()?.thumbnail(decoded, decoded).to_rgba8();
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
    catalog
        .applications
        .iter()
        .filter_map(|app| {
            let path = find(app.icon.as_deref()?, &data_dirs)?;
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
        let dirs = [data];
        assert_eq!(find("kate", &dirs), Some(svg_icon));
        assert_eq!(find("code", &dirs), Some(png.clone()));
        assert_eq!(find(&png.to_string_lossy(), &[]), Some(png.clone()));
        assert_eq!(find("absent", &dirs), None);
        assert!(matches!(load(&png), Some(AppIcon::Raster(_))));
    }
}
