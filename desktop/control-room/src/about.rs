//! What the « À propos » page shows (lot D-26e): the system, from `os-release` (its version,
//! the name of its major, its build), and the machine, from the kernel: its model (DMI), its
//! processor (`/proc/cpuinfo`), its memory (`/proc/meminfo`), its graphics cards (their PCI ids
//! under `/sys/class/drm`, named by hwdata's `pci.ids`), its kernel and the room on its system
//! disk. Read only, off the interface thread, once the page opens.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Where each thing is read: the system's, or a folder of the tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Roots {
    pub os_release: PathBuf,
    pub dmi: PathBuf,
    pub cpuinfo: PathBuf,
    pub meminfo: PathBuf,
    pub drm: PathBuf,
    pub pci_ids: PathBuf,
    pub kernel: PathBuf,
    /// The folder whose disk is measured: the root.
    pub disk: PathBuf,
}

impl Default for Roots {
    fn default() -> Self {
        Self {
            os_release: PathBuf::from("/etc/os-release"),
            dmi: PathBuf::from("/sys/class/dmi/id"),
            cpuinfo: PathBuf::from("/proc/cpuinfo"),
            meminfo: PathBuf::from("/proc/meminfo"),
            drm: PathBuf::from("/sys/class/drm"),
            pci_ids: PathBuf::from("/usr/share/hwdata/pci.ids"),
            kernel: PathBuf::from("/proc/sys/kernel/osrelease"),
            disk: PathBuf::from("/"),
        }
    }
}

/// The system and the machine, each part `None` when it cannot be read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct About {
    /// `NAME`, « SherlockOS ».
    pub name: String,
    /// The version without the name of its major, « 2027.0.0 », and that name, « Lisbon ».
    pub version: Option<String>,
    pub codename: Option<String>,
    /// `BUILD_ID`: the version of the packages.
    pub build: Option<String>,
    /// `HOME_URL`, where the release notes are.
    pub home: Option<String>,
    pub machine: Option<String>,
    /// The processor's name, and its logical cores.
    pub processor: Option<(String, usize)>,
    /// The memory the system has, in GiB rounded up.
    pub memory_gib: Option<u64>,
    pub graphics: Vec<String>,
    pub kernel: Option<String>,
    /// The system disk: its size and its free room, in bytes.
    pub disk: Option<(u64, u64)>,
}

/// Longest file read: `pci.ids` is about 1.5 MB; the others are short.
const MAX_READ: u64 = 8 * 1024 * 1024;

fn read_text(path: &Path) -> Option<String> {
    mime_apps::read_bounded(path, MAX_READ).ok()
}

/// One line of a sysfs attribute or a short file, trimmed, empty as none.
fn line(path: &Path) -> Option<String> {
    let text = read_text(path)?;
    let text = text.lines().next()?.trim();
    (!text.is_empty()).then(|| text.chars().take(128).collect())
}

/// Reads everything.
pub fn read(roots: &Roots) -> About {
    let release = read_text(&roots.os_release)
        .map(|t| os_release(&t))
        .unwrap_or_default();
    let field = |key: &str| release.get(key).filter(|v| !v.is_empty()).cloned();
    let (version, codename) = match field("VERSION") {
        Some(shown) => match shown.split_once(" (") {
            Some((version, name)) => (
                Some(version.to_owned()),
                Some(name.trim_end_matches(')').to_owned()),
            ),
            None => (Some(shown), None),
        },
        None => (field("VERSION_ID"), None),
    };
    About {
        name: field("NAME").unwrap_or_else(|| String::from("Linux")),
        version,
        codename,
        build: field("BUILD_ID"),
        home: field("HOME_URL").filter(|url| url.starts_with("https://")),
        machine: machine(&roots.dmi),
        processor: read_text(&roots.cpuinfo).and_then(|t| processor(&t)),
        memory_gib: read_text(&roots.meminfo).and_then(|t| memory_gib(&t)),
        graphics: graphics(&roots.drm, &roots.pci_ids),
        kernel: line(&roots.kernel),
        disk: disk(&roots.disk),
    }
}

