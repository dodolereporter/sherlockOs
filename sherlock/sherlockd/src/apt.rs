//! APT, for the packages server (lot A-15, ADR 0038): the installed packages (`dpkg-query`), the
//! repositories (`apt-cache`), and what an installation, a removal or an update would do
//! (`apt-get --simulate`, which needs no right), then that same change made through polkit
//! (`pkexec apt-get`). Never `sudo`, never a shell; every name checked before it is given, after
//! `--`; fixed arguments, an emptied environment, a time limit and a bounded output.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use crate::own_server::{cut, plain};

/// How long a read or a simulation may run; an applied change (polkit's password, the
/// downloads, dpkg).
const READ_TIMEOUT: Duration = Duration::from_secs(60);
const APPLY_TIMEOUT: Duration = Duration::from_secs(30 * 60);
/// Bytes read of each output.
const MAX_OUTPUT: u64 = 8 * 1024 * 1024;
/// Changes of one plan at most.
const MAX_CHANGES: usize = 2000;

/// Where the programs are: the usual places, fakes in the tests.
#[derive(Debug, Clone)]
pub struct Apt {
    pub apt_get: PathBuf,
    pub apt_cache: PathBuf,
    pub dpkg_query: PathBuf,
    pub pkexec: PathBuf,
}

impl Default for Apt {
    fn default() -> Self {
        Self {
            apt_get: PathBuf::from("/usr/bin/apt-get"),
            apt_cache: PathBuf::from("/usr/bin/apt-cache"),
            dpkg_query: PathBuf::from("/usr/bin/dpkg-query"),
            pkexec: PathBuf::from("/usr/bin/pkexec"),
        }
    }
}

/// A package's name, checked: what Debian accepts (`[a-z0-9][a-z0-9+.-]+`, 2 to 128 bytes), an
/// architecture after `:` at most. Never an option (`-…`), a version (`=…`), a release (`/…`),
/// a pattern (`?…`, `~…`, `*`) nor a space.
pub fn package_name(name: &str) -> Result<String, String> {
    let (stem, arch) = match name.split_once(':') {
        Some((stem, arch)) => (stem, Some(arch)),
        None => (name, None),
    };
    let stem_ok = (2..=128).contains(&stem.len())
        && stem.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && stem
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "+.-".contains(c));
    let arch_ok = arch.is_none_or(|a| {
        (1..=16).contains(&a.len())
            && a.starts_with(|c: char| c.is_ascii_lowercase())
            && a.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    });
    if stem_ok && arch_ok {
        Ok(name.to_owned())
    } else {
        Err(format!("paquet : nom invalide « {} »", plain(name, 64)))
    }
}

/// A version as APT prints it: `[0-9A-Za-z.+~:-]`, starting with a letter or a digit.
fn version(text: &str) -> Option<String> {
    let ok = (1..=128).contains(&text.len())
        && text.starts_with(|c: char| c.is_ascii_alphanumeric())
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".+~:-".contains(c));
    ok.then(|| text.to_owned())
}

