//! The steps of an installation, in order, and the pure parts of them: the partition table, the
//! names of the partitions, the rewriting of `/etc/fstab`. What runs them is in `run.rs`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::plan::{Language, Layout, Plan, Shrink};

/// Size of the EFI partition made when the disk is erased: GRUB, and room for the firmware
/// updates of fwupd.
pub const EFI_MIB: u64 = 512;

/// Free room asked for beyond the system's image, so that the first updates fit.
pub const FREE_MIB: u64 = 4096;

/// One step of an installation. Its id names it in the events and in the installer's window,
/// which shows its own text for each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Step {
    /// Reads the disk: large enough, nothing of it mounted.
    Check,
    /// Without an image: the signed index of the repository downloaded and checked, pacman's
    /// keyring of the installation made (ADR 0055). Nothing is written on the disk before it.
    Index,
    /// Windows' NTFS file system, then its partition, shrunk (`ntfsresize`, ADR 0049).
    Shrink,
    /// A new GPT partition table: EFI, then SherlockOS; or, beside another system, a partition
    /// for SherlockOS in the disk's largest free space.
    Partition,
    /// FAT32 on the EFI partition.
    FormatEfi,
    /// SherlockOS's partition made a LUKS2 container and opened (ADR 0050).
    Encrypt,
    /// The system's image (btrfs in subvolumes, `docs/disk.md`) written on its partition; without
    /// an image, the disk's packages downloaded and installed by `pacstrap` (ADR 0055).
    WriteSystem,
    /// A new UUID for the file system, which then takes the whole partition.
    Identity,
    /// The subvolumes and the EFI partition mounted, as the installed `/etc/fstab` lists them;
    /// without an image, btrfs and its subvolumes made first.
    Mount,
    /// Language, keyboard, time zone, host name, machine id, the new UUIDs in fstab and GRUB, the
    /// migrations marked applied.
    Configure,
    /// The user's account, an administrator; root locked.
    Account,
    /// pacman's keyring, made for this machine.
    Keyring,
    /// The drivers this machine needs (`sherlockos-hardware-packages`: NVIDIA's modules, a
    /// maker's tools), installed from the key's packages, without a network (lot S-23b).
    Drivers,
    /// The initramfs of both kernels, with the chosen keyboard.
    Initramfs,
    /// GRUB on the EFI partition.
    Bootloader,
    /// The journal copied, everything unmounted.
    Finish,
}

/// A step as the summary lists it: whether it destroys data, and what it touches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Operation {
    pub step: Step,
    pub destructive: bool,
    /// In English, for the journal and the tests; the window has its own words.
    pub detail: String,
}

/// What the system is installed from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Payload {
    /// The system's image the key carries (ADR 0048).
    Image,
    /// The signed repository and Arch's archive at the date the CI tested (ADR 0055).
    Network,
}

/// The steps of a plan, in the order they run, from the key's image.
pub fn operations(plan: &Plan) -> Vec<Operation> {
    operations_from(plan, Payload::Image)
}

