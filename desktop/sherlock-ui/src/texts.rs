//! Interface texts and their formatting: dates, sizes, item counts. The shared formats are
//! translated (`locales/<lang>/common.ftl`, ADR 0047); the modules below are moved to the
//! translations program by program, and stay in French until then. Programs write no
//! interface text in their code: they take it from here. The `evidence` module holds the texts
//! of Evidence, the file manager; the launcher and Sherlock will reuse them to talk about files.

/// A local date and time, already converted by the program (time zone included).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime {
    pub year: i32,
    /// From 1 to 12.
    pub month: u8,
    /// From 1 to 31.
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl LocalTime {
    /// Days elapsed since 1 January 1970, to compare two calendar dates (Howard Hinnant's
    /// "days from civil" algorithm).
    pub fn days(self) -> i64 {
        let month = i64::from(self.month);
        let year = i64::from(self.year) - i64::from(month <= 2);
        let era = year.div_euclid(400);
        let year_of_era = year - era * 400;
        let day_of_year =
            (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(self.day) - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        era * 146_097 + day_of_era - 719_468
    }
}

/// Abbreviated month, in the interface's language: « nov. », "Nov".
fn month(when: LocalTime) -> String {
    crate::t!("common-month-short", month = when.month.clamp(1, 12))
}

/// Short date of a listing: « aujourd'hui, 21:40 », « hier, 18:02 », « 22 nov. », « 3 mars 2025 »
/// for another year; the clock as the region writes it (`i18n::Region`, lot I-01).
pub fn short_date(when: LocalTime, now: LocalTime) -> String {
    let time = crate::i18n::Region::current().clock(when.hour, when.minute);
    match now.days() - when.days() {
        0 => crate::t!("common-today-at", time = time),
        1 => crate::t!("common-yesterday-at", time = time),
        _ if when.year == now.year => {
            crate::t!("common-date-this-year", day = when.day, month = month(when))
        }
        _ => crate::t!(
            "common-date-other-year",
            day = when.day,
            month = month(when),
            year = when.year
        ),
    }
}

/// Full date: « 22 nov. 2026, 18:02 ».
pub fn full_date(when: LocalTime) -> String {
    let time = crate::i18n::Region::current().clock(when.hour, when.minute);
    crate::t!(
        "common-date-full",
        day = when.day,
        month = month(when),
        year = when.year,
        time = time
    )
}

/// Size of a file: « 816 octets », « 48 Ko », « 1,5 Mo ». A kilo is a thousand, as disk
/// datasheets write it; the decimal separator is the region's.
pub fn size(bytes: u64) -> String {
    const KILO: u64 = 1000;
    const MEGA: u64 = KILO * KILO;
    const GIGA: u64 = MEGA * KILO;
    let region = crate::i18n::Region::current();
    let decimal = |unit: u64| {
        let tenths = (bytes * 10 + unit / 2) / unit;
        let digits = usize::from(!tenths.is_multiple_of(10));
        region.number(tenths as f64 / 10.0, digits)
    };
    match bytes {
        b if b < KILO => crate::t!("common-size-bytes", count = b),
        b if b < MEGA => crate::t!(
            "common-size-kilo",
            size = region.number(((b + KILO / 2) / KILO) as f64, 0)
        ),
        b if b < GIGA => crate::t!("common-size-mega", size = decimal(MEGA)),
        _ => crate::t!("common-size-giga", size = decimal(GIGA)),
    }
}

/// Content of a folder: « vide », « 1 élément », « 6 éléments ».
pub fn items(count: usize) -> String {
    crate::t!("common-items", count = count)
}

/// Texts of Evidence, the file manager.
pub mod evidence {
    use crate::i18n::Tr;

    /// Name of the application, in its title bar.
    pub const APP_NAME: Tr = Tr("evidence-app-name");

    /// The tags (lot E-18): their section, and the colours' names until the user changes them.
    pub const TAGS: Tr = Tr("evidence-tags");
    pub const TAG_NAMES: [Tr; 7] = [
        Tr("evidence-tag-rouge"),
        Tr("evidence-tag-orange"),
        Tr("evidence-tag-jaune"),
        Tr("evidence-tag-vert"),
        Tr("evidence-tag-bleu"),
        Tr("evidence-tag-violet"),
        Tr("evidence-tag-gris"),
    ];

    /// Files that kept their tags as they were.
    pub fn tags_refused(n: usize) -> String {
        crate::t!("evidence-tags-refused", count = n)
    }

    // Sidebar places.
    pub const FAVORITES: Tr = Tr("evidence-favorites");
    pub const SYSTEM: Tr = Tr("evidence-system");
    pub const HOME: Tr = Tr("evidence-home");
    pub const DESKTOP: Tr = Tr("evidence-desktop");
    pub const DOCUMENTS: Tr = Tr("evidence-documents");
    pub const DOWNLOADS: Tr = Tr("evidence-downloads");
    pub const PICTURES: Tr = Tr("evidence-pictures");
    pub const MUSIC: Tr = Tr("evidence-music");
    pub const VIDEOS: Tr = Tr("evidence-videos");
    pub const PROJECTS: Tr = Tr("evidence-projects");
    pub const TRASH: Tr = Tr("evidence-trash");
    /// Devices: disks, keys, cards.
    pub const DEVICES: Tr = Tr("evidence-devices");
    /// The file servers of the local network (lot E-07).
    pub const NETWORK: Tr = Tr("evidence-network");
    pub const NETWORK_NO_GIO: Tr = Tr("evidence-network-no-gio");
    pub const NETWORK_CREDENTIALS: Tr = Tr("evidence-network-credentials");
    pub const NETWORK_TIMEOUT: Tr = Tr("evidence-network-timeout");
    pub const NETWORK_NO_FOLDER: Tr = Tr("evidence-network-no-folder");
    pub fn network_failed(why: &str) -> String {
        crate::t!("evidence-network-failed", why = why)
    }
    pub fn connecting(server: &str) -> String {
        crate::t!("evidence-connecting", server = server)
    }
    pub const DISCONNECTED: Tr = Tr("evidence-disconnected");
    /// The sheet that asks a server's name and password (lot E-07b).
    pub fn login_title(server: &str) -> String {
        crate::t!("evidence-login-title", server = server)
    }
    pub const LOGIN_USER: Tr = Tr("evidence-login-user");
    pub const LOGIN_DOMAIN: Tr = Tr("evidence-login-domain");
    pub const LOGIN_PASSWORD: Tr = Tr("evidence-login-password");
    pub const LOGIN_REMEMBER: Tr = Tr("evidence-login-remember");
    pub const LOGIN_CONNECT: Tr = Tr("evidence-login-connect");
    /// The search's tokens (lot E-15): their names, their choices, where it looks.
    pub const FILTER_KIND: Tr = Tr("evidence-filter-kind");
    pub const FILTER_TAG: Tr = Tr("evidence-filter-tag");
    pub const FILTER_DATE: Tr = Tr("evidence-filter-date");
    pub const FILTER_SIZE: Tr = Tr("evidence-filter-size");
    pub const FILTER_ANY: Tr = Tr("evidence-filter-any");
    pub const FILTER_IMAGES: Tr = Tr("evidence-filter-images");
    pub const FILTER_DOCUMENTS: Tr = Tr("evidence-filter-documents");
    pub const FILTER_VIDEOS: Tr = Tr("evidence-filter-videos");
    pub const FILTER_AUDIO: Tr = Tr("evidence-filter-audio");
    pub const FILTER_ARCHIVES: Tr = Tr("evidence-filter-archives");
    pub const FILTER_FOLDERS: Tr = Tr("evidence-filter-folders");
    pub const FILTER_TODAY: Tr = Tr("evidence-filter-today");
    pub const FILTER_WEEK: Tr = Tr("evidence-filter-week");
    pub const FILTER_MONTH: Tr = Tr("evidence-filter-month");
    pub const FILTER_YEAR: Tr = Tr("evidence-filter-year");
    pub const FILTER_SMALL: Tr = Tr("evidence-filter-small");
    pub const FILTER_MEDIUM: Tr = Tr("evidence-filter-medium");
    pub const FILTER_LARGE: Tr = Tr("evidence-filter-large");
    pub const SCOPE_FOLDER: Tr = Tr("evidence-scope-folder");
    pub const SCOPE_SUBFOLDERS: Tr = Tr("evidence-scope-subfolders");
    pub const FILTER_CLEAR: Tr = Tr("evidence-filter-clear");
    /// The « Présentation » menu (lot E-15b): the list's groups.
    pub const PRESENTATION: Tr = Tr("evidence-presentation");
    pub const GROUP_BY: Tr = Tr("evidence-group-by");
    pub const GROUP_NONE: Tr = Tr("evidence-group-none");
    pub const GROUP_OTHER: Tr = Tr("evidence-group-other");
    pub const GROUP_YESTERDAY: Tr = Tr("evidence-group-yesterday");
    pub const GROUP_OLDER: Tr = Tr("evidence-group-older");
    /// A token and what it keeps: « Type : Images, Vidéos ».
    pub fn token(name: &str, chosen: &str) -> String {
        crate::t!("evidence-token", name = name, chosen = chosen)
    }
    /// On a server of the « Réseau » section: choose the name and the password, even when
    /// the guest gets in (lot Q-56).
    pub const LOGIN_AS: Tr = Tr("evidence-login-as");
    pub const SYSTEM_DISK: Tr = Tr("evidence-system-disk");
    pub const MOUNT: Tr = Tr("evidence-mount");
    pub const UNMOUNT: Tr = Tr("evidence-unmount");
    pub const EJECT: Tr = Tr("evidence-eject");
    pub const LOCKED: Tr = Tr("evidence-locked");
    pub const EJECTED: Tr = Tr("evidence-ejected");
    pub const UNMOUNTED: Tr = Tr("evidence-unmounted");
    pub fn free_space(size: &str) -> String {
        crate::t!("evidence-free-space", size = size)
    }
    /// Name of a volume without a label: « SanDisk Cruzer de 16 Go ».
    pub fn model_of(model: &str, size: &str) -> String {
        crate::t!("evidence-model-of", model = model, size = size)
    }
    /// Name of a volume without label nor model: « Volume de 64 Go ».
    pub fn volume_of(size: &str) -> String {
        crate::t!("evidence-volume-of", size = size)
    }
    pub const DEVICE_BUSY: Tr = Tr("evidence-device-busy");
    pub const DEVICE_NOT_ALLOWED: Tr = Tr("evidence-device-not-allowed");
    pub const DEVICE_LOCKED: Tr = Tr("evidence-device-locked");
    pub const DEVICE_UNAVAILABLE: Tr = Tr("evidence-device-unavailable");
    pub const DEVICE_FAILED: Tr = Tr("evidence-device-failed");
    /// Name of the root folder in the breadcrumb.
    pub const ROOT: Tr = Tr("evidence-root");
    /// Folded breadcrumb segments.
    pub const FOLDED: Tr = Tr("evidence-folded");

    // Toolbar.
    pub const BACK: Tr = Tr("evidence-back");
    pub const FORWARD: Tr = Tr("evidence-forward");
    /// The close button of a tab (lot D-27b).
    pub const CLOSE_TAB: Tr = Tr("evidence-close-tab");
    /// The path bar in text mode, and the « Aller au dossier » sheet (lot E-04).
    pub const PATH_PLACEHOLDER: Tr = Tr("evidence-path-placeholder");
    pub const GO_TO_FOLDER: Tr = Tr("evidence-go-to-folder");
    pub const GO_TO_FOLDER_MENU: Tr = Tr("evidence-go-to-folder-menu");
    pub const EDIT_PATH: Tr = Tr("evidence-edit-path");
    pub const GO: Tr = Tr("evidence-go");
    pub const RECENT_FOLDERS: Tr = Tr("evidence-recent-folders");
    pub const SEARCH: Tr = Tr("evidence-search");
    /// A file whose name hides what it is (lot E-06): « malgré son nom en .pdf, ce fichier est
    /// un programme ».
    pub fn disguised(extension: &str, real: &str) -> String {
        crate::t!("evidence-disguised", extension = extension, real = real)
    }
    pub const REAL_PROGRAM: Tr = Tr("evidence-real-program");
    pub const REAL_PNG: Tr = Tr("evidence-real-png");
    pub const REAL_JPEG: Tr = Tr("evidence-real-jpeg");
    pub const REAL_GIF: Tr = Tr("evidence-real-gif");
    pub const REAL_PDF: Tr = Tr("evidence-real-pdf");
    pub const REAL_ZIP: Tr = Tr("evidence-real-zip");
    /// Opening a program or a launcher that no application opens (lot E-06).
    pub const IS_PROGRAM: Tr = Tr("evidence-is-program");
    /// A rename to a name with a control character (a line feed, an escape).
    pub const CONTROL_IN_NAME: Tr = Tr("evidence-control-in-name");
    pub const PATH_NOT_FOUND: Tr = Tr("evidence-path-not-found");
    pub const PATH_DENIED: Tr = Tr("evidence-path-denied");
    pub fn search_placeholder(folder: &str) -> String {
        crate::t!("evidence-search-placeholder", folder = folder)
    }
    pub fn branch(name: &str) -> String {
        crate::t!("evidence-branch", name = name)
    }

    // Window buttons.
    pub const MINIMIZE: Tr = Tr("evidence-minimize");
    pub const MAXIMIZE: Tr = Tr("evidence-maximize");
    pub const CLOSE: Tr = Tr("evidence-close");

    // Listing headers.
    pub const COLUMN_NAME: Tr = Tr("evidence-column-name");
    pub const COLUMN_MODIFIED: Tr = Tr("evidence-column-modified");
    pub const COLUMN_SIZE: Tr = Tr("evidence-column-size");
    pub const COLUMN_KIND: Tr = Tr("evidence-column-kind");
    pub const COLUMN_GIT: Tr = Tr("evidence-column-git");
    pub const COLUMN_DELETED: Tr = Tr("evidence-column-deleted");
    pub const COLUMN_ORIGIN: Tr = Tr("evidence-column-origin");

    // Git status of a file.
    pub const GIT_MODIFIED: Tr = Tr("evidence-git-modified");
    pub const GIT_NEW: Tr = Tr("evidence-git-new");
    pub const GIT_IGNORED: Tr = Tr("evidence-git-ignored");

    // File kinds.
    pub const KIND_FOLDER: Tr = Tr("evidence-kind-folder");
    pub const KIND_LINK: Tr = Tr("evidence-kind-link");
    /// Named pipe, socket or device: never opened by the file manager.
    pub const KIND_SPECIAL: Tr = Tr("evidence-kind-special");
    pub const KIND_FILE: Tr = Tr("evidence-kind-file");
    /// Kind of a file from its exact name, checked before the extension.
    pub const KINDS_BY_NAME: [(&str, Tr); 7] = [
        ("Dockerfile", Tr("evidence-kind-dockerfile")),
        ("Cargo.lock", Tr("evidence-kind-verrou-cargo")),
        ("justfile", Tr("evidence-kind-recettes-just")),
        ("Makefile", Tr("evidence-kind-recettes-make")),
        ("LICENSE", Tr("evidence-kind-licence")),
        (".gitignore", Tr("evidence-kind-exclusions-git")),
        (".editorconfig", Tr("evidence-kind-reglages-dediteur")),
    ];
    /// Kind of a file from its lowercase extension.
    pub const KINDS_BY_EXTENSION: [(&str, Tr); 38] = [
        ("txt", Tr("evidence-kind-texte")),
        ("md", Tr("evidence-kind-markdown")),
        ("toml", Tr("evidence-kind-toml")),
        ("json", Tr("evidence-kind-json")),
        ("yml", Tr("evidence-kind-yaml")),
        ("yaml", Tr("evidence-kind-yaml")),
        ("xml", Tr("evidence-kind-xml")),
        ("csv", Tr("evidence-kind-tableau-csv")),
        ("log", Tr("evidence-kind-journal")),
        ("conf", Tr("evidence-kind-configuration")),
        ("ini", Tr("evidence-kind-configuration")),
        ("rs", Tr("evidence-kind-rust")),
        ("py", Tr("evidence-kind-python")),
        ("sh", Tr("evidence-kind-script-shell")),
        ("js", Tr("evidence-kind-javascript")),
        ("ts", Tr("evidence-kind-typescript")),
        ("tsx", Tr("evidence-kind-typescript")),
        ("jsx", Tr("evidence-kind-javascript")),
        ("html", Tr("evidence-kind-html")),
        ("css", Tr("evidence-kind-css")),
        ("java", Tr("evidence-kind-java")),
        ("c", Tr("evidence-kind-c")),
        ("h", Tr("evidence-kind-en-tete-c")),
        ("cpp", Tr("evidence-kind-cpp")),
        ("go", Tr("evidence-kind-go")),
        ("sql", Tr("evidence-kind-sql")),
        ("png", Tr("evidence-kind-image-png")),
        ("jpg", Tr("evidence-kind-image-jpeg")),
        ("jpeg", Tr("evidence-kind-image-jpeg")),
        ("gif", Tr("evidence-kind-image-gif")),
        ("webp", Tr("evidence-kind-image-webp")),
        ("svg", Tr("evidence-kind-image-svg")),
        ("pdf", Tr("evidence-kind-pdf")),
        ("zip", Tr("evidence-kind-archive")),
        ("gz", Tr("evidence-kind-archive")),
        ("mp4", Tr("evidence-kind-video")),
        ("mp3", Tr("evidence-kind-son")),
        ("ttf", Tr("evidence-kind-police")),
    ];
    /// Kind of a file with an unknown extension: « Fichier XYZ ».
    pub fn kind_from_extension(extension: &str) -> String {
        crate::t!(
            "evidence-kind-from-extension",
            extension = extension.to_uppercase()
        )
    }

    // Right-click menu and shortcuts.
    pub const OPEN: Tr = Tr("evidence-open");
    pub const OPEN_WITH: Tr = Tr("evidence-open-with");
    /// The submenu « Demander à Sherlock » and its entries (lot A-32).
    pub const ASK_SHERLOCK: Tr = Tr("evidence-ask-sherlock");
    pub const ASK_EXPLAIN: Tr = Tr("evidence-ask-explain");
    pub const ASK_SUMMARIZE: Tr = Tr("evidence-ask-summarize");
    pub const ASK_TIDY: Tr = Tr("evidence-ask-tidy");
    pub const ASK_RENAME: Tr = Tr("evidence-ask-rename");
    pub const ASK_CONVERT: Tr = Tr("evidence-ask-convert");
    pub const ASK_DUPLICATES: Tr = Tr("evidence-ask-duplicates");
    pub const DEFAULT_APP: Tr = Tr("evidence-default-app");
    pub const TERMINAL_HERE: Tr = Tr("evidence-terminal-here");
    pub const OTHER_APP: Tr = Tr("evidence-other-app");
    /// In the « Ouvrir avec » submenu: the switch that makes the chosen application the default.
    pub const ALWAYS_SHORT: Tr = Tr("evidence-always-short");
    /// The same switch in the chooser of every application.
    pub const ALWAYS: Tr = Tr("evidence-always");
    pub const CHOOSER_TITLE: Tr = Tr("evidence-chooser-title");
    pub const CHOOSER_SEARCH: Tr = Tr("evidence-chooser-search");
    pub const CHOOSER_EMPTY: Tr = Tr("evidence-chooser-empty");
    pub const DEFAULT_NOT_SAVED: Tr = Tr("evidence-default-not-saved");
    pub const RENAME: Tr = Tr("evidence-rename");
    pub const DUPLICATE: Tr = Tr("evidence-duplicate");
    pub const COPY_PATH: Tr = Tr("evidence-copy-path");
    pub const COPY: Tr = Tr("evidence-copy");
    pub const CUT: Tr = Tr("evidence-cut");
    pub const PASTE: Tr = Tr("evidence-paste");
    pub const NEW_FOLDER: Tr = Tr("evidence-new-folder");
    pub const SHOW_HIDDEN: Tr = Tr("evidence-show-hidden");
    pub const MOVE_TO_TRASH: Tr = Tr("evidence-move-to-trash");
    pub const RESTORE: Tr = Tr("evidence-restore");
    pub const EMPTY_TRASH: Tr = Tr("evidence-empty-trash");
    pub const KEY_OPEN: Tr = Tr("evidence-key-open");
    pub const KEY_RENAME: Tr = Tr("evidence-key-rename");
    pub const KEY_DUPLICATE: Tr = Tr("evidence-key-duplicate");
    pub const KEY_COPY_PATH: Tr = Tr("evidence-key-copy-path");
    pub const KEY_COPY: Tr = Tr("evidence-key-copy");
    pub const KEY_CUT: Tr = Tr("evidence-key-cut");
    pub const KEY_PASTE: Tr = Tr("evidence-key-paste");
    pub const KEY_NEW_FOLDER: Tr = Tr("evidence-key-new-folder");
    pub const KEY_HIDDEN: Tr = Tr("evidence-key-hidden");
    pub const KEY_TRASH: Tr = Tr("evidence-key-trash");

    // Menus in the bar (lot D-36c).
    pub const MENU_FILE: Tr = Tr("evidence-menu-file");
    pub const MENU_EDIT: Tr = Tr("evidence-menu-edit");
    pub const MENU_VIEW: Tr = Tr("evidence-menu-view");
    pub const MENU_GO: Tr = Tr("evidence-menu-go");
    pub const MENU_WINDOW: Tr = Tr("evidence-menu-window");
    pub const PARENT_FOLDER: Tr = Tr("evidence-parent-folder");
    pub const SHOW_PREVIEW: Tr = Tr("evidence-show-preview");
    /// The toolbar button that shows or hides the preview (lot E-08).
    pub const PREVIEW_BUTTON: Tr = Tr("evidence-preview-button");
    pub const REFRESH: Tr = Tr("evidence-refresh");
    pub const SELECT_ALL: Tr = Tr("evidence-select-all");
    pub const CLOSE_WINDOW: Tr = Tr("evidence-close-window");

    // Names given by the application.
    /// Name of a new folder, then « Nouveau dossier 2 »…
    pub fn new_folder_name(n: usize) -> String {
        match n {
            0 | 1 => NEW_FOLDER.get().to_owned(),
            n => crate::t!("evidence-new-folder-numbered", n = n),
        }
    }
    /// What a copy adds to its name: « (copie) », « (copie 2) »… Kept apart so that names
    /// that are not UTF-8 can be built from their raw bytes.
    pub fn copy_suffix(n: usize) -> String {
        // A space, then the words: Fluent keeps no space at the start of a message.
        format!(" {}", crate::t!("evidence-copy-suffix", n = n))
    }
    /// Name of a copy when the name is taken: « notes (copie).txt », « notes (copie 2).txt ».
    pub fn copy_name(stem: &str, n: usize, extension: Option<&str>) -> String {
        let suffix = copy_suffix(n);
        match extension {
            Some(extension) => format!("{stem}{suffix}.{extension}"),
            None => format!("{stem}{suffix}"),
        }
    }

    // Status bar.
    pub fn status(count: usize, selected: usize) -> String {
        let items = if count == 0 {
            crate::t!("evidence-status-empty")
        } else {
            super::items(count)
        };
        match selected {
            0 => items,
            n => crate::t!("evidence-status-selected", items = items, count = n),
        }
    }
    pub const HINT: Tr = Tr("evidence-hint");
    pub fn copying(count: usize) -> String {
        crate::t!("evidence-copying", items = super::items(count))
    }
    pub fn moving(count: usize) -> String {
        crate::t!("evidence-moving", items = super::items(count))
    }
    pub fn trashed(count: usize) -> String {
        crate::t!("evidence-trashed", count = count)
    }
    pub fn restored(count: usize) -> String {
        crate::t!("evidence-restored", count = count)
    }
    /// A copy that left special files (sockets, devices) aside.
    pub fn done_skipping(skipped: usize) -> String {
        crate::t!("evidence-done-skipping", count = skipped)
    }
    pub const DONE: Tr = Tr("evidence-done");
    /// Undo and redo (lot E-10).
    pub const UNDO: Tr = Tr("evidence-undo");
    pub const REDO: Tr = Tr("evidence-redo");
    pub const UNDONE: Tr = Tr("evidence-undone");
    pub const REDONE: Tr = Tr("evidence-redone");
    pub const NOTHING_TO_UNDO: Tr = Tr("evidence-nothing-to-undo");
    /// Copies and moves: stopped, and the question on taken names (lot E-11).
    pub const STOPPED: Tr = Tr("evidence-stopped");
    pub const STOP: Tr = Tr("evidence-stop");
    pub fn taken_question(count: usize, first: &str) -> String {
        match count {
            1 => already_exists(first),
            n => crate::t!("evidence-taken-many", first = first, others = n - 1),
        }
    }
    pub const TAKEN_DETAIL: Tr = Tr("evidence-taken-detail");
    pub const REPLACE: Tr = Tr("evidence-replace");
    pub const KEEP_BOTH: Tr = Tr("evidence-keep-both");
    pub const SKIP: Tr = Tr("evidence-skip");
    pub const PATH_COPIED: Tr = Tr("evidence-path-copied");
    pub const TRASH_EMPTIED: Tr = Tr("evidence-trash-emptied");

    // Confirmation before emptying the trash.
    pub const EMPTY_TRASH_QUESTION: Tr = Tr("evidence-empty-trash-question");
    pub fn empty_trash_detail(count: usize) -> String {
        crate::t!("evidence-empty-trash-detail", count = count)
    }
    pub const CANCEL: Tr = Tr("evidence-cancel");
    pub const CONFIRM_EMPTY: Tr = Tr("evidence-confirm-empty");

    // Empty content.
    pub const EMPTY_FOLDER: Tr = Tr("evidence-empty-folder");
    pub const EMPTY_TRASH_VIEW: Tr = Tr("evidence-empty-trash-view");
    pub const NO_MATCH: Tr = Tr("evidence-no-match");

    // Preview.
    pub fn in_git(size: &str, state: &str) -> String {
        crate::t!("evidence-in-git", size = size, state = state)
    }
    pub const NO_PREVIEW: Tr = Tr("evidence-no-preview");
    pub const NOTHING_SELECTED: Tr = Tr("evidence-nothing-selected");
    pub const LOCATION: Tr = Tr("evidence-location");

    // Errors, said simply.
    pub fn already_exists(name: &str) -> String {
        crate::t!("evidence-already-exists", name = name)
    }
    pub const INVALID_NAME: Tr = Tr("evidence-invalid-name");
    pub const INTO_ITSELF: Tr = Tr("evidence-into-itself");
    pub const NOT_ALLOWED: Tr = Tr("evidence-not-allowed");
    pub const NOT_FOUND: Tr = Tr("evidence-not-found");
    pub const DISK_FULL: Tr = Tr("evidence-disk-full");
    pub const OTHER_DISK: Tr = Tr("evidence-other-disk");
    pub const NOT_IN_TRASH: Tr = Tr("evidence-not-in-trash");
    pub const CANNOT_OPEN: Tr = Tr("evidence-cannot-open");
    pub const UNREADABLE: Tr = Tr("evidence-unreadable");
    pub fn system_error(detail: &str) -> String {
        crate::t!("evidence-system-error", detail = detail)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(year: i32, month: u8, day: u8, hour: u8, minute: u8) -> LocalTime {
        LocalTime {
            year,
            month,
            day,
            hour,
            minute,
            second: 0,
        }
    }

    #[test]
    fn days_are_counted_from_1970() {
        assert_eq!(at(1970, 1, 1, 0, 0).days(), 0);
        assert_eq!(at(2000, 3, 1, 0, 0).days(), 11_017);
        assert_eq!(
            at(2026, 1, 1, 0, 0).days() - at(2025, 12, 31, 0, 0).days(),
            1
        );
    }

    #[test]
    fn short_date_follows_the_mockups() {
        let now = at(2026, 11, 24, 21, 46);
        assert_eq!(
            short_date(at(2026, 11, 24, 21, 40), now),
            "aujourd'hui, 21:40"
        );
        assert_eq!(short_date(at(2026, 11, 23, 18, 2), now), "hier, 18:02");
        assert_eq!(short_date(at(2026, 11, 22, 9, 0), now), "22 nov.");
        assert_eq!(short_date(at(2025, 3, 3, 9, 0), now), "3 mars 2025");
        // Yesterday, even across two years.
        assert_eq!(
            short_date(at(2025, 12, 31, 23, 59), at(2026, 1, 1, 0, 1)),
            "hier, 23:59"
        );
    }

    #[test]
    fn sizes_are_in_octets_ko_mo_go() {
        assert_eq!(size(0), "0 octet");
        assert_eq!(size(816), "816 octets");
        assert_eq!(size(1_000), "1 Ko");
        assert_eq!(size(48_400), "48 Ko");
        assert_eq!(size(1_500_000), "1,5 Mo");
        assert_eq!(size(2_000_000_000), "2 Go");
    }

    #[test]
    fn copy_names_keep_the_extension() {
        assert_eq!(
            evidence::copy_name("notes", 1, Some("txt")),
            "notes (copie).txt"
        );
        assert_eq!(evidence::copy_name("src", 3, None), "src (copie 3)");
        assert_eq!(evidence::new_folder_name(2), "Nouveau dossier 2");
        assert_eq!(evidence::status(10, 1), "10 éléments, 1 sélectionné");
    }
}

/// What Sherlock's watchers say (lot A-22): a notification each, and the request its action
/// « Sherlock peut s'en occuper » writes in Sherlock's panel.
pub mod alerts {
    /// The application named in the notifications.
    pub const APP: &str = "Sherlock";
    /// The action of every alert.
    pub const TAKE_CARE: &str = "Sherlock peut s'en occuper";

    pub const DISK_TITLE: &str = "Ton disque est presque plein";
    /// `free` and `total` already formatted (`texts::size`).
    pub fn disk_body(place: &str, free: &str, total: &str) -> String {
        format!("Il reste {free} sur {total} ({place}).")
    }
    pub fn disk_request(place: &str) -> String {
        format!(
            "Mon disque est presque plein ({place}) : regarde ce qui prend de la place et \
             propose-moi quoi faire."
        )
    }

    /// What « Expliquer » writes in Sherlock's panel for an error (lot A-32, `sherlock.ftl`).
    pub fn disk_explain(place: &str) -> String {
        crate::t!("sherlock-alert-disk-explain", place = place)
    }
    pub fn unit_explain(unit: &str) -> String {
        crate::t!("sherlock-alert-unit-explain", unit = unit)
    }

    pub const UNIT_TITLE: &str = "Un service est en panne";
    pub fn unit_body(unit: &str) -> String {
        format!("{unit} s'est arrêté sur une erreur.")
    }
    pub fn unit_request(unit: &str) -> String {
        format!(
            "Le service {unit} est en panne : regarde ce qui se passe et propose-moi de le réparer."
        )
    }

    pub const UPDATES_TITLE: &str = "Des mises à jour attendent";
    pub fn updates_body(count: usize) -> String {
        match count {
            1 => String::from("Une mise à jour attend que tu l'installes."),
            n => format!("{n} mises à jour attendent que tu les installes."),
        }
    }
    pub const UPDATES_REQUEST: &str =
        "Des mises à jour attendent : montre-moi lesquelles et installe-les.";

    pub const BATTERY_TITLE: &str = "Ta batterie s'use";
    pub fn battery_body(percent: u32) -> String {
        format!("Elle ne tient plus que {percent} % de sa charge d'origine.")
    }
    pub fn battery_request(percent: u32) -> String {
        format!(
            "Ma batterie ne tient plus que {percent} % de sa charge d'origine : qu'est-ce que je \
             peux faire pour la ménager ?"
        )
    }
}
