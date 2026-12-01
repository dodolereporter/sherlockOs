//! pacman, for the packages server (lots A-15 and A-15p, ADR 0038, ADR 0057): the installed
//! packages (`pacman -Qi`), the repositories (`pacman -Ss`, `pacman -Si`), what an installation
//! or a removal would do (`pacman -S --print`, `pacman -R --print`, which need no right and take
//! no lock), then that same change made through polkit (`pkexec pacman`). The updates are those
//! of `sherlockos-update`: the plan its last check left, then the whole system updated by it,
//! through polkit. Never `sudo`, never a shell; every name checked before it is given, after
//! `--`; fixed arguments, an emptied environment, a time limit and a bounded output.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use crate::own_server::{cut, plain};

/// How long a read or a simulation may run; an applied change (polkit's password, the
/// downloads, pacman's transaction, a whole update).
const READ_TIMEOUT: Duration = Duration::from_secs(60);
const APPLY_TIMEOUT: Duration = Duration::from_secs(30 * 60);
/// Bytes read of each output.
const MAX_OUTPUT: u64 = 8 * 1024 * 1024;
/// Changes of one plan at most.
const MAX_CHANGES: usize = 2000;
/// Never removed, with every package `base` depends on: what starts the system, lets the user
/// in, and updates it.
const PROTECTED: [&str; 11] = [
    "base",
    "filesystem",
    "glibc",
    "pacman",
    "systemd",
    "linux",
    "linux-lts",
    "grub",
    "polkit",
    "sherlockos-update",
    "sherlockos-keyring",
];
/// The results of `sherlockos-update` whose plan is still to install.
const PENDING: [&str; 4] = ["available", "ready", "waiting", "held"];

/// Where the programs are: the usual places, fakes in the tests.
#[derive(Debug, Clone)]
pub struct Pacman {
    pub pacman: PathBuf,
    pub vercmp: PathBuf,
    pub pkexec: PathBuf,
    /// `sherlockos-update`, and the folder where it leaves its state and its plan.
    pub update: PathBuf,
    pub update_state: PathBuf,
}

impl Default for Pacman {
    fn default() -> Self {
        Self {
            pacman: PathBuf::from("/usr/bin/pacman"),
            vercmp: PathBuf::from("/usr/bin/vercmp"),
            pkexec: PathBuf::from("/usr/bin/pkexec"),
            update: PathBuf::from("/usr/lib/sherlockos/sherlockos-update"),
            update_state: PathBuf::from("/var/lib/sherlockos-update"),
        }
    }
}

/// A package's name, checked: what Arch accepts (`[a-z0-9@._+-]`, 1 to 128 bytes, starting with
/// a letter or a digit). Never an option (`-…`), a version constraint (`=…`, `>…`), a repository
/// (`extra/…`), a pattern (`*`) nor a space.
pub fn package_name(name: &str) -> Result<String, String> {
    let ok = (1..=128).contains(&name.len())
        && name.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "@._+-".contains(c));
    if ok {
        Ok(name.to_owned())
    } else {
        Err(format!("paquet : nom invalide « {} »", plain(name, 64)))
    }
}

/// A version as pacman prints it (`[epoch:]version-release`): `[0-9A-Za-z._+:~-]`, starting with
/// a letter or a digit.
fn version(text: &str) -> Option<String> {
    let ok = (1..=128).contains(&text.len())
        && text.starts_with(|c: char| c.is_ascii_alphanumeric())
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._+:~-".contains(c));
    ok.then(|| text.to_owned())
}

/// A size as pacman prints it, `12.73 MiB`, in bytes.
fn size_bytes(text: &str) -> u64 {
    let mut words = text.split_whitespace();
    let number: f64 = words.next().and_then(|n| n.parse().ok()).unwrap_or(0.0);
    let unit = match words.next() {
        Some("KiB") => 1024.0,
        Some("MiB") => 1024.0 * 1024.0,
        Some("GiB") => 1024.0 * 1024.0 * 1024.0,
        _ => 1.0,
    };
    // A size is never negative nor beyond u64 here: the cast saturates anyway.
    (number * unit).max(0.0) as u64
}