/// The steps of a plan from a payload. From the network, the index is read before anything is
/// written; btrfs is made and mounted, then the packages installed in it.
pub fn operations_from(plan: &Plan, payload: Payload) -> Vec<Operation> {
    let list = image_operations(plan);
    if payload == Payload::Image {
        return list;
    }
    let root = if plan.encryption.is_some() {
        format!("/dev/mapper/{LUKS_NAME}")
    } else {
        match plan.target.layout {
            Layout::Erase => partition_path(&plan.target.device, 2).display().to_string(),
            Layout::Beside { .. } => "SherlockOS's partition".to_owned(),
        }
    };
    let mut network = Vec::with_capacity(list.len() + 1);
    for op in list {
        match op.step {
            // The drivers come with the system's packages, from the network: pacstrap installs
            // what sherlockos-hardware-packages names (run.rs, install_packages).
            Step::Identity | Step::Mount | Step::Drivers => {}
            Step::WriteSystem => {
                network.push(Operation {
                    step: Step::Mount,
                    destructive: op.destructive,
                    detail: format!("make btrfs and its subvolumes on {root}, mount them"),
                });
                network.push(Operation {
                    step: Step::WriteSystem,
                    destructive: false,
                    detail: match plan.modules.is_empty() {
                        true => "download the system's packages, install them (the base alone)"
                            .to_owned(),
                        false => format!(
                            "download the system's packages, install them with the modules {}",
                            plan.modules
                                .iter()
                                .chain(&plan.options)
                                .cloned()
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                    },
                });
            }
            Step::Check => {
                network.push(op);
                network.push(Operation {
                    step: Step::Index,
                    destructive: false,
                    detail: "read the signed index of the repository".to_owned(),
                });
            }
            _ => network.push(op),
        }
    }
    network
}

fn image_operations(plan: &Plan) -> Vec<Operation> {
    let mut list = layout_operations(plan);
    // Once pacman's keyring is made, and before the initramfs is built with what they bring.
    if let Some(keyring) = list.iter().position(|op| op.step == Step::Keyring) {
        list.insert(
            keyring + 1,
            Operation {
                step: Step::Drivers,
                destructive: false,
                detail: "install the drivers this machine needs, from the key".to_owned(),
            },
        );
    }
    if plan.encryption.is_some() {
        let at = list
            .iter()
            .position(|op| op.step == Step::WriteSystem)
            .unwrap_or(list.len());
        list.insert(
            at,
            Operation {
                step: Step::Encrypt,
                destructive: false,
                detail:
                    "encrypt SherlockOS's partition (LUKS2), the passphrase asked at each start"
                        .to_owned(),
            },
        );
    }
    list
}

fn layout_operations(plan: &Plan) -> Vec<Operation> {
    let device = plan.target.device.display().to_string();
    let efi = partition_path(&plan.target.device, 1).display().to_string();
    let root = partition_path(&plan.target.device, 2).display().to_string();
    let op = |step, destructive, detail: String| Operation {
        step,
        destructive,
        detail,
    };
    match &plan.target.layout {
        Layout::Beside { shrink } => beside(plan, shrink.as_ref()),
        Layout::Erase => vec![
            op(Step::Check, false, format!("read {device}")),
            op(
                Step::Partition,
                true,
                format!("erase every partition of {device}, write a new GPT table"),
            ),
            op(
                Step::FormatEfi,
                true,
                format!("format {efi} as FAT32 ({EFI_MIB} MiB)"),
            ),
            op(
                Step::WriteSystem,
                true,
                format!("write the system on {root}"),
            ),
            op(
                Step::Identity,
                false,
                format!("give {root} its own UUID, grow it to the partition"),
            ),
            op(Step::Mount, false, format!("mount {root} and {efi}")),
            op(
                Step::Configure,
                false,
                "language, keyboard, time zone, host name".to_owned(),
            ),
            op(
                Step::Account,
                false,
                format!("create the account {}", plan.account.user),
            ),
            op(Step::Keyring, false, "make pacman's keyring".to_owned()),
            op(
                Step::Initramfs,
                false,
                "build the initramfs of both kernels".to_owned(),
            ),
            op(Step::Bootloader, false, format!("install GRUB on {efi}")),
            op(Step::Finish, false, "copy the journal, unmount".to_owned()),
        ],
    }
}

/// The steps beside another system: nothing erased, the EFI partition shared.
fn beside(plan: &Plan, shrink: Option<&Shrink>) -> Vec<Operation> {
    let device = plan.target.device.display().to_string();
    let op = |step, destructive, detail: String| Operation {
        step,
        destructive,
        detail,
    };
    let mut list = vec![op(
        Step::Check,
        false,
        format!("read {device} and its EFI partition"),
    )];
    if let Some(shrink) = shrink {
        let gib = shrink.bytes as f64 / f64::from(1 << 30);
        list.push(op(
            Step::Shrink,
            true,
            format!("shrink {} to {gib:.1} GiB", shrink.partition.display()),
        ));
    }
    list.extend([
        op(
            Step::Partition,
            false,
            format!("add a partition for SherlockOS in the free space of {device}"),
        ),
        op(
            Step::WriteSystem,
            false,
            "write the system on it".to_owned(),
        ),
        op(
            Step::Identity,
            false,
            "give it its own UUID, grow it".to_owned(),
        ),
        op(
            Step::Mount,
            false,
            "mount it and the EFI partition".to_owned(),
        ),
        op(
            Step::Configure,
            false,
            "language, keyboard, time zone, host name".to_owned(),
        ),
        op(
            Step::Account,
            false,
            format!("create the account {}", plan.account.user),
        ),
        op(Step::Keyring, false, "make pacman's keyring".to_owned()),
        op(
            Step::Initramfs,
            false,
            "build the initramfs of both kernels".to_owned(),
        ),
        op(
            Step::Bootloader,
            false,
            "install GRUB beside Windows' boot manager, both in GRUB's menu".to_owned(),
        ),
        op(Step::Finish, false, "copy the journal, unmount".to_owned()),
    ]);
    list
}

/// The package files that install `packages` (what `sherlockos-hardware-packages` printed, one
/// per line), read from the key's lists (`distro/disk/drivers.sh`): `list` gives the content of
/// `<package>.list`. Each file once, in the order of the lists; the packages without a list (or a
/// name that is not a package's) come second, to be said in the journal.
pub fn driver_files(
    packages: &str,
    list: impl Fn(&str) -> Option<String>,
) -> (Vec<String>, Vec<String>) {
    let mut files = Vec::new();
    let mut missing = Vec::new();
    for package in packages.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let named = package
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "@._+-".contains(c));
        match list(package).filter(|_| named) {
            Some(text) => {
                for file in text.lines().map(str::trim) {
                    let file_name = !file.contains('/') && file.contains(".pkg.tar.");
                    if file_name && !files.iter().any(|f| f == file) {
                        files.push(file.to_owned());
                    }
                }
            }
            None => missing.push(package.to_owned()),
        }
    }
    (files, missing)
}

/// A disk's partition table, as `sfdisk --json` gives it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Table {
    pub sectorsize: u64,
    pub firstlba: u64,
    pub lastlba: u64,
    #[serde(default)]
    pub partitions: Vec<Entry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Entry {
    pub node: PathBuf,
    pub start: u64,
    pub size: u64,
}

#[derive(Deserialize)]
struct Dump {
    partitiontable: Table,
}

/// Reads the output of `sfdisk --json`.
pub fn table(json: &str) -> Result<Table, serde_json::Error> {
    serde_json::from_str::<Dump>(json).map(|dump| dump.partitiontable)
}

impl Table {
    const ALIGN: u64 = 1024 * 1024;

    /// The largest free space, aligned on 1 MiB: its first sector and its count of sectors.
    pub fn largest_gap(&self) -> Option<(u64, u64)> {
        let align = (Self::ALIGN / self.sectorsize.max(1)).max(1);
        let mut used: Vec<(u64, u64)> = self.partitions.iter().map(|p| (p.start, p.size)).collect();
        used.sort_unstable();
        let mut cursor = self.firstlba;
        let mut best: Option<(u64, u64)> = None;
        let ends = used
            .iter()
            .map(|(start, size)| (*start, start + size))
            .chain([(self.lastlba + 1, 0)]);
        for (start, end) in ends {
            let first = cursor.div_ceil(align) * align;
            if start > first {
                let count = (start - first) / align * align;
                if count > 0 && best.is_none_or(|(_, b)| count > b) {
                    best = Some((first, count));
                }
            }
            cursor = cursor.max(end);
        }
        best
    }

    /// This table with one partition shrunk to `sectors`, as it will be once shrunk.
    pub fn shrunk(&self, node: &Path, sectors: u64) -> Self {
        let mut table = self.clone();
        for entry in &mut table.partitions {
            if entry.node == node {
                entry.size = sectors;
            }
        }
        table
    }

    /// Bytes of the largest free space.
    pub fn largest_gap_bytes(&self) -> u64 {
        self.largest_gap()
            .map_or(0, |(_, count)| count * self.sectorsize)
    }
}

/// The sectors a partition keeps around a file system of `bytes`: rounded up to 1 MiB.
pub fn sectors_for(bytes: u64, sectorsize: u64) -> u64 {
    bytes.div_ceil(Table::ALIGN) * Table::ALIGN / sectorsize.max(1)
}

/// The number of a partition from its node: 3 for `/dev/sda3` and `/dev/nvme0n1p3`.
pub fn partition_number(node: &Path) -> Option<u32> {
    let name = node.to_str()?;
    let digits = name.len() - name.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    name[name.len() - digits..].parse().ok()
}

