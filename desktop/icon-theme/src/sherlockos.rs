//! SherlockOS's own icon theme (lot UI-13): `assets/icons/sherlockos/` in the repository,
//! installed as `<data dir>/icons/SherlockOS`. Its PNG files are made by `icon-sizes` (feature
//! `render`) from one picture per icon, `assets/icons/source/<name>.png` at 1024 pixels on a
//! transparent ground, with `<name>.svg` beside it when there is one; `index_theme` writes its
//! index. See "SherlockOS's theme" in `docs/icon-theme.md`.

/// The theme's folder under `<data dir>/icons`, and its name for the lookups.
pub const THEME: &str = "SherlockOS";

/// The themes it inherits, in order, as other programs read its `index.theme`: the usual
/// installed themes (one not installed is skipped), then `hicolor`. The session's own programs
/// put the user's chosen theme right after it instead (`session_lookup`).
pub const INHERITS: [&str; 3] = ["Adwaita", "breeze", "hicolor"];

/// The sizes of its fixed folders, each at scale 1 and 2.
pub const SIZES: [u32; 8] = [16, 24, 32, 48, 64, 128, 256, 512];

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
/// themes after it.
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
            "unknown",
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

/// The context icon `name` belongs to, if the theme expects it.
pub fn context_of(name: &str) -> Option<&'static Context> {
    CONTEXTS.iter().find(|c| c.icons.contains(&name))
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
            for scale in [1, 2] {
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
        assert!(index.contains("Inherits=Adwaita,breeze,hicolor"));
        let directories = index
            .lines()
            .find_map(|l| l.strip_prefix("Directories="))
            .unwrap_or_default();
        assert_eq!(
            directories.split(',').count(),
            CONTEXTS.len() * (SIZES.len() * 2 + 1)
        );
    }
}
