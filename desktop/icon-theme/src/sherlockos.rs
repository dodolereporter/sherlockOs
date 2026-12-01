//! SherlockOS's own icon theme (lot UI-13): made by `just icons` in `target/icons/sherlockos/`
//! (lot UI-13d: not committed),
//! installed as `<data dir>/icons/SherlockOS`. Its PNG files are made by `icon-sizes` (feature
//! `render`) from one picture per icon, `assets/icons/source/<name>.png` at 1024 pixels on a
//! transparent ground, with `<name>.svg` beside it when there is one; `index_theme` writes its
//! index. See "SherlockOS's theme" in `docs/icon-theme.md`.

use std::path::{Path, PathBuf};

use crate::Lookup;

/// The theme's folder under `<data dir>/icons`, and its name for the lookups.
pub const THEME: &str = "SherlockOS";

/// The themes it inherits, as other programs read its `index.theme`: `hicolor` alone, which the
/// specification puts last in every chain (lot E-20). Adwaita's or breeze's icons are not
/// SherlockOS's: an icon it lacks takes the generic icon of its family in the theme itself
/// (`find_first`), and the session's programs never follow `Inherits` anyway (`lookup`,
/// `session_lookup`), so that an index installed before still names no other theme for them.
pub const INHERITS: [&str; 1] = ["hicolor"];

/// The icon of a file of an unknown type, the last one tried (`find_first`).
pub const UNKNOWN: &str = "unknown";

/// The lookup of what the desktop draws itself (lot E-20): the file types, the places (folders,
/// drives, the trash), the actions and the states, in SherlockOS's theme alone. An application's
/// icon is looked up with `session_lookup` instead.
pub fn lookup(data_dirs: &[PathBuf], home: Option<&Path>) -> Lookup {
    Lookup::only(data_dirs, home, THEME)
}

/// The first of `names` the theme has, in order (a type's own icon, then those of the types it
/// derives from, then its generic family: `text-x-generic`, `package-x-generic`…), else
/// `unknown`.
pub fn find_first<'a>(
    lookup: &Lookup,
    names: impl IntoIterator<Item = &'a str>,
    size: u32,
    scale: u32,
) -> Option<PathBuf> {
    names
        .into_iter()
        .chain([UNKNOWN])
        .find_map(|name| lookup.find(name, size, scale))
}

/// The sizes of its fixed folders, each at scale 1 and 2.
pub const SIZES: [u32; 8] = [16, 24, 32, 48, 64, 128, 256, 512];

/// The scales of fixed size `size`: 1 and 2, but 512 at scale 1 only. At scale 2 it would be
/// the source itself, 1024 pixels, some 27 MB for the theme, and nothing shows an icon that big
/// (lot UI-13b): the `scalable` picture, or the 512 one, answers.
pub fn scales(size: u32) -> &'static [u32] {
    if size >= 512 { &[1] } else { &[1, 2] }
}

/// Up to this size (at scale 1 or 2, in pixels), a reduced picture is sharpened.
pub const SHARPEN_UP_TO: u32 = 64;

/// A context of the theme: its folder, its `Context` value, and the icons expected in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Context {
    pub folder: &'static str,
    pub name: &'static str,
    pub icons: &'static [&'static str],
}