/// What a program printed, and how it ended (`None`: killed by a signal).
struct Ran {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

impl Ran {
    /// The error lines pacman printed (`error: …`), for the model.
    fn errors(&self) -> String {
        let lines: Vec<&str> = self
            .stderr
            .lines()
            .chain(self.stdout.lines())
            .filter(|l| l.starts_with("error: ") || l.starts_with(":: "))
            .collect();
        if lines.is_empty() {
            return match self.code {
                Some(code) => format!("sortie en erreur (code {code})"),
                None => String::from("arrêté par un signal"),
            };
        }
        plain(&lines.join(" ; "), 400)
    }
}

/// Runs `program` with `args`, an emptied environment, no input, within `timeout`. A program
/// still running past it is killed when it can be; one that runs as root (pacman, through
/// pkexec) cannot be, and is left to finish: a package half installed is worse.
fn run(program: &Path, args: &[String], timeout: Duration) -> Result<Ran, String> {
    let name = program
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut child = Command::new(program)
        .args(args)
        .env_clear()
        .env("PATH", "/usr/bin")
        .env("LC_ALL", "C.UTF-8")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| format!("{name} est absent"))?;
    let read = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(pipe) = pipe {
                let _ = pipe.take(MAX_OUTPUT).read_to_end(&mut bytes);
            }
            String::from_utf8_lossy(&bytes).into_owned()
        })
    };
    let stdout = read(child.stdout.take().map(|p| Box::new(p) as _));
    let stderr = read(child.stderr.take().map(|p| Box::new(p) as _));
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                std::thread::spawn(move || child.wait());
                return Err(format!("{name} ne répond pas"));
            }
        }
    };
    Ok(Ran {
        code: status.code(),
        stdout: stdout.join().unwrap_or_default(),
        stderr: stderr.join().unwrap_or_default(),
    })
}

/// A package installed, as `pacman -Qi` knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub name: String,
    pub version: String,
    /// In KiB.
    pub size: u64,
    pub summary: String,
    /// The names it depends on, without their version constraints.
    pub depends: Vec<String>,
}

fn installed_of(stanza: &[(String, String)]) -> Option<Installed> {
    let name = package_name(field(stanza, "Name")?).ok()?;
    let depends = field(stanza, "Depends On")
        .unwrap_or_default()
        .split_whitespace()
        .filter(|d| *d != "None")
        .filter_map(|d| d.split(['<', '>', '=']).next())
        .map(str::to_owned)
        .collect();
    Some(Installed {
        name,
        version: field(stanza, "Version")
            .and_then(version)
            .unwrap_or_default(),
        size: size_bytes(field(stanza, "Installed Size").unwrap_or_default()) / 1024,
        summary: plain(field(stanza, "Description").unwrap_or_default(), 200),
        depends,
    })
}

/// A change of a plan.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Change {
    Install {
        name: String,
        new: String,
    },
    Upgrade {
        name: String,
        old: String,
        new: String,
    },
    Downgrade {
        name: String,
        old: String,
        new: String,
    },
    Remove {
        name: String,
        old: String,
    },
}

impl Change {
    pub fn name(&self) -> &str {
        match self {
            Self::Install { name, .. }
            | Self::Upgrade { name, .. }
            | Self::Downgrade { name, .. }
            | Self::Remove { name, .. } => name,
        }
    }

    /// One line, the same for the fingerprint and for the model.
    pub fn line(&self) -> String {
        match self {
            Self::Install { name, new } => format!("ajout {name} {new}"),
            Self::Upgrade { name, old, new } => format!("mise à jour {name} {old} → {new}"),
            Self::Downgrade { name, old, new } => format!("retour arrière {name} {old} → {new}"),
            Self::Remove { name, old } => format!("retrait {name} {old}"),
        }
    }
}

/// What is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Install,
    Remove,
    /// The whole system, by `sherlockos-update`.
    Upgrade,
}

/// What an operation would do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub operation: Operation,
    pub requested: Vec<String>,
    pub changes: Vec<Change>,
    /// The protected packages it would remove: such a plan is never applied.
    pub essential: Vec<String>,
    /// Why `sherlockos-update` holds the update back, when it does: never applied either.
    pub held: Option<String>,
    /// Bytes to download; bytes the disk gains (negative: frees).
    pub download: u64,
    pub disk: i64,
}

