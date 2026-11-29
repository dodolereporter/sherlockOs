//! File types from the shared MIME-info database: the `globs2` files (patterns on names) and
//! the `subclasses` files (a Rust source file is also plain text), and the icons of the types
//! (`icons`, `generic-icons`). Content sniffing (`magic`)
//! is not done: a name without a known pattern is `application/octet-stream`.

use std::collections::HashMap;
use std::path::Path;

use crate::Dirs;

/// Type of a folder.
pub const DIRECTORY: &str = "inode/directory";
/// Type of anything else that is not recognised.
pub const UNKNOWN: &str = "application/octet-stream";
const TEXT: &str = "text/plain";

/// SherlockOS's own patterns (lot UI-13e), for the developer's files shared-mime-info has no
/// type for, read after the database's: TypeScript (above MPEG-TS's `*.ts`), JSX, TSX (above
/// Tiled's tilesets), Vue, Svelte, `.env`, lock files, Git's files, private keys (above
/// Keynote's `*.key`, weighed 80 there). `*.mts` stays a video (AVCHD). Their types name the
/// icons of SherlockOS's theme.
pub const SHERLOCKOS_GLOBS: &str = "\
60:application/x-typescript:*.ts
50:application/x-typescript:*.cts
60:text/tsx:*.tsx
50:text/jsx:*.jsx
50:text/x-vue:*.vue
50:text/x-svelte:*.svelte
50:text/x-dotenv:.env
50:text/x-dotenv:.env.*
50:text/x-gitignore:.gitignore
50:text/x-gitignore:.gitattributes
50:text/x-gitignore:.gitmodules
50:text/x-lock:*.lock
60:text/x-lock:package-lock.json
90:application/x-pem-key:*.key
";

/// What SherlockOS's own types derive from.
pub const SHERLOCKOS_SUBCLASSES: &str = "\
application/x-typescript text/plain
application/x-pem-key text/plain
";

#[derive(Debug, Clone, PartialEq, Eq)]
struct Glob {
    weight: u32,
    mime: String,
    pattern: String,
    case_sensitive: bool,
}

/// The MIME database, read once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MimeDb {
    globs: Vec<Glob>,
    parents: HashMap<String, Vec<String>>,
    /// Icon names of `icons` and `generic-icons`, by type (lot E-16).
    icons: HashMap<String, String>,
    generic_icons: HashMap<String, String>,
}

impl MimeDb {
    /// Reads `mime/globs2` and `mime/subclasses` from every data directory.
    pub fn load(dirs: &Dirs) -> Self {
        let mut db = Self::default();
        for dir in dirs.data() {
            if let Ok(text) = std::fs::read_to_string(dir.join("mime/globs2")) {
                db.add_globs(&text);
            }
            if let Ok(text) = std::fs::read_to_string(dir.join("mime/subclasses")) {
                db.add_subclasses(&text);
            }
            if let Ok(text) = std::fs::read_to_string(dir.join("mime/icons")) {
                add_icons(&mut db.icons, &text);
            }
            if let Ok(text) = std::fs::read_to_string(dir.join("mime/generic-icons")) {
                add_icons(&mut db.generic_icons, &text);
            }
        }
        db.add_globs(SHERLOCKOS_GLOBS);
        db.add_subclasses(SHERLOCKOS_SUBCLASSES);
        // Heaviest first, then longest pattern, as the specification recommends.
        db.globs.sort_by(|a, b| {
            b.weight
                .cmp(&a.weight)
                .then(b.pattern.len().cmp(&a.pattern.len()))
        });
        db
    }

