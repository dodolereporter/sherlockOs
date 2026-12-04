//! The Proton versions a game can run with (ADR 0062): Valve's, in the libraries' `common`
//! folders, and the others (GE-Proton) in `compatibilitytools.d`; and the one the client was
//! told to use for a game, from `config.vdf`'s `CompatToolMapping`.

use std::path::{Path, PathBuf};

use crate::steam::{self, Steam};
use crate::vdf::Vdf;

/// Folders looked at in a `compatibilitytools.d`, at most.
const MAX_TOOLS: usize = 64;

/// Where a tool comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Origin {
    /// Proton Experimental, Proton Hotfix, the numbered Protons.
    Valve,
    /// Installed by hand or by a tool: GE-Proton and others.
    Custom,
}

/// A compatibility tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tool {
    /// The name the client knows it by (`proton_experimental`, `proton_9`, `GE-Proton9-20`).
    pub name: String,
    /// The name shown.
    pub display: String,
    pub origin: Origin,
    pub path: PathBuf,
}

/// The client's name of one of Valve's Proton folders: « Proton - Experimental » is
/// `proton_experimental`, « Proton 9.0 » `proton_9`, « Proton 6.3 » `proton_63`.
pub fn valve_name(folder: &str) -> Option<String> {
    let rest = folder
        .strip_prefix("Proton")?
        .trim()
        .trim_start_matches('-')
        .trim();
    if rest.eq_ignore_ascii_case("experimental") {
        return Some("proton_experimental".into());
    }
    if rest.eq_ignore_ascii_case("hotfix") {
        return Some("proton_hotfix".into());
    }
    let (major, minor) = rest.split_once('.').unwrap_or((rest, "0"));
    let digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    if !digits(major) || !digits(minor) {
        return None;
    }
    Some(if minor.trim_start_matches('0').is_empty() {
        format!("proton_{major}")
    } else {
        format!("proton_{major}{minor}")
    })
}

/// The tools found for `steam`: Valve's, newest first after Experimental, then the others by
/// name, newest first.
pub fn tools(steam: &Steam) -> Vec<Tool> {
    let mut tools = Vec::new();
    for library in steam.libraries() {
        let Ok(entries) = std::fs::read_dir(library.steamapps().join("common")) else {
            continue;
        };
        for entry in entries.flatten() {
            let folder = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();
            if !path.join("proton").is_file() {
                continue;
            }
            if let Some(name) = valve_name(&folder)
                && !tools.iter().any(|t: &Tool| t.name == name)
            {
                tools.push(Tool {
                    name,
                    display: folder.replace(" - ", " "),
                    origin: Origin::Valve,
                    path,
                });
            }
        }
    }
    for folder in custom_folders(steam) {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten().take(MAX_TOOLS) {
            let path = entry.path();
            let Some(doc) = steam::document(&path.join("compatibilitytool.vdf")) else {
                continue;
            };
            let Some(declared) = doc.value.get("compat_tools") else {
                continue;
            };
            for (name, tool) in declared.entries() {
                if tools.iter().any(|t| &t.name == name) {
                    continue;
                }
                tools.push(Tool {
                    name: name.clone(),
                    display: tool.text_at(&["display_name"]).unwrap_or(name).to_owned(),
                    origin: Origin::Custom,
                    path: path.clone(),
                });
            }
        }
    }
    tools.sort_by(|a, b| {
        let experimental = |t: &Tool| t.name != "proton_experimental";
        a.origin
            .cmp(&b.origin)
            .then_with(|| experimental(a).cmp(&experimental(b)))
            .then_with(|| natural(&b.display).cmp(&natural(&a.display)))
    });
    tools
}

/// The folders of the tools that are not Valve's.
fn custom_folders(steam: &Steam) -> Vec<PathBuf> {
    vec![
        steam.root.join("compatibilitytools.d"),
        PathBuf::from("/usr/share/steam/compatibilitytools.d"),
    ]
}

/// A name cut into words and numbers, so that « Proton 10 » sorts after « Proton 9 ».
fn natural(name: &str) -> Vec<(String, u64)> {
    let mut parts = Vec::new();
    let mut word = String::new();
    let mut number: Option<u64> = None;
    for c in name.chars() {
        match (c.to_digit(10), number) {
            (Some(d), Some(n)) => number = Some(n.saturating_mul(10).saturating_add(d.into())),
            (Some(d), None) => {
                parts.push((std::mem::take(&mut word), 0));
                number = Some(d.into());
            }
            (None, Some(n)) => {
                parts.push((String::new(), n));
                number = None;
                word.push(c);
            }
            (None, None) => word.push(c.to_ascii_lowercase()),
        }
    }
    parts.push((word, number.unwrap_or(0)));
    parts
}

/// `config.vdf`, where the client keeps the tool chosen for each game.
pub fn config_file(steam: &Steam) -> PathBuf {
    steam.root.join("config/config.vdf")
}

/// The mapping of `config.vdf`, whatever the depth Steam wrote it at.
fn mapping(config: &Vdf) -> Option<&Vdf> {
    config.path(&["Software", "Valve", "Steam", "CompatToolMapping"])
}

/// The tool chosen for `appid` in the client, or the default one (`0`) when none is.
pub fn chosen(config: &Path, appid: u32) -> Option<String> {
    let doc = steam::document(config)?;
    let mapping = mapping(&doc.value)?;
    [appid.to_string(), "0".to_owned()]
        .iter()
        .find_map(|id| mapping.text_at(&[id, "name"]))
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_valve_folders() {
        assert_eq!(
            valve_name("Proton - Experimental").as_deref(),
            Some("proton_experimental")
        );
        assert_eq!(
            valve_name("Proton Hotfix").as_deref(),
            Some("proton_hotfix")
        );
        assert_eq!(valve_name("Proton 9.0").as_deref(), Some("proton_9"));
        assert_eq!(valve_name("Proton 10.0").as_deref(), Some("proton_10"));
        assert_eq!(valve_name("Proton 6.3").as_deref(), Some("proton_63"));
        assert_eq!(valve_name("Proton 5.13").as_deref(), Some("proton_513"));
        assert_eq!(valve_name("Proton EasyAntiCheat Runtime"), None);
        assert_eq!(valve_name("Steam Linux Runtime 3.0 (sniper)"), None);
    }

    #[test]
    fn sorts_numbers_as_numbers() {
        let mut names = vec!["Proton 9.0", "Proton 10.0", "Proton 8.0"];
        names.sort_by_key(|n| std::cmp::Reverse(natural(n)));
        assert_eq!(names, ["Proton 10.0", "Proton 9.0", "Proton 8.0"]);
    }
}