/// What the theme is to hold, by context. A name without its picture yet falls back to the
/// generic icon of its family (`find_first`), or for an application to `hicolor`.
pub const CONTEXTS: [Context; 4] = [
    Context {
        folder: "apps",
        name: "Applications",
        icons: &[
            "evidence",
            "control-room",
            "terminal",
            "sherlock",
            "lab",
            "games",
            "installer",
            "inquiry",
            // The Sherlock application (lot A-28), its tile from the author's sixth lot (E-20d).
            "sherlock-app",
            // The Applications view of the dock.
            "view-app-grid",
            // The pages of Control Room, as macOS's Settings draws them.
            "cr-network",
            "cr-bluetooth",
            "cr-sound",
            "cr-displays",
            "cr-appearance",
            "cr-keyboard",
            "cr-touchpad",
            "cr-lock",
            "cr-accessibility",
            "cr-clipboard",
            "cr-default-apps",
            "cr-sherlock",
            "cr-updates",
            "cr-power",
            "cr-notifications",
            "cr-users",
            "cr-privacy",
            "cr-graphics",
            "cr-gaming",
        ],
    },
    Context {
        folder: "places",
        name: "Places",
        icons: &[
            "folder",
            "user-home",
            "user-desktop",
            "folder-documents",
            "folder-download",
            "folder-pictures",
            "folder-music",
            "folder-videos",
            "folder-remote",
            "folder-publicshare",
            "folder-templates",
            "folder-games",
            "folder-development",
            "network-server",
            "drive-harddisk",
            "drive-harddisk-system",
            "drive-removable-media",
            "drive-removable-media-usb",
            "media-flash",
            "media-optical",
            "user-trash",
            "user-trash-full",
        ],
    },
    Context {
        folder: "mimetypes",
        name: "MimeTypes",
        icons: &[
            "application-pdf",
            "image-x-generic",
            "text-x-generic",
            "x-office-document",
            "x-office-spreadsheet",
            "x-office-presentation",
            "audio-x-generic",
            "video-x-generic",
            "package-x-generic",
            "text-x-script",
            "application-x-executable",
            "application-vnd.debian.binary-package",
            "application-x-cd-image",
            "font-x-generic",
            "text-html",
            "text-x-dockerfile",
            "text-markdown",
            "application-json",
            "image-svg+xml",
            "application-x-appimage",
            "text-calendar",
            "application-x-sqlite3",
            "unknown",
            // The developer's files (lot UI-13e), drawn by the author: their shared-mime-info
            // names, or SherlockOS's own for the types it lacks (`mime_apps::mime`).
            "application-pgp-keys",
            "application-sql",
            "application-toml",
            "application-wasm",
            "application-x-ipynb+json",
            "application-x-java",
            "application-x-java-archive",
            "application-x-pem-file",
            "application-x-php",
            "application-x-ruby",
            "application-x-shellscript",
            "application-x-typescript",
            "application-x-yaml",
            "application-xml",
            "text-css",
            "text-csv",
            "text-javascript",
            "text-jsx",
            "text-rust",
            "text-tsx",
            "text-x-c++src",
            "text-x-chdr",
            "text-x-cmake",
            "text-x-csharp",
            "text-x-csrc",
            "text-x-dotenv",
            "text-x-gitignore",
            "text-x-go",
            "text-x-gradle",
            "text-x-java",
            "text-x-kotlin",
            "text-x-lock",
            "text-x-log",
            "text-x-makefile",
            "text-x-maven+xml",
            "text-x-patch",
            "text-x-python",
            "text-x-scss",
            "text-x-svelte",
            "text-x-vue",
            // The author's fifth lot (lot E-20b): common files that fell on `unknown` or on a
            // blank sheet, each with its badge.
            "application-x-qemu-disk",
            "application-x-bittorrent",
            "application-pgp-encrypted",
            "x-office-address-book",
            "message-rfc822",
            "application-epub+zip",
        ],
    },
    // The picture of an account without one, at the login screen; filed under `status`, as
    // Adwaita does.
    Context {
        folder: "status",
        name: "Status",
        icons: &["avatar-default"],
    },
];