    /// Lines `weight:type:pattern[:flags]`.
    pub fn add_globs(&mut self, text: &str) {
        for line in text.lines().filter(|l| !l.starts_with('#')) {
            let mut fields = line.splitn(4, ':');
            let (Some(weight), Some(mime), Some(pattern)) =
                (fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            let Ok(weight) = weight.parse() else {
                continue;
            };
            let case_sensitive = fields
                .next()
                .is_some_and(|flags| flags.split(',').any(|f| f == "cs"));
            self.globs.push(Glob {
                weight,
                mime: mime.to_owned(),
                pattern: pattern.to_owned(),
                case_sensitive,
            });
        }
    }

    /// Lines `type parent`.
    pub fn add_subclasses(&mut self, text: &str) {
        for line in text.lines() {
            if let Some((child, parent)) = line.split_once(' ') {
                self.parents
                    .entry(child.to_owned())
                    .or_default()
                    .push(parent.trim().to_owned());
            }
        }
    }

    /// Lines `type:icon-name` of `generic-icons`: `application/zip:package-x-generic`.
    pub fn add_generic_icons(&mut self, text: &str) {
        add_icons(&mut self.generic_icons, text);
    }

    /// The icon names to look for, in order, for a file of type `mime`, after the Shared
    /// MIME-info and Icon Naming specifications: its own icon (`icons`, else the type with
    /// `-` for `/`), then the same for each type it derives from, then its generic icon
    /// (`generic-icons`, else `<media>-x-generic`).
    pub fn icon_names(&self, mime: &str) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        let mut push = |name: String| {
            if !names.contains(&name) {
                names.push(name);
            }
        };
        let ancestors = self.ancestors(mime);
        for kind in &ancestors {
            match self.icons.get(kind) {
                Some(icon) => push(icon.clone()),
                None => push(kind.replace('/', "-")),
            }
        }
        for kind in &ancestors {
            match self.generic_icons.get(kind) {
                Some(icon) => push(icon.clone()),
                None => {
                    let media = kind.split('/').next().unwrap_or_default();
                    push(format!("{media}-x-generic"));
                }
            }
        }
        names
    }

    /// The type of a file from its name; `inode/directory` for a folder.
    pub fn type_of(&self, path: &Path, is_dir: bool) -> String {
        if is_dir {
            return DIRECTORY.to_owned();
        }
        let Some(name) = path.file_name().map(|n| n.to_string_lossy()) else {
            return UNKNOWN.to_owned();
        };
        let lower = name.to_lowercase();
        self.globs
            .iter()
            .find(|glob| {
                let candidate = if glob.case_sensitive {
                    name.as_ref()
                } else {
                    lower.as_str()
                };
                let pattern = if glob.case_sensitive {
                    glob.pattern.clone()
                } else {
                    glob.pattern.to_lowercase()
                };
                matches(&pattern, candidate)
            })
            .map_or_else(|| UNKNOWN.to_owned(), |glob| glob.mime.clone())
    }

    /// The type and every type it derives from, closest first: `text/rust`, `text/plain`.
    /// Every `text/*` type derives from `text/plain`.
    pub fn ancestors(&self, mime: &str) -> Vec<String> {
        let mut out = vec![mime.to_owned()];
        let mut i = 0;
        while i < out.len() {
            if let Some(parents) = self.parents.get(&out[i]) {
                for parent in parents {
                    if !out.contains(parent) {
                        out.push(parent.clone());
                    }
                }
            }
            i += 1;
        }
        if mime.starts_with("text/") && !out.iter().any(|m| m == TEXT) {
            out.push(TEXT.to_owned());
        }
        out
    }
}

/// Glob matching with `*`, `?` and `[...]`, enough for the shared MIME database patterns.
fn matches(pattern: &str, name: &str) -> bool {
    let (p, n): (Vec<char>, Vec<char>) = (pattern.chars().collect(), name.chars().collect());
    fn go(p: &[char], n: &[char]) -> bool {
        match p.first() {
            None => n.is_empty(),
            Some('*') => (0..=n.len()).any(|i| go(&p[1..], &n[i..])),
            Some('?') => !n.is_empty() && go(&p[1..], &n[1..]),
            Some('[') => {
                let Some(end) = p.iter().position(|c| *c == ']') else {
                    return n.first() == Some(&'[') && go(&p[1..], &n[1..]);
                };
                let set = &p[1..end];
                !n.is_empty() && set.contains(&n[0]) && go(&p[end + 1..], &n[1..])
            }
            Some(c) => n.first() == Some(c) && go(&p[1..], &n[1..]),
        }
    }
    go(&p, &n)
}