/// The smallest size `ntfsresize --info` allows: « You might resize at N bytes ».
pub fn ntfs_minimum(info: &str) -> Option<u64> {
    info.lines()
        .find_map(|line| line.trim().strip_prefix("You might resize at "))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// What Windows' NTFS volume allows, as `ntfsfix --no-action` says it (ADR 0049).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WindowsState {
    /// Shut down cleanly: it may be shrunk.
    Ready,
    /// Hibernated, or left by Windows' fast startup: its files may still change.
    Hibernated,
    /// Marked for a check by Windows (chkdsk).
    Unclean,
    /// Encrypted by BitLocker: unreadable from here.
    BitLocker,
}

impl WindowsState {
    /// The state from `ntfsfix --no-action`'s output and whether it succeeded.
    pub fn from_ntfsfix(output: &str, succeeded: bool) -> Self {
        let text = output.to_lowercase();
        if text.contains("hibernat") || text.contains("fast restart") {
            Self::Hibernated
        } else if !succeeded
            || text.contains("unclean")
            || text.contains("inconsisten")
            || text.contains("chkdsk")
        {
            Self::Unclean
        } else {
            Self::Ready
        }
    }

    /// Why it cannot be shrunk, for the journal; the window has its own words.
    pub fn refusal(self) -> Option<&'static str> {
        match self {
            Self::Ready => None,
            Self::Hibernated => Some(
                "Windows is hibernated or uses fast startup: start Windows, turn fast startup off, then shut it down fully",
            ),
            Self::Unclean => {
                Some("Windows must check its disk first: run chkdsk in Windows, then shut it down")
            }
            Self::BitLocker => {
                Some("the partition is encrypted by BitLocker: suspend BitLocker in Windows first")
            }
        }
    }
}

/// Why the dry run of the shrink (`ntfsresize --no-action --size`) refuses Windows' volume, in
/// the words of [`WindowsState::refusal`] when it is Windows' state: hibernated, fast startup,
/// or marked for a check. Checked before anything is written; the shrink itself never forces.
pub fn dry_run_refusal(output: &str, succeeded: bool) -> Option<String> {
    if succeeded {
        return None;
    }
    let text = output.to_lowercase();
    let state = if text.contains("hibernat") || text.contains("fast restart") {
        WindowsState::Hibernated
    } else if text.contains("scheduled for check") || text.contains("chkdsk") {
        WindowsState::Unclean
    } else {
        let last = output.lines().rev().find(|l| !l.trim().is_empty());
        return Some(format!(
            "ntfsresize refuses the shrink: {}",
            last.unwrap_or("no reason given").trim()
        ));
    };
    state.refusal().map(str::to_owned)
}

/// The free room an EFI partition must have to be shared: GRUB and its modules.
pub const EFI_FREE_MIN_MIB: u64 = 64;

/// The systems `os-prober` found started from an EFI partition: the partition, the boot
/// manager's path on it, and the system's long name (« Windows Boot Manager »).
pub fn efi_systems(output: &str) -> Vec<(PathBuf, String, String)> {
    output
        .lines()
        .filter_map(|line| {
            let mut fields = line.trim().split(':');
            let location = fields.next()?;
            let long = fields.next()?.to_owned();
            let _short = fields.next()?;
            (fields.next()? == "efi").then_some(())?;
            let (partition, path) = location.split_once('@')?;
            Some((PathBuf::from(partition), path.to_owned(), long))
        })
        .collect()
}

/// The installer's mark, beside Windows, that the EFI partition's fallback path is Windows': the
/// hook that writes GRUB again (`sherlockos-grub-install`, lot S-25) then never touches it.
pub const NOT_FALLBACK_MARK: &str = "/etc/sherlockos/grub-not-fallback";

/// Where Windows keeps its boot manager on an EFI partition, as Windows writes it.
pub const WINDOWS_BOOT_MANAGER: &str = "/EFI/Microsoft/Boot/bootmgfw.efi";

/// The systems to put in GRUB's menu beside Windows: those `os-prober` found, and Windows' boot
/// manager on the shared EFI partition when `os-prober` did not list it (it skips a partition
/// mounted under the installed system, as the shared one is then).
pub fn systems_beside(
    os_prober: &str,
    efi: &Path,
    windows_on_efi: bool,
) -> Vec<(PathBuf, String, String)> {
    let mut found = efi_systems(os_prober);
    if windows_on_efi && !found.iter().any(|(partition, _, _)| partition == efi) {
        found.push((
            efi.to_path_buf(),
            WINDOWS_BOOT_MANAGER.to_owned(),
            "Windows Boot Manager".to_owned(),
        ));
    }
    found
}

/// The other systems' entries, beside Windows: the only file of them, read and counted by the
/// menu's `entries.cfg` (lot S-19), rewritten neither by `sherlockos-grub-config` nor by
/// `sherlockos-boot-theme`.
pub const OTHER_SYSTEMS_MENU: &str = "/efi/grub/other-systems.cfg";

/// The first lines of [`OTHER_SYSTEMS_MENU`].
pub const OTHER_SYSTEMS_HEADER: &str = "# The other systems of this disk, found when SherlockOS was installed beside them (ADR 0049).\n\
     # Each entry sets sherlockos_others, so that the menu shows (lot S-19, docs/boot-theme.md).\n";

/// GRUB's entry that starts another system's boot manager from an EFI partition.
pub fn efi_entry(name: &str, efi_uuid: &str, path: &str) -> String {
    let id: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    format!(
        "\nset sherlockos_others=1\n\
         menuentry \"{name}\" --class boot-other-os --unrestricted --id {id} {{\n    \
         insmod part_gpt\n    insmod fat\n    insmod chain\n    \
         search --no-floppy --fs-uuid --set=root {efi_uuid}\n    \
         chainloader {path}\n}}\n"
    )
}

/// The name of the opened container (ADR 0050).
pub const LUKS_NAME: &str = "sherlockos";

/// Where [`luks_initramfs`] goes. mkinitcpio sources its drop-ins in the order of a glob, and
/// the installer runs it with `LC_ALL=C`: there `sherlockos-luks.conf` would come before the
/// image's `sherlockos.conf`, whose `HOOKS` would then drop `encrypt` again. `zz-` keeps it last
/// in any collation.
pub const LUKS_INITRAMFS_DROP_IN: &str = "/etc/mkinitcpio.conf.d/zz-sherlockos-luks.conf";

