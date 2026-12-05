//! The « Modules » page's view of the modules (lot S-30e, ADR 0060, `docs/modules.md`): which are
//! installed (`sherlockos-update module list`), what adding or removing one would change and
//! weighs (`sherlockos-update module plan add|remove <id>`, as any user, nothing locked), and the
//! change itself, the unit `sherlockos-module@<verb>-<id>.service` started through `systemctl`
//! as « Mises à jour » starts its own: polkit asks the administrator's password
//! (`50-sherlockos-module.rules`), and the run is the system's, so closing the window never stops
//! pacman. Its progress and its end are read from `/var/lib/sherlockos-update/module`. Every call
//! runs off the interface thread.

use std::collections::{BTreeSet, HashMap};
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use iced::Task;
pub use sherlock_ui::modules::Module;

/// Where the modules are read and what changes them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    /// `sherlockos-update`, whose `module` command lists, plans, adds and removes.
    pub update: OsString,
    /// The state a run leaves, one `key=value` per line.
    pub state: PathBuf,
    /// The packages installed, to tell the system's update from the module's packages.
    pub pacman: OsString,
    pub systemctl: OsString,
}

impl Default for Paths {
    fn default() -> Self {
        Self {
            update: OsString::from("/usr/lib/sherlockos/sherlockos-update"),
            state: PathBuf::from("/var/lib/sherlockos-update/module"),
            pacman: OsString::from("pacman"),
            systemctl: OsString::from("systemctl"),
        }
    }
}

/// Adding or removing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Verb {
    Add,
    Remove,
}

impl Verb {
    pub fn key(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Remove => "remove",
        }
    }
}

/// The unit that adds or removes `module`: `sherlockos-module@add-office.service`.
pub fn unit(verb: Verb, module: Module) -> String {
    format!("sherlockos-module@{}-{}.service", verb.key(), module.id())
}

/// What a module weighs, from its plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    /// Not installed: what its own packages download, in bytes.
    Download(u64),
    /// Installed: what removing it would free, in bytes.
    OnDisk(u64),
    /// No plan: no check made yet, or the plan failed.
    Unknown,
}

/// A package of a plan: its name, its version, its size (downloaded for an addition, installed
/// for a removal; 0 when pacman did not say it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    pub version: String,
    pub size: u64,
}

/// What adding or removing a module changes, as `sherlockos-update module plan` says it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    /// Packages not installed that come: the module's.
    pub added: Vec<Package>,
    /// Packages installed that come in a newer version: the system's update, made with it.
    pub updated: Vec<Package>,
    pub removed: Vec<Package>,
    /// Applications of Flathub installed or removed (WPS Office).
    pub flatpak: Vec<String>,
    /// Units started once it is added, stopped before it is removed.
    pub started: Vec<String>,
    pub stopped: Vec<String>,
    /// What stays when it is removed: its data.
    pub kept: Vec<String>,
    /// It is already as asked: installed for an addition, absent for a removal.
    pub nothing: bool,
}

impl Plan {
    pub fn download(&self) -> u64 {
        self.added.iter().chain(&self.updated).map(|p| p.size).sum()
    }

    pub fn freed(&self) -> u64 {
        self.removed.iter().map(|p| p.size).sum()
    }
}

/// Why there is no plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanError {
    /// An addition is planned on the databases of the last check, and none was made.
    NoCheck,
    /// Removing it would break a package that needs it: pacman refuses, so does the page.
    Required {
        package: String,
        by: String,
    },
    /// The package databases are missing or cannot be refreshed: no connection, most often.
    Databases,
    Failed,
}

/// Most lines read of a plan: pacman's own output, bounded anyway.
const MOST_LINES: usize = 4096;

