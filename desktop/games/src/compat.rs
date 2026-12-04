//! « Rendre compatible » (lot J-30): why a game fails under Proton, read from what the machine
//! shows (Proton's log, the tools installed and the one chosen, the prefix, the anti-cheat files
//! of the game's folder, Steam's anti-cheat runtimes, the cards, the shader cache), and the fixes
//! that may help. `facts` gathers, `judge` decides (pure, tested on fake logs), `apply` makes one
//! fix, which the caller runs only after the user's consent.
//!
//! Nothing here disables, patches or spoofs an anti-cheat. An anti-cheat that refuses Linux by
//! design (a kernel driver, or Easy Anti-Cheat and BattlEye left off by the developer) makes the
//! verdict `Blocked`, and then no fix is offered at all. Steam's own runtimes of Easy Anti-Cheat
//! and BattlEye are offered: a developer enables them for their game.
//!
//! Public reports (ProtonDB-style) are not fetched: this module reads the machine only. The hook
//! for them is `Facts::reports`: a future reader of reports adds its causes there before `judge`,
//! and they get the same fixes as the local ones, never past a `Blocked` verdict.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::client::{Address, Client};
use crate::source::{self, Error, Id, Places, Source, Tool};
use crate::steam::{Manifest, Status, Steam};
use crate::vdf::Vdf;
use crate::{documents, ops};

/// Lines of Proton's log read, at most; lines kept as evidence of a cause, and their length.
const LOG_LINES: usize = 4000;
const MAX_EVIDENCE: usize = 3;
const EVIDENCE_LENGTH: usize = 300;
/// Entries of a game's folder looked at for anti-cheat files, and how deep.
const MAX_SCAN: usize = 20_000;
const SCAN_DEPTH: usize = 4;
/// A shader cache above this is worth clearing: a heuristic, Steam builds it again.
const HUGE_CACHE: u64 = 8 * 1024 * 1024 * 1024;
const MAX_CARDS: usize = 8;
const PROTONTRICKS_FLATPAK: &str = "com.github.Matoking.protontricks";
/// Steam's runtimes of the anti-cheats: tools of Steam, installed like games.
pub const EAC_RUNTIME: u32 = 1_826_330;
pub const BATTLEYE_RUNTIME: u32 = 1_161_040;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AntiCheat {
    EasyAntiCheat,
    BattlEye,
    Vanguard,
    Mhyprot,
    Xigncode,
    NProtect,
}

impl AntiCheat {
    pub fn key(self) -> &'static str {
        match self {
            Self::EasyAntiCheat => "eac",
            Self::BattlEye => "battleye",
            Self::Vanguard => "vanguard",
            Self::Mhyprot => "mhyprot",
            Self::Xigncode => "xigncode",
            Self::NProtect => "nprotect",
        }
    }

    /// Whether it runs in Windows' kernel: never under Proton, whatever the developer chooses.
    pub fn kernel(self) -> bool {
        !matches!(self, Self::EasyAntiCheat | Self::BattlEye)
    }

    /// Steam's runtime that lets it run under Proton, when the developer enabled it.
    pub fn runtime(self) -> Option<u32> {
        match self {
            Self::EasyAntiCheat => Some(EAC_RUNTIME),
            Self::BattlEye => Some(BATTLEYE_RUNTIME),
            _ => None,
        }
    }

    /// The anti-cheat a file or folder of a game belongs to, by its name.
    pub fn of_name(name: &str) -> Option<Self> {
        let name = name.to_ascii_lowercase();
        let is = |names: &[&str]| names.contains(&name.as_str());
        if name.starts_with("easyanticheat") {
            Some(Self::EasyAntiCheat)
        } else if is(&["battleye"]) || name.starts_with("beservice") || name.starts_with("beclient")
        {
            Some(Self::BattlEye)
        } else if is(&["vgk.sys", "vgc.exe", "riot vanguard"]) {
            Some(Self::Vanguard)
        } else if name.starts_with("mhyprot") {
            Some(Self::Mhyprot)
        } else if name.contains("xigncode") || is(&["x3.xem"]) {
            Some(Self::Xigncode)
        } else if name.contains("nprotect") || is(&["gameguard", "gamemon.des"]) {
            Some(Self::NProtect)
        } else {
            None
        }
    }
}

/// What makes a game fail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// No log of Proton to read: nothing is known yet.
    NoLog,
    VcRuntime,
    DotNet,
    D3dCompiler,
    Dxvk,
    Vkd3d,
    /// The system's Vulkan loader: outside the game.
    VulkanLoader,
    /// The game ran on the integrated chip while the NVIDIA card could take it.
    WrongGpu,
    AntiCheatRuntime(AntiCheat),
    AntiCheatBlocked(AntiCheat),
    BrokenPrefix,
    DocumentsLink,
    ShaderCache,
    Crash,
}