/// The drop-in of mkinitcpio: `encrypt` before `filesystems`, so that the initramfs asks the
/// passphrase (through the splash when Plymouth's hook is there). mkinitcpio sources it with
/// bash after `sherlockos.conf`.
pub fn luks_initramfs() -> String {
    "# Written by the installer (ADR 0050): the encrypt hook asks the passphrase and opens\n\
     # SherlockOS's container before the file systems are mounted.\n\
     hooks=()\n\
     for hook in \"${HOOKS[@]}\"; do\n    \
     [[ $hook == filesystems ]] && hooks+=(encrypt)\n    \
     hooks+=(\"$hook\")\n\
     done\n\
     HOOKS=(\"${hooks[@]}\")\n\
     unset hook hooks\n"
        .to_owned()
}

/// What the kernel's command line adds for the container of UUID `uuid`.
pub fn luks_cmdline(uuid: &str) -> String {
    format!("cryptdevice=UUID={uuid}:{LUKS_NAME}")
}

/// Where [`AUTODETECT_INITRAMFS`] goes: after the image's `sherlockos.conf`, as `LC_ALL=C` sorts
/// them, so that its `HOOKS` are those changed.
pub const AUTODETECT_INITRAMFS_DROP_IN: &str =
    "/etc/mkinitcpio.conf.d/zz-sherlockos-autodetect.conf";

/// The drop-in of mkinitcpio that gives the initramfs of `linux` this machine's drivers only
/// (lot S-31, docs/splash.md). The image is built in a container, so its `HOOKS` have no
/// `autodetect`, which would keep the container's. `keyboard` goes before it, unfiltered: a
/// keyboard plugged later still types the disk's password. The migration `0003-initramfs` writes
/// the same text on systems installed before.
pub const AUTODETECT_INITRAMFS: &str = "\
# Written by the installer (lot S-31, docs/splash.md): the initramfs holds this machine's own
# drivers (autodetect), and every keyboard's (keyboard before autodetect). The rescue entry's
# kernel, linux-lts, keeps every driver: its preset skips autodetect.
hooks=()
for hook in \"${HOOKS[@]}\"; do
    [[ $hook == autodetect || $hook == keyboard ]] && continue
    hooks+=(\"$hook\")
    [[ $hook == udev || $hook == systemd ]] && hooks+=(keyboard autodetect)
done
HOOKS=(\"${hooks[@]}\")
unset hook hooks
";

/// The preset of the rescue entry's kernel, written over the one mkinitcpio makes.
pub const LTS_PRESET: &str = "/etc/mkinitcpio.d/linux-lts.preset";

/// Its text: one initramfs, which keeps every driver (`-S autodetect`), so that the rescue entry
/// starts on any machine the disk is moved to, or after a change of hardware.
pub const LTS_PRESET_TEXT: &str = "\
# mkinitcpio preset of linux-lts, the kernel of the rescue entry, written by SherlockOS's
# installer (lot S-31, docs/splash.md): its initramfs keeps every driver, autodetect skipped.
ALL_kver=\"/boot/vmlinuz-linux-lts\"
PRESETS=('default')
default_image=\"/boot/initramfs-linux-lts.img\"
default_options=\"-S autodetect\"
";

/// A recovery key from 24 random bytes: eight groups of six digits, as FileVault shows one.
pub fn recovery_key(random: &[u8]) -> String {
    random
        .chunks(3)
        .take(8)
        .map(|c| {
            let n = c.iter().fold(0u32, |n, b| (n << 8) | u32::from(*b));
            format!("{:06}", n % 1_000_000)
        })
        .collect::<Vec<_>>()
        .join("-")
}

/// The path of a disk's partition, as the kernel names it: `sda2`, but `nvme0n1p2`.
pub fn partition_path(device: &Path, number: u32) -> PathBuf {
    let mut name = device.as_os_str().to_owned();
    if device
        .to_string_lossy()
        .ends_with(|c: char| c.is_ascii_digit())
    {
        name.push("p");
    }
    name.push(number.to_string());
    PathBuf::from(name)
}

/// The partition table of an erased disk, for `sfdisk`: EFI from 1 MiB, SherlockOS on the rest.
pub fn erase_table(encrypted: bool) -> String {
    // Encrypted, `/boot` stays clear on a partition of its own, before the container (ADR 0050).
    let boot = if encrypted {
        format!("size={BOOT_MIB}MiB, type=linux, name=\"SherlockOS boot\"\n")
    } else {
        String::new()
    };
    format!(
        "label: gpt\n\
         start=1MiB, size={EFI_MIB}MiB, type=uefi, name=\"EFI\"\n\
         {boot}type=linux, name=\"SherlockOS\"\n"
    )
}

/// Size of the clear `/boot` of an encrypted system: both kernels and their initramfs.
pub const BOOT_MIB: u64 = 1024;

/// The smallest disk the system's image fits on, in bytes.
pub fn minimum_disk(image_bytes: u64) -> u64 {
    const MIB: u64 = 1024 * 1024;
    image_bytes + (2 + EFI_MIB + FREE_MIB) * MIB
}

/// One line of `/etc/fstab` that mounts a file system by its UUID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mount {
    pub uuid: String,
    pub path: String,
    pub fstype: String,
    pub options: String,
}

/// The lines of an fstab that mount by UUID, in their order.
pub fn mounts(fstab: &str) -> Vec<Mount> {
    fstab
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let uuid = fields.next()?.strip_prefix("UUID=")?.to_owned();
            let path = fields.next()?.to_owned();
            let fstype = fields.next()?.to_owned();
            let options = fields.next().unwrap_or("defaults").to_owned();
            Some(Mount {
                uuid,
                path,
                fstype,
                options,
            })
        })
        .collect()
}

/// A file of the image (fstab) with the UUIDs of this disk: each `old` replaced by
/// its `new` wherever it is.
pub fn replace_uuids(text: &str, pairs: &[(&str, &str)]) -> String {
    let mut out = text.to_owned();
    for (old, new) in pairs {
        if !old.is_empty() {
            out = out.replace(old, new);
        }
    }
    out
}

/// How `grub-install` is run: for the firmware's own entry, or on the fallback path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrubInstall {
    /// The firmware's entry « SherlockOS »; `nvram` false when its variables cannot be written.
    Entry { nvram: bool },
    /// `EFI/BOOT/BOOTX64.EFI`, which every firmware boots from a disk.
    Removable,
}