/// Other names of some icons (lot UI-13e): the aliases shared-mime-info gives their types, and
/// the types it names otherwise (`text/x-python3` beside `text/x-python`, `.iso` files). The theme holds each
/// as a link to the icon's own picture, in the same folders: `(alias, icon)`.
pub const ALIASES: [(&str, &str); 39] = [
    ("text-x-python3", "text-x-python"),
    ("application-javascript", "text-javascript"),
    ("application-x-javascript", "text-javascript"),
    ("text-x-c", "text-x-csrc"),
    ("text-x-c++hdr", "text-x-chdr"),
    ("text-x-java-source", "text-x-java"),
    ("application-yaml", "application-x-yaml"),
    ("text-yaml", "application-x-yaml"),
    ("text-x-yaml", "application-x-yaml"),
    ("application-java-archive", "application-x-java-archive"),
    ("application-x-jar", "application-x-java-archive"),
    ("application-java", "application-x-java"),
    ("application-x-java-class", "application-x-java"),
    ("application-java-byte-code", "application-x-java"),
    ("application-java-vm", "application-x-java"),
    ("application-x-java-vm", "application-x-java"),
    ("text-x-sh", "application-x-shellscript"),
    ("text-x-sql", "application-sql"),
    ("text-xml", "application-xml"),
    ("text-x-csv", "text-csv"),
    ("text-x-comma-separated-values", "text-csv"),
    ("text-x-diff", "text-x-patch"),
    ("application-x-x509-ca-cert", "application-x-pem-file"),
    ("application-x-pem-key", "application-pgp-keys"),
    ("application-pkcs8", "application-pgp-keys"),
    // shared-mime-info 2.4 names an `.iso` `application/vnd.efi.iso`, which derives from no
    // CD image: without it, the image showed `unknown` (lot E-20).
    ("application-vnd.efi.iso", "application-x-cd-image"),
    // Lot E-20b. The disks of the other virtual machines and macOS's disk images take QEMU's
    // disk, under shared-mime-info's names and their aliases.
    ("application-x-virtualbox-vmdk", "application-x-qemu-disk"),
    ("application-x-vmdk-disk", "application-x-qemu-disk"),
    ("application-x-virtualbox-vdi", "application-x-qemu-disk"),
    ("application-x-vdi-disk", "application-x-qemu-disk"),
    ("application-x-virtualbox-vhd", "application-x-qemu-disk"),
    ("application-x-vhd-disk", "application-x-qemu-disk"),
    ("application-x-virtualbox-vhdx", "application-x-qemu-disk"),
    ("application-x-vhdx-disk", "application-x-qemu-disk"),
    ("application-x-apple-diskimage", "application-x-qemu-disk"),
    ("application-pgp", "application-pgp-encrypted"),
    // A contact card is `text/vcard`, whose own name comes before its generic icon: without
    // these, it showed the blank sheet of `text/plain`.
    ("text-vcard", "x-office-address-book"),
    ("text-x-vcard", "x-office-address-book"),
    ("text-directory", "x-office-address-book"),
];

/// The context icon `name` belongs to, if the theme expects it.
pub fn context_of(name: &str) -> Option<&'static Context> {
    CONTEXTS.iter().find(|c| c.icons.contains(&name))
}

/// The shape of an icon, which sets its optical size on the grid of the theme (lot UI-13b): the
/// sources are drawn edge to edge, and each family is brought back to the room the icons of
/// macOS give it on a canvas of 1024, so that they look the same size side by side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// A rounded square: the applications, the pages of Control Room.
    Squircle,
    /// A folder, the places that are folders.
    Folder,
    /// A sheet: the file types.
    Document,
    /// An object alone: the drives, the media, the server, the trash.
    Object,
    /// A round picture: the default avatar.
    Avatar,
}

impl Family {
    /// The box its drawing fits in, width then height, on a canvas of `SOURCE_SIDE`.
    pub fn room(self) -> (u32, u32) {
        match self {
            Self::Squircle => (824, 824),
            Self::Folder => (880, 880),
            Self::Document => (720, 880),
            Self::Object => (820, 820),
            Self::Avatar => (900, 900),
        }
    }
}

/// Side of a source picture, and of the canvas its drawing is placed on.
pub const SOURCE_SIDE: u32 = 1024;

/// The family of icon `name`.
pub fn family(name: &str) -> Family {
    let folder = name.starts_with("folder") || matches!(name, "user-home" | "user-desktop");
    let object = name.starts_with("drive-")
        || name.starts_with("media-")
        || name.starts_with("user-trash")
        || name == "network-server";
    match context_of(name).map(|c| c.folder) {
        _ if name == "avatar-default" => Family::Avatar,
        _ if folder => Family::Folder,
        _ if object => Family::Object,
        Some("mimetypes") => Family::Document,
        _ => Family::Squircle,
    }
}

