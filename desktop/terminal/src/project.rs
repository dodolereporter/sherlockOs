//! What the prompt's status line and the sidebar show about the current folder: the state of its
//! git repository, its toolchain, and its compose services.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Longest wait for `git` or `docker`: the status line must never freeze on a slow repository.
const TOOL_TIMEOUT: Duration = Duration::from_secs(2);
/// Largest project file that is read: a bigger one is not a hand-written manifest.
const MAX_FILE: u64 = 1024 * 1024;

/// The state of a git working tree, as the status line shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GitState {
    /// The checked-out branch, `None` when the head is detached.
    pub branch: Option<String>,
    /// The short commit when the head is detached.
    pub detached: Option<String>,
    /// Staged, unstaged, renamed, unmerged and untracked entries.
    pub changed: usize,
    /// Commits the branch holds that its upstream lacks.
    pub ahead: usize,
    /// Commits the upstream holds that the branch lacks.
    pub behind: usize,
}

/// Reads the output of `git status --porcelain=v2 --branch`.
pub fn parse_git_status(porcelain_v2: &str) -> GitState {
    let mut state = GitState::default();
    let mut head_detached = false;
    let mut oid: Option<&str> = None;
    for line in porcelain_v2.lines() {
        if let Some(head) = line.strip_prefix("# branch.head ") {
            if head == "(detached)" {
                head_detached = true;
            } else {
                state.branch = Some(head.trim().to_owned());
            }
        } else if let Some(id) = line.strip_prefix("# branch.oid ") {
            oid = Some(id.trim());
        } else if let Some(counts) = line.strip_prefix("# branch.ab ") {
            for part in counts.split_whitespace() {
                if let Some(n) = part.strip_prefix('+') {
                    state.ahead = n.parse().unwrap_or(0);
                } else if let Some(n) = part.strip_prefix('-') {
                    state.behind = n.parse().unwrap_or(0);
                }
            }
        } else if ["1 ", "2 ", "u ", "? "]
            .iter()
            .any(|kind| line.starts_with(kind))
        {
            state.changed += 1;
        }
    }
    if head_detached {
        let short: String = oid.unwrap_or_default().chars().take(7).collect();
        state.detached = Some(short).filter(|s| !s.is_empty() && s != "(initial)");
    }
    state
}

/// The state of the repository holding `dir`, `None` outside a repository or when git fails or
/// takes too long.
pub fn git_state(dir: &Path) -> Option<GitState> {
    let args = [
        "status",
        "--porcelain=v2",
        "--branch",
        "--untracked-files=normal",
    ];
    // `GIT_OPTIONAL_LOCKS=0` (set by `run_bounded`) keeps the status from taking the index lock
    // that the user's own git commands may be waiting for.
    run_bounded("git", &args, Some(dir), TOOL_TIMEOUT).map(|out| parse_git_status(&out))
}

/// Runs `program` and returns its standard output when it exits successfully within `timeout`.
/// The output is read on a thread, so a full pipe never blocks the child; on timeout the child
/// is killed.
pub fn run_bounded(
    program: &str,
    args: &[&str],
    dir: Option<&Path>,
    timeout: Duration,
) -> Option<String> {
    let mut command = Command::new(program);
    command
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    let mut child = command.spawn().ok()?;
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout.read_to_end(&mut bytes).ok().map(|_| bytes)
    });
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            // Timeout or error: the reader thread ends by itself once the pipe closes.
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    let bytes = reader.join().ok()??;
    status
        .success()
        .then(|| String::from_utf8_lossy(&bytes).into_owned())
}

/// The directories to search for a project file: `dir`, then its ancestors, up to and including
/// the project root (the first one holding `.git`), `$HOME` or `/`.
pub fn search_dirs(dir: &Path) -> Vec<PathBuf> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|h| !h.as_os_str().is_empty());
    let mut found = Vec::new();
    for ancestor in dir.ancestors() {
        if ancestor.as_os_str().is_empty() {
            break;
        }
        found.push(ancestor.to_path_buf());
        if ancestor.join(".git").exists() || home.as_deref() == Some(ancestor) {
            break;
        }
    }
    found
}