/// The arguments of `grub-install`, run in the installed system. As `distro/disk/build.sh` lays
/// it out (lot S-11c, `docs/disk.md`): GRUB's modules and menu on the EFI partition, in
/// `/efi/grub`, so that they survive a `snapper rollback`, which changes the subvolume of `/`.
pub fn grub_install(how: GrubInstall) -> Vec<&'static str> {
    let mut args = vec![
        "grub-install",
        "--target=x86_64-efi",
        "--efi-directory=/efi",
        "--boot-directory=/efi",
    ];
    match how {
        GrubInstall::Entry { nvram } => {
            args.push("--bootloader-id=SherlockOS");
            if !nvram {
                args.push("--no-nvram");
            }
        }
        GrubInstall::Removable => args.push("--removable"),
    }
    args
}

/// The default subvolume's path, from `btrfs subvolume get-default`: « ID 256 gen 42 top level 5
/// path @ » gives `@`, the subvolume `/` is mounted from.
pub fn default_subvolume(said: &str) -> Option<String> {
    let line = said.lines().find(|l| l.starts_with("ID "))?;
    let path = line.split_once(" path ")?.1.trim();
    (!path.is_empty()).then(|| path.to_owned())
}

/// The X11 keyboard file as `localectl` writes it, read back by `localectl status`.
pub fn x11_keyboard(layout: &str, variant: &str) -> String {
    let mut text = String::from(
        "# Written by the installer of SherlockOS, as localectl writes it.\n\
         Section \"InputClass\"\n        Identifier \"system-keyboard\"\n        \
         MatchIsKeyboard \"on\"\n",
    );
    text.push_str(&format!("        Option \"XkbLayout\" \"{layout}\"\n"));
    if !variant.is_empty() {
        text.push_str(&format!("        Option \"XkbVariant\" \"{variant}\"\n"));
    }
    text.push_str("EndSection\n");
    text
}

/// grub-btrfs's configuration with the name of its submenu in the system's language: the
/// image's is English, the default; the other lines kept.
pub fn grub_btrfs_config(current: &str, language: Language) -> String {
    let name = match language {
        Language::En => "Snapshots",
        // Shown in the menu, in French (check-language: allow-next-line)
        Language::Fr => "Instantanés",
    };
    current
        .lines()
        .map(|line| {
            if line
                .trim_start_matches('#')
                .starts_with("GRUB_BTRFS_SUBMENUNAME=")
            {
                format!("GRUB_BTRFS_SUBMENUNAME=\"{name}\"\n")
            } else {
                format!("{line}\n")
            }
        })
        .collect()
}

/// `/etc/vconsole.conf` with its `KEYMAP` set, the other lines (the font) kept.
pub fn vconsole(current: &str, keymap: &str) -> String {
    let mut out: String = current
        .lines()
        .filter(|line| !line.starts_with("KEYMAP="))
        .map(|line| format!("{line}\n"))
        .collect();
    out.push_str(&format!("KEYMAP={keymap}\n"));
    out
}

#[cfg(test)]
mod tests {
    /// grub-btrfs's submenu in the system's language: « Snapshots », « Instantanés ».
    #[test]
    fn the_snapshots_submenu_speaks_the_system_language() {
        let image = "#GRUB_BTRFS_TITLE_FORMAT=(\"date\")\nGRUB_BTRFS_SUBMENUNAME=\"Snapshots\"\nGRUB_BTRFS_GRUB_DIRNAME=\"/efi/grub\"\n";
        let fr = grub_btrfs_config(image, Language::Fr);
        // check-language: allow-next-line
        assert!(fr.contains("GRUB_BTRFS_SUBMENUNAME=\"Instantanés\"\n"));
        assert!(fr.contains("GRUB_BTRFS_GRUB_DIRNAME=\"/efi/grub\"\n"));
        assert!(fr.starts_with("#GRUB_BTRFS_TITLE_FORMAT"));
        assert_eq!(grub_btrfs_config(&fr, Language::En), image);
    }

    use super::*;

    #[test]
    fn grub_goes_on_the_efi_partition_as_on_the_disk_image() {
        let entry = grub_install(GrubInstall::Entry { nvram: true });
        assert!(entry.contains(&"--efi-directory=/efi"));
        assert!(entry.contains(&"--boot-directory=/efi"));
        assert!(entry.contains(&"--bootloader-id=SherlockOS"));
        assert!(!entry.contains(&"--no-nvram"));
        assert!(grub_install(GrubInstall::Entry { nvram: false }).contains(&"--no-nvram"));
        let removable = grub_install(GrubInstall::Removable);
        assert!(removable.contains(&"--boot-directory=/efi"));
        assert!(removable.contains(&"--removable"));
        assert!(!removable.iter().any(|a| a.starts_with("--bootloader-id")));
    }

    /// The image's `HOOKS`, then the installer's drop-ins and the splash's, as mkinitcpio sources
    /// them on an installed machine.
    fn installed_hooks(encrypted: bool) -> String {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
        let dir = std::env::temp_dir().join(format!("install-engine-hooks-{encrypted}"));
        std::fs::create_dir_all(&dir).unwrap();
        let mut files = vec![format!(
            "{root}/distro/disk/rootfs/etc/mkinitcpio.conf.d/sherlockos.conf"
        )];
        let autodetect = dir.join("zz-sherlockos-autodetect.conf");
        std::fs::write(&autodetect, AUTODETECT_INITRAMFS).unwrap();
        files.push(autodetect.display().to_string());
        if encrypted {
            let luks = dir.join("zz-sherlockos-luks.conf");
            std::fs::write(&luks, luks_initramfs()).unwrap();
            files.push(luks.display().to_string());
        }
        files.push(format!(
            "{root}/distro/packages/sherlockos/plymouth/zz-sherlockos-plymouth.conf"
        ));
        let output = std::process::Command::new("bash")
            .arg("-c")
            .arg("for f in \"$@\"; do . \"$f\"; done; printf '%s ' \"${HOOKS[@]}\"")
            .arg("bash")
            .args(&files)
            .output()
            .unwrap();
        assert!(output.status.success());
        String::from_utf8(output.stdout)
            .unwrap()
            .trim_end()
            .to_owned()
    }