/// What a program printed, and how it ended (`None`: killed by a signal).
struct Ran {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

impl Ran {
    /// The error lines APT printed (`E: …`), for the model.
    fn errors(&self) -> String {
        let lines: Vec<&str> = self
            .stderr
            .lines()
            .chain(self.stdout.lines())
            .filter(|l| l.starts_with("E: "))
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
/// still running past it is killed when it can be; one that runs as root (dpkg, through
/// pkexec) cannot be, and is left to finish: a package half installed is worse.
fn run(program: &Path, args: &[String], timeout: Duration) -> Result<Ran, String> {
    let name = program
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut child = Command::new(program)
        .args(args)
        .env_clear()
        .env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin")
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

/// A package as `dpkg-query` knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub name: String,
    pub version: String,
    /// `ii` for an installed package.
    pub status: String,
    /// In KiB.
    pub size: u64,
    /// Essential, protected or required: never removed.
    pub essential: bool,
    pub summary: String,
}

/// The format given to `dpkg-query`, one line per package.
const DPKG_FORMAT: &str = "${binary:Package}\\t${Version}\\t${db:Status-Abbrev}\\t\
    ${Installed-Size}\\t${Essential}\\t${Priority}\\t${Protected}\\t${binary:Summary}\\n";

fn installed_line(line: &str) -> Option<Installed> {
    let fields: Vec<&str> = line.split('\t').collect();
    let [
        name,
        version,
        status,
        size,
        essential,
        priority,
        protected,
        summary,
    ] = fields[..]
    else {
        return None;
    };
    Some(Installed {
        name: name.to_owned(),
        version: version.to_owned(),
        status: status.trim().to_owned(),
        size: size.parse().unwrap_or(0),
        essential: essential == "yes" || protected == "yes" || priority == "required",
        summary: plain(summary, 200),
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

    /// The version it brings, if any.
    fn brought(&self) -> Option<&str> {
        match self {
            Self::Install { new, .. } | Self::Upgrade { new, .. } | Self::Downgrade { new, .. } => {
                Some(new)
            }
            Self::Remove { .. } => None,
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

/// What is asked of APT.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Install,
    Remove,
    /// The given packages, or every one when none is given.
    Upgrade,
}

/// What an operation would do, computed by APT's simulation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub operation: Operation,
    pub requested: Vec<String>,
    pub changes: Vec<Change>,
    /// The essential packages it would remove: such a plan is never applied.
    pub essential: Vec<String>,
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
    }
}

/// The arguments of `apt-get` for `operation` on `names`, simulated or for real. The same
/// options both times, so that the change made is the one simulated.
fn apt_get_args(operation: Operation, names: &[String], real: Option<&Plan>) -> Vec<String> {
    let mut args: Vec<String> = ["-q", "-o", "Dpkg::Options::=--force-confdef"]
        .into_iter()
        .chain(["-o", "Dpkg::Options::=--force-confold"])
        .map(String::from)
        .collect();
    args.push(String::from(if real.is_some() {
        "--assume-yes"
    } else {
        "--simulate"
    }));
    match (operation, names.is_empty()) {
        (Operation::Install, _) => args.push("install".into()),
        (Operation::Remove, _) => args.push("remove".into()),
        (Operation::Upgrade, true) => args.push("upgrade".into()),
        (Operation::Upgrade, false) => args.extend(["install".into(), "--only-upgrade".into()]),
    }
    // For real: nothing removed that the plan did not show, and the asked packages at the
    // version it showed.
    let mut names = names.to_vec();
    if let Some(plan) = real {
        if !plan
            .changes
            .iter()
            .any(|c| matches!(c, Change::Remove { .. }))
        {
            args.push("--no-remove".into());
        }
        for name in &mut names {
            if let Some(new) = plan
                .changes
                .iter()
                .find(|c| c.name() == name)
                .and_then(Change::brought)
            {
                *name = format!("{name}={new}");
            }
        }
    }
    args.push("--".into());
    args.extend(names);
    args
}

/// The changes of `apt-get --simulate`'s output, and whether it warned of an essential package
/// removed.
/// The names of the `Inst` lines of a simulation whose origin is a security repository.
fn security_lines(output: &str) -> Vec<String> {
    let mut names: Vec<String> = output
        .lines()
        .filter_map(|line| line.strip_prefix("Inst "))
        .filter(|rest| {
            let origin = rest.rsplit_once('(').map_or("", |(_, o)| o);
            origin.contains("Debian-Security:") || origin.contains("-security")
        })
        .filter_map(|rest| rest.split_whitespace().next())
        .filter_map(|name| package_name(name).ok())
        .collect();
    names.dedup();
    names
}

fn simulated(output: &str) -> Result<(Vec<Change>, bool), String> {
    let mut changes = Vec::new();
    let mut warned = false;
    let unreadable = |line: &str| format!("sortie d'apt illisible : {}", plain(line, 120));
    for line in output.lines() {
        if line.starts_with("Note, selecting") {
            // A virtual package, a pattern: APT chose another package than the name given.
            return Err(format!(
                "ce nom ne désigne pas un paquet précis ({}) : donne le nom exact",
                plain(line, 160)
            ));
        }
        if line.starts_with("WARNING: The following essential packages will be removed") {
            warned = true;
        }
        let Some((kind, rest)) = line.split_once(' ') else {
            continue;
        };
        if !matches!(kind, "Inst" | "Remv" | "Purg") {
            continue;
        }
        let mut words = rest.split_whitespace();
        let name = words
            .next()
            .and_then(|n| package_name(n).ok())
            .ok_or_else(|| unreadable(line))?;
        let mut next = words.next();
        let old = match next.and_then(|w| w.strip_prefix('[')?.strip_suffix(']')) {
            Some(old) => {
                next = words.next();
                Some(version(old).ok_or_else(|| unreadable(line))?)
            }
            None => None,
        };
        let new = next.and_then(|w| w.strip_prefix('(')).and_then(version);
        let change = match (kind, old, new) {
            ("Inst", None, Some(new)) => Change::Install { name, new },
            // APT prints `[old] (new …)`; a lower new version is a downgrade, which
            // `--assume-yes` refuses to make: shown as such.
            ("Inst", Some(old), Some(new)) if is_downgrade(output, &name) => {
                Change::Downgrade { name, old, new }
            }
            ("Inst", Some(old), Some(new)) => Change::Upgrade { name, old, new },
            ("Remv" | "Purg", Some(old), _) => Change::Remove { name, old },
            _ => return Err(unreadable(line)),
        };
        changes.push(change);
        if changes.len() > MAX_CHANGES {
            return Err(format!(
                "plus de {MAX_CHANGES} changements : trop pour un plan"
            ));
        }
    }
    Ok((changes, warned))
}

/// Whether APT announced `name` among the packages it downgrades.
fn is_downgrade(output: &str, name: &str) -> bool {
    let mut lines = output.lines();
    while let Some(line) = lines.next() {
        if line.starts_with("The following packages will be DOWNGRADED") {
            return lines
                .take_while(|l| l.starts_with(' '))
                .any(|l| l.split_whitespace().any(|w| w == name));
        }
    }
    false
}

/// One stanza of `apt-cache show`: its fields, a continued field's lines joined.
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
            fields.push((key.to_owned(), value.trim().to_owned()));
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

impl Apt {
    /// The packages `dpkg-query` knows, or those of `names` only.
    pub fn installed(&self, names: &[String]) -> Result<Vec<Installed>, String> {
        let mut args = vec![String::from("-W"), format!("-f={DPKG_FORMAT}"), "--".into()];
        args.extend_from_slice(names);
        let ran = run(&self.dpkg_query, &args, READ_TIMEOUT)?;
        // 1: some of `names` are unknown, the others are listed.
        if !matches!(ran.code, Some(0 | 1)) {
            return Err(format!("dpkg-query refuse : {}", plain(&ran.stderr, 300)));
        }
        Ok(ran.stdout.lines().filter_map(installed_line).collect())
    }

    /// The packages of the repositories whose name or description match every word of `words`.
    pub fn search(&self, words: &[String]) -> Result<Vec<(String, String)>, String> {
        let mut args = vec![String::from("search"), "--".into()];
        args.extend_from_slice(words);
        let ran = run(&self.apt_cache, &args, READ_TIMEOUT)?;
        if ran.code != Some(0) {
            return Err(format!("apt-cache refuse : {}", ran.errors()));
        }
        Ok(ran
            .stdout
            .lines()
            .filter_map(|l| l.split_once(" - "))
            .filter(|(name, _)| package_name(name).is_ok())
            .map(|(name, summary)| (name.to_owned(), plain(summary, 200)))
            .collect())
    }

    /// The stanzas of `apt-cache show` for `names` (`name` or `name=version`), the candidate
    /// version only.
    pub fn show(&self, names: &[String]) -> Result<Vec<Vec<(String, String)>>, String> {
        let mut args = vec![
            String::from("show"),
            "--no-all-versions".into(),
            "--".into(),
        ];
        args.extend_from_slice(names);
        let ran = run(&self.apt_cache, &args, READ_TIMEOUT)?;
        if ran.code != Some(0) {
            return Err(format!("paquet inconnu des dépôts : {}", ran.errors()));
        }
        Ok(stanzas(&ran.stdout))
    }

    /// What `operation` on `requested` would do, from APT's simulation, with its sizes and the
    /// essential packages it would remove.
    /// The packages a full upgrade would take from a security repository (`Debian-Security`,
    /// `…-security`), as APT's simulation lists them from the lists it has (lot A-22): what
    /// the watcher of security updates counts. Run as the user, nothing changes.
    pub fn security_updates(&self) -> Result<Vec<String>, String> {
        let ran = run(
            &self.apt_get,
            &apt_get_args(Operation::Upgrade, &[], None),
            READ_TIMEOUT,
        )?;
        if ran.code != Some(0) {
            return Err(format!("apt refuse : {}", ran.errors()));
        }
        Ok(security_lines(&ran.stdout))
    }

    pub fn plan(&self, operation: Operation, requested: &[String]) -> Result<Plan, String> {
        let ran = run(
            &self.apt_get,
            &apt_get_args(operation, requested, None),
            READ_TIMEOUT,
        )?;
        if ran.code != Some(0) {
            return Err(format!("apt refuse : {}", ran.errors()));
        }
        let (changes, warned) = simulated(&ran.stdout)?;
        // What the disk holds now of what changes; what the repositories give.
        let touched: Vec<String> = changes
            .iter()
            .filter(|c| !matches!(c, Change::Install { .. }))
            .map(|c| c.name().to_owned())
            .collect();
        let known = if touched.is_empty() {
            Vec::new()
        } else {
            self.installed(&touched)?
        };
        let brought: Vec<String> = changes
            .iter()
            .filter_map(|c| c.brought().map(|new| format!("{}={new}", c.name())))
            .collect();
        let shown = if brought.is_empty() {
            Vec::new()
        } else {
            self.show(&brought)?
        };
        let (mut download, mut disk) = (0u64, 0i64);
        for stanza in &shown {
            let number = |key| field(stanza, key).and_then(|v| v.parse::<i64>().ok());
            download += number("Size")
                .and_then(|n| u64::try_from(n).ok())
                .unwrap_or(0);
            disk += number("Installed-Size").unwrap_or(0) * 1024;
        }
        for package in &known {
            disk -= i64::try_from(package.size).unwrap_or(0) * 1024;
        }
        let removed = |name: &str| {
            changes
                .iter()
                .any(|c| matches!(c, Change::Remove { name: n, .. } if n == name))
        };
        let mut essential: Vec<String> = known
            .iter()
            .filter(|p| p.essential && removed(&p.name))
            .map(|p| p.name.clone())
            .collect();
        if warned && essential.is_empty() {
            essential.push(String::from("(annoncé par apt)"));
        }
        Ok(Plan {
            operation,
            requested: requested.to_vec(),
            changes,
            essential,
            download,
            disk,
        })
    }

    /// Makes the change of `plan`, through polkit: `pkexec apt-get`, the same arguments as its
    /// simulation, the asked packages pinned at their version, nothing removed that it did not
    /// show. polkit asks the user for a password where its policy wants one.
    pub fn apply(&self, plan: &Plan) -> Result<String, String> {
        let mut args = vec![
            String::from("--disable-internal-agent"),
            self.apt_get.to_string_lossy().into_owned(),
        ];
        args.extend(apt_get_args(plan.operation, &plan.requested, Some(plan)));
        let ran = run(&self.pkexec, &args, APPLY_TIMEOUT)?;
        match ran.code {
            Some(0) => {
                let tail: Vec<&str> = ran.stdout.lines().rev().take(5).collect();
                Ok(cut(&plain(&tail.join(" ; "), 600), 600))
            }
            // pkexec: the user dismissed the dialog, or is not authorized.
            Some(126 | 127) => Err(String::from(
                "refusé par polkit : l'autorisation n'a pas été donnée",
            )),
            _ => Err(format!("apt a échoué : {}", ran.errors())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_never_options_patterns_nor_versions() {
        for good in [
            "sl",
            "steam-installer",
            "libgl1:i386",
            "g++",
            "libstdc++6",
            "0ad",
        ] {
            assert!(package_name(good).is_ok(), "{good}");
        }
        for bad in [
            "",
            "x",
            "-y",
            "--allow-remove-essential",
            "-oAPT::Get::x=1",
            "Steam",
            "sl=5.0",
            "sl/stable",
            "?installed",
            "~nsl",
            "lib*",
            "a b",
            "a;reboot",
            "sl:",
            "sl:-x",
            "../x",
            "sl\n",
        ] {
            assert!(package_name(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_simulation_read_into_changes() {
        let output = "NOTE: This is only a simulation!\n\
            The following packages will be DOWNGRADED:\n  old\n\
            0 upgraded, 1 newly installed, 1 to remove and 0 not upgraded.\n\
            Inst cowsay (3.03+dfsg2-8 Debian:13.8/stable [all])\n\
            Inst libzstd1 [1.5.7+dfsg-1] (1.5.7+dfsg-1+deb13u1 Debian-Security:13 [amd64])\n\
            Inst old [2.0] (1.0 Debian:13.8/stable [amd64])\n\
            Remv sl [5.02-1+b1]\n\
            Conf cowsay (3.03+dfsg2-8 Debian:13.8/stable [all])\n";
        let (changes, warned) = simulated(output).unwrap();
        assert!(!warned);
        assert_eq!(
            changes,
            [
                Change::Install {
                    name: "cowsay".into(),
                    new: "3.03+dfsg2-8".into()
                },
                Change::Upgrade {
                    name: "libzstd1".into(),
                    old: "1.5.7+dfsg-1".into(),
                    new: "1.5.7+dfsg-1+deb13u1".into()
                },
                Change::Downgrade {
                    name: "old".into(),
                    old: "2.0".into(),
                    new: "1.0".into()
                },
                Change::Remove {
                    name: "sl".into(),
                    old: "5.02-1+b1".into()
                },
            ]
        );
        assert!(simulated("Note, selecting 'mawk' instead of 'awk'\n").is_err());
        assert!(simulated("Inst --evil (1.0 x)\n").is_err());
        // The watcher of security updates (A-22): only those from a security repository.
        assert_eq!(security_lines(output), ["libzstd1"]);
        let ubuntu =
            "Inst openssl [3.0.2] (3.0.2-0ubuntu1.18 Ubuntu:22.04/jammy-security [amd64])\n";
        assert_eq!(security_lines(ubuntu), ["openssl"]);
        assert!(simulated("Inst sl ($(reboot) x)\n").is_err());
        let (_, warned) =
            simulated("WARNING: The following essential packages will be removed.\n").unwrap();
        assert!(warned);
    }

    #[test]
    fn applied_with_the_simulations_arguments_pinned_and_nothing_else_removed() {
        let plan = Plan {
            operation: Operation::Install,
            requested: vec!["sl".into()],
            changes: vec![Change::Install {
                name: "sl".into(),
                new: "5.02-1+b1".into(),
            }],
            essential: Vec::new(),
            download: 0,
            disk: 0,
        };
        let simulated = apt_get_args(Operation::Install, &plan.requested, None);
        let real = apt_get_args(Operation::Install, &plan.requested, Some(&plan));
        assert_eq!(simulated[..5], real[..5]);
        assert_eq!(
            real[5..].join(" "),
            "--assume-yes install --no-remove -- sl=5.02-1+b1"
        );
        assert_eq!(simulated[5..].join(" "), "--simulate install -- sl");
        let upgrade = apt_get_args(Operation::Upgrade, &[], None);
        assert_eq!(upgrade[5..].join(" "), "--simulate upgrade --");
        assert_eq!(plan.fingerprint().len(), 16);
    }
}