impl Plan {
    /// SHA-256 of the operation, the packages asked and every change with its versions, 16 hex
    /// digits: two plans that do the same thing have the same fingerprint.
    pub fn fingerprint(&self) -> String {
        let mut hash = Sha256::new();
        hash.update(format!(
            "{:?}\n{}\n",
            self.operation,
            self.requested.join(" ")
        ));
        for change in &self.changes {
            hash.update(change.line());
            hash.update("\n");
        }
        hash.finalize()[..8]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    /// Whether it does the same changes as `other`: the system has not changed in between.
    pub fn same_changes(&self, other: &Self) -> bool {
        self.operation == other.operation
            && self.requested == other.requested
            && self.changes == other.changes
            && self.essential == other.essential
            && self.held == other.held
    }
}

/// The arguments of `pacman` for `operation` on `names`, printed only or for real. The same
/// options both times, so that the change made is the one printed: `--needed` (nothing
/// reinstalled), `--noconfirm` (a conflict to remove is answered no, so the transaction fails;
/// a removal is made as printed).
fn pacman_args(operation: Operation, names: &[String], real: bool) -> Vec<String> {
    let mut args: Vec<String> = match operation {
        Operation::Install => vec!["-S".into(), "--needed".into()],
        _ => vec!["-R".into()],
    };
    args.extend(["--noconfirm".into(), "--noprogressbar".into()]);
    if !real {
        args.extend(["--print".into(), "--print-format".into(), "%n %v %s".into()]);
    }
    args.push("--".into());
    args.extend_from_slice(names);
    args
}

/// The packages of `pacman --print`'s output: name, version, and size (to download for `-S`,
/// installed for `-R`).
fn printed(output: &str) -> Result<Vec<(String, String, u64)>, String> {
    let mut targets = Vec::new();
    let unreadable = |line: &str| format!("sortie de pacman illisible : {}", plain(line, 120));
    for line in output.lines() {
        if line.starts_with(":: There are") {
            // A group, or a name several packages provide: pacman would choose for the user.
            return Err(format!(
                "ce nom ne désigne pas un paquet précis ({}) : donne le nom exact",
                plain(line, 160)
            ));
        }
        if line.trim().is_empty() || line.trim() == "there is nothing to do" {
            continue;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        let [name, new, bytes] = words[..] else {
            return Err(unreadable(line));
        };
        let name = package_name(name).map_err(|_| unreadable(line))?;
        let new = version(new).ok_or_else(|| unreadable(line))?;
        let bytes = bytes.parse().map_err(|_| unreadable(line))?;
        targets.push((name, new, bytes));
        if targets.len() > MAX_CHANGES {
            return Err(format!(
                "plus de {MAX_CHANGES} changements : trop pour un plan"
            ));
        }
    }
    Ok(targets)
}

/// The stanzas of `pacman -Qi` or `-Si`: their fields, a continued field's lines joined.
fn stanzas(text: &str) -> Vec<Vec<(String, String)>> {
    let mut all = Vec::new();
    let mut fields: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            if !fields.is_empty() {
                all.push(std::mem::take(&mut fields));
            }
        } else if line.starts_with([' ', '\t']) {
            if let Some((_, value)) = fields.last_mut() {
                value.push('\n');
                value.push_str(line.trim());
            }
        } else if let Some((key, value)) = line.split_once(':') {
            fields.push((key.trim().to_owned(), value.trim().to_owned()));
        }
    }
    if !fields.is_empty() {
        all.push(fields);
    }
    all
}

/// A field of a stanza.
pub fn field<'a>(stanza: &'a [(String, String)], key: &str) -> Option<&'a str> {
    stanza
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

/// What `sherlockos-update` left after its last check or run (`docs/updates.md`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpdateState {
    /// `up-to-date`, `available`, `held`, `ready`, `installed`…; empty when it never ran.
    pub result: String,
    pub reason: Option<String>,
    /// The updates still to install: name, version installed, new version.
    pub plan: Vec<(String, String, String)>,
}

impl UpdateState {
    /// Read from `folder`: its `state`, and its `plan` while the result says it is pending.
    pub fn read(folder: &Path) -> Self {
        let text = |name: &str| {
            let mut text = String::new();
            let _ = std::fs::File::open(folder.join(name))
                .and_then(|f| f.take(MAX_OUTPUT).read_to_string(&mut text));
            text
        };
        let state = text("state");
        let value = |key: &str| {
            state
                .lines()
                .rev()
                .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
                .map(|v| plain(v, 200))
        };
        let result = value("result").unwrap_or_default();
        let plan = if PENDING.contains(&result.as_str()) {
            text("plan")
                .lines()
                .take(MAX_CHANGES)
                .filter_map(|line| {
                    let words: Vec<&str> = line.split_whitespace().collect();
                    let [name, old, new] = words[..] else {
                        return None;
                    };
                    Some((package_name(name).ok()?, version(old)?, version(new)?))
                })
                .collect()
        } else {
            Vec::new()
        };
        Self {
            result,
            reason: value("reason").filter(|r| !r.is_empty()),
            plan,
        }
    }