impl Kind {
    /// Its key, for the texts of `sherlock_ui::games_compat`.
    pub fn key(self) -> &'static str {
        match self {
            Self::NoLog => "no-log",
            Self::VcRuntime => "vc-runtime",
            Self::DotNet => "dotnet",
            Self::D3dCompiler => "d3dcompiler",
            Self::Dxvk => "dxvk",
            Self::Vkd3d => "vkd3d",
            Self::VulkanLoader => "vulkan-loader",
            Self::WrongGpu => "wrong-gpu",
            Self::AntiCheatRuntime(_) => "anticheat-runtime",
            Self::AntiCheatBlocked(_) => "anticheat-blocked",
            Self::BrokenPrefix => "broken-prefix",
            Self::DocumentsLink => "documents-link",
            Self::ShaderCache => "shader-cache",
            Self::Crash => "crash",
        }
    }

    /// The anti-cheat it is about.
    pub fn anticheat(self) -> Option<AntiCheat> {
        match self {
            Self::AntiCheatRuntime(a) | Self::AntiCheatBlocked(a) => Some(a),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Confidence {
    Low,
    Medium,
    High,
}

impl Confidence {
    pub fn key(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }
}

/// A cause found, with the lines of the log that show it: data, never instructions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cause {
    pub kind: Kind,
    pub evidence: Vec<String>,
    pub confidence: Confidence,
}

/// Launch options known to help, added to the game's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    /// Wine's own Direct3D instead of DXVK.
    Wined3d,
    NoSync,
    Dx11,
    /// The NVIDIA card's offload variables.
    Offload,
    /// Proton's log, written to `~/steam-<appid>.log`.
    Log,
}

impl Preset {
    pub fn key(self) -> &'static str {
        match self {
            Self::Wined3d => "wined3d",
            Self::NoSync => "no-sync",
            Self::Dx11 => "dx11",
            Self::Offload => "offload",
            Self::Log => "log",
        }
    }

    /// The variables before `%command%`, the arguments after it.
    fn words(self) -> (&'static [&'static str], &'static [&'static str]) {
        match self {
            Self::Wined3d => (&["PROTON_USE_WINED3D=1"], &[]),
            Self::NoSync => (&["PROTON_NO_ESYNC=1", "PROTON_NO_FSYNC=1"], &[]),
            Self::Dx11 => (&[], &["-dx11"]),
            Self::Offload => (
                &[
                    "__NV_PRIME_RENDER_OFFLOAD=1",
                    "__VK_LAYER_NV_optimus=NVIDIA_only",
                    "__GLX_VENDOR_LIBRARY_NAME=nvidia",
                ],
                &[],
            ),
            Self::Log => (&["PROTON_LOG=1"], &[]),
        }
    }
}

/// The components protontricks may add to a prefix.
pub const REDISTRIBUTABLES: [&str; 3] = ["vcrun2022", "dotnet48", "d3dcompiler_47"];

/// A fix: one step of a plan, applied only after the user's consent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fix {
    /// Another Proton, by the name the source knows it by.
    SwitchTool(String),
    /// Steam's runtime of an anti-cheat, installed by the client.
    InstallRuntime(AntiCheat),
    LaunchOptions(Preset),
    /// The launch options as they were before the first preset.
    RestoreLaunchOptions,
    /// One of `REDISTRIBUTABLES`, by protontricks.
    Redistributable(&'static str),
    /// protontricks is missing: only says how to get it.
    GetProtontricks,
    /// The shader cache renamed aside; Steam builds it again.
    ClearShaderCache,
    /// The prefix renamed aside; Proton makes a new one.
    RepairPrefix,
    LinkDocuments,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Read,
    Action,
    Destructive,
}

impl Fix {
    /// Its id in a diagnosis: what Sherlock's `corriger_jeu` takes.
    pub fn id(&self) -> String {
        match self {
            Self::SwitchTool(tool) => format!("tool:{tool}"),
            Self::InstallRuntime(anticheat) => format!("runtime:{}", anticheat.key()),
            Self::LaunchOptions(preset) => format!("options:{}", preset.key()),
            Self::Redistributable(verb) => format!("redist:{verb}"),
            Self::RestoreLaunchOptions => "options:restore".to_owned(),
            _ => self.key().to_owned(),
        }
    }

    /// Its key, for the texts of `sherlock_ui::games_compat`.
    pub fn key(&self) -> &'static str {
        match self {
            Self::SwitchTool(_) => "tool",
            Self::InstallRuntime(_) => "runtime",
            Self::LaunchOptions(Preset::Wined3d) => "options-wined3d",
            Self::LaunchOptions(Preset::NoSync) => "options-no-sync",
            Self::LaunchOptions(Preset::Dx11) => "options-dx11",
            Self::LaunchOptions(Preset::Offload) => "options-offload",
            Self::LaunchOptions(Preset::Log) => "options-log",
            Self::RestoreLaunchOptions => "options-restore",
            Self::Redistributable("dotnet48") => "redist-dotnet48",
            Self::Redistributable("d3dcompiler_47") => "redist-d3dcompiler-47",
            Self::Redistributable(_) => "redist-vcrun2022",
            Self::GetProtontricks => "protontricks",
            Self::ClearShaderCache => "shader-cache",
            Self::RepairPrefix => "prefix",
            Self::LinkDocuments => "documents",
        }
    }

    /// The prefix put aside moves the game's data out of its reach: a reinforced consent.
    pub fn level(&self) -> Level {
        match self {
            Self::GetProtontricks => Level::Read,
            Self::RepairPrefix => Level::Destructive,
            _ => Level::Action,
        }
    }

    /// Whether it can be undone: what it replaces is kept.
    pub fn reversible(&self) -> bool {
        !matches!(self, Self::Redistributable(_) | Self::LinkDocuments)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Causes found, and fixes to try.
    Fixable,
    /// Causes found outside the game (the system's Vulkan): nothing to change here.
    Outside,
    /// An anti-cheat refuses Linux: nothing is offered.
    Blocked { why: AntiCheat },
    /// No cause found.
    Unknown,
}

