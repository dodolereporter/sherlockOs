//! What the window needs to offer « beside Windows » (ADR 0049), read as root without writing:
//! each Windows partition of a disk, its state, the least size `ntfsresize` allows. The window
//! runs `pkexec sherlockos-install probe <disk>` and reads the JSON it prints.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

use crate::disks::{self, Kind};
use crate::steps::{self, WindowsState};

/// A Windows partition, as the window shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Windows {
    pub partition: PathBuf,
    pub bytes: u64,
    pub state: WindowsState,
    /// The least size of the volume, when it can be read (ready volumes only).
    pub minimum: Option<u64>,
}

/// The probe of a disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Probe {
    pub device: PathBuf,
    pub windows: Vec<Windows>,
}

/// Runs a program for what it says, nothing through a shell: success and both outputs.
fn ask(program: &str, args: &[&str]) -> Option<(bool, String)> {
    let output = Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .inspect_err(|err| tracing::warn!(program, "{err}"))
        .ok()?;
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    Some((output.status.success(), text))
}

/// The partition types and file systems of `device` read as the engine reads them, without udev,
/// which may not have probed a disk just plugged in.
fn without_udev(device: &str) -> disks::Probed {
    let _ = ask("udevadm", &["settle", "--timeout=30"]);
    let types = ask("sfdisk", &["--json", device])
        .filter(|(ok, _)| *ok)
        .and_then(|(_, json)| disks::table_types(&json).ok())
        .unwrap_or_default();
    let filesystems = types
        .iter()
        .filter_map(|(node, _)| {
            let part = node.display().to_string();
            let args = ["--probe", "--match-tag", "TYPE", "--output", "value", &part];
            ask("blkid", &args)
                .filter(|(ok, said)| *ok && !said.trim().is_empty())
                .map(|(_, said)| (node.clone(), said.trim().to_owned()))
        })
        .collect();
    disks::Probed { types, filesystems }
}

/// Reads `device`'s Windows partitions. Writes nothing: `ntfsfix --no-action`,
/// `ntfsresize --info`.
pub fn probe(device: &Path) -> Result<Probe, String> {
    let shown = device.display().to_string();
    let (ok, listing) = ask(
        "lsblk",
        &[
            "--json",
            "--bytes",
            "--output",
            disks::LSBLK_COLUMNS,
            &shown,
        ],
    )
    .ok_or("lsblk could not run")?;
    if !ok {
        return Err(format!("lsblk failed on {shown}"));
    }
    let disk = disks::parse_with(&listing, &without_udev(&shown))
        .map_err(|err| err.to_string())?
        .into_iter()
        .next()
        .ok_or_else(|| format!("{shown} is in use or not a disk"))?;
    let mut windows = Vec::new();
    for part in disk.partitions.iter().filter(|p| p.kind == Kind::Windows) {
        let path = part.path.display().to_string();
        let state = if part.fstype.as_deref() == Some("BitLocker") {
            WindowsState::BitLocker
        } else {
            ask("ntfsfix", &["--no-action", &path]).map_or(WindowsState::Unclean, |(ok, said)| {
                WindowsState::from_ntfsfix(&said, ok)
            })
        };
        let minimum = (state == WindowsState::Ready)
            .then(|| ask("ntfsresize", &["--info", "--no-progress-bar", &path]))
            .flatten()
            .and_then(|(_, said)| steps::ntfs_minimum(&said));
        windows.push(Windows {
            partition: part.path.clone(),
            bytes: part.bytes,
            state,
            minimum,
        });
    }
    Ok(Probe {
        device: device.to_path_buf(),
        windows,
    })
}

/// The sizes the window's slider offers Windows, in bytes: from what it needs, with room for
/// its updates, to what leaves SherlockOS its least room; and the size it advises, which leaves
/// SherlockOS 64 GiB when the disk allows it, counting the disk's `free` bytes that SherlockOS
/// gets too. `None` when SherlockOS does not fit.
pub fn windows_range(
    windows: &Windows,
    sherlockos_least: u64,
    free: u64,
) -> Option<(u64, u64, u64)> {
    const GIB: u64 = 1 << 30;
    let needs = windows.minimum?;
    // Windows keeps a tenth more than its files and 8 GiB for its updates.
    let least = (needs + needs / 10 + 8 * GIB).max(crate::plan::SHRINK_MIN_BYTES);
    let most = windows.bytes.checked_sub(sherlockos_least)?;
    if least > most {
        return None;
    }
    let advised = (windows.bytes + free)
        .saturating_sub(64 * GIB)
        .clamp(least, most);
    Some((least, most, advised))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1 << 30;

    fn windows(bytes: u64, minimum: u64) -> Windows {
        Windows {
            partition: PathBuf::from("/dev/nvme0n1p3"),
            bytes,
            state: WindowsState::Ready,
            minimum: Some(minimum),
        }
    }

    #[test]
    fn the_range_leaves_windows_room_and_advises_64_gib() {
        let (least, most, advised) =
            windows_range(&windows(500 * GIB, 100 * GIB), 12 * GIB, 0).unwrap();
        assert_eq!(least, 118 * GIB);
        assert_eq!(most, 488 * GIB);
        assert_eq!(advised, 436 * GIB);
        // A small disk: SherlockOS gets what it can.
        let (least, most, advised) =
            windows_range(&windows(80 * GIB, 30 * GIB), 12 * GIB, 0).unwrap();
        assert_eq!((least, most, advised), (41 * GIB, 68 * GIB, 41 * GIB));
        // No room at all.
        assert!(windows_range(&windows(60 * GIB, 40 * GIB), 12 * GIB, 0).is_none());
    }

    /// The disk's free room counts in SherlockOS's 64 GiB: with 40 GiB free, Windows is advised
    /// to give 24 GiB only; with more than 64 GiB free, the least shrink.
    #[test]
    fn the_free_room_counts_in_the_advice() {
        let (_, most, advised) =
            windows_range(&windows(500 * GIB, 100 * GIB), 12 * GIB, 40 * GIB).unwrap();
        assert_eq!(advised, 476 * GIB);
        assert_eq!(500 * GIB - advised + 40 * GIB, 64 * GIB);
        let (_, _, advised) =
            windows_range(&windows(500 * GIB, 100 * GIB), 12 * GIB, 400 * GIB).unwrap();
        assert_eq!(advised, most);
    }

    #[test]
    fn the_probe_is_read_back() {
        let probe = Probe {
            device: PathBuf::from("/dev/vdb"),
            windows: vec![windows(40 * GIB, 5 * GIB)],
        };
        let json = serde_json::to_string(&probe).unwrap();
        assert!(json.contains("\"state\":\"ready\""));
        assert_eq!(serde_json::from_str::<Probe>(&json).unwrap(), probe);
    }
}
