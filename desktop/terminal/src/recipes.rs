//! The project's recipes (justfile, Makefile, `package.json` scripts): what the sidebar lists and
//! what a click runs.

use std::path::{Path, PathBuf};

use crate::project::{read_text, search_dirs};

/// The tool a recipe belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// A `justfile`.
    Just,
    /// A `Makefile`.
    Make,
    /// The `scripts` of a `package.json`.
    Npm,
}

/// One runnable recipe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recipe {
    /// The file it comes from.
    pub source: Source,
    /// Its name, as passed to the tool.
    pub name: String,
    /// What the file says about it, if anything.
    pub description: Option<String>,
}

impl Recipe {
    /// The command line that runs the recipe.
    pub fn command(&self) -> String {
        match self.source {
            Source::Just => format!("just {}", self.name),
            Source::Make => format!("make {}", self.name),
            Source::Npm => format!("npm run {}", self.name),
        }
    }
}

/// The recipes found for a folder, and the file that holds them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The file the recipes were read from.
    pub file: PathBuf,
    /// The tool of that file.
    pub source: Source,
    /// The recipes, in file order.
    pub recipes: Vec<Recipe>,
}

/// The comment lines directly above a definition, and the attributes between them.
#[derive(Default)]
struct Pending {
    comments: Vec<String>,
    doc: Option<String>,
    private: bool,
}

impl Pending {
    fn description(&mut self) -> Option<String> {
        let joined = self
            .comments
            .iter()
            .filter(|c| !c.is_empty())
            .cloned()
            .collect::<Vec<_>>();
        let text = self.doc.take().unwrap_or_else(|| joined.join(" "));
        (!text.is_empty()).then_some(text)
    }
}

/// The text of a `# comment` line, without the marks.
fn comment_text(line: &str) -> String {
    line.trim_start_matches('#').trim().to_owned()
}

/// The recipes of a justfile that are not private, in file order.
pub fn parse_justfile(text: &str) -> Vec<Recipe> {
    let mut recipes = Vec::new();
    let mut pending = Pending::default();
    for line in text.lines() {
        let line = line.trim_end();
        if line.is_empty() || line.starts_with([' ', '\t']) {
            pending = Pending::default();
        } else if line.starts_with('#') {
            pending.comments.push(comment_text(line));
        } else if let Some(attrs) = line.strip_prefix('[') {
            just_attributes(attrs.trim_end_matches(']'), &mut pending);
        } else {
            if let Some(name) = just_recipe_name(line)
                && !pending.private
                && !name.starts_with('_')
            {
                let description = pending.description();
                recipes.push(Recipe {
                    source: Source::Just,
                    name,
                    description,
                });
            }
            pending = Pending::default();
        }
    }
    recipes
}