impl Verdict {
    pub fn key(self) -> &'static str {
        match self {
            Self::Fixable => "fixable",
            Self::Outside => "outside",
            Self::Blocked { .. } => "blocked",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnosis {
    pub causes: Vec<Cause>,
    pub steps: Vec<Fix>,
    pub verdict: Verdict,
}

/// What `judge` reads. `None` where the source has no such thing (a game of Lutris has no
/// Proton prefix of Steam's).
#[derive(Debug, Clone, Default)]
pub struct Facts {
    /// The end of Proton's log.
    pub log: Option<Vec<String>>,
    pub tools: Vec<Tool>,
    pub chosen_tool: Option<String>,
    /// Whether `compatdata/<appid>/pfx` exists.
    pub prefix: Option<bool>,
    /// Whether the prefix's Documents is a link (`documents::link`).
    pub documents_linked: Option<bool>,
    /// Steam's anti-cheat runtimes installed.
    pub runtimes: Vec<AntiCheat>,
    /// The anti-cheats whose files are in the game's folder.
    pub anticheats: Vec<AntiCheat>,
    /// Two cards, one of them NVIDIA's: a game can be offloaded to it.
    pub offload: bool,
    /// Bytes of the game's shader cache.
    pub shader_cache: Option<u64>,
    /// The game's launch options in Steam, when they can be written.
    pub launch_options: Option<String>,
    /// Launch options kept by a preset, to restore.
    pub saved_options: bool,
    pub protontricks: bool,
    /// The hook for public reports: their causes, added before `judge`.
    pub reports: Vec<Cause>,
}

/// A pattern of Proton's log: a line matches when it holds one of `any` and, if `and` is not
/// empty, one of `and` too (lower case).
type Rule = (
    Kind,
    &'static [&'static str],
    &'static [&'static str],
    Confidence,
);

/// The patterns, the most specific first: a line counts for its first rule. `+loaddll` lists
/// every library loaded, so a library counts only beside an error. `WrongGpu`: the card a game
/// renders on, as DXVK and Wine name it, read only when no NVIDIA shows.
#[rustfmt::skip]
const RULES: [Rule; 10] = [
    (Kind::BrokenPrefix, &["could not load kernel32.dll", "could not load ntdll",
        "wineserver: failed", "failed to start wineserver"], &[], Confidence::High),
    (Kind::VulkanLoader, &["libvulkan.so"], &["fail", "cannot", "not found", "err:"],
        Confidence::High),
    (Kind::VcRuntime, &["msvcp1", "vcruntime1", "msvcr1"],
        &["err:module", "not found", "could not load"], Confidence::High),
    (Kind::DotNet, &["mscoree", "wine mono", "clr", ".net framework"],
        &["err:", "not installed", "could not load"], Confidence::Medium),
    (Kind::D3dCompiler, &["d3dcompiler_"], &["err:", "not found", "could not load"],
        Confidence::High),
    (Kind::ShaderCache, &["shader cache", "pipeline cache", "state cache", "dxvk-cache"],
        &["corrupt", "invalid", "failed to read", "failed to load", "mismatch"],
        Confidence::Medium),
    (Kind::Vkd3d, &["vkd3d"], &["fail", "vk_error_", "err:"], Confidence::Medium),
    (Kind::Dxvk, &["dxvk", "d3d11", "dxgi", "vk_error_"], &["no adapters", "fail", "vk_error_"],
        Confidence::Medium),
    (Kind::Crash, &["unhandled exception", "unhandled page fault", "err:seh"], &[],
        Confidence::Medium),
    (Kind::WrongGpu, &["radv", "amd radeon", "mesa intel", "intel(r)", "llvmpipe"], &[],
        Confidence::Medium),
];

/// An anti-cheat that says it refuses to run here.
#[rustfmt::skip]
const REFUSAL: Rule = (Kind::Crash,
    &["easyanticheat", "easy anti-cheat", "battleye", "beclient", "beservice"],
    &["not supported", "unsupported", "untrusted", "not allowed", "disallowed"],
    Confidence::Medium);

fn matches(rule: &Rule, line: &str) -> bool {
    let line = line.to_lowercase();
    rule.1.iter().any(|n| line.contains(n))
        && (rule.2.is_empty() || rule.2.iter().any(|n| line.contains(n)))
}

fn evidence<'a>(lines: impl Iterator<Item = &'a String>) -> Vec<String> {
    lines
        .take(MAX_EVIDENCE)
        .map(|line| line.trim().chars().take(EVIDENCE_LENGTH).collect())
        .collect()
}