/// Reads a plan: `install <name> <version> <size>` (the upgrade waiting included; a package of
/// `installed` is the system's update), `remove <name> <version> [<size>]`, `start`, `stop`,
/// `flatpak`, `keep`, `installed=yes|no`.
pub fn parse_plan(text: &str, installed: &BTreeSet<String>) -> Plan {
    let mut plan = Plan::default();
    for line in text.lines().take(MOST_LINES) {
        let words: Vec<&str> = line.split_whitespace().collect();
        let package = || Package {
            name: words.get(1).copied().unwrap_or_default().to_owned(),
            version: words.get(2).copied().unwrap_or_default().to_owned(),
            size: words.get(3).and_then(|s| s.parse().ok()).unwrap_or(0),
        };
        match words.as_slice() {
            ["install", name, _, ..] if installed.contains(*name) => plan.updated.push(package()),
            ["install", _, _, ..] => plan.added.push(package()),
            ["remove", _, _, ..] => plan.removed.push(package()),
            ["flatpak", app] => plan.flatpak.push((*app).to_owned()),
            ["start", unit] => plan.started.push((*unit).to_owned()),
            ["stop", unit] => plan.stopped.push((*unit).to_owned()),
            ["keep", kept] => plan.kept.push((*kept).to_owned()),
            ["installed=yes" | "installed=no"] => plan.nothing = true,
            _ => {}
        }
    }
    plan
}

/// Why a plan failed, from what the script and pacman said (in English: `LC_ALL=C`).
pub fn parse_plan_error(stderr: &str) -> PlanError {
    if stderr.contains("no check made yet") {
        return PlanError::NoCheck;
    }
    // The script's own words, and pacman's when a database is missing.
    if stderr.contains("databases are not synced") || stderr.contains("could not find database") {
        return PlanError::Databases;
    }
    // « :: removing sherlockos-module-office breaks dependency 'sherlockos-module-office'
    // required by sherlockos-desktop »
    for line in stderr.lines() {
        let Some((removing, by)) = line.split_once(" breaks dependency ") else {
            continue;
        };
        let package = removing.rsplit(' ').next().unwrap_or_default();
        let by = by.rsplit(" required by ").next().unwrap_or_default().trim();
        if !package.is_empty() && !by.is_empty() {
            return PlanError::Required {
                package: package.to_owned(),
                by: by.to_owned(),
            };
        }
    }
    PlanError::Failed
}

/// Reads `module list`: `<id> installed|absent [option-of=<id>]`. The modules this Control Room
/// does not know are left out.
pub fn parse_list(text: &str) -> Vec<(Module, bool)> {
    let mut found: Vec<(Module, bool)> = text
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let module = Module::from_id(words.next()?)?;
            match words.next()? {
                "installed" => Some((module, true)),
                "absent" => Some((module, false)),
                _ => None,
            }
        })
        .collect();
    found.sort();
    found.dedup_by_key(|(m, _)| *m);
    found
}

/// Where a run is (`step` of the state).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Check,
    Download,
    Install,
    Remove,
    Flatpak,
}

/// Why a run failed, from its `reason` (in English, for the journal).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// An update is held back: a kernel without its NVIDIA modules.
    Held,
    /// No index read yet.
    NoRelease,
    Download,
    /// No snapshot could be taken before: nothing changed.
    Snapshot,
    /// pacman failed: the snapshot taken before, to go back to.
    Pacman(Option<u32>),
    Flathub,
    Other,
}

impl Failure {
    pub fn of(reason: &str, snapshot: Option<u32>) -> Self {
        if reason.contains("held back") {
            Self::Held
        } else if reason.contains("no release followed") {
            Self::NoRelease
        } else if reason.contains("cannot be downloaded") {
            Self::Download
        } else if reason.contains("no snapshot") || reason.contains("snapshot before failed") {
            Self::Snapshot
        } else if reason.contains("pacman failed") {
            Self::Pacman(snapshot)
        } else if reason.contains("from Flathub") {
            Self::Flathub
        } else {
            Self::Other
        }
    }
}

/// How a run is, or ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Running(Option<Step>),
    Done,
    Failed(Failure),
}

/// The last run, as the state says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    /// When the state was written: a run asked since writes it again.
    pub changed: String,
    pub verb: Verb,
    pub module: Module,
    pub outcome: Outcome,
    /// The system's update made with it asks a restart.
    pub restart: bool,
}

