//! The steps of an installation, in order, and the pure parts of them: the partition table, the
//! names of the partitions, the rewriting of `/etc/fstab`. What runs them is in `run.rs`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::plan::{Layout, Plan};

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
    /// A new GPT partition table: EFI, then SherlockOS.
    Partition,
    /// FAT32 on the EFI partition.
    FormatEfi,
    /// The system's image (btrfs in subvolumes, `docs/disk.md`) written on its partition.
    WriteSystem,
    /// A new UUID for the file system, which then takes the whole partition.
    Identity,
    /// The subvolumes and the EFI partition mounted, as the installed `/etc/fstab` lists them.
    Mount,
    /// Language, keyboard, time zone, host name, machine id, the new UUIDs in fstab and GRUB, the
    /// migrations marked applied.
    Configure,
    /// The user's account, an administrator; root locked.
    Account,
    /// pacman's keyring, made for this machine.
    Keyring,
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

/// The steps of a plan, in the order they run.
pub fn operations(plan: &Plan) -> Vec<Operation> {
    let device = plan.target.device.display().to_string();
    let efi = partition_path(&plan.target.device, 1).display().to_string();
    let root = partition_path(&plan.target.device, 2).display().to_string();
    let op = |step, destructive, detail: String| Operation {
        step,
        destructive,
        detail,
    };
    match plan.target.layout {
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
pub fn erase_table() -> String {
    format!(
        "label: gpt\n\
         start=1MiB, size={EFI_MIB}MiB, type=uefi, name=\"EFI\"\n\
         type=linux, name=\"SherlockOS\"\n"
    )
}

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
        let table = erase_table();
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
}