    #[test]
    fn the_installed_initramfs_is_for_this_machine_and_every_keyboard() {
        assert_eq!(
            installed_hooks(false),
            "base udev plymouth keyboard autodetect microcode modconf kms keymap block \
             filesystems grub-btrfs-overlayfs"
        );
        assert_eq!(
            installed_hooks(true),
            "base udev plymouth keyboard autodetect microcode modconf kms keymap block \
             sherlockos-crypt-prompt encrypt filesystems grub-btrfs-overlayfs"
        );
        // After the image's own drop-in, byte by byte as `LC_ALL=C` sorts them.
        let name = AUTODETECT_INITRAMFS_DROP_IN.rsplit('/').next().unwrap();
        assert!(name.as_bytes() > "sherlockos.conf".as_bytes());
        assert!(LTS_PRESET_TEXT.contains("default_options=\"-S autodetect\""));
        // Systems installed before get the same files from their migration.
        let migration = include_str!("../../../distro/update/migrations/0003-initramfs");
        assert!(migration.contains(AUTODETECT_INITRAMFS));
        assert!(migration.contains(LTS_PRESET_TEXT));
        assert!(migration.contains(AUTODETECT_INITRAMFS_DROP_IN));
        assert!(migration.contains(LTS_PRESET));
    }

    #[test]
    fn the_default_subvolume_is_read() {
        assert_eq!(
            default_subvolume("ID 256 gen 42 top level 5 path @\n").as_deref(),
            Some("@")
        );
        assert_eq!(
            default_subvolume("ID 300 gen 9 top level 260 path @snapshots/1/snapshot").as_deref(),
            Some("@snapshots/1/snapshot")
        );
        assert_eq!(default_subvolume("ID 5 (FS_TREE)"), None);
    }
    use crate::plan::EXAMPLE;