impl Run {
    pub fn running(&self) -> bool {
        matches!(self.outcome, Outcome::Running(_))
    }
}

/// Reads the state of a run; none when it is not one this Control Room knows.
pub fn parse_run(text: &str) -> Option<Run> {
    let mut values: HashMap<&str, &str> = HashMap::new();
    for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
        values.insert(key, value);
    }
    let verb = match *values.get("action")? {
        "add" => Verb::Add,
        "remove" => Verb::Remove,
        _ => return None,
    };
    let module = Module::from_id(values.get("id")?)?;
    let snapshot = values.get("snapshot").and_then(|n| n.parse().ok());
    let outcome = match *values.get("result")? {
        "running" => Outcome::Running(match values.get("step").copied() {
            Some("check") => Some(Step::Check),
            Some("download") => Some(Step::Download),
            Some("install") => Some(Step::Install),
            Some("remove") => Some(Step::Remove),
            Some("flatpak") => Some(Step::Flatpak),
            _ => None,
        }),
        "done" => Outcome::Done,
        "failed" => Outcome::Failed(Failure::of(
            values.get("reason").copied().unwrap_or_default(),
            snapshot,
        )),
        _ => return None,
    };
    Some(Run {
        changed: values
            .get("changed")
            .copied()
            .unwrap_or_default()
            .to_owned(),
        verb,
        module,
        outcome,
        restart: values.get("restart") == Some(&"yes"),
    })
}

/// The output of `program args`, and whether it succeeded; `None` when it does not run.
fn run(program: &OsString, args: &[&str]) -> Option<(bool, String, String)> {
    let out = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| tracing::warn!(?program, %error, "did not start"))
        .ok()?;
    Some((
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    ))
}

/// The modules and whether each is installed; none when the script does not answer.
pub fn list(paths: &Paths) -> Option<Vec<(Module, bool)>> {
    match run(&paths.update, &["module", "list"])? {
        (true, out, _) => Some(parse_list(&out)),
        (false, _, err) => {
            tracing::warn!(%err, "the modules were not listed");
            None
        }
    }
}

/// The names of the packages installed.
fn installed(paths: &Paths) -> BTreeSet<String> {
    match run(&paths.pacman, &["-Qq"]) {
        Some((true, out, _)) => out.lines().map(str::to_owned).collect(),
        _ => BTreeSet::new(),
    }
}

/// What adding or removing `module` would change.
pub fn plan(paths: &Paths, verb: Verb, module: Module) -> Result<Plan, PlanError> {
    let args = ["module", "plan", verb.key(), module.id()];
    match run(&paths.update, &args) {
        Some((true, out, _)) => Ok(parse_plan(&out, &installed(paths))),
        Some((false, _, err)) => Err(parse_plan_error(&err)),
        None => Err(PlanError::Failed),
    }
}

/// The modules, and what each weighs: what it downloads when it is not installed, what it frees
/// when it is.
pub fn survey(paths: &Paths) -> Survey {
    let Some(modules) = list(paths) else {
        return Survey::default();
    };
    let installed = installed(paths);
    let sizes = modules
        .iter()
        .map(|&(module, on)| {
            // An option comes from Flathub: no package to weigh.
            if module.parent().is_some() {
                return (module, Size::Unknown);
            }
            let verb = if on { Verb::Remove } else { Verb::Add };
            let args = ["module", "plan", verb.key(), module.id()];
            let size = match run(&paths.update, &args) {
                Some((true, out, _)) => {
                    let plan = parse_plan(&out, &installed);
                    match on {
                        true if plan.freed() > 0 => Size::OnDisk(plan.freed()),
                        false if !plan.added.is_empty() => {
                            Size::Download(plan.added.iter().map(|p| p.size).sum())
                        }
                        _ => Size::Unknown,
                    }
                }
                _ => Size::Unknown,
            };
            (module, size)
        })
        .collect();
    Survey {
        modules: Some(modules),
        sizes,
    }
}