/// Where a drawing of `width` by `height` goes on the canvas to fill `family`'s room, its
/// proportions kept, centred: left, top, width, height.
pub fn placement(family: Family, width: u32, height: u32) -> (u32, u32, u32, u32) {
    let (room_w, room_h) = family.room();
    let scale = f64::min(
        f64::from(room_w) / f64::from(width.max(1)),
        f64::from(room_h) / f64::from(height.max(1)),
    );
    let w = (f64::from(width) * scale).round() as u32;
    let h = (f64::from(height) * scale).round() as u32;
    ((SOURCE_SIDE - w) / 2, (SOURCE_SIDE - h) / 2, w, h)
}

/// The folder of a fixed size: `48x48`, or `48x48@2` at scale 2.
pub fn size_folder(size: u32, scale: u32) -> String {
    match scale {
        1 => format!("{size}x{size}"),
        _ => format!("{size}x{size}@{scale}"),
    }
}

/// The theme's `index.theme`: every fixed size at scale 1 and 2, and `scalable`, for each
/// context.
pub fn index_theme() -> String {
    let mut folders = Vec::new();
    let mut groups = String::new();
    for context in &CONTEXTS {
        for size in SIZES {
            for &scale in scales(size) {
                let folder = format!("{}/{}", size_folder(size, scale), context.folder);
                groups.push_str(&format!(
                    "\n[{folder}]\nSize={size}\nScale={scale}\nContext={}\nType=Fixed\n",
                    context.name
                ));
                folders.push(folder);
            }
        }
        let folder = format!("scalable/{}", context.folder);
        groups.push_str(&format!(
            "\n[{folder}]\nSize=128\nMinSize=8\nMaxSize=1024\nContext={}\nType=Scalable\n",
            context.name
        ));
        folders.push(folder);
    }
    format!(
        "[Icon Theme]\nName={THEME}\nComment=Icons of SherlockOS\nInherits={}\nDirectories={}\n{groups}",
        INHERITS.join(","),
        folders.join(",")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_family_has_its_room_and_a_drawing_is_centred_in_it() {
        assert_eq!(family("evidence"), Family::Squircle);
        assert_eq!(family("cr-network"), Family::Squircle);
        assert_eq!(family("folder-music"), Family::Folder);
        assert_eq!(family("user-home"), Family::Folder);
        assert_eq!(family("user-trash-full"), Family::Object);
        assert_eq!(family("media-optical"), Family::Object);
        assert_eq!(family("application-pdf"), Family::Document);
        assert_eq!(family("avatar-default"), Family::Avatar);
        // Edge to edge: brought back to 824, in the middle.
        assert_eq!(
            placement(Family::Squircle, 1024, 1024),
            (100, 100, 824, 824)
        );
        // A sheet taller than wide: its height fills the room.
        let (x, y, w, h) = placement(Family::Document, 800, 1000);
        assert_eq!((h, w), (880, 704));
        assert_eq!((x, y), ((1024 - 704) / 2, (1024 - 880) / 2));
    }

    #[test]
    fn every_name_has_one_context_and_the_index_lists_every_folder() {
        let mut seen = std::collections::HashSet::new();
        for context in &CONTEXTS {
            for name in context.icons {
                assert!(seen.insert(*name), "{name} twice");
                assert_eq!(context_of(name), Some(context));
            }
        }
        assert_eq!(context_of("nothing"), None);
        let index = index_theme();
        assert!(index.contains("[48x48@2/places]\nSize=48\nScale=2\nContext=Places"));
        assert!(index.contains("Inherits=hicolor\n"));
        let directories = index
            .lines()
            .find_map(|l| l.strip_prefix("Directories="))
            .unwrap_or_default();
        assert_eq!(
            directories.split(',').count(),
            CONTEXTS.len() * (SIZES.len() * 2 - 1 + 1)
        );
    }
}