    const WINDOWS: &str = r#"{ "partitiontable": { "label": "gpt", "id": "X", "device": "/dev/vdb",
        "unit": "sectors", "firstlba": 2048, "lastlba": 83886046, "sectorsize": 512,
        "partitions": [
            { "node": "/dev/vdb1", "start": 2048, "size": 204800, "type": "C12A7328-F81F-11D2-BA4B-00A0C93EC93B" },
            { "node": "/dev/vdb2", "start": 206848, "size": 32768, "type": "E3C9E316-0B5C-4DB8-817D-F92DF00215AE" },
            { "node": "/dev/vdb3", "start": 239616, "size": 82319360, "type": "EBD0A0A2-B9E5-4433-87C0-68B6B72699C7" },
            { "node": "/dev/vdb4", "start": 82558976, "size": 1228800, "type": "DE94BBA4-06D1-4D40-A16A-BFD50179D6AC" }
        ] } }"#;

    #[test]
    fn the_free_space_appears_once_windows_is_shrunk() {
        let table = table(WINDOWS).unwrap();
        assert!(table.largest_gap_bytes() < 100 << 20);
        let sectors = sectors_for(16 << 30, 512);
        let shrunk = table.shrunk(Path::new("/dev/vdb3"), sectors);
        let (start, count) = shrunk.largest_gap().unwrap();
        assert_eq!(start, 239616 + sectors);
        assert_eq!(start % 2048, 0);
        assert_eq!(start + count, 82558976);
        assert!(shrunk.largest_gap_bytes() > 20 << 30);
    }

    #[test]
    fn a_blank_table_is_one_gap() {
        let json = r#"{ "partitiontable": { "label": "gpt", "firstlba": 34, "lastlba": 1000000,
            "sectorsize": 512 } }"#;
        let (start, count) = table(json).unwrap().largest_gap().unwrap();
        assert_eq!(start, 2048);
        assert_eq!((start + count) % 2048, 0);
        assert!(start + count <= 1000001);
    }

    #[test]
    fn numbers_minimum_and_windows_entry() {
        assert_eq!(partition_number(Path::new("/dev/nvme0n1p3")), Some(3));
        assert_eq!(partition_number(Path::new("/dev/sda12")), Some(12));
        let info = "ntfsresize v2022.10.3\nYou might resize at 5368709120 bytes or 5369 MB (freeing 3000 MB).\n";
        assert_eq!(ntfs_minimum(info), Some(5368709120));
        assert_eq!(ntfs_minimum("nothing"), None);
        let found = efi_systems(
            "/dev/vdb1@/EFI/Microsoft/Boot/bootmgfw.efi:Windows Boot Manager:Windows:efi\n\
             /dev/sda2:Debian GNU/Linux 12:Debian:linux\n",
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, Path::new("/dev/vdb1"));
        let entry = efi_entry(&found[0].2, "ABCD-1234", &found[0].1);
        // Counted by the menu, which then shows; bootable without GRUB's password (lot S-19).
        assert!(entry.starts_with("\nset sherlockos_others=1\n"));
        assert!(entry.contains(
            "menuentry \"Windows Boot Manager\" --class boot-other-os --unrestricted --id windows-boot-manager"
        ));
        assert!(entry.contains("--fs-uuid --set=root ABCD-1234"));
        assert!(entry.contains("chainloader /EFI/Microsoft/Boot/bootmgfw.efi"));
    }

    #[test]
    fn windows_states_are_read() {
        let ok = "Mounting volume... OK\nProcessing of $MFT and $MFTMirr completed successfully.\n";
        assert_eq!(WindowsState::from_ntfsfix(ok, true), WindowsState::Ready);
        let hibernated =
            "Windows is hibernated, refused to mount.\nThe disk contains an unclean file system";
        assert_eq!(
            WindowsState::from_ntfsfix(hibernated, false),
            WindowsState::Hibernated
        );
        assert_eq!(
            WindowsState::from_ntfsfix("Volume is unclean", true),
            WindowsState::Unclean
        );
        assert_eq!(WindowsState::from_ntfsfix("", false), WindowsState::Unclean);
        assert!(WindowsState::Ready.refusal().is_none());
        assert!(WindowsState::BitLocker.refusal().is_some());
    }

    /// A volume Windows left marked for its check (or hibernated) is refused by the check, the
    /// first step, before the shrink: the only `--force` is the read after our own shrink.
    #[test]
    fn a_dirty_volume_is_refused_before_anything_is_written() {
        let dirty = "ntfsresize v2026.9.28 (libntfs-3g)\nERROR: Volume is scheduled for check.\n\
                     Run chkdsk /f and please try again, or see option -f.\n";
        let why = dry_run_refusal(dirty, false).unwrap();
        assert_eq!(why, WindowsState::Unclean.refusal().unwrap());
        let hibernated = "The NTFS partition is in an unsafe state. Windows is hibernated.";
        assert_eq!(
            dry_run_refusal(hibernated, false).unwrap(),
            WindowsState::Hibernated.refusal().unwrap()
        );
        assert!(dry_run_refusal("Needed relocations : 0 (0 MB)", true).is_none());
        assert!(
            dry_run_refusal("ERROR: New size is too small\n", false)
                .unwrap()
                .contains("too small")
        );
        let mut plan = Plan::parse(EXAMPLE).unwrap();
        plan.target.layout = Layout::Beside {
            shrink: Some(Shrink {
                partition: PathBuf::from("/dev/vdb3"),
                bytes: 20 << 30,
            }),
        };
        let steps: Vec<_> = operations(&plan).iter().map(|op| op.step).collect();
        assert_eq!(steps[0], Step::Check);
        assert!(steps.contains(&Step::Shrink));
    }

    #[test]
    fn encryption_comes_before_the_system() {
        let mut plan = Plan::parse(EXAMPLE).unwrap();
        plan.encryption = Some(crate::plan::Encryption {
            passphrase: "secret phrase".into(),
        });
        let steps: Vec<_> = operations(&plan).iter().map(|op| op.step).collect();
        let encrypt = steps.iter().position(|s| *s == Step::Encrypt).unwrap();
        assert_eq!(steps[encrypt + 1], Step::WriteSystem);
        assert!(steps[..encrypt].contains(&Step::Partition));
    }

    /// From the network: the index before anything is written, btrfs made then the packages
    /// installed in it, no image to give a new UUID to (ADR 0055).
    #[test]
    fn from_the_network_the_index_comes_first() {
        let plan = Plan::parse(EXAMPLE).unwrap();
        let ops = operations_from(&plan, Payload::Network);
        let steps: Vec<_> = ops.iter().map(|op| op.step).collect();
        assert_eq!(
            steps,
            [
                Step::Check,
                Step::Index,
                Step::Partition,
                Step::FormatEfi,
                Step::Mount,
                Step::WriteSystem,
                Step::Configure,
                Step::Account,
                Step::Keyring,
                Step::Initramfs,
                Step::Bootloader,
                Step::Finish,
            ]
        );
        let mount = &ops[4];
        assert!(mount.destructive);
        assert!(mount.detail.contains("/dev/vdb2"));
        assert!(!ops[5].destructive);
        assert_eq!(operations_from(&plan, Payload::Image), operations(&plan));
    }

    #[test]
    fn from_the_network_encryption_comes_before_btrfs() {
        let mut plan = Plan::parse(EXAMPLE).unwrap();
        plan.encryption = Some(crate::plan::Encryption {
            passphrase: "secret phrase".into(),
        });
        let ops = operations_from(&plan, Payload::Network);
        let steps: Vec<_> = ops.iter().map(|op| op.step).collect();
        let encrypt = steps.iter().position(|s| *s == Step::Encrypt).unwrap();
        assert_eq!(steps[encrypt + 1], Step::Mount);
        assert_eq!(steps[encrypt + 2], Step::WriteSystem);
        assert!(ops[encrypt + 1].detail.contains("/dev/mapper/sherlockos"));
        plan.target.layout = Layout::Beside { shrink: None };
        let ops = operations_from(&plan, Payload::Network);
        assert!(ops.iter().all(|op| !op.destructive));
        assert!(!ops.iter().any(|op| op.step == Step::Identity));
    }

    #[test]
    fn an_encrypted_system_boots_from_its_clear_boot() {
        assert!(luks_initramfs().contains("hooks+=(encrypt)"));
        // After the image's own drop-in, byte by byte as `LC_ALL=C` sorts them.
        let name = LUKS_INITRAMFS_DROP_IN.rsplit('/').next().unwrap();
        assert!(name.as_bytes() > "sherlockos.conf".as_bytes());
        assert_eq!(
            luks_cmdline("1234-abcd"),
            "cryptdevice=UUID=1234-abcd:sherlockos"
        );
        assert!(erase_table(true).contains("size=1024MiB, type=linux, name=\"SherlockOS boot\""));
        assert!(!erase_table(false).contains("boot"));
        let key = recovery_key(&[7u8; 24]);
        assert_eq!(key.len(), 8 * 6 + 7);
        assert!(key.chars().all(|c| c.is_ascii_digit() || c == '-'));
    }

    #[test]
    fn windows_on_the_shared_efi_partition_is_listed_once() {
        let efi = Path::new("/dev/vdb1");
        let found = systems_beside("", efi, true);
        assert_eq!(
            found,
            [(
                PathBuf::from("/dev/vdb1"),
                WINDOWS_BOOT_MANAGER.to_owned(),
                "Windows Boot Manager".to_owned()
            )]
        );
        let prober =
            "/dev/vdb1@/EFI/Microsoft/Boot/bootmgfw.efi:Windows Boot Manager:Windows:efi\n";
        assert_eq!(systems_beside(prober, efi, true).len(), 1);
        assert!(systems_beside("", efi, false).is_empty());
    }

    #[test]
    fn beside_lists_the_shrink_as_destructive() {
        let mut plan = Plan::parse(EXAMPLE).unwrap();
        plan.target.layout = Layout::Beside {
            shrink: Some(Shrink {
                partition: PathBuf::from("/dev/vdb3"),
                bytes: 20 << 30,
            }),
        };
        let ops = operations(&plan);
        let destructive: Vec<_> = ops
            .iter()
            .filter(|op| op.destructive)
            .map(|op| op.step)
            .collect();
        assert_eq!(destructive, [Step::Shrink]);
        assert!(!ops.iter().any(|op| op.step == Step::FormatEfi));
        plan.target.layout = Layout::Beside { shrink: None };
        assert!(operations(&plan).iter().all(|op| !op.destructive));
    }

    #[test]
    fn partitions_are_named_as_the_kernel_does() {
        assert_eq!(
            partition_path(Path::new("/dev/sda"), 2),
            Path::new("/dev/sda2")
        );
        assert_eq!(
            partition_path(Path::new("/dev/vdb"), 1),
            Path::new("/dev/vdb1")
        );
        assert_eq!(
            partition_path(Path::new("/dev/nvme0n1"), 2),
            Path::new("/dev/nvme0n1p2")
        );
        assert_eq!(
            partition_path(Path::new("/dev/mmcblk0"), 1),
            Path::new("/dev/mmcblk0p1")
        );
    }

    #[test]
    fn erasing_lists_its_destructive_steps_first() {
        let plan = Plan::parse(EXAMPLE).unwrap();
        let ops = operations(&plan);
        let destructive: Vec<_> = ops
            .iter()
            .filter(|op| op.destructive)
            .map(|op| op.step)
            .collect();
        assert_eq!(
            destructive,
            [Step::Partition, Step::FormatEfi, Step::WriteSystem]
        );
        assert_eq!(ops.first().map(|op| op.step), Some(Step::Check));
        assert!(ops[1].detail.contains("/dev/vdb"));
        assert!(ops[3].detail.contains("/dev/vdb2"));
    }

    #[test]
    fn the_table_has_efi_then_sherlockos() {
        let table = erase_table(false);
        assert!(table.starts_with("label: gpt\n"));
        assert!(table.contains("size=512MiB, type=uefi"));
        assert!(table.lines().last().unwrap().contains("type=linux"));
    }

    #[test]
    fn fstab_is_read_and_its_uuids_replaced() {
        let fstab = "# comment UUID=aaaa\n\
            UUID=aaaa / btrfs rw,noatime,subvol=/@ 0 0\n\
            UUID=aaaa /home btrfs rw,subvol=/@home 0 0\n\
            UUID=12AB-34CD /efi vfat umask=0077 0 2\n\
            tmpfs /tmp tmpfs defaults 0 0\n";
        let list = mounts(fstab);
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].path, "/");
        assert_eq!(list[0].options, "rw,noatime,subvol=/@");
        assert_eq!(list[2].fstype, "vfat");
        let new = replace_uuids(fstab, &[("aaaa", "bbbb"), ("12AB-34CD", "9F00-0001")]);
        assert!(!new.contains("aaaa"));
        assert!(new.contains("UUID=9F00-0001 /efi"));
        assert!(new.contains("tmpfs /tmp"));
    }

    #[test]
    fn keyboard_files() {
        let x11 = x11_keyboard("ch", "fr");
        assert!(x11.contains("\"XkbLayout\" \"ch\""));
        assert!(x11.contains("\"XkbVariant\" \"fr\""));
        assert!(!x11_keyboard("fr", "").contains("XkbVariant"));
        assert_eq!(
            vconsole("KEYMAP=us\nFONT=ter-v16n\n", "fr"),
            "FONT=ter-v16n\nKEYMAP=fr\n"
        );
    }

    #[test]
    fn the_disk_must_hold_the_image_and_room() {
        let gib = 1024 * 1024 * 1024;
        assert!(minimum_disk(5 * gib) > 9 * gib);
        assert!(minimum_disk(5 * gib) < 10 * gib);
    }

    #[test]
    fn the_drivers_come_after_the_keyring_and_before_the_initramfs() {
        let ops: Vec<_> = operations(&Plan::parse(EXAMPLE).unwrap())
            .iter()
            .map(|op| op.step)
            .collect();
        let at = ops.iter().position(|s| *s == Step::Drivers).unwrap();
        assert_eq!((ops[at - 1], ops[at + 1]), (Step::Keyring, Step::Initramfs));
    }

    #[test]
    fn driver_files_are_read_from_the_lists_once_each() {
        let lists = |package: &str| {
            match package {
            "nvidia-open" => Some("nvidia-open-1-1-x86_64.pkg.tar.zst\nnvidia-utils-1-1-x86_64.pkg.tar.zst\n".to_owned()),
            "nvidia-open-lts" => Some("nvidia-open-lts-1-1-x86_64.pkg.tar.zst\nnvidia-utils-1-1-x86_64.pkg.tar.zst\n../x.pkg.tar.zst\n".to_owned()),
            _ => None,
        }
        };
        let (files, missing) = driver_files("nvidia-open\nnvidia-open-lts\nunknown\n../x\n", lists);
        assert_eq!(
            files,
            [
                "nvidia-open-1-1-x86_64.pkg.tar.zst",
                "nvidia-utils-1-1-x86_64.pkg.tar.zst",
                "nvidia-open-lts-1-1-x86_64.pkg.tar.zst"
            ]
        );
        assert_eq!(missing, ["unknown", "../x"]);
        assert_eq!(driver_files("", lists), (vec![], vec![]));
    }

    /// The chain the installer runs, with the real `sherlockos-hardware-packages` on fake `/sys`
    /// folders: a machine with an NVIDIA graphics card gets the modules of both kernels, QEMU's
    /// (the CI's) nothing.
    #[test]
    fn an_nvidia_card_gets_its_modules_and_qemu_nothing() {
        let script = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../distro/packages/sherlockos/hardware/sherlockos-hardware-packages");
        let root =
            std::env::temp_dir().join(format!("install-engine-drivers-{}", std::process::id()));
        // Each device: its vendor, class and device ID (an RTX 3060 is 2520, lot S-32).
        let machine = |name: &str, vendor: &str, devices: &[(&str, &str, &str)]| {
            let sys = root.join(name);
            std::fs::create_dir_all(sys.join("class/dmi/id")).unwrap();
            std::fs::write(sys.join("class/dmi/id/sys_vendor"), format!("{vendor}\n")).unwrap();
            for (number, (id, class, model)) in devices.iter().enumerate() {
                let device = sys.join(format!("bus/pci/devices/0000:0{number}:00.0"));
                std::fs::create_dir_all(&device).unwrap();
                std::fs::write(device.join("vendor"), format!("{id}\n")).unwrap();
                std::fs::write(device.join("class"), format!("{class}\n")).unwrap();
                std::fs::write(device.join("device"), format!("{model}\n")).unwrap();
            }
            let out = std::process::Command::new("sh")
                .arg(&script)
                .env("SHERLOCKOS_SYS", &sys)
                .output()
                .unwrap();
            assert!(out.status.success());
            let lists = |package: &str| Some(format!("{package}-1-1-x86_64.pkg.tar.zst\n"));
            driver_files(&String::from_utf8(out.stdout).unwrap(), lists).0
        };
        let reference = [
            ("0x1002", "0x030000", "0x1636"),
            ("0x10de", "0x030200", "0x2520"),
            ("0x10de", "0x040300", "0x228e"),
        ];
        let files = machine("g713im", "ASUSTeK COMPUTER INC.", &reference);
        let qemu = machine(
            "qemu",
            "QEMU",
            &[
                ("0x8086", "0x060000", "0x29c0"),
                ("0x1234", "0x030000", "0x1111"),
            ],
        );
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(
            files,
            [
                "sherlockos-hw-asus-1-1-x86_64.pkg.tar.zst",
                "nvidia-open-1-1-x86_64.pkg.tar.zst",
                "nvidia-open-lts-1-1-x86_64.pkg.tar.zst"
            ]
        );
        assert!(qemu.is_empty());
    }
}