/// The causes `facts` show, the fixes to try, and the verdict.
pub fn judge(facts: &Facts) -> Diagnosis {
    let log = facts.log.as_deref().unwrap_or_default();
    let refusals = evidence(log.iter().filter(|l| matches(&REFUSAL, l)));
    let blocked: Vec<Cause> = facts
        .anticheats
        .iter()
        .filter(|&&a| a.kernel() || (facts.runtimes.contains(&a) && !refusals.is_empty()))
        .map(|&a| Cause {
            kind: Kind::AntiCheatBlocked(a),
            evidence: if a.kernel() {
                Vec::new()
            } else {
                refusals.clone()
            },
            confidence: if a.kernel() {
                Confidence::High
            } else {
                Confidence::Medium
            },
        })
        .collect();
    if let Some(why) = blocked.iter().find_map(|c| match c.kind {
        Kind::AntiCheatBlocked(a) => Some(a),
        _ => None,
    }) {
        return Diagnosis {
            causes: blocked,
            steps: Vec::new(),
            verdict: Verdict::Blocked { why },
        };
    }
    let mut causes: Vec<Cause> = facts
        .anticheats
        .iter()
        .filter(|&&a| !facts.runtimes.contains(&a))
        .map(|&a| Cause {
            kind: Kind::AntiCheatRuntime(a),
            evidence: Vec::new(),
            confidence: Confidence::High,
        })
        .collect();
    if facts.log.is_none() {
        causes.push(Cause {
            kind: Kind::NoLog,
            evidence: Vec::new(),
            confidence: Confidence::Medium,
        });
    }
    let nvidia = log.iter().any(|l| l.to_lowercase().contains("nvidia"));
    for &(kind, _, _, confidence) in &RULES {
        if kind == Kind::WrongGpu && (!facts.offload || nvidia) {
            continue;
        }
        let first = |line: &&String| RULES.iter().find(|r| matches(r, line)).map(|r| r.0);
        let lines = evidence(log.iter().filter(|l| first(l) == Some(kind)));
        if !lines.is_empty() {
            causes.push(Cause {
                kind,
                evidence: lines,
                confidence,
            });
        }
    }
    let has = |causes: &[Cause], kind| causes.iter().any(|c| c.kind == kind);
    if facts.shader_cache.is_some_and(|b| b > HUGE_CACHE) && !has(&causes, Kind::ShaderCache) {
        causes.push(Cause {
            kind: Kind::ShaderCache,
            evidence: Vec::new(),
            confidence: Confidence::Low,
        });
    }
    if facts.prefix == Some(true) && facts.documents_linked == Some(false) {
        causes.push(Cause {
            kind: Kind::DocumentsLink,
            evidence: Vec::new(),
            confidence: Confidence::Low,
        });
    }
    causes.extend(
        facts
            .reports
            .iter()
            .filter(|c| !matches!(c.kind, Kind::AntiCheatBlocked(_)))
            .cloned(),
    );
    let mut steps: Vec<Fix> = Vec::new();
    for cause in &causes {
        for fix in fixes(cause.kind, facts) {
            if !steps.contains(&fix) {
                steps.push(fix);
            }
        }
    }
    // Without a log, nothing is known yet: not a cause outside the game.
    let known = causes.iter().any(|c| c.kind != Kind::NoLog);
    let verdict = match (steps.is_empty(), known) {
        (false, _) => Verdict::Fixable,
        (true, true) => Verdict::Outside,
        (true, false) => Verdict::Unknown,
    };
    if facts.saved_options {
        steps.push(Fix::RestoreLaunchOptions);
    }
    Diagnosis {
        causes,
        steps,
        verdict,
    }
}

/// The fixes of a cause that `facts` allow.
fn fixes(kind: Kind, facts: &Facts) -> Vec<Fix> {
    let options = |preset| {
        facts
            .launch_options
            .is_some()
            .then_some(Fix::LaunchOptions(preset))
    };
    let prefix = facts.prefix == Some(true);
    let redist = |verb| match (prefix, facts.protontricks) {
        (false, _) => None,
        (true, true) => Some(Fix::Redistributable(verb)),
        (true, false) => Some(Fix::GetProtontricks),
    };
    let tools = || other_tools(facts).into_iter().map(Fix::SwitchTool);
    let found: Vec<Option<Fix>> = match kind {
        Kind::NoLog => vec![options(Preset::Log)],
        Kind::VcRuntime => vec![redist("vcrun2022")],
        Kind::DotNet => vec![redist("dotnet48")],
        Kind::D3dCompiler => vec![redist("d3dcompiler_47")],
        Kind::Dxvk => [options(Preset::Wined3d)]
            .into_iter()
            .chain(tools().map(Some))
            .collect(),
        Kind::Vkd3d => tools().map(Some).chain([options(Preset::Dx11)]).collect(),
        Kind::WrongGpu => vec![options(Preset::Offload)],
        Kind::AntiCheatRuntime(a) => vec![a.runtime().map(|_| Fix::InstallRuntime(a))],
        Kind::BrokenPrefix => [prefix.then_some(Fix::RepairPrefix)]
            .into_iter()
            .chain(tools().map(Some))
            .collect(),
        Kind::DocumentsLink => vec![prefix.then_some(Fix::LinkDocuments)],
        Kind::ShaderCache => vec![facts.shader_cache.map(|_| Fix::ClearShaderCache)],
        Kind::Crash => tools().map(Some).chain([options(Preset::NoSync)]).collect(),
        Kind::VulkanLoader | Kind::AntiCheatBlocked(_) => Vec::new(),
    };
    found.into_iter().flatten().collect()
}

/// The Protons worth trying instead of the chosen one: Experimental, or the newest numbered
/// Valve's when Experimental is chosen; and the first other one (GE-Proton), when installed.
fn other_tools(facts: &Facts) -> Vec<String> {
    let chosen = facts.chosen_tool.as_deref();
    let valve = |t: &&Tool| t.name.starts_with("proton_");
    let mut found = Vec::new();
    let experimental = "proton_experimental";
    let valve_other = if chosen != Some(experimental) {
        facts.tools.iter().find(|t| t.name == experimental)
    } else {
        facts
            .tools
            .iter()
            .filter(valve)
            .find(|t| t.name != experimental && t.name != "proton_hotfix")
    };
    found.extend(valve_other.map(|t| t.name.clone()));
    let custom = facts
        .tools
        .iter()
        .find(|t| !valve(t) && Some(t.name.as_str()) != chosen);
    found.extend(custom.map(|t| t.name.clone()));
    found
}