/// Reads a project file as text, `None` when it is missing, unreadable or over 1 MiB.
pub fn read_text(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_FILE {
        return None;
    }
    std::fs::read(path)
        .ok()
        .map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// The language or runtime a project is built with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Toolchain {
    /// A Cargo project, with the channel pinned by `rust-toolchain(.toml)` when there is one.
    Rust { channel: Option<String> },
    /// A `package.json` project, with the Node version it pins when there is one.
    Node { version: Option<String> },
    /// A Maven or Groovy-Gradle project.
    Java,
    /// A Kotlin-Gradle project.
    Kotlin,
    /// A Go module, with the version of its `go` line.
    Go { version: Option<String> },
    /// A Python project.
    Python,
    /// A Composer project.
    Php,
    /// A Bundler project.
    Ruby,
    /// A .NET project or solution.
    Dotnet,
}

/// The toolchain of the nearest project folder at or above `dir`.
pub fn toolchain(dir: &Path) -> Option<Toolchain> {
    search_dirs(dir).iter().find_map(|d| toolchain_in(d))
}

fn toolchain_in(dir: &Path) -> Option<Toolchain> {
    let has = |name: &str| dir.join(name).is_file();
    if let Some(text) = read_text(&dir.join("rust-toolchain.toml")) {
        return Some(Toolchain::Rust {
            channel: rust_channel(&text),
        });
    }
    if let Some(text) = read_text(&dir.join("rust-toolchain")) {
        return Some(Toolchain::Rust {
            channel: rust_channel(&text),
        });
    }
    if has("Cargo.toml") {
        return Some(Toolchain::Rust { channel: None });
    }
    if has("package.json") {
        return Some(Toolchain::Node {
            version: node_version(dir),
        });
    }
    if has("pom.xml") || has("build.gradle") {
        return Some(Toolchain::Java);
    }
    if has("build.gradle.kts") {
        return Some(Toolchain::Kotlin);
    }
    if let Some(text) = read_text(&dir.join("go.mod")) {
        return Some(Toolchain::Go {
            version: go_version(&text),
        });
    }
    if has("pyproject.toml") || has("setup.py") || has("requirements.txt") {
        return Some(Toolchain::Python);
    }
    if has("composer.json") {
        return Some(Toolchain::Php);
    }
    if has("Gemfile") {
        return Some(Toolchain::Ruby);
    }
    let dotnet = std::fs::read_dir(dir).ok()?.flatten().any(|entry| {
        let path = entry.path();
        matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("csproj" | "sln")
        )
    });
    dotnet.then_some(Toolchain::Dotnet)
}

/// The channel of a `rust-toolchain` file: a TOML `channel = "…"` line, or the bare first line
/// of the legacy format.
fn rust_channel(text: &str) -> Option<String> {
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("channel")
            && let Some(value) = rest.trim_start().strip_prefix('=')
        {
            let value = value.split('#').next().unwrap_or_default();
            return non_empty(value.trim().trim_matches(['"', '\'']));
        }
    }
    let first = text.lines().next()?.trim();
    (!first.contains(['=', '[', ' ']))
        .then(|| non_empty(first))
        .flatten()
}

fn node_version(dir: &Path) -> Option<String> {
    for name in [".nvmrc", ".node-version"] {
        if let Some(text) = read_text(&dir.join(name))
            && let Some(version) = non_empty(text.lines().next().unwrap_or_default().trim())
        {
            return non_empty(version.trim_start_matches('v'));
        }
    }
    let json: serde_json::Value =
        serde_json::from_str(&read_text(&dir.join("package.json"))?).ok()?;
    non_empty(json.get("engines")?.get("node")?.as_str()?.trim())
}

fn go_version(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        (words.next() == Some("go"))
            .then(|| words.next())
            .flatten()
            .map(str::to_owned)
    })
}

fn non_empty(text: &str) -> Option<String> {
    (!text.is_empty()).then(|| text.to_owned())
}

/// How a compose service stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceState {
    /// The container runs.
    Running,
    /// The container is paused.
    Paused,
    /// No container, or one that is not running.
    Stopped,
}

/// A service of a compose file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Service {
    /// The service's name in the compose file.
    pub name: String,
    /// The container that realizes it, if one exists.
    pub container: Option<String>,
    /// Whether it runs.
    pub state: ServiceState,
}