    /// How many updates wait for the user: downloaded or found, not installed by themselves.
    pub fn waiting(&self) -> usize {
        match self.result.as_str() {
            "available" | "ready" => self.plan.len(),
            _ => 0,
        }
    }
}

impl Pacman {
    /// The packages installed, or those of `names` only.
    pub fn installed(&self, names: &[String]) -> Result<Vec<Installed>, String> {
        let mut args = vec![String::from("-Qi"), "--".into()];
        args.extend_from_slice(names);
        let ran = run(&self.pacman, &args, READ_TIMEOUT)?;
        // 1: some of `names` are not installed, the others are listed.
        if !matches!(ran.code, Some(0 | 1)) {
            return Err(format!("pacman refuse : {}", ran.errors()));
        }
        Ok(stanzas(&ran.stdout)
            .iter()
            .filter_map(|s| installed_of(s))
            .collect())
    }

    /// The packages never removed: `PROTECTED`, and what the installed `base` depends on.
    pub fn protected(&self) -> Result<Vec<String>, String> {
        let mut names: Vec<String> = PROTECTED.iter().map(|n| (*n).to_owned()).collect();
        for base in self.installed(&[String::from("base")])? {
            names.extend(base.depends);
        }
        Ok(names)
    }

    /// The packages of the repositories whose name or description match every word of `words`.
    pub fn search(&self, words: &[String]) -> Result<Vec<(String, String)>, String> {
        let mut args = vec![String::from("-Ss"), "--".into()];
        args.extend_from_slice(words);
        let ran = run(&self.pacman, &args, READ_TIMEOUT)?;
        // 1: nothing found, nothing printed.
        if !(ran.code == Some(0) || ran.code == Some(1) && ran.stdout.trim().is_empty()) {
            return Err(format!("pacman refuse : {}", ran.errors()));
        }
        let mut found = Vec::new();
        let mut lines = ran.stdout.lines().peekable();
        while let Some(line) = lines.next() {
            if line.starts_with(char::is_whitespace) {
                continue;
            }
            // `extra/steam 1.0.0.85-1 [installed]`, then its description, indented.
            let name = line
                .split_whitespace()
                .next()
                .and_then(|n| n.rsplit_once('/'))
                .and_then(|(_, n)| package_name(n).ok());
            let summary = lines
                .next_if(|l| l.starts_with(char::is_whitespace))
                .map(|l| plain(l.trim(), 200))
                .unwrap_or_default();
            if let Some(name) = name {
                found.push((name, summary));
            }
        }
        Ok(found)
    }

    /// The stanzas of `pacman -Si` for `names`, the repository pacman installs from first.
    pub fn show(&self, names: &[String]) -> Result<Vec<Vec<(String, String)>>, String> {
        let mut args = vec![String::from("-Si"), "--".into()];
        args.extend_from_slice(names);
        let ran = run(&self.pacman, &args, READ_TIMEOUT)?;
        if ran.code != Some(0) {
            return Err(format!("paquet inconnu des dépôts : {}", ran.errors()));
        }
        Ok(stanzas(&ran.stdout))
    }

    /// Whether `new` is older than `old`, by pacman's own `vercmp`.
    fn older(&self, old: &str, new: &str) -> Result<bool, String> {
        let ran = run(
            &self.vercmp,
            &[old.to_owned(), new.to_owned()],
            READ_TIMEOUT,
        )?;
        match ran.stdout.trim().parse::<i32>() {
            Ok(order) if ran.code == Some(0) => Ok(order > 0),
            _ => Err(String::from("vercmp ne compare pas ces versions")),
        }
    }

    /// The state `sherlockos-update` left.
    pub fn update_state(&self) -> UpdateState {
        UpdateState::read(&self.update_state)
    }