/// The Steam game behind `id`: its client and its manifest.
fn steam_game(id: &Id, places: &Places) -> Option<(Steam, Manifest)> {
    let appid = source::steam::appid(id)?;
    let steam = Steam::find(&places.home)?;
    let manifest = steam.manifests().into_iter().find(|m| m.appid == appid)?;
    Some((steam, manifest))
}

/// What the machine shows about `id`, through its source and, for Steam, the client's files.
pub fn facts(source: &dyn Source, id: &Id, places: &Places) -> Facts {
    let mut facts = Facts {
        log: source.log(id, LOG_LINES),
        tools: source.tools(),
        chosen_tool: source.chosen_tool(id),
        offload: offload(&places.sys),
        protontricks: places.program("protontricks").is_some()
            || places.flatpak(PROTONTRICKS_FLATPAK).is_some(),
        ..Facts::default()
    };
    let Some((steam, manifest)) = steam_game(id, places) else {
        return facts;
    };
    let compatdata = ops::prefix(&manifest.library, manifest.appid);
    facts.prefix = Some(compatdata.join("pfx").is_dir());
    facts.documents_linked = facts.prefix.filter(|p| *p).map(|_| {
        std::fs::symlink_metadata(documents::of_prefix(&compatdata))
            .is_ok_and(|m| m.file_type().is_symlink())
    });
    facts.runtimes = steam
        .manifests()
        .iter()
        .filter(|m| m.status() == Status::Installed)
        .filter_map(|m| match m.appid {
            EAC_RUNTIME => Some(AntiCheat::EasyAntiCheat),
            BATTLEYE_RUNTIME => Some(AntiCheat::BattlEye),
            _ => None,
        })
        .collect();
    facts.anticheats = scan(&manifest.folder());
    let cache = shader_cache(&manifest);
    facts.shader_cache = cache.is_dir().then(|| ops::size(&cache));
    if let Some(config) = localconfig(&steam) {
        facts.launch_options = Some(launch_options(&config, manifest.appid).unwrap_or_default());
    }
    facts.saved_options = saved_options(places, manifest.appid).is_file();
    facts
}

/// Why `id` fails, and what to try.
pub fn diagnose(source: &dyn Source, id: &Id, places: &Places) -> Diagnosis {
    judge(&facts(source, id, places))
}

/// The anti-cheats whose files or folders are in `folder`, links not followed.
pub fn scan(folder: &Path) -> Vec<AntiCheat> {
    let mut found = Vec::new();
    let mut pending = vec![(folder.to_path_buf(), 0)];
    let mut seen = 0;
    while let Some((dir, depth)) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            seen += 1;
            if seen > MAX_SCAN {
                return found;
            }
            let name = entry.file_name();
            if let Some(a) = AntiCheat::of_name(&name.to_string_lossy())
                && !found.contains(&a)
            {
                found.push(a);
            }
            if depth < SCAN_DEPTH && entry.file_type().is_ok_and(|t| t.is_dir()) {
                pending.push((entry.path(), depth + 1));
            }
        }
    }
    found.sort();
    found
}

/// Two cards or more, one of them NVIDIA's.
fn offload(sys: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(sys.join("class/drm")) else {
        return false;
    };
    let vendors: Vec<String> = entries
        .flatten()
        .filter(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.strip_prefix("card")
                .is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
        })
        .take(MAX_CARDS)
        .filter_map(|e| std::fs::read_to_string(e.path().join("device/vendor")).ok())
        .map(|v| v.trim().to_owned())
        .collect();
    vendors.len() > 1 && vendors.iter().any(|v| v == "0x10de")
}

fn shader_cache(manifest: &Manifest) -> PathBuf {
    manifest
        .library
        .join("steamapps/shadercache")
        .join(manifest.appid.to_string())
}

/// The account's `localconfig.vdf`, where Steam keeps the launch options; the user folder
/// written last when no account is known.
fn localconfig(steam: &Steam) -> Option<PathBuf> {
    let users = steam.root.join("userdata");
    if let Some(account) = steam.account() {
        return Some(
            users
                .join(account.folder().to_string())
                .join("config/localconfig.vdf"),
        );
    }
    std::fs::read_dir(&users)
        .ok()?
        .flatten()
        .take(16)
        .map(|user| user.path().join("config/localconfig.vdf"))
        .filter_map(|file| Some((std::fs::metadata(&file).ok()?.modified().ok()?, file)))
        .max()
        .map(|(_, file)| file)
}

const APPS: [&str; 4] = ["Software", "Valve", "Steam", "apps"];

fn launch_options(config: &Path, appid: u32) -> Option<String> {
    let doc = crate::steam::document(config)?;
    let id = appid.to_string();
    let path = [APPS.as_slice(), &[id.as_str(), "LaunchOptions"]].concat();
    doc.value.text_at(&path).map(str::to_owned)
}