/// The modules read, and their sizes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Survey {
    /// None when `sherlockos-update` did not answer.
    pub modules: Option<Vec<(Module, bool)>>,
    pub sizes: HashMap<Module, Size>,
}

/// What systemd says of a unit: `active`, `activating`, `inactive`, `failed`…
fn active_state(paths: &Paths, verb: Verb, module: Module) -> String {
    let unit = unit(verb, module);
    run(&paths.systemctl, &["is-active", &unit])
        .map(|(_, out, _)| out.trim().to_owned())
        .unwrap_or_default()
}

/// The state of the last run, and whether the unit of the run started here (`started`) failed
/// without writing it (the script refused before its first step). A run said running whose unit
/// is no longer active was stopped (the machine went off in the middle): it is said failed.
pub fn read_run(paths: &Paths, started: Option<(Verb, Module)>) -> Reading {
    let mut run = std::fs::read_to_string(&paths.state)
        .ok()
        .and_then(|text| parse_run(&text));
    if let Some(run) = run.as_mut().filter(|r| r.running())
        && !matches!(
            active_state(paths, run.verb, run.module).as_str(),
            "active" | "activating"
        )
    {
        run.outcome = Outcome::Failed(Failure::Other);
    }
    let lost = started.is_some_and(|(verb, module)| active_state(paths, verb, module) == "failed");
    Reading { run, lost }
}

/// The state read, and whether the unit started here failed without a word.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reading {
    pub run: Option<Run>,
    pub lost: bool,
}

/// Starts the unit that adds or removes `module`, without waiting for its end: polkit asks the
/// administrator's password first. False when it was refused or did not start.
pub fn start(paths: &Paths, verb: Verb, module: Module) -> bool {
    let unit = unit(verb, module);
    match run(&paths.systemctl, &["start", "--no-block", &unit]) {
        Some((true, _, _)) => true,
        Some((false, _, err)) => {
            tracing::warn!(%unit, %err, "the module's unit was not started");
            false
        }
        None => false,
    }
}

/// A plan asked: computing, then shown until confirmed or cancelled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub verb: Verb,
    pub module: Module,
    pub plan: Option<Result<Plan, PlanError>>,
}

/// A run started here: the time of the state then, to see when it is over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Started {
    pub verb: Verb,
    pub module: Module,
    pub before: Option<String>,
}

#[derive(Debug, Clone)]
pub enum Msg {
    /// The page opens: the modules, their sizes and the last run read.
    Open,
    /// Read the run again: `READ_EVERY` passed.
    Tick,
    Surveyed(Box<Survey>),
    Read(Box<Reading>),
    /// « Ajouter… », « Retirer… »: the plan first.
    Ask(Verb, Module),
    Planned(Box<Result<Plan, PlanError>>),
    Cancel,
    /// The plan confirmed: the unit started, after the password.
    Confirm,
    Started(bool),
    Restart,
    Restarted(bool),
}

/// The page's state.
#[derive(Debug, Default)]
pub struct Modules {
    pub paths: Paths,
    /// `updates::restart` runs `systemctl reboot` from these.
    pub updates: crate::updates::Paths,
    pub survey: Option<Survey>,
    pub asked: Option<Asked>,
    pub started: Option<Started>,
    /// The module whose start polkit or systemd refused.
    pub refused: Option<Module>,
    pub run: Option<Run>,
    /// The module whose run this page follows, started here or seen running: its end is said.
    pub followed: Option<Module>,
    /// The run started here whose unit failed before it wrote anything.
    pub lost: Option<(Verb, Module)>,
    pub restart_refused: bool,
}

impl Modules {
    /// A run under way, asked here or elsewhere (Sherlock): nothing else is offered.
    pub fn busy(&self) -> bool {
        self.started.is_some() || self.run.as_ref().is_some_and(Run::running)
    }

    pub fn installed(&self, module: Module) -> Option<bool> {
        let modules = self.survey.as_ref()?.modules.as_ref()?;
        modules
            .iter()
            .find(|(m, _)| *m == module)
            .map(|(_, on)| *on)
    }

