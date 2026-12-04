//! While a game runs (ADR 0062, lot J-25): the performance power profile and the running
//! containers paused (the Lab's sandboxes are containers too, ADR 0009); each put back as it was
//! found when the game ends. The notifications need nothing: the game mode's session runs no
//! notification daemon. Through the programs the user has, so that a missing one is skipped:
//! `powerprofilesctl` (power-profiles-daemon) and `docker`.

use std::process::{Command, Stdio};

/// What was changed, to be put back.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Kept {
    /// The profile active before, when it was not performance already.
    pub profile: Option<String>,
    /// The containers paused here, and only those.
    pub containers: Vec<String>,
}

/// The output of a program, when it ran and succeeded.
fn output(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn run(program: &str, args: &[&str]) -> bool {
    output(program, args).is_some()
}

/// The ids `docker ps -q` printed: one per line, hexadecimal.
pub fn ids(listed: &str) -> Vec<String> {
    listed
        .lines()
        .map(str::trim)
        .filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(str::to_owned)
        .collect()
}

/// Prepares the machine for a game.
pub fn enter() -> Kept {
    let mut kept = Kept::default();
    if let Some(profile) = output("powerprofilesctl", &["get"]) {
        let profile = profile.trim().to_owned();
        if profile != "performance" && run("powerprofilesctl", &["set", "performance"]) {
            kept.profile = Some(profile);
        }
    }
    if let Some(listed) = output("docker", &["ps", "-q", "--filter", "status=running"]) {
        for id in ids(&listed) {
            if run("docker", &["pause", &id]) {
                kept.containers.push(id);
            }
        }
    }
    tracing::info!(?kept, "the machine is ready for the game");
    kept
}

/// Puts back what `enter` changed.
pub fn leave(kept: Kept) {
    for id in &kept.containers {
        if !run("docker", &["unpause", id]) {
            tracing::warn!(%id, "a container paused for the game is not resumed");
        }
    }
    if let Some(profile) = &kept.profile
        && ["power-saver", "balanced", "performance"].contains(&profile.as_str())
        && !run("powerprofilesctl", &["set", profile])
    {
        tracing::warn!(%profile, "the power profile is not put back");
    }
    tracing::info!(?kept, "the machine is back as it was");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_container_ids() {
        assert_eq!(ids("3f2a1b\n\n9c0d\n"), ["3f2a1b", "9c0d"]);
        assert!(ids("Cannot connect to the Docker daemon\n").is_empty());
        assert!(ids("").is_empty());
    }
}