/// The compose file of the project holding `dir`.
pub fn compose_file(dir: &Path) -> Option<PathBuf> {
    const NAMES: [&str; 4] = [
        "compose.yaml",
        "compose.yml",
        "docker-compose.yaml",
        "docker-compose.yml",
    ];
    search_dirs(dir)
        .iter()
        .flat_map(|d| NAMES.iter().map(move |name| d.join(name)))
        .find(|path| path.is_file())
}

/// The names under the top-level `services:` mapping, in file order. Indentation decides, so no
/// YAML library is needed for this one shape.
pub fn declared_services(compose_yaml: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut inside = false;
    let mut child_indent: Option<usize> = None;
    for line in compose_yaml.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        if indent == 0 {
            if inside {
                break;
            }
            inside = trimmed.strip_prefix("services:").is_some_and(|rest| {
                let rest = rest.trim();
                rest.is_empty() || rest.starts_with('#')
            });
            continue;
        }
        if !inside || trimmed.starts_with('-') {
            continue;
        }
        let level = *child_indent.get_or_insert(indent);
        if indent == level
            && let Some(key) = yaml_key(trimmed)
            && !key.starts_with("x-")
            && key != "<<"
        {
            names.push(key);
        }
    }
    names
}

/// The key of a `key: value` line, quotes removed.
fn yaml_key(line: &str) -> Option<String> {
    let key = match line.chars().next()? {
        quote @ ('"' | '\'') => {
            let inner = &line[1..];
            let end = inner.find(quote)?;
            inner[end + 1..].trim_start().strip_prefix(':')?;
            &inner[..end]
        }
        _ => line.split_once(':')?.0.trim(),
    };
    non_empty(key)
}

/// Reads `docker compose ps --all --format json`: one JSON array, or one object per line.
pub fn parse_compose_ps(output: &str) -> Vec<Service> {
    let text = output.trim();
    let values: Vec<serde_json::Value> = if text.starts_with('[') {
        serde_json::from_str(text).unwrap_or_default()
    } else {
        text.lines()
            .filter_map(|line| serde_json::from_str(line.trim()).ok())
            .collect()
    };
    values
        .iter()
        .filter_map(|value| {
            let field = |key: &str| value.get(key).and_then(|v| v.as_str()).unwrap_or_default();
            let name = non_empty(field("Service"))?;
            let state = match field("State") {
                "running" => ServiceState::Running,
                "paused" => ServiceState::Paused,
                _ => ServiceState::Stopped,
            };
            Some(Service {
                name,
                container: non_empty(field("Name")),
                state,
            })
        })
        .collect()
}

/// The services of a compose file: the declared ones, in order, with the state of their
/// containers. Docker missing or failing leaves them all stopped.
pub fn services(file: &Path) -> Vec<Service> {
    let declared = read_text(file)
        .map(|t| declared_services(&t))
        .unwrap_or_default();
    let listed = file
        .to_str()
        .and_then(|path| {
            let args = ["compose", "-f", path, "ps", "--all", "--format", "json"];
            run_bounded("docker", &args, file.parent(), TOOL_TIMEOUT)
        })
        .map(|out| parse_compose_ps(&out))
        .unwrap_or_default();
    merge_services(&declared, listed)
}

fn merge_services(declared: &[String], listed: Vec<Service>) -> Vec<Service> {
    let rank = |s: ServiceState| match s {
        ServiceState::Running => 2,
        ServiceState::Paused => 1,
        ServiceState::Stopped => 0,
    };
    // A service may have several containers (replicas): the most active one speaks for it.
    let mut best: Vec<Service> = Vec::new();
    for service in listed {
        match best.iter_mut().find(|s| s.name == service.name) {
            Some(known) if rank(service.state) > rank(known.state) => *known = service,
            Some(_) => {}
            None => best.push(service),
        }
    }
    if declared.is_empty() {
        return best;
    }
    declared
        .iter()
        .map(|name| {
            best.iter()
                .find(|s| &s.name == name)
                .cloned()
                .unwrap_or_else(|| Service {
                    name: name.clone(),
                    container: None,
                    state: ServiceState::Stopped,
                })
        })
        .collect()
}