    pub fn update(&mut self, message: Msg) -> Task<Msg> {
        match message {
            Msg::Open => {
                if !self.busy() {
                    self.refused = None;
                    self.asked = None;
                }
                return Task::batch([self.read_survey(), self.read_run()]);
            }
            Msg::Tick => return self.read_run(),
            Msg::Surveyed(survey) => self.survey = Some(*survey),
            Msg::Read(reading) => {
                let Reading { run, lost } = *reading;
                let was_running = self.run.as_ref().is_some_and(Run::running);
                let mut over = false;
                if let Some(started) = &self.started
                    && let Some(run) = &run
                    && Some(&run.changed) != started.before.as_ref()
                    && (run.verb, run.module) == (started.verb, started.module)
                {
                    over = !run.running();
                    self.followed = Some(started.module);
                    if over {
                        self.started = None;
                    }
                }
                if let Some(run) = run.as_ref().filter(|r| r.running()) {
                    self.followed = Some(run.module);
                }
                // Started, the state not written since, and the unit failed: the script refused
                // before its first step.
                if lost
                    && let Some(started) = self
                        .started
                        .take_if(|s| run.as_ref().map(|r| &r.changed) == s.before.as_ref())
                {
                    self.lost = Some((started.verb, started.module));
                }
                over |= was_running && !run.as_ref().is_some_and(Run::running);
                self.run = run;
                if over {
                    return self.read_survey();
                }
            }
            Msg::Ask(verb, module) => {
                if self.busy() {
                    return Task::none();
                }
                self.refused = None;
                self.followed = None;
                self.lost = None;
                self.asked = Some(Asked {
                    verb,
                    module,
                    plan: None,
                });
                let paths = self.paths.clone();
                return Task::perform(async move { plan(&paths, verb, module) }, |plan| {
                    Msg::Planned(Box::new(plan))
                });
            }
            Msg::Planned(plan) => {
                if let Some(asked) = &mut self.asked {
                    asked.plan = Some(*plan);
                }
            }
            Msg::Cancel => self.asked = None,
            Msg::Confirm => {
                let Some(asked) = self.asked.take() else {
                    return Task::none();
                };
                if self.busy() || !matches!(&asked.plan, Some(Ok(plan)) if !plan.nothing) {
                    return Task::none();
                }
                let (verb, module) = (asked.verb, asked.module);
                self.started = Some(Started {
                    verb,
                    module,
                    before: self.run.as_ref().map(|r| r.changed.clone()),
                });
                self.followed = Some(module);
                let paths = self.paths.clone();
                return Task::perform(async move { start(&paths, verb, module) }, Msg::Started);
            }
            Msg::Started(ok) => {
                if !ok {
                    self.refused = self.started.take().map(|s| s.module);
                    self.followed = None;
                }
                return self.read_run();
            }
            Msg::Restart => {
                self.restart_refused = false;
                let paths = self.updates.clone();
                return Task::perform(
                    async move { crate::updates::restart(&paths) },
                    Msg::Restarted,
                );
            }
            Msg::Restarted(ok) => self.restart_refused = !ok,
        }
        Task::none()
    }

    fn read_survey(&self) -> Task<Msg> {
        let paths = self.paths.clone();
        Task::perform(async move { survey(&paths) }, |survey| {
            Msg::Surveyed(Box::new(survey))
        })
    }