    /// What `operation` on `requested` would do: from pacman's printed transaction for an
    /// installation or a removal, with the sizes and the protected packages it would remove;
    /// from the plan of `sherlockos-update` for the whole system's update.
    pub fn plan(&self, operation: Operation, requested: &[String]) -> Result<Plan, String> {
        let mut plan = Plan {
            operation,
            requested: requested.to_vec(),
            changes: Vec::new(),
            essential: Vec::new(),
            held: None,
            download: 0,
            disk: 0,
        };
        if operation == Operation::Upgrade {
            let state = self.update_state();
            if state.result.is_empty() {
                return Err(String::from(
                    "sherlockos-update n'a encore rien vérifié sur ce système",
                ));
            }
            plan.changes = (state.plan.iter())
                .map(|(name, old, new)| Change::Upgrade {
                    name: name.clone(),
                    old: old.clone(),
                    new: new.clone(),
                })
                .collect();
            if state.result == "held" {
                plan.held = Some(state.reason.unwrap_or_default());
            }
            return Ok(plan);
        }
        let ran = run(
            &self.pacman,
            &pacman_args(operation, requested, false),
            READ_TIMEOUT,
        )?;
        if ran.code != Some(0) {
            return Err(format!("pacman refuse : {}", ran.errors()));
        }
        let targets = printed(&ran.stdout)?;
        let names: Vec<String> = targets.iter().map(|t| t.0.clone()).collect();
        let touched = if names.is_empty() {
            Vec::new()
        } else {
            self.installed(&names)?
        };
        // Every name asked is the package changed, or one installed already: never a group nor
        // a provider pacman would choose.
        let asked_installed = self.installed(requested)?;
        if let Some(name) = requested.iter().find(|name| {
            !names.contains(name)
                && (operation == Operation::Remove
                    || !asked_installed.iter().any(|p| &p.name == *name))
        }) {
            return Err(format!(
                "ce nom ne désigne pas un paquet précis ({name}) : donne le nom exact"
            ));
        }
        for (name, new, bytes) in &targets {
            let old = touched.iter().find(|p| &p.name == name);
            let change = match (operation, old) {
                (Operation::Remove, _) => {
                    plan.disk -= i64::try_from(*bytes).unwrap_or(i64::MAX);
                    Change::Remove {
                        name: name.clone(),
                        old: new.clone(),
                    }
                }
                (_, None) => Change::Install {
                    name: name.clone(),
                    new: new.clone(),
                },
                (_, Some(old)) if self.older(&old.version, new)? => Change::Downgrade {
                    name: name.clone(),
                    old: old.version.clone(),
                    new: new.clone(),
                },
                (_, Some(old)) => Change::Upgrade {
                    name: name.clone(),
                    old: old.version.clone(),
                    new: new.clone(),
                },
            };
            plan.changes.push(change);
        }
        if operation == Operation::Remove {
            let protected = self.protected()?;
            plan.essential = names
                .iter()
                .filter(|n| protected.contains(n))
                .cloned()
                .collect();
            return Ok(plan);
        }
        plan.download = targets.iter().map(|t| t.2).sum();
        if !names.is_empty() {
            let mut seen: Vec<String> = Vec::new();
            for stanza in self.show(&names)? {
                // The first stanza of a name: the repository pacman installs from.
                let Some(name) = field(&stanza, "Name") else {
                    continue;
                };
                if seen.iter().any(|n| n == name) {
                    continue;
                }
                seen.push(name.to_owned());
                let bytes = size_bytes(field(&stanza, "Installed Size").unwrap_or_default());
                plan.disk += i64::try_from(bytes).unwrap_or(i64::MAX);
            }
        }
        for package in &touched {
            plan.disk -= i64::try_from(package.size * 1024).unwrap_or(i64::MAX);
        }
        Ok(plan)
    }

