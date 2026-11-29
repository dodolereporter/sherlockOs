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
    /// Name of the application, in its title bar.
    pub const APP_NAME: &str = "Evidence";

    /// The tags (lot E-18): their section, and the colours' names until the user changes them.
    pub const TAGS: &str = "Étiquettes";
    pub const TAG_NAMES: [&str; 7] = ["Rouge", "Orange", "Jaune", "Vert", "Bleu", "Violet", "Gris"];

    /// Files that kept their tags as they were.
    pub fn tags_refused(n: usize) -> String {
        if n == 1 {
            String::from("Un élément n'a pas pu être étiqueté.")
        } else {
            format!("{n} éléments n'ont pas pu être étiquetés.")
        }
    }

    // Sidebar places.
    pub const FAVORITES: &str = "Favoris";
    pub const SYSTEM: &str = "Système";
    pub const HOME: &str = "Accueil";
    pub const DESKTOP: &str = "Bureau";
    pub const DOCUMENTS: &str = "Documents";
    pub const DOWNLOADS: &str = "Téléchargements";
    pub const PICTURES: &str = "Images";
    pub const MUSIC: &str = "Musique";
    pub const VIDEOS: &str = "Vidéos";
    pub const PROJECTS: &str = "Projets";
    pub const TRASH: &str = "Corbeille";
    /// Devices: disks, keys, cards.
    pub const DEVICES: &str = "Appareils";
    /// The file servers of the local network (lot E-07).
    pub const NETWORK: &str = "Réseau";
    pub const NETWORK_NO_GIO: &str =
        "Pour te connecter à un serveur, il faut gvfs (la commande gio), qui n'est pas installé.";
    pub const NETWORK_CREDENTIALS: &str = "Ce serveur demande un nom et un mot de passe.";
    pub const NETWORK_TIMEOUT: &str = "Le serveur ne répond pas.";
    pub const NETWORK_NO_FOLDER: &str = "Le serveur est monté, mais sans dossier à ouvrir.";
    pub fn network_failed(why: &str) -> String {
        format!("La connexion n'a pas marché : {why}")
    }
    pub fn connecting(server: &str) -> String {
        format!("Connexion à {server}…")
    }
    pub const DISCONNECTED: &str = "Le serveur est déconnecté.";
    /// The sheet that asks a server's name and password (lot E-07b).
    pub fn login_title(server: &str) -> String {
        format!("Se connecter à {server}")
    }
    pub const LOGIN_USER: &str = "Nom d'utilisateur";
    pub const LOGIN_DOMAIN: &str = "Domaine (facultatif)";
    pub const LOGIN_PASSWORD: &str = "Mot de passe";
    pub const LOGIN_REMEMBER: &str = "Retenir dans le trousseau";
    pub const LOGIN_CONNECT: &str = "Se connecter";
    /// The search's tokens (lot E-15): their names, their choices, where it looks.
    pub const FILTER_KIND: &str = "Type";
    pub const FILTER_TAG: &str = "Étiquette";
    pub const FILTER_DATE: &str = "Date";
    pub const FILTER_SIZE: &str = "Taille";
    pub const FILTER_ANY: &str = "Tous";
    pub const FILTER_IMAGES: &str = "Images";
    pub const FILTER_DOCUMENTS: &str = "Documents";
    pub const FILTER_VIDEOS: &str = "Vidéos";
    pub const FILTER_AUDIO: &str = "Audio";
    pub const FILTER_ARCHIVES: &str = "Archives";
    pub const FILTER_FOLDERS: &str = "Dossiers";
    pub const FILTER_TODAY: &str = "Aujourd'hui";
    pub const FILTER_WEEK: &str = "7 derniers jours";
    pub const FILTER_MONTH: &str = "30 derniers jours";
    pub const FILTER_YEAR: &str = "12 derniers mois";
    pub const FILTER_SMALL: &str = "Moins de 1 Mo";
    pub const FILTER_MEDIUM: &str = "De 1 à 100 Mo";
    pub const FILTER_LARGE: &str = "Plus de 100 Mo";
    pub const SCOPE_FOLDER: &str = "Ce dossier";
    pub const SCOPE_SUBFOLDERS: &str = "Sous-dossiers aussi";
    pub const FILTER_CLEAR: &str = "Effacer";
    /// The « Présentation » menu (lot E-15b): the list's groups.
    pub const PRESENTATION: &str = "Présentation";
    pub const GROUP_BY: &str = "Grouper par";
    pub const GROUP_NONE: &str = "Aucun";
    pub const GROUP_OTHER: &str = "Autres";
    pub const GROUP_YESTERDAY: &str = "Hier";
    pub const GROUP_OLDER: &str = "Plus ancien";
    /// A token and what it keeps: « Type : Images, Vidéos ».
    pub fn token(name: &str, chosen: &str) -> String {
        format!("{name} : {chosen}")
    }
    /// On a server of the « Réseau » section: choose the name and the password, even when
    /// the guest gets in (lot Q-56).
    pub const LOGIN_AS: &str = "Se connecter en tant que…";
    pub const SYSTEM_DISK: &str = "Disque système";
    pub const MOUNT: &str = "Monter";
    pub const UNMOUNT: &str = "Démonter";
    pub const EJECT: &str = "Éjecter";
    pub const LOCKED: &str = "Verrouillé";
    pub const EJECTED: &str = "Tu peux le retirer.";
    pub const UNMOUNTED: &str = "Démonté.";
    pub fn free_space(size: &str) -> String {
        format!("{size} libres")
    }
    /// Name of a volume without a label: "SanDisk Cruzer de 16 Go".
    pub fn model_of(model: &str, size: &str) -> String {
        format!("{model} de {size}")
    }
    /// Name of a volume without label nor model: "Volume de 64 Go".
    pub fn volume_of(size: &str) -> String {
        format!("Volume de {size}")
    }
    pub const DEVICE_BUSY: &str = "Ce support est occupé : ferme ce qui l'utilise, puis réessaie.";
    pub const DEVICE_NOT_ALLOWED: &str = "Tu n'as pas eu l'autorisation.";
    pub const DEVICE_LOCKED: &str =
        "Ce volume est chiffré. Le déverrouiller ici n'est pas encore possible.";
    pub const DEVICE_UNAVAILABLE: &str = "Les appareils ne répondent pas pour l'instant.";
    pub const DEVICE_FAILED: &str = "Ça n'a pas marché avec ce support.";
    /// Name of the root folder in the breadcrumb.
    pub const ROOT: &str = "Disque";
    /// Folded breadcrumb segments.
    pub const FOLDED: &str = "…";

    // Toolbar.
    pub const BACK: &str = "Précédent";
    pub const FORWARD: &str = "Suivant";
    /// The close button of a tab (lot D-27b).
    pub const CLOSE_TAB: &str = "Fermer l'onglet";
    /// The path bar in text mode, and the « Aller au dossier » sheet (lot E-04).
    pub const PATH_PLACEHOLDER: &str = "Chemin, par exemple ~/Documents";
    pub const GO_TO_FOLDER: &str = "Aller au dossier";
    pub const GO_TO_FOLDER_MENU: &str = "Aller au dossier…";
    pub const EDIT_PATH: &str = "Saisir un chemin";
    pub const GO: &str = "Aller";
    pub const RECENT_FOLDERS: &str = "Récents";
    pub const SEARCH: &str = "Rechercher";
    /// A file whose name hides what it is (lot E-06): « malgré son nom en .pdf, ce fichier est
    /// un programme ».
    pub fn disguised(extension: &str, real: &str) -> String {
        format!("Attention : malgré son nom en .{extension}, ce fichier est {real}.")
    }
    pub const REAL_PROGRAM: &str = "un programme";
    pub const REAL_PNG: &str = "une image PNG";
    pub const REAL_JPEG: &str = "une image JPEG";
    pub const REAL_GIF: &str = "une image GIF";
    pub const REAL_PDF: &str = "un document PDF";
    pub const REAL_ZIP: &str = "une archive ZIP";
    /// Opening a program or a launcher that no application opens (lot E-06).
    pub const IS_PROGRAM: &str = "Ce fichier est un programme. Evidence ne le lance pas : ouvre-le depuis un terminal si tu lui fais confiance.";
    /// A rename to a name with a control character (a line feed, an escape).
    pub const CONTROL_IN_NAME: &str = "Un nom ne peut pas contenir de caractère de contrôle.";
    pub const PATH_NOT_FOUND: &str = "Rien ne se trouve à cet endroit.";
    pub const PATH_DENIED: &str = "Tu n'as pas accès à cet endroit.";
    pub fn search_placeholder(folder: &str) -> String {
        format!("Rechercher dans {folder}")
    }
    pub fn branch(name: &str) -> String {
        format!("branche {name}")
    }

    // Window buttons.
    pub const MINIMIZE: &str = "Réduire";
    pub const MAXIMIZE: &str = "Agrandir";
    pub const CLOSE: &str = "Fermer";

    // Listing headers.
    pub const COLUMN_NAME: &str = "Nom";
    pub const COLUMN_MODIFIED: &str = "Modifié";
    pub const COLUMN_SIZE: &str = "Taille";
    pub const COLUMN_KIND: &str = "Type";
    pub const COLUMN_GIT: &str = "Git";
    pub const COLUMN_DELETED: &str = "Supprimé";
    pub const COLUMN_ORIGIN: &str = "Venait de";

    // Git status of a file.
    pub const GIT_MODIFIED: &str = "modifié";
    pub const GIT_NEW: &str = "nouveau";
    pub const GIT_IGNORED: &str = "ignoré";

    // File kinds.
    pub const KIND_FOLDER: &str = "Dossier";
    pub const KIND_LINK: &str = "Lien";
    /// Named pipe, socket or device: never opened by the file manager.
    pub const KIND_SPECIAL: &str = "Fichier spécial";
    pub const KIND_FILE: &str = "Fichier";
    /// Kind of a file from its exact name, checked before the extension.
    pub const KINDS_BY_NAME: [(&str, &str); 7] = [
        ("Dockerfile", "Dockerfile"),
        ("Cargo.lock", "Verrou Cargo"),
        ("justfile", "Recettes just"),
        ("Makefile", "Recettes make"),
        ("LICENSE", "Licence"),
        (".gitignore", "Exclusions git"),
        (".editorconfig", "Réglages d'éditeur"),
    ];
    /// Kind of a file from its lowercase extension.
    pub const KINDS_BY_EXTENSION: [(&str, &str); 38] = [
        ("txt", "Texte"),
        ("md", "Markdown"),
        ("toml", "TOML"),
        ("json", "JSON"),
        ("yml", "YAML"),
        ("yaml", "YAML"),
        ("xml", "XML"),
        ("csv", "Tableau CSV"),
        ("log", "Journal"),
        ("conf", "Configuration"),
        ("ini", "Configuration"),
        ("rs", "Rust"),
        ("py", "Python"),
        ("sh", "Script shell"),
        ("js", "JavaScript"),
        ("ts", "TypeScript"),
        ("tsx", "TypeScript"),
        ("jsx", "JavaScript"),
        ("html", "HTML"),
        ("css", "CSS"),
        ("java", "Java"),
        ("c", "C"),
        ("h", "En-tête C"),
        ("cpp", "C++"),
        ("go", "Go"),
        ("sql", "SQL"),
        ("png", "Image PNG"),
        ("jpg", "Image JPEG"),
        ("jpeg", "Image JPEG"),
        ("gif", "Image GIF"),
        ("webp", "Image WebP"),
        ("svg", "Image SVG"),
        ("pdf", "PDF"),
        ("zip", "Archive"),
        ("gz", "Archive"),
        ("mp4", "Vidéo"),
        ("mp3", "Son"),
        ("ttf", "Police"),
    ];
    /// Kind of a file with an unknown extension: « Fichier XYZ ».
    pub fn kind_from_extension(extension: &str) -> String {
        format!("{KIND_FILE} {}", extension.to_uppercase())
    }

    // Right-click menu and shortcuts.
    pub const OPEN: &str = "Ouvrir";
    pub const OPEN_WITH: &str = "Ouvrir avec";
    pub const DEFAULT_APP: &str = "Application par défaut";
    pub const TERMINAL_HERE: &str = "Terminal, dans ce dossier";
    pub const OTHER_APP: &str = "Autre application…";
    /// In the « Ouvrir avec » submenu: the switch that makes the chosen application the default.
    pub const ALWAYS_SHORT: &str = "Toujours ouvrir ce type ainsi";
    /// The same switch in the chooser of every application.
    pub const ALWAYS: &str = "Toujours ouvrir ce type de fichier avec cette application";
    pub const CHOOSER_TITLE: &str = "Ouvrir avec une autre application";
    pub const CHOOSER_SEARCH: &str = "Rechercher une application";
    pub const CHOOSER_EMPTY: &str = "Aucune application ne correspond.";
    pub const DEFAULT_NOT_SAVED: &str = "Ce choix n'a pas pu être enregistré.";
    pub const RENAME: &str = "Renommer";
    pub const DUPLICATE: &str = "Dupliquer";
    pub const COPY_PATH: &str = "Copier le chemin";
    pub const COPY: &str = "Copier";
    pub const CUT: &str = "Couper";
    pub const PASTE: &str = "Coller";
    pub const NEW_FOLDER: &str = "Nouveau dossier";
    pub const SHOW_HIDDEN: &str = "Fichiers cachés";
    pub const MOVE_TO_TRASH: &str = "Mettre à la corbeille";
    pub const RESTORE: &str = "Restaurer";
    pub const EMPTY_TRASH: &str = "Vider la corbeille";
    pub const KEY_OPEN: &str = "Entrée";
    pub const KEY_RENAME: &str = "F2";
    pub const KEY_DUPLICATE: &str = "Ctrl+D";
    pub const KEY_COPY_PATH: &str = "Ctrl+Maj+C";
    pub const KEY_COPY: &str = "Ctrl+C";
    pub const KEY_CUT: &str = "Ctrl+X";
    pub const KEY_PASTE: &str = "Ctrl+V";
    pub const KEY_NEW_FOLDER: &str = "Ctrl+Maj+N";
    pub const KEY_HIDDEN: &str = "Ctrl+H";
    pub const KEY_TRASH: &str = "Suppr";

    // Menus in the bar (lot D-36c).
    pub const MENU_FILE: &str = "Fichier";
    pub const MENU_EDIT: &str = "Édition";
    pub const MENU_VIEW: &str = "Présentation";
    pub const MENU_GO: &str = "Aller";
    pub const MENU_WINDOW: &str = "Fenêtre";
    pub const PARENT_FOLDER: &str = "Dossier parent";
    pub const SHOW_PREVIEW: &str = "Aperçu";
    /// The toolbar button that shows or hides the preview (lot E-08).
    pub const PREVIEW_BUTTON: &str = "Afficher ou masquer l'aperçu (Ctrl+Alt+P)";
    pub const REFRESH: &str = "Actualiser";
    pub const SELECT_ALL: &str = "Tout sélectionner";
    pub const CLOSE_WINDOW: &str = "Fermer la fenêtre";

    // Names given by the application.
    /// Name of a new folder, then "Nouveau dossier 2"…
    pub fn new_folder_name(n: usize) -> String {
        match n {
            0 | 1 => String::from(NEW_FOLDER),
            n => format!("{NEW_FOLDER} {n}"),
        }
    }
    /// What a copy adds to its name: « (copie) », « (copie 2) »… Kept apart so that names
    /// that are not UTF-8 can be built from their raw bytes.
    pub fn copy_suffix(n: usize) -> String {
        match n {
            0 | 1 => String::from(" (copie)"),
            n => format!(" (copie {n})"),
        }
    }
    /// Name of a copy when the name is taken: "notes (copie).txt", "notes (copie 2).txt".
    pub fn copy_name(stem: &str, n: usize, extension: Option<&str>) -> String {
        let suffix = copy_suffix(n);
        match extension {
            Some(extension) => format!("{stem}{suffix}.{extension}"),
            None => format!("{stem}{suffix}"),
        }
    }

    // Status bar.
    pub fn status(count: usize, selected: usize) -> String {
        let items = super::items(count);
        let items = if count == 0 {
            String::from("Aucun élément")
        } else {
            items
        };
        match selected {
            0 => items,
            1 => format!("{items}, 1 sélectionné"),
            n => format!("{items}, {n} sélectionnés"),
        }
    }
    pub const HINT: &str = "Clic droit pour le menu, Espace pour l'aperçu";
    pub fn copying(count: usize) -> String {
        format!("Copie de {} en cours…", super::items(count))
    }
    pub fn moving(count: usize) -> String {
        format!("Déplacement de {} en cours…", super::items(count))
    }
    pub fn trashed(count: usize) -> String {
        match count {
            1 => String::from("C'est dans la corbeille."),
            n => format!("{n} éléments sont dans la corbeille."),
        }
    }
    pub fn restored(count: usize) -> String {
        match count {
            1 => String::from("C'est revenu à sa place."),
            n => format!("{n} éléments sont revenus à leur place."),
        }
    }
    /// A copy that left special files (sockets, devices) aside.
    pub fn done_skipping(skipped: usize) -> String {
        match skipped {
            1 => String::from(
                "C'est fait. Un fichier spécial (socket ou périphérique) est resté de côté.",
            ),
            n => format!(
                "C'est fait. {n} fichiers spéciaux (sockets ou périphériques) sont restés de côté."
            ),
        }
    }
    pub const DONE: &str = "C'est fait.";
    /// Undo and redo (lot E-10).
    pub const UNDO: &str = "Annuler";
    pub const REDO: &str = "Rétablir";
    pub const UNDONE: &str = "C'est annulé.";
    pub const REDONE: &str = "C'est rétabli.";
    pub const NOTHING_TO_UNDO: &str = "Il n'y a rien à annuler.";
    /// Copies and moves: stopped, and the question on taken names (lot E-11).
    pub const STOPPED: &str = "Arrêté. Ce qui était en cours d'écriture a été retiré.";
    pub const STOP: &str = "Arrêter";
    pub fn taken_question(count: usize, first: &str) -> String {
        match count {
            1 => format!("« {first} » existe déjà ici."),
            n => format!(
                "« {first} » et {} autres éléments existent déjà ici.",
                n - 1
            ),
        }
    }
    pub const TAKEN_DETAIL: &str =
        "Ton choix vaut pour tous. Un élément remplacé va à la corbeille.";
    pub const REPLACE: &str = "Remplacer";
    pub const KEEP_BOTH: &str = "Garder les deux";
    pub const SKIP: &str = "Ignorer";
    pub const PATH_COPIED: &str = "Chemin copié.";
    pub const TRASH_EMPTIED: &str = "La corbeille est vide.";

    // Confirmation before emptying the trash.
    pub const EMPTY_TRASH_QUESTION: &str = "Vider la corbeille ?";
    pub fn empty_trash_detail(count: usize) -> String {
        let what = match count {
            1 => String::from("L'élément de la corbeille sera supprimé"),
            n => format!("Les {n} éléments de la corbeille seront supprimés"),
        };
        format!("{what} pour de bon. Tu ne pourras pas revenir en arrière.")
    }
    pub const CANCEL: &str = "Annuler";
    pub const CONFIRM_EMPTY: &str = "Vider";

    // Empty content.
    pub const EMPTY_FOLDER: &str = "Ce dossier est vide.";
    pub const EMPTY_TRASH_VIEW: &str = "La corbeille est vide.";
    pub const NO_MATCH: &str = "Rien ne correspond à ta recherche.";

    // Preview.
    pub fn in_git(size: &str, state: &str) -> String {
        format!("{size}, {state} dans git")
    }
    pub const NO_PREVIEW: &str = "Pas d'aperçu pour ce fichier.";
    pub const NOTHING_SELECTED: &str = "Choisis un fichier pour le voir ici.";
    pub const LOCATION: &str = "Emplacement";

    // Errors, said simply.
    pub fn already_exists(name: &str) -> String {
        format!("« {name} » existe déjà ici.")
    }
    pub const INVALID_NAME: &str = "Ce nom n'est pas possible : évite « / » et les noms vides.";
    pub const INTO_ITSELF: &str = "Tu ne peux pas mettre un dossier dans lui-même.";
    pub const NOT_ALLOWED: &str = "Tu n'as pas le droit de faire ça ici.";
    pub const NOT_FOUND: &str = "Ce fichier n'existe plus.";
    pub const DISK_FULL: &str = "Le disque est plein.";
    pub const OTHER_DISK: &str =
        "Ce fichier est sur un autre disque : la corbeille ne le prend pas encore.";
    pub const NOT_IN_TRASH: &str = "Cet élément n'est plus dans la corbeille.";
    pub const CANNOT_OPEN: &str = "Aucune application n'a pu l'ouvrir.";
    pub const UNREADABLE: &str = "Tu ne peux pas lire ce dossier.";
    pub fn system_error(detail: &str) -> String {
        format!("Le système a refusé : {detail}")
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

    pub const UNIT_TITLE: &str = "Un service est en panne";
    pub fn unit_body(unit: &str) -> String {
        format!("{unit} s'est arrêté sur une erreur.")
    }
    pub fn unit_request(unit: &str) -> String {
        format!(
            "Le service {unit} est en panne : regarde ce qui se passe et propose-moi de le réparer."
        )
    }

    pub const UPDATES_TITLE: &str = "Des mises à jour de sécurité attendent";
    pub fn updates_body(count: usize) -> String {
        match count {
            1 => String::from("Un correctif de sécurité attend d'être installé."),
            n => format!("{n} correctifs de sécurité attendent d'être installés."),
        }
    }
    pub const UPDATES_REQUEST: &str =
        "Des mises à jour de sécurité attendent : montre-moi lesquelles et installe-les.";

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