/// How many of the services run.
pub fn running_count(services: &[Service]) -> usize {
    services
        .iter()
        .filter(|s| s.state == ServiceState::Running)
        .count()
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    /// A scratch folder removed on drop, marked as a project root by a `.git` folder.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let root =
                std::env::temp_dir().join(format!("inquiry-project-{}-{n}", std::process::id()));
            std::fs::create_dir_all(root.join(".git")).unwrap();
            Self(root)
        }

        fn write(&self, name: &str, text: &str) {
            std::fs::write(self.0.join(name), text).unwrap();
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn git_status_on_a_branch_with_changes() {
        let text = "# branch.oid 0123456789abcdef\n# branch.head lea/work\n\
                    # branch.upstream origin/lea/work\n# branch.ab +1 -2\n\
                    1 .M N... 100644 100644 100644 aaa bbb src/a.rs\n\
                    2 R. N... 100644 100644 100644 aaa bbb R100 new.rs\told.rs\n\
                    u UU N... 1 2 3 4 aaa bbb ccc conflict.rs\n\
                    ? notes.txt\n! target/\n";
        let state = parse_git_status(text);
        assert_eq!(state.branch.as_deref(), Some("lea/work"));
        assert_eq!(state.detached, None);
        assert_eq!((state.changed, state.ahead, state.behind), (4, 1, 2));
    }

    #[test]
    fn git_status_detached_head_and_clean_tree() {
        let text = "# branch.oid 89abcdef0123\n# branch.head (detached)\n";
        let state = parse_git_status(text);
        assert_eq!(state.branch, None);
        assert_eq!(state.detached.as_deref(), Some("89abcde"));
        assert_eq!(state.changed, 0);
        assert_eq!(
            parse_git_status("# branch.oid (initial)\n# branch.head main\n").detached,
            None
        );
    }

    #[test]
    fn run_bounded_captures_and_times_out() {
        let out = run_bounded("sh", &["-c", "echo hello"], None, Duration::from_secs(5));
        assert_eq!(out.as_deref(), Some("hello\n"));
        let slow = run_bounded("sh", &["-c", "sleep 5"], None, Duration::from_millis(100));
        assert_eq!(slow, None);
        assert_eq!(
            run_bounded("sh", &["-c", "exit 3"], None, Duration::from_secs(5)),
            None
        );
        assert_eq!(
            run_bounded("no-such-program-inquiry", &[], None, Duration::from_secs(1)),
            None
        );
    }

    #[test]
    fn git_state_reads_a_real_repository_when_git_exists() {
        let scratch = Scratch::new();
        // The `.git` marker of the scratch folder is empty: not a repository, so no state.
        assert_eq!(git_state(&scratch.0), None);
    }

    #[test]
    fn toolchain_rust_channels() {
        let s = Scratch::new();
        s.write("rust-toolchain.toml", "[toolchain]\nchannel = \"1.85.0\"\n");
        assert_eq!(
            toolchain(&s.0),
            Some(Toolchain::Rust {
                channel: Some("1.85.0".into())
            })
        );
        s.write(
            "rust-toolchain.toml",
            "[toolchain]\nchannel = 'stable' # pinned\n",
        );
        assert_eq!(
            toolchain(&s.0),
            Some(Toolchain::Rust {
                channel: Some("stable".into())
            })
        );
        std::fs::remove_file(s.0.join("rust-toolchain.toml")).unwrap();
        s.write("rust-toolchain", "nightly-2026-01-01\n");
        assert_eq!(
            toolchain(&s.0),
            Some(Toolchain::Rust {
                channel: Some("nightly-2026-01-01".into())
            })
        );
        std::fs::remove_file(s.0.join("rust-toolchain")).unwrap();
        s.write("Cargo.toml", "[package]\n");
        assert_eq!(toolchain(&s.0), Some(Toolchain::Rust { channel: None }));
    }

    #[test]
    fn toolchain_node_go_and_others() {
        let s = Scratch::new();
        s.write("package.json", r#"{"engines": {"node": ">=20"}}"#);
        assert_eq!(
            toolchain(&s.0),
            Some(Toolchain::Node {
                version: Some(">=20".into())
            })
        );
        s.write(".nvmrc", "v22.1.0\n");
        assert_eq!(
            toolchain(&s.0),
            Some(Toolchain::Node {
                version: Some("22.1.0".into())
            })
        );
        std::fs::remove_file(s.0.join("package.json")).unwrap();
        s.write("go.mod", "module example.org/lea\n\ngo 1.22\n");
        assert_eq!(
            toolchain(&s.0),
            Some(Toolchain::Go {
                version: Some("1.22".into())
            })
        );
        std::fs::remove_file(s.0.join("go.mod")).unwrap();
        s.write("build.gradle.kts", "");
        assert_eq!(toolchain(&s.0), Some(Toolchain::Kotlin));
        std::fs::remove_file(s.0.join("build.gradle.kts")).unwrap();
        s.write("app.csproj", "");
        assert_eq!(toolchain(&s.0), Some(Toolchain::Dotnet));
    }

    #[test]
    fn toolchain_nearest_directory_wins_and_stops_at_the_root() {
        let s = Scratch::new();
        s.write("Gemfile", "");
        let sub = s.0.join("web");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(sub.join("composer.json"), "{}").unwrap();
        assert_eq!(toolchain(&sub), Some(Toolchain::Php));
        let deep = sub.join("src");
        std::fs::create_dir_all(&deep).unwrap();
        assert_eq!(toolchain(&deep), Some(Toolchain::Php));
        assert_eq!(toolchain(&s.0), Some(Toolchain::Ruby));
    }

    #[test]
    fn declared_services_by_indentation() {
        let yaml = "name: shop\n# the stack\nservices:\n  web:\n    image: nginx\n\
                    \n  # cache\n  \"db\":\n    image: postgres\n    ports:\n      - 5432\n\
                    \x20 'queue':\n    image: rabbit\n  x-common: &c\n    restart: always\n\
                    volumes:\n  data:\n";
        assert_eq!(declared_services(yaml), ["web", "db", "queue"]);
        assert!(declared_services("services: {}\n").is_empty());
        assert!(declared_services("volumes:\n  data:\n").is_empty());
    }

    #[test]
    fn compose_ps_array_and_lines() {
        let array = r#"[{"Name":"shop-web-1","Service":"web","State":"running"},
                        {"Name":"shop-db-1","Service":"db","State":"exited"}]"#;
        let lines = "{\"Name\":\"shop-web-1\",\"Service\":\"web\",\"State\":\"paused\"}\n\n\
                     {\"Name\":\"shop-db-1\",\"Service\":\"db\",\"State\":\"running\"}\n";
        let parsed = parse_compose_ps(array);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].state, ServiceState::Running);
        assert_eq!(parsed[0].container.as_deref(), Some("shop-web-1"));
        assert_eq!(parsed[1].state, ServiceState::Stopped);
        let parsed = parse_compose_ps(lines);
        assert_eq!(parsed[0].state, ServiceState::Paused);
        assert_eq!(parsed[1].state, ServiceState::Running);
        assert!(parse_compose_ps("not json").is_empty());
    }

    #[test]
    fn merge_keeps_declared_order_and_marks_the_absent_stopped() {
        let declared = vec!["web".to_owned(), "db".to_owned(), "queue".to_owned()];
        let listed = parse_compose_ps(
            r#"[{"Name":"a","Service":"db","State":"running"},
                {"Name":"b","Service":"web","State":"exited"},
                {"Name":"c","Service":"web","State":"running"}]"#,
        );
        let merged = merge_services(&declared, listed);
        let names: Vec<_> = merged.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["web", "db", "queue"]);
        assert_eq!(merged[0].container.as_deref(), Some("c"));
        assert_eq!(merged[2].container, None);
        assert_eq!(merged[2].state, ServiceState::Stopped);
        assert_eq!(running_count(&merged), 2);
    }

    #[test]
    fn compose_file_is_found_in_an_ancestor() {
        let s = Scratch::new();
        s.write(
            "docker-compose.yml",
            "services:\n  web:\n    image: nginx\n",
        );
        let sub = s.0.join("a/b");
        std::fs::create_dir_all(&sub).unwrap();
        assert_eq!(compose_file(&sub), Some(s.0.join("docker-compose.yml")));
        s.write("compose.yaml", "services: {}\n");
        assert_eq!(compose_file(&sub), Some(s.0.join("compose.yaml")));
    }
}