    /// Makes the change of `plan`, through polkit: `pkexec pacman` with the arguments printed
    /// before, or `pkexec sherlockos-update run --now` for the whole system. polkit asks the
    /// user for a password where its policy wants one.
    pub fn apply(&self, plan: &Plan) -> Result<String, String> {
        let mut args = vec![String::from("--disable-internal-agent")];
        let what = match plan.operation {
            Operation::Upgrade => {
                args.push(self.update.to_string_lossy().into_owned());
                args.extend(["run".into(), "--now".into()]);
                "sherlockos-update"
            }
            operation => {
                args.push(self.pacman.to_string_lossy().into_owned());
                args.extend(pacman_args(operation, &plan.requested, true));
                "pacman"
            }
        };
        let ran = run(&self.pkexec, &args, APPLY_TIMEOUT)?;
        match ran.code {
            Some(0) if plan.operation == Operation::Upgrade => {
                let state = self.update_state();
                let reason = state.reason.map(|r| format!(" ({r})")).unwrap_or_default();
                Ok(format!("sherlockos-update : {}{reason}", state.result))
            }
            Some(0) => {
                let tail: Vec<&str> = ran.stdout.lines().rev().take(5).collect();
                Ok(cut(&plain(&tail.join(" ; "), 600), 600))
            }
            // pkexec: the user dismissed the dialog, or is not authorized.
            Some(126 | 127) => Err(String::from(
                "refusé par polkit : l'autorisation n'a pas été donnée",
            )),
            _ => Err(format!("{what} a échoué : {}", ran.errors())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_never_options_patterns_nor_versions() {
        for good in [
            "r",
            "steam",
            "lib32-mesa",
            "gtk4",
            "libc++",
            "python-pyqt5",
            "0ad",
        ] {
            assert!(package_name(good).is_ok(), "{good}");
        }
        for bad in [
            "",
            "-y",
            "--overwrite=*",
            "--config=/tmp/x",
            "Steam",
            "sl=5.0",
            "sl>=5",
            "extra/sl",
            "lib*",
            "a b",
            "a;reboot",
            ".hidden",
            "../x",
            "sl\n",
        ] {
            assert!(package_name(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_printed_transaction_read_into_targets() {
        let output = "steam 1.0.0.85-1 3000000\nlib32-mesa 1:25.2.7-1 9000000\n";
        assert_eq!(
            printed(output).unwrap(),
            [
                ("steam".into(), "1.0.0.85-1".into(), 3_000_000),
                ("lib32-mesa".into(), "1:25.2.7-1".into(), 9_000_000),
            ]
        );
        assert!(printed(" there is nothing to do\n").unwrap().is_empty());
        assert!(printed(":: There are 3 providers available for java-runtime:\n").is_err());
        assert!(printed("--evil 1.0 1\n").is_err());
        assert!(printed("sl $(reboot) 1\n").is_err());
        assert!(printed("sl 1.0\n").is_err());
    }

    #[test]
    fn stanzas_sizes_and_the_state_of_the_updates() {
        let text = "Name            : steam\nVersion         : 1.0.0.85-1\n\
            Description     : Valve's digital software delivery system\n\
            Depends On      : bash  glibc>=2.40  lib32-libgl\n\
            Optional Deps   : a: one\n                  b: two\n\
            Installed Size  : 12.50 MiB\n\nName            : base\nDepends On      : None\n";
        let all = stanzas(text);
        assert_eq!(all.len(), 2);
        let steam = installed_of(&all[0]).unwrap();
        assert_eq!(steam.size, 12_800);
        assert_eq!(steam.depends, ["bash", "glibc", "lib32-libgl"]);
        assert_eq!(field(&all[0], "Optional Deps"), Some("a: one\nb: two"));
        assert!(installed_of(&all[1]).unwrap().depends.is_empty());
        assert_eq!(size_bytes("850.00 KiB"), 870_400);
        assert_eq!(size_bytes("0.00 B"), 0);

        let dir = std::env::temp_dir().join(format!("sherlockd-update-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("plan"), "glibc 2.40-1 2.40-2\nbad line\n").unwrap();
        std::fs::write(dir.join("state"), "checked=x\nresult=ready\navailable=1\n").unwrap();
        let ready = UpdateState::read(&dir);
        assert_eq!(
            ready.plan,
            [("glibc".into(), "2.40-1".into(), "2.40-2".into())]
        );
        assert_eq!(ready.waiting(), 1);
        // Once installed, the plan left behind is not pending any more.
        std::fs::write(dir.join("state"), "result=installed\ninstalled=1\n").unwrap();
        assert!(UpdateState::read(&dir).plan.is_empty());
        std::fs::write(
            dir.join("state"),
            "result=held\nreason=linux without nvidia\n",
        )
        .unwrap();
        let held = UpdateState::read(&dir);
        assert_eq!(held.waiting(), 0);
        assert_eq!(held.reason.as_deref(), Some("linux without nvidia"));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(UpdateState::read(&dir), UpdateState::default());
    }

    #[test]
    fn applied_with_the_printed_arguments() {
        let names = vec![String::from("sl")];
        let printed = pacman_args(Operation::Install, &names, false);
        let real = pacman_args(Operation::Install, &names, true);
        assert_eq!(
            printed.join(" "),
            "-S --needed --noconfirm --noprogressbar --print --print-format %n %v %s -- sl"
        );
        assert_eq!(
            real.join(" "),
            "-S --needed --noconfirm --noprogressbar -- sl"
        );
        assert_eq!(
            pacman_args(Operation::Remove, &names, true).join(" "),
            "-R --noconfirm --noprogressbar -- sl"
        );
    }
}