    fn read_run(&self) -> Task<Msg> {
        let paths = self.paths.clone();
        let started = self.started.as_ref().map(|s| (s.verb, s.module));
        Task::perform(
            async move { Box::new(read_run(&paths, started)) },
            Msg::Read,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plan_tells_the_module_from_the_system_s_update() {
        let installed: BTreeSet<String> = ["linux", "mesa"].map(String::from).into();
        let text = "module=development\naction=add\n\
                    install docker 1:29.1.0-1 31457280\n\
                    install git 2.52.0-1 9437184\n\
                    install linux 6.18.2-1 157286400\n\
                    start sherlockos-docker-group.service\nstart docker.service\n\
                    keep /var/lib/docker\nkeep /var/lib/containerd\n";
        let plan = parse_plan(text, &installed);
        let names: Vec<&str> = plan.added.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["docker", "git"]);
        assert_eq!(plan.updated.len(), 1);
        assert_eq!(plan.download(), 31_457_280 + 9_437_184 + 157_286_400);
        assert_eq!(
            plan.started,
            ["sherlockos-docker-group.service", "docker.service"]
        );
        assert_eq!(plan.kept, ["/var/lib/docker", "/var/lib/containerd"]);
        assert!(!plan.nothing);
        // A removal, with or without the sizes; nothing to do.
        let removal = parse_plan(
            "remove steam 1.0.0.85-1 12582912\nremove lib32-mesa 25.3.1-1\nstop x.service\n",
            &installed,
        );
        assert_eq!(removal.freed(), 12_582_912);
        assert_eq!(removal.removed.len(), 2);
        assert_eq!(removal.stopped, ["x.service"]);
        assert!(parse_plan("module=office\ninstalled=yes\n", &installed).nothing);
    }

    #[test]
    fn a_refused_plan_says_why() {
        let pacman = "checking dependencies...\nerror: failed to prepare transaction (could not satisfy dependencies)\n\
                      :: removing sherlockos-module-office breaks dependency 'sherlockos-module-office' required by sherlockos-desktop\n";
        assert_eq!(
            parse_plan_error(pacman),
            PlanError::Required {
                package: String::from("sherlockos-module-office"),
                by: String::from("sherlockos-desktop"),
            }
        );
        assert_eq!(
            parse_plan_error("error: no check made yet\n"),
            PlanError::NoCheck
        );
        assert_eq!(
            parse_plan_error("error: the package databases are not synced (multilib)\n"),
            PlanError::Databases
        );
        assert_eq!(
            parse_plan_error("error: failed to prepare transaction (could not find database)\n"),
            PlanError::Databases
        );
        assert_eq!(parse_plan_error("anything else"), PlanError::Failed);
    }

    #[test]
    fn the_list_and_the_state_are_read() {
        let list = parse_list(
            "creation absent\noffice installed\noffice-wps absent option-of=office\nnew absent\n",
        );
        assert_eq!(
            list,
            [
                (Module::Office, true),
                (Module::OfficeWps, false),
                (Module::Creation, false)
            ]
        );
        let run = parse_run(
            "changed=2026-12-01T10:00:00Z\naction=add\nid=gaming\nresult=running\nstep=download\n",
        )
        .expect("a run");
        assert_eq!(run.outcome, Outcome::Running(Some(Step::Download)));
        assert_eq!((run.verb, run.module), (Verb::Add, Module::Gaming));
        let failed = parse_run(
            "changed=x\naction=add\nid=office\nresult=failed\nsnapshot=42\n\
             reason=pacman failed: the system can go back to snapshot 42\n",
        )
        .expect("a failure");
        assert_eq!(failed.outcome, Outcome::Failed(Failure::Pacman(Some(42))));
        let done =
            parse_run("changed=y\naction=remove\nid=development\nresult=done\nrestart=yes\n");
        assert!(done.is_some_and(|r| r.outcome == Outcome::Done && r.restart));
        assert_eq!(parse_run("action=add\nid=unknown\nresult=done\n"), None);
        for (reason, failure) in [
            (
                "an update is held back (a kernel without its NVIDIA modules)",
                Failure::Held,
            ),
            ("no release followed yet: ...", Failure::NoRelease),
            ("the packages cannot be downloaded", Failure::Download),
            ("no snapshot can be taken (snapper)", Failure::Snapshot),
            (
                "com.wps.Office could not be installed from Flathub",
                Failure::Flathub,
            ),
            ("stopped, see journalctl -u x", Failure::Other),
        ] {
            assert_eq!(Failure::of(reason, None), failure, "{reason}");
        }
        assert_eq!(
            unit(Verb::Remove, Module::OfficeWps),
            "sherlockos-module@remove-office-wps.service"
        );
    }
}