/// Lines `type:icon-name`; the first data directory wins.
fn add_icons(map: &mut HashMap<String, String>, text: &str) {
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        if let Some((mime, icon)) = line.split_once(':') {
            let icon = icon.trim();
            if !icon.is_empty() && !icon.contains('/') {
                map.entry(mime.to_owned())
                    .or_insert_with(|| icon.to_owned());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> MimeDb {
        let mut db = MimeDb::default();
        db.add_globs(
            "50:text/rust:*.rs\n50:text/x-makefile:Makefile:cs\n50:image/jpeg:*.jpg\n\
             50:application/x-compressed-tar:*.tar.gz\n50:application/gzip:*.gz\n",
        );
        db.add_subclasses("text/rust text/plain\napplication/x-compressed-tar application/gzip\n");
        db.globs.sort_by(|a, b| {
            b.weight
                .cmp(&a.weight)
                .then(b.pattern.len().cmp(&a.pattern.len()))
        });
        db
    }

    /// Lot UI-13e: the developer's files the database lacks get SherlockOS's types, above the
    /// patterns that would take them otherwise (MPEG-TS's `*.ts`, Tiled's `*.tsx`).
    #[test]
    fn sherlockos_names_the_developer_files_the_database_lacks() {
        let dir = std::env::temp_dir().join(format!("mime-sherlockos-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("mime")).unwrap();
        std::fs::write(
            dir.join("mime/globs2"),
            "50:video/mp2t:*.ts\n50:application/x-tiled-tsx:*.tsx\n50:application/json:*.json\n",
        )
        .unwrap();
        let dirs = Dirs {
            config_home: dir.clone(),
            config_dirs: Vec::new(),
            data_home: dir.clone(),
            data_dirs: Vec::new(),
        };
        let db = MimeDb::load(&dirs);
        for (name, mime) in [
            ("app.ts", "application/x-typescript"),
            ("App.tsx", "text/tsx"),
            ("Button.jsx", "text/jsx"),
            ("Page.vue", "text/x-vue"),
            ("Card.svelte", "text/x-svelte"),
            (".env", "text/x-dotenv"),
            (".env.local", "text/x-dotenv"),
            (".gitignore", "text/x-gitignore"),
            ("Cargo.lock", "text/x-lock"),
            ("package-lock.json", "text/x-lock"),
            ("server.key", "application/x-pem-key"),
            ("data.json", "application/json"),
        ] {
            assert_eq!(db.type_of(Path::new(name), false), mime, "{name}");
        }
        assert_eq!(db.ancestors("application/x-typescript")[1], TEXT);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn names_give_types() {
        let db = db();
        assert_eq!(db.type_of(Path::new("/a/main.rs"), false), "text/rust");
        assert_eq!(db.type_of(Path::new("PHOTO.JPG"), false), "image/jpeg");
        assert_eq!(db.type_of(Path::new("Makefile"), false), "text/x-makefile");
        assert_eq!(db.type_of(Path::new("makefile"), false), UNKNOWN);
        // The longest pattern wins.
        assert_eq!(
            db.type_of(Path::new("a.tar.gz"), false),
            "application/x-compressed-tar"
        );
        assert_eq!(db.type_of(Path::new("src"), true), DIRECTORY);
        assert!(matches("*.[ch]", "x.h"));
    }

    #[test]
    fn types_have_their_parents() {
        let db = db();
        assert_eq!(db.ancestors("text/rust"), ["text/rust", "text/plain"]);
        assert_eq!(
            db.ancestors("text/x-makefile"),
            ["text/x-makefile", "text/plain"]
        );
        assert_eq!(
            db.ancestors("application/x-compressed-tar"),
            ["application/x-compressed-tar", "application/gzip"]
        );
    }

    #[test]
    fn types_have_icon_names_from_the_closest_to_the_generic() {
        let mut db = db();
        db.add_generic_icons("application/gzip:package-x-generic\n");
        assert_eq!(
            db.icon_names("text/rust"),
            ["text-rust", "text-plain", "text-x-generic"]
        );
        assert_eq!(
            db.icon_names("application/x-compressed-tar"),
            [
                "application-x-compressed-tar",
                "application-gzip",
                "application-x-generic",
                "package-x-generic"
            ]
        );
        assert_eq!(
            db.icon_names("image/jpeg"),
            ["image-jpeg", "image-x-generic"]
        );
    }
}