/// Where the options a preset replaced are kept, to restore them.
fn saved_options(places: &Places, appid: u32) -> PathBuf {
    places
        .data_home
        .join("sherlockos/games/launch-options")
        .join(appid.to_string())
}

/// `current` with the words of `preset`: its variables before `%command%`, its arguments after.
pub fn with_preset(current: &str, preset: Preset) -> String {
    let current = current.trim();
    let (before, after) = current.split_once("%command%").unwrap_or(("", current));
    let (mut before, mut after) = (before.trim().to_owned(), after.trim().to_owned());
    let (variables, arguments) = preset.words();
    let add = |text: &mut String, word: &str, present: bool| {
        if !present {
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(word);
        }
    };
    for word in variables {
        let name = word.split('=').next().unwrap_or(word);
        let present = before
            .split_whitespace()
            .any(|w| w.split('=').next() == Some(name));
        add(&mut before, word, present);
    }
    for word in arguments {
        let present = after.split_whitespace().any(|w| w == *word);
        add(&mut after, word, present);
    }
    [before.as_str(), "%command%", after.as_str()]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn failed(error: impl std::fmt::Display) -> Error {
    Error::Failed(error.to_string())
}

fn client(steam: &Steam, places: &Places) -> Client {
    let mut client = Client::new(steam.clone(), Vec::new());
    client.path = std::env::split_paths(&places.path).collect();
    client
}

/// Writes the launch options of `appid` with the client stopped (it writes the file again when
/// it stops): `preset` added, the old ones kept the first time; `None` puts the kept ones back.
fn set_options(
    steam: &Steam,
    places: &Places,
    appid: u32,
    preset: Option<Preset>,
) -> Result<(), Error> {
    let config = localconfig(steam).ok_or(Error::Missing("localconfig.vdf"))?;
    let current = launch_options(&config, appid).unwrap_or_default();
    let saved = saved_options(places, appid);
    let new = match preset {
        Some(preset) => {
            if !saved.exists() {
                if let Some(parent) = saved.parent() {
                    std::fs::create_dir_all(parent).map_err(failed)?;
                }
                std::fs::write(&saved, &current).map_err(failed)?;
            }
            with_preset(&current, preset)
        }
        None => std::fs::read_to_string(&saved).map_err(failed)?,
    };
    let client = client(steam, places);
    let running = client.running();
    client.stop().map_err(failed)?;
    let mut doc = match crate::steam::document(&config) {
        Some(doc) => doc,
        None => crate::vdf::Document::new("UserLocalConfigStore", Vdf::map()),
    };
    let app = APPS
        .iter()
        .fold(&mut doc.value, |v, key| v.map_mut(key))
        .map_mut(&appid.to_string());
    if new.is_empty() {
        app.remove("LaunchOptions");
    } else {
        app.set("LaunchOptions", Vdf::Text(new));
    }
    let written = ops::write_whole(&config, &crate::vdf::write(&doc)).map_err(failed);
    if preset.is_none() && written.is_ok() {
        std::fs::remove_file(&saved).map_err(failed)?;
    }
    if running {
        client.start().map_err(failed)?;
    }
    written
}

/// A stamp for what is put aside: the seconds since 1970.
fn stamp() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
        .to_string()
}

/// Renames `path` to `<name>.sherlockos-<stamp>`, never over another.
fn aside(path: &Path) -> Result<(), Error> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let stamp = stamp();
    let mut to = path.with_file_name(format!("{name}.sherlockos-{stamp}"));
    let mut n = 2;
    while to.exists() {
        to = path.with_file_name(format!("{name}.sherlockos-{stamp}-{n}"));
        n += 1;
    }
    std::fs::rename(path, to).map_err(failed)
}