/// Reads the items of one `[a, b('x')]` attribute line.
fn just_attributes(inner: &str, pending: &mut Pending) {
    let mut items = Vec::new();
    let (mut depth, mut quote, mut start) = (0usize, None, 0);
    for (i, c) in inner.char_indices() {
        match (c, quote) {
            ('\'' | '"', None) => quote = Some(c),
            (q, Some(open)) if q == open => quote = None,
            ('(', None) => depth += 1,
            (')', None) => depth = depth.saturating_sub(1),
            (',', None) if depth == 0 => {
                items.push(&inner[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    items.push(&inner[start..]);
    for item in items.into_iter().map(str::trim) {
        if item == "private" {
            pending.private = true;
        } else if let Some(arg) = item.strip_prefix("doc")
            && let Some(arg) = arg.trim().strip_prefix(['(', ':'])
        {
            let text = arg
                .trim()
                .trim_end_matches(')')
                .trim()
                .trim_matches(['"', '\'']);
            pending.doc = Some(text.to_owned());
        }
    }
}

/// The name of the recipe a justfile line at column 0 defines, if it defines one.
fn just_recipe_name(line: &str) -> Option<String> {
    let line = line.strip_prefix('@').unwrap_or(line);
    let end = line.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))?;
    let (name, rest) = line.split_at(end);
    if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit() || c == '-') {
        return None;
    }
    if !rest.starts_with(|c: char| c == ':' || c.is_whitespace()) {
        return None;
    }
    if rest.starts_with(char::is_whitespace)
        && matches!(
            name,
            "set" | "alias" | "import" | "mod" | "export" | "unexport"
        )
    {
        return None;
    }
    // The first colon outside quotes ends the signature; `:=` makes it an assignment.
    let mut quote = None;
    for (i, c) in rest.char_indices() {
        match (c, quote) {
            ('\'' | '"' | '`', None) => quote = Some(c),
            (q, Some(open)) if q == open => quote = None,
            (':', None) => return (!rest[i + 1..].starts_with('=')).then(|| name.to_owned()),
            _ => {}
        }
    }
    None
}

/// The targets of a Makefile, in file order, first definition wins.
pub fn parse_makefile(text: &str) -> Vec<Recipe> {
    let mut recipes: Vec<Recipe> = Vec::new();
    let mut pending = Pending::default();
    let mut in_define = false;
    for line in text.lines() {
        let line = line.trim_end();
        let word = line.split_whitespace().next();
        if in_define {
            in_define = word != Some("endef");
        } else if word == Some("define") {
            in_define = true;
        } else if line.starts_with('\t') || line.is_empty() {
            pending = Pending::default();
        } else if line.starts_with('#') {
            pending.comments.push(comment_text(line));
        } else {
            for (name, doc) in make_targets(line) {
                if recipes.iter().all(|r| r.name != name) {
                    let description = doc.or_else(|| pending.description());
                    recipes.push(Recipe {
                        source: Source::Make,
                        name,
                        description,
                    });
                }
            }
            pending = Pending::default();
        }
    }
    recipes
}

/// The targets a Makefile line at column 0 defines, each with its trailing `## doc`.
fn make_targets(line: &str) -> Vec<(String, Option<String>)> {
    let Some((before, after)) = line.split_once(':') else {
        return Vec::new();
    };
    // `X = a:b`, `X ?= …`, `X := …`, `X ::= …`: variable assignments.
    if before.contains('=') || after.starts_with('=') || after.starts_with(":=") {
        return Vec::new();
    }
    let valid = |t: &str| {
        t.chars()
            .all(|c| c.is_ascii_alphanumeric() || "_.-/".contains(c))
    };
    let names: Vec<&str> = before.split_whitespace().collect();
    if names.is_empty() || !names.iter().all(|t| valid(t)) {
        return Vec::new();
    }
    let doc = after
        .split_once("##")
        .map(|(_, d)| d.trim())
        .filter(|d| !d.is_empty());
    names
        .into_iter()
        .filter(|t| !t.starts_with('.'))
        .map(|t| (t.to_owned(), doc.map(str::to_owned)))
        .collect()
}

/// The scripts of a `package.json`, described by their command. Invalid JSON gives none.
pub fn parse_package_json(text: &str) -> Vec<Recipe> {
    let Ok(json) = serde_json::from_str::<serde_json::Value>(text) else {
        return Vec::new();
    };
    let Some(scripts) = json.get("scripts").and_then(|s| s.as_object()) else {
        return Vec::new();
    };
    scripts
        .iter()
        .map(|(name, command)| Recipe {
            source: Source::Npm,
            name: name.clone(),
            description: command
                .as_str()
                .map(str::trim)
                .filter(|c| !c.is_empty())
                .map(str::to_owned),
        })
        .collect()
}

/// The first file with recipes, looking in `dir` then in its ancestors up to the project root.
pub fn find(dir: &Path) -> Option<Found> {
    const FILES: [(&str, Source); 7] = [
        ("justfile", Source::Just),
        ("Justfile", Source::Just),
        (".justfile", Source::Just),
        ("Makefile", Source::Make),
        ("makefile", Source::Make),
        ("GNUmakefile", Source::Make),
        ("package.json", Source::Npm),
    ];
    for folder in search_dirs(dir) {
        for (name, source) in FILES {
            let file = folder.join(name);
            let Some(text) = read_text(&file) else {
                continue;
            };
            let recipes = match source {
                Source::Just => parse_justfile(&text),
                Source::Make => parse_makefile(&text),
                Source::Npm => parse_package_json(&text),
            };
            if !recipes.is_empty() {
                return Some(Found {
                    file,
                    source,
                    recipes,
                });
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(recipes: &[Recipe]) -> Vec<&str> {
        recipes.iter().map(|r| r.name.as_str()).collect()
    }

    #[test]
    fn justfile_recipes_with_docs_attributes_and_params() {
        let text = "\
set shell := [\"bash\", \"-c\"]
version := \"1.0\"
alias b := build
import 'more.just'
export FOO := \"bar\"

# Build the project
# in release mode
build:
    cargo build

# Hidden helper
_helper:
    true

[private]
secret:
    true

# Ignored comment
[doc('Run the tests')]
[group('ci')]
@test +args='a:b': build
    cargo test

deploy env target='prod' *rest:
    true

# Detached comment

lint:
    true
";
        let recipes = parse_justfile(text);
        assert_eq!(names(&recipes), ["build", "test", "deploy", "lint"]);
        assert_eq!(
            recipes[0].description.as_deref(),
            Some("Build the project in release mode")
        );
        assert_eq!(recipes[1].description.as_deref(), Some("Run the tests"));
        assert_eq!(recipes[2].description, None);
        assert_eq!(recipes[3].description, None);
        assert_eq!(recipes[1].command(), "just test");
    }

    #[test]
    fn makefile_targets_skip_variables_patterns_and_phony() {
        let text = "\
CC := gcc
CFLAGS ?= -O2
OBJS = a.o b.o
X::= 1
.PHONY: all test clean

define HELP
help: not a target
endef

# Build everything
all: lib app

test: all ## Run the tests
\t./run-tests

%.o: %.c
\t$(CC) -c $<

clean:
\trm -rf build

all: again
.hidden:
sub/dir-1.x: dep
";
        let recipes = parse_makefile(text);
        assert_eq!(names(&recipes), ["all", "test", "clean", "sub/dir-1.x"]);
        assert_eq!(recipes[0].description.as_deref(), Some("Build everything"));
        assert_eq!(recipes[1].description.as_deref(), Some("Run the tests"));
        assert_eq!(recipes[2].description, None);
        assert_eq!(recipes[1].command(), "make test");
    }

    #[test]
    fn package_json_scripts() {
        let text = r#"{"name":"lea-app","scripts":{"build":"vite build","dev":"vite"}}"#;
        let recipes = parse_package_json(text);
        assert_eq!(names(&recipes), ["build", "dev"]);
        assert_eq!(recipes[0].description.as_deref(), Some("vite build"));
        assert_eq!(recipes[0].command(), "npm run build");
        assert!(parse_package_json("{not json").is_empty());
        assert!(parse_package_json(r#"{"name":"x"}"#).is_empty());
    }

    #[test]
    fn find_walks_up_to_the_project_root_and_prefers_justfile() {
        let root = std::env::temp_dir().join(format!("inquiry-recipes-{}", std::process::id()));
        let deep = root.join("a/b");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::create_dir_all(root.join(".git")).unwrap();
        std::fs::write(
            root.join("package.json"),
            r#"{"scripts":{"start":"node ."}}"#,
        )
        .unwrap();
        std::fs::write(root.join("Makefile"), "all:\n\ttrue\n").unwrap();

        let found = find(&deep).unwrap();
        assert_eq!(found.source, Source::Make);
        assert_eq!(found.file, root.join("Makefile"));

        std::fs::write(root.join("justfile"), "# Run it\nrun:\n    true\n").unwrap();
        let found = find(&deep).unwrap();
        assert_eq!(found.source, Source::Just);
        assert_eq!(found.recipes[0].description.as_deref(), Some("Run it"));

        // A file without recipe is skipped for the next one.
        std::fs::write(root.join("justfile"), "set shell := [\"sh\"]\n").unwrap();
        assert_eq!(find(&deep).unwrap().source, Source::Make);

        let _ = std::fs::remove_dir_all(&root);
    }
}