/// The `KEY=value` lines of `os-release`, their quotes taken off.
pub fn os_release(text: &str) -> HashMap<String, String> {
    text.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .map(|(key, value)| {
            let value = value.trim();
            let value = value
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .or_else(|| value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')))
                .unwrap_or(value);
            (key.trim().to_owned(), value.replace("\\\"", "\""))
        })
        .collect()
}

/// What a firmware writes when it was not told: not a name.
fn placeholder(text: &str) -> bool {
    let lower = text.to_lowercase();
    [
        "to be filled",
        "system product name",
        "system manufacturer",
        "default string",
        "not applicable",
        "not specified",
        "o.e.m.",
    ]
    .iter()
    .any(|p| lower.contains(p))
}

/// The machine's maker and model, from DMI: Lenovo writes the model in `product_version`.
fn machine(dmi: &Path) -> Option<String> {
    let get = |file: &str| line(&dmi.join(file)).filter(|t| !placeholder(t));
    let vendor = get("sys_vendor").map(|v| maker(&v));
    let product = match vendor.as_deref() {
        Some(v) if v.eq_ignore_ascii_case("lenovo") => {
            get("product_version").or_else(|| get("product_name"))
        }
        _ => get("product_name"),
    };
    match (vendor, product) {
        (Some(vendor), Some(product)) if product.starts_with(&vendor) => Some(product),
        (Some(vendor), Some(product)) => Some(format!("{vendor} {product}")),
        (vendor, product) => product.or(vendor),
    }
}

/// A maker's name as people say it: « Dell » for « Dell Inc. », « Lenovo » for « LENOVO »,
/// « ASUSTeK » for « ASUSTeK COMPUTER INC. ».
pub fn maker(name: &str) -> String {
    const SUFFIXES: [&str; 6] = [
        " computer inc.",
        ", inc.",
        " inc.",
        " co., ltd.",
        " corporation",
        " corp.",
    ];
    let mut name = name.trim();
    for suffix in SUFFIXES {
        let head = name
            .len()
            .checked_sub(suffix.len())
            .and_then(|at| name.split_at_checked(at));
        if let Some((head, tail)) = head
            && !head.is_empty()
            && tail.eq_ignore_ascii_case(suffix)
        {
            name = head;
        }
    }
    let shouted = name.len() > 4 && name.chars().all(|c| c.is_ascii_uppercase());
    match shouted {
        true => {
            let mut chars = name.chars();
            let first: String = chars.next().into_iter().collect();
            first + &chars.as_str().to_lowercase()
        }
        false => name.to_owned(),
    }
}

/// The processor's name and its logical cores, from `/proc/cpuinfo`.
pub fn processor(cpuinfo: &str) -> Option<(String, usize)> {
    let value = |line: &str, key: &str| {
        let (k, v) = line.split_once(':')?;
        (k.trim() == key).then(|| v.trim().to_owned())
    };
    let name = cpuinfo.lines().find_map(|l| value(l, "model name"))?;
    let cores = cpuinfo
        .lines()
        .filter(|l| value(l, "processor").is_some())
        .count();
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    Some((name, cores.max(1)))
}

/// `MemTotal` of `/proc/meminfo` in GiB, rounded up: the memory the system has, a little less
/// than the modules hold.
pub fn memory_gib(meminfo: &str) -> Option<u64> {
    let line = meminfo.lines().find(|l| l.starts_with("MemTotal:"))?;
    let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    let gib = kib.div_ceil(1024 * 1024);
    (gib > 0).then_some(gib)
}

/// The graphics cards under `drm` (`card0`, not its connectors `card0-eDP-1`), each named by
/// `pci.ids`, else by its ids; each card once.
fn graphics(drm: &Path, pci_ids: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(drm) else {
        return Vec::new();
    };
    let mut cards: Vec<(String, (u16, u16))> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let number = name.strip_prefix("card")?;
            if number.is_empty() || !number.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            let id = |file: &str| {
                let text = line(&entry.path().join("device").join(file))?;
                u16::from_str_radix(text.trim_start_matches("0x"), 16).ok()
            };
            Some((name, (id("vendor")?, id("device")?)))
        })
        .collect();
    cards.sort();
    let ids = read_text(pci_ids).unwrap_or_default();
    let mut names: Vec<String> = Vec::new();
    for (_, (vendor, device)) in cards {
        let name =
            pci_name(&ids, vendor, device).unwrap_or_else(|| format!("{vendor:04x}:{device:04x}"));
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// The name of a card in `pci.ids`: its maker's short name (the part in brackets, else its
/// first word) and its model (the part in brackets, else the whole).
pub fn pci_name(ids: &str, vendor: u16, device: u16) -> Option<String> {
    let short = |name: &str| -> String {
        match name.rsplit_once('[') {
            Some((_, inside)) => inside.trim_end_matches(']').to_owned(),
            None => name.to_owned(),
        }
    };
    let vendor_key = format!("{vendor:04x}");
    let device_key = format!("{device:04x}");
    let mut lines = ids.lines().skip_while(|l| !l.starts_with(&vendor_key));
    let maker = lines.next()?.get(4..)?.trim();
    let maker = match maker.rsplit_once('[') {
        Some(_) => short(maker),
        None => maker.split_whitespace().next()?.to_owned(),
    };
    // The vendor's devices: the lines that start with one tab, until the next vendor.
    let model = lines
        .take_while(|l| l.starts_with('\t') || l.starts_with('#') || l.is_empty())
        .filter(|l| !l.starts_with("\t\t"))
        .find_map(|l| l.strip_prefix('\t')?.strip_prefix(&device_key))?;
    let model = short(model.trim());
    // The maker's name is often in the model already (« Radeon », « GeForce » are not).
    match model.starts_with(&maker) {
        true => Some(model),
        false => Some(format!("{maker} {model}")),
    }
}

/// The size and the free room of the disk that holds `place`.
fn disk(place: &Path) -> Option<(u64, u64)> {
    let stat = rustix::fs::statvfs(place).ok()?;
    let total = stat.f_blocks.saturating_mul(stat.f_frsize);
    let free = stat.f_bavail.saturating_mul(stat.f_frsize);
    (total > 0).then_some((total, free))
}

/// Starts `program` with `args` (the browser on the release notes), and waits for it on a
/// thread of its own, so that it never stays a zombie. Its failure goes to the log; the
/// program runs in a systemd scope of its own, its output in the user's journal (lot D-53).
pub fn launch(program: std::ffi::OsString, args: Vec<std::ffi::OsString>) {
    let id = program.to_string_lossy().into_owned();
    let mut command = mime_apps::launch::command(&id, &program);
    command.args(&args);
    sherlock_ui::gpu::for_child(&mut command);
    match command.spawn() {
        Ok(mut child) => {
            let reaped = std::thread::Builder::new()
                .name("browser".into())
                .spawn(move || child.wait());
            if let Err(error) = reaped {
                tracing::warn!(%error, "the browser will not be waited for");
            }
        }
        Err(error) => tracing::warn!(%error, ?program, "the browser did not start"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PCI_IDS: &str = "# a comment\n\
        1002  Advanced Micro Devices, Inc. [AMD/ATI]\n\
        \t15bf  Phoenix1\n\
        \t73df  Navi 22 [Radeon RX 6700/6700 XT/6750 XT / 6800M/6850M XT]\n\
        \t\t1002 0e36  a subsystem\n\
        10de  NVIDIA Corporation\n\
        \t2560  GA106M [GeForce RTX 3060 Mobile / Max-Q]\n\
        8086  Intel Corporation\n";

    #[test]
    fn a_card_is_named_by_its_maker_and_its_model() {
        assert_eq!(
            pci_name(PCI_IDS, 0x10de, 0x2560).as_deref(),
            Some("NVIDIA GeForce RTX 3060 Mobile / Max-Q")
        );
        assert_eq!(
            pci_name(PCI_IDS, 0x1002, 0x15bf).as_deref(),
            Some("AMD/ATI Phoenix1")
        );
        // A device of another vendor is not taken for this one's.
        assert_eq!(pci_name(PCI_IDS, 0x8086, 0x2560), None);
        assert_eq!(pci_name(PCI_IDS, 0x1234, 0x0001), None);
    }

    #[test]
    fn the_release_the_processor_and_the_memory_are_read() {
        let release = os_release(
            "NAME=\"SherlockOS\"\nVERSION=\"2027.0.0 (Lisbon)\"\nBUILD_ID=2027.0.0beta1\n# x\n",
        );
        assert_eq!(release["NAME"], "SherlockOS");
        assert_eq!(release["BUILD_ID"], "2027.0.0beta1");
        let cpu = "processor\t: 0\nmodel name\t: AMD Ryzen 7  5800H\nprocessor\t: 1\n";
        assert_eq!(processor(cpu), Some(("AMD Ryzen 7 5800H".into(), 2)));
        assert_eq!(processor("flags: x\n"), None);
        assert_eq!(memory_gib("MemTotal:       15728640 kB\n"), Some(15));
        assert_eq!(memory_gib("MemTotal:       16039500 kB\n"), Some(16));
        assert_eq!(memory_gib("MemFree: 1 kB\n"), None);
        assert!(placeholder("To Be Filled By O.E.M."));
        assert_eq!(maker("LENOVO"), "Lenovo");
        assert_eq!(maker("Dell Inc."), "Dell");
        assert_eq!(maker("ASUSTeK COMPUTER INC."), "ASUSTeK");
        assert_eq!(maker("HP"), "HP");
        assert_eq!(
            maker("Micro-Star International Co., Ltd."),
            "Micro-Star International"
        );
    }
}