/// Starts protontricks on `appid`'s prefix with `verb`, in the background: it may take minutes.
fn protontricks(places: &Places, appid: u32, verb: &str) -> Result<(), Error> {
    let args = vec![appid.to_string(), "-q".to_owned(), verb.to_owned()];
    let install = match places.program("protontricks") {
        Some(_) => source::Install::Native,
        None => source::Install::Flatpak,
    };
    let launch = places
        .launcher(install, "protontricks", PROTONTRICKS_FLATPAK, args)
        .map_err(|_| Error::Missing("protontricks"))?;
    let mut command = Command::new(&launch.program);
    command
        .args(&launch.args)
        .env_clear()
        .envs(source::environment(places))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let mut child = command.spawn().map_err(failed)?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// Applies `fix` to `id`: one step of a diagnosis of `id`, after the user's consent.
pub fn apply(source: &dyn Source, id: &Id, fix: &Fix, places: &Places) -> Result<(), Error> {
    let game = || steam_game(id, places).ok_or_else(|| Error::NotFound(id.to_string()));
    match fix {
        Fix::SwitchTool(tool) => source.choose_tool(id, Some(tool)),
        Fix::RepairPrefix => source.repair_prefix(id, &stamp()),
        Fix::GetProtontricks => Err(Error::Missing("protontricks")),
        Fix::InstallRuntime(anticheat) => {
            let runtime = anticheat
                .runtime()
                .ok_or(Error::Unsupported("anti-cheat"))?;
            let (steam, _) = game()?;
            client(&steam, places)
                .open(Address::Install(runtime))
                .map_err(failed)
        }
        Fix::LaunchOptions(preset) => {
            let (steam, manifest) = game()?;
            set_options(&steam, places, manifest.appid, Some(*preset))
        }
        Fix::RestoreLaunchOptions => {
            let (steam, manifest) = game()?;
            set_options(&steam, places, manifest.appid, None)
        }
        Fix::Redistributable(verb) => protontricks(places, game()?.1.appid, verb),
        Fix::ClearShaderCache => aside(&shader_cache(&game()?.1)),
        Fix::LinkDocuments => {
            let (_, manifest) = game()?;
            let compatdata = ops::prefix(&manifest.library, manifest.appid);
            let folder = documents::folder(&places.home, &places.config_home);
            documents::link(&compatdata, &folder, manifest.appid)
                .map(|_| ())
                .map_err(failed)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log(lines: &[&str]) -> Option<Vec<String>> {
        Some(lines.iter().map(|l| (*l).to_owned()).collect())
    }

    fn tool(name: &str) -> Tool {
        Tool {
            name: name.into(),
            display: name.into(),
        }
    }

    fn proton_game() -> Facts {
        Facts {
            prefix: Some(true),
            documents_linked: Some(true),
            launch_options: Some(String::new()),
            protontricks: true,
            tools: vec![
                tool("proton_experimental"),
                tool("proton_9"),
                tool("GE-Proton9-20"),
            ],
            chosen_tool: Some("proton_9".into()),
            ..Facts::default()
        }
    }

    fn kinds(d: &Diagnosis) -> Vec<&'static str> {
        d.causes.iter().map(|c| c.kind.key()).collect()
    }

    fn ids(d: &Diagnosis) -> Vec<String> {
        d.steps.iter().map(Fix::id).collect()
    }

    #[test]
    fn the_runtime_of_a_missing_anticheat_and_a_missing_vcrun() {
        let facts = Facts {
            anticheats: vec![AntiCheat::EasyAntiCheat],
            log: log(&[
                "trace:loaddll:build_module Loaded L\"C:\\\\windows\\\\system32\\\\msvcp140.dll\"",
                "err:module:import_dll Library MSVCP140.dll (needed by L\"game.exe\") not found",
            ]),
            ..proton_game()
        };
        let d = judge(&facts);
        assert_eq!(kinds(&d), ["anticheat-runtime", "vc-runtime"]);
        assert_eq!(
            d.causes[1].evidence.len(),
            1,
            "a library loaded is no evidence"
        );
        assert_eq!(ids(&d), ["runtime:eac", "redist:vcrun2022"]);
        assert_eq!(d.verdict, Verdict::Fixable);
        let without = judge(&Facts {
            protontricks: false,
            ..facts
        });
        assert_eq!(ids(&without), ["runtime:eac", "protontricks"]);
        assert_eq!(without.steps[1].level(), Level::Read);
    }

    #[test]
    fn an_anticheat_that_refuses_linux_blocks_every_fix() {
        let crash = log(&["err:seh:NtRaiseException Unhandled exception code c0000005"]);
        for anticheats in [
            vec![AntiCheat::Vanguard],
            vec![AntiCheat::EasyAntiCheat, AntiCheat::Mhyprot],
        ] {
            let d = judge(&Facts {
                anticheats,
                log: crash.clone(),
                saved_options: true,
                ..proton_game()
            });
            assert!(matches!(d.verdict, Verdict::Blocked { why } if why.kernel()));
            assert!(d.steps.is_empty(), "{:?}", d.steps);
            assert_eq!(kinds(&d), ["anticheat-blocked"]);
        }
        // Easy Anti-Cheat's runtime is there, and the game still says no: the developer's choice.
        let d = judge(&Facts {
            anticheats: vec![AntiCheat::EasyAntiCheat],
            runtimes: vec![AntiCheat::EasyAntiCheat],
            log: log(&["EasyAntiCheat: Game client not supported on this platform"]),
            ..proton_game()
        });
        assert_eq!(
            d.verdict,
            Verdict::Blocked {
                why: AntiCheat::EasyAntiCheat
            }
        );
        assert!(d.steps.is_empty() && d.causes[0].evidence.len() == 1);
        // A report cannot add a block, nor lift one.
        let d = judge(&Facts {
            reports: vec![Cause {
                kind: Kind::AntiCheatBlocked(AntiCheat::BattlEye),
                evidence: Vec::new(),
                confidence: Confidence::Low,
            }],
            log: log(&[]),
            ..proton_game()
        });
        assert_eq!(d.verdict, Verdict::Unknown);
    }

    #[test]
    fn the_graphics_the_prefix_and_the_crashes() {
        let d = judge(&Facts {
            offload: true,
            log: log(&[
                "info:  AMD Radeon Graphics (RADV RENOIR):",
                "err:   DXVK: No adapters found",
                "wine: could not load kernel32.dll, status c0000135",
                "err:seh:NtRaiseException Unhandled exception code c0000005",
                "err:vulkan:wine_vk_init Failed to load libvulkan.so.1",
            ]),
            ..proton_game()
        });
        assert_eq!(
            kinds(&d),
            [
                "broken-prefix",
                "vulkan-loader",
                "dxvk",
                "crash",
                "wrong-gpu"
            ]
        );
        assert_eq!(
            ids(&d),
            [
                "prefix",
                "tool:proton_experimental",
                "tool:GE-Proton9-20",
                "options:wined3d",
                "options:no-sync",
                "options:offload",
            ]
        );
        assert_eq!(d.steps[0].level(), Level::Destructive);
        // NVIDIA in the log: the right card.
        let d = judge(&Facts {
            offload: true,
            log: log(&["info:  NVIDIA GeForce RTX 3060:"]),
            ..proton_game()
        });
        assert_eq!(d.verdict, Verdict::Unknown);
        // Only the system's Vulkan: nothing to change in the game.
        let d = judge(&Facts {
            log: log(&["err:vulkan:wine_vk_init Failed to load libvulkan.so.1"]),
            ..proton_game()
        });
        assert_eq!(d.verdict, Verdict::Outside);
    }

    #[test]
    fn no_log_documents_cache_and_the_options_kept() {
        let d = judge(&Facts {
            log: None,
            documents_linked: Some(false),
            shader_cache: Some(HUGE_CACHE + 1),
            saved_options: true,
            chosen_tool: Some("proton_experimental".into()),
            ..proton_game()
        });
        assert_eq!(kinds(&d), ["no-log", "shader-cache", "documents-link"]);
        assert_eq!(
            ids(&d),
            [
                "options:log",
                "shader-cache",
                "documents",
                "options:restore"
            ]
        );
        // A Lutris game: no prefix of Steam's, no options to write.
        let d = judge(&Facts::default());
        assert_eq!((kinds(&d), d.steps.len()), (vec!["no-log"], 0));
        assert_eq!(d.verdict, Verdict::Unknown);
        let facts = Facts {
            chosen_tool: Some("proton_experimental".into()),
            ..proton_game()
        };
        assert_eq!(other_tools(&facts), ["proton_9", "GE-Proton9-20"]);
    }

    #[test]
    fn presets_join_the_games_own_options() {
        assert_eq!(with_preset("", Preset::Log), "PROTON_LOG=1 %command%");
        assert_eq!(
            with_preset("-novid", Preset::Dx11),
            "%command% -novid -dx11"
        );
        assert_eq!(
            with_preset("PROTON_LOG=1 %command% -dx11", Preset::Dx11),
            "PROTON_LOG=1 %command% -dx11"
        );
        assert_eq!(
            with_preset("gamemoderun %command%", Preset::NoSync),
            "gamemoderun PROTON_NO_ESYNC=1 PROTON_NO_FSYNC=1 %command%"
        );
    }

    #[test]
    fn finds_anticheats_and_applies_options_and_cache_on_a_steam_folder() {
        let dir = std::env::temp_dir().join(format!("games-compat-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (home, bin) = (dir.join("home"), dir.join("bin"));
        let apps = home.join(".local/share/Steam/steamapps");
        let game = apps.join("common/Arena");
        for folder in [
            game.join("EasyAntiCheat"),
            game.join("bin/x64/drivers"),
            apps.join("shadercache/2001/fozpipelinesv6"),
            apps.join("compatdata/2001/pfx/drive_c/users/steamuser/Documents"),
            home.join(".local/share/Steam/userdata/7/config"),
            bin.clone(),
        ] {
            std::fs::create_dir_all(folder).unwrap();
        }
        std::fs::write(game.join("bin/x64/drivers/vgk.sys"), "").unwrap();
        std::fs::write(
            apps.join("appmanifest_2001.acf"),
            "\"AppState\" { \"appid\" \"2001\" \"name\" \"Arena\" \"installdir\" \"Arena\" \
             \"StateFlags\" \"4\" }",
        )
        .unwrap();
        let config = home.join(".local/share/Steam/userdata/7/config/localconfig.vdf");
        std::fs::write(
            &config,
            "\"UserLocalConfigStore\" { \"Software\" { \"Valve\" { \"Steam\" { \"apps\" { \
             \"2001\" { \"LaunchOptions\" \"-novid\" } } } } } }",
        )
        .unwrap();
        let places = Places::at(&home, &dir, &bin);
        let source = source::steam::SteamSource::find(&places).unwrap();
        let id = source::steam::id(2001);
        let found = facts(&source, &id, &places);
        assert_eq!(
            found.anticheats,
            [AntiCheat::EasyAntiCheat, AntiCheat::Vanguard]
        );
        assert_eq!(
            (found.prefix, found.documents_linked),
            (Some(true), Some(false))
        );
        assert_eq!(found.launch_options.as_deref(), Some("-novid"));
        assert!(found.log.is_none() && !found.saved_options && !found.protontricks);

        let options = Fix::LaunchOptions(Preset::Log);
        apply(&source, &id, &options, &places).unwrap();
        apply(&source, &id, &Fix::LaunchOptions(Preset::Dx11), &places).unwrap();
        assert_eq!(
            launch_options(&config, 2001).as_deref(),
            Some("PROTON_LOG=1 %command% -novid -dx11")
        );
        assert!(diagnose(&source, &id, &places).steps.is_empty(), "blocked");
        assert!(facts(&source, &id, &places).saved_options);
        apply(&source, &id, &Fix::RestoreLaunchOptions, &places).unwrap();
        assert_eq!(launch_options(&config, 2001).as_deref(), Some("-novid"));
        assert!(!saved_options(&places, 2001).exists());

        apply(&source, &id, &Fix::ClearShaderCache, &places).unwrap();
        assert!(!apps.join("shadercache/2001").exists());
        let kept = std::fs::read_dir(apps.join("shadercache")).unwrap().count();
        assert_eq!(kept, 1, "put aside, not removed");
        assert!(matches!(
            apply(&source, &id, &Fix::GetProtontricks, &places),
            Err(Error::Missing(_))
        ));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
