//! Application icons for the « Ouvrir avec » submenu and the chooser: found as the rest of the
//! session finds them (`icon_theme::session_lookup`: SherlockOS's theme, then hicolor, then the
//! user's theme, then the pixmaps folder, lots UI-13 and E-20), or at an absolute path, and
//! decoded off the interface thread.
//!
//! The icons of the file types (lot E-16) come from SherlockOS's theme alone (lot E-20): the
//! first of the names the MIME database gives (`MimeDb::icon_names`: the closest type first,
//! down to its generic family) that the theme has, else its `unknown`; never another theme's. A
//! `.desktop` file shows its application's icon. The folders take SherlockOS's own icon
//! (`folder`, `user-home`, `folder-documents`…), else their drawing (`sherlock_ui::folder`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use iced::widget::{image, svg};
use mime_apps::Catalog;
use sherlock_ui::folder::Folder;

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
    load_at(path, DECODED)
}

/// Pixel size a type icon given as a picture is decoded to: the largest it is shown at, in the
/// gallery, at scale 2 would be 320; 160 keeps it sharp enough and small in memory.
const TYPE_DECODED: u32 = 160;
/// Size and scale the theme is asked for: a scalable icon wins when there is one.
const TYPE_LOOKUP: (u32, u32) = (64, 2);
/// Largest `.desktop` file read for its `Icon` key.
const MAX_DESKTOP_FILE: u64 = 64 * 1024;

/// Finds the icons of the file types in SherlockOS's theme.
#[derive(Debug)]
pub struct TypeIcons {
    /// SherlockOS's theme alone, for the types and the folders (lot E-20).
    mime_types: icon_theme::Lookup,
    places: icon_theme::Lookup,
    /// SherlockOS's theme, hicolor, then the user's, for the applications of the `.desktop`
    /// files.
    applications: icon_theme::Lookup,
    /// Each picture decoded once: the types that share an icon (`unknown`, `text-x-generic`)
    /// share its handle, which the renderer then uploads once.
    decoded: Mutex<HashMap<PathBuf, Option<AppIcon>>>,
}

impl TypeIcons {
    /// Looks in `data_dirs` and `home/.icons`; theme `theme` (the user's) only for the
    /// applications.
    pub fn new(data_dirs: &[PathBuf], home: Option<&Path>, theme: Option<&str>) -> Self {
        let ours = icon_theme::sherlockos::lookup(data_dirs, home);
        Self {
            mime_types: ours.clone().context("MimeTypes"),
            places: ours.context("Places"),
            applications: icon_theme::session_lookup(data_dirs, home, theme)
                .context("Applications"),
            decoded: Mutex::default(),
        }
    }

    /// SherlockOS's own picture of `folder`, if its theme has one: the drawing otherwise.
    pub fn folder(&self, folder: Folder) -> Option<(PathBuf, AppIcon)> {
        let (size, scale) = TYPE_LOOKUP;
        let found = self.places.find(folder.theme_name(), size, scale)?;
        let icon = self.decode(&found)?;
        Some((found, icon))
    }

    /// The picture of `path`, decoded the first time it is asked for.
    fn decode(&self, path: &Path) -> Option<AppIcon> {
        let mut decoded = self.decoded.lock().unwrap_or_else(PoisonError::into_inner);
        decoded
            .entry(path.to_path_buf())
            .or_insert_with(|| load_at(path, TYPE_DECODED))
            .clone()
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
            None => {
                let names = db.icon_names(key);
                let names = names.iter().map(String::as_str);
                icon_theme::sherlockos::find_first(&self.mime_types, names, size, scale)
            }
        };
        let found = found?;
        let icon = self.decode(&found)?;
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

    /// Lot E-20: with Adwaita and breeze installed, and named by an index of SherlockOS's written
    /// before, a type SherlockOS's theme lacks takes the generic icon of its family there, else
    /// its `unknown`; the application of a `.desktop` file keeps its icon of hicolor, else the
    /// user's theme's (breeze).
    #[test]
    fn a_type_takes_sherlockos_generic_icon_never_adwaitas_or_breezes() {
        let tmp = TempDir::new("generic-icons");
        let data = tmp.path().join("share");
        let svg = "<svg xmlns='http://www.w3.org/2000/svg'/>";
        let write = |path: &str, text: &str| {
            let path = data.join("icons").join(path);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
            std::fs::write(path, text).expect("write");
        };
        let index = icon_theme::sherlockos::index_theme()
            .replace("Inherits=hicolor", "Inherits=Adwaita,breeze,hicolor");
        write("SherlockOS/index.theme", &index);
        for name in ["text-x-generic", "package-x-generic", "unknown"] {
            write(&format!("SherlockOS/scalable/mimetypes/{name}.svg"), svg);
        }
        let scalable = "Directories=scalable/mimetypes,scalable/apps\n\
             [scalable/mimetypes]\nSize=64\nMinSize=8\nMaxSize=512\nType=Scalable\nContext=MimeTypes\n\
             [scalable/apps]\nSize=64\nMinSize=8\nMaxSize=512\nType=Scalable\nContext=Applications\n";
        for other in ["Adwaita", "breeze"] {
            write(
                &format!("{other}/index.theme"),
                &format!("[Icon Theme]\nInherits=hicolor\n{scalable}"),
            );
            for name in [
                "text-x-python",
                "application-x-rar",
                "application-x-blender",
            ] {
                write(&format!("{other}/scalable/mimetypes/{name}.svg"), svg);
            }
            write(
                &format!("{other}/scalable/apps/utilities-terminal.svg"),
                svg,
            );
        }
        write("hicolor/index.theme", &format!("[Icon Theme]\n{scalable}"));
        write("hicolor/scalable/apps/blender.svg", svg);
        let mut db = mime_apps::MimeDb::default();
        db.add_subclasses("text/x-python text/plain\n");
        db.add_generic_icons("application/x-rar:package-x-generic\n");
        let finder = TypeIcons::new(std::slice::from_ref(&data), None, Some("breeze"));
        let ours = data.join("icons/SherlockOS/scalable/mimetypes");
        for (key, icon) in [
            ("text/x-python", "text-x-generic"),
            ("application/x-rar", "package-x-generic"),
            ("application/x-blender", "unknown"),
        ] {
            let (found, _) = finder.icon(key, &db).expect("an icon");
            assert_eq!(found, ours.join(format!("{icon}.svg")), "{key}");
        }
        let (blender, _) = finder.icon("app:blender", &db).expect("hicolor's");
        assert_eq!(
            blender,
            data.join("icons/hicolor/scalable/apps/blender.svg")
        );
        let (terminal, _) = finder
            .icon("app:utilities-terminal", &db)
            .expect("breeze's");
        assert_eq!(
            terminal,
            data.join("icons/breeze/scalable/apps/utilities-terminal.svg")
        );
    }
}
