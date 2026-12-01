//! The disk controllers that hide a disk from Linux (lot S-34, `docs/installer.md`): Intel's in
//! RAID mode (Rapid Storage Technology, the SATA controller of class `0104` that remaps the NVMe
//! disks behind it) or its Volume Management Device (VMD, of the same class), as many laptops
//! leave the factory. The kernel then shows no NVMe disk, and the installer finds nothing to
//! install on, or only a second disk. The firmware's settings fix it: AHCI instead of RAID, VMD
//! off. Read from `/sys`, which any user may read: the window asks nothing of root. The display
//! controllers too, for the default of the Gaming module (lot S-30d, ADR 0060).

use std::fs;
use std::path::Path;

use crate::disks::Disk;

/// PCI's vendor of Intel.
const INTEL: &str = "0x8086";
/// The PCI class of RAID controllers (`01` mass storage, `04` RAID), whatever their interface.
const RAID_CLASS: &str = "0x0104";

/// PCI's vendor of NVIDIA.
const NVIDIA: &str = "0x10de";
/// The PCI class of display controllers (`03`: VGA, 3D, others).
const DISPLAY_CLASS: &str = "0x03";

/// The vendor and class of each PCI device of `sys`, in lower case.
fn pci_devices(sys: &Path) -> Vec<(String, String)> {
    let Ok(devices) = fs::read_dir(sys.join("bus/pci/devices")) else {
        return Vec::new();
    };
    let read = |device: &Path, name: &str| {
        fs::read_to_string(device.join(name))
            .map(|value| value.trim().to_ascii_lowercase())
            .unwrap_or_default()
    };
    devices
        .flatten()
        .map(|entry| {
            let device = entry.path();
            (read(&device, "vendor"), read(&device, "class"))
        })
        .collect()
}

/// Whether `sys` (`/sys` on the machine) shows one of Intel's controllers in RAID mode or VMD.
pub fn intel_raid(sys: &Path) -> bool {
    pci_devices(sys)
        .iter()
        .any(|(vendor, class)| vendor == INTEL && class.starts_with(RAID_CLASS))
}

/// Whether the machine has a dedicated graphics card, for the Gaming module's default (ADR
/// 0060): an NVIDIA display controller, or two display controllers or more (a hybrid laptop). A
/// desktop whose only card is a discrete AMD or Intel one is not told apart from an integrated
/// chip.
pub fn dedicated_card(sys: &Path) -> bool {
    let displays: Vec<String> = pci_devices(sys)
        .into_iter()
        .filter(|(_, class)| class.starts_with(DISPLAY_CLASS))
        .map(|(vendor, _)| vendor)
        .collect();
    displays.len() >= 2 || displays.iter().any(|vendor| vendor == NVIDIA)
}

/// Whether the installer should explain the RAID mode: such a controller is there and no NVMe
/// disk shows. When the kernel's `vmd` driver did show the disks behind VMD, nothing is said.
pub fn hides_disks(intel_raid: bool, disks: &[Disk]) -> bool {
    intel_raid
        && !disks
            .iter()
            .any(|disk| disk.path.to_string_lossy().starts_with("/dev/nvme"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A fake `/sys` with these PCI devices (vendor, class), removed when dropped.
    struct Sys(PathBuf);

    impl Sys {
        fn new(name: &str, devices: &[(&str, &str)]) -> Self {
            let root = std::env::temp_dir().join(format!(
                "install-engine-controllers-{name}-{}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&root);
            for (index, (vendor, class)) in devices.iter().enumerate() {
                let device = root.join(format!("bus/pci/devices/0000:00:{index:02x}.0"));
                fs::create_dir_all(&device).unwrap();
                fs::write(device.join("vendor"), format!("{vendor}\n")).unwrap();
                fs::write(device.join("class"), format!("{class}\n")).unwrap();
            }
            Self(root)
        }
    }

    impl Drop for Sys {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn disk(path: &str, removable: bool) -> Disk {
        Disk {
            path: PathBuf::from(path),
            model: String::new(),
            bytes: 512 << 30,
            removable,
            partitions: Vec::new(),
        }
    }

    #[test]
    fn intels_raid_and_vmd_controllers_are_found() {
        // A laptop in RST mode: Intel's SATA controller of class RAID (0104 00).
        let rst = Sys::new("rst", &[("0x8086", "0x060000"), ("0x8086", "0x010400")]);
        assert!(intel_raid(&rst.0));
        // VMD (8086:9a0b on Tiger Lake), class RAID too.
        let vmd = Sys::new("vmd", &[("0x8086", "0x010400"), ("0x8086", "0x030000")]);
        assert!(intel_raid(&vmd.0));
    }

    #[test]
    fn ahci_another_makers_raid_and_no_sys_say_nothing() {
        // AHCI (0106 01) and an NVMe controller (0108 02): the usual case.
        let ahci = Sys::new("ahci", &[("0x8086", "0x010601"), ("0x144d", "0x010802")]);
        assert!(!intel_raid(&ahci.0));
        // AMD's RAID (RAIDXpert) is another story, not Intel's switch in the firmware.
        let amd = Sys::new("amd", &[("0x1022", "0x010400")]);
        assert!(!intel_raid(&amd.0));
        assert!(!intel_raid(Path::new("/nonexistent/sys")));
    }

    /// Lot S-30d: the Gaming module's default.
    #[test]
    fn a_dedicated_card_is_nvidia_s_or_a_second_display_controller() {
        // The reference laptop: AMD's chip and an RTX 3060 (3D controller, 0302 00).
        let hybrid = Sys::new("hybrid", &[("0x1002", "0x030000"), ("0x10de", "0x030200")]);
        assert!(dedicated_card(&hybrid.0));
        let nvidia = Sys::new("nvidia", &[("0x8086", "0x060000"), ("0x10de", "0x030000")]);
        assert!(dedicated_card(&nvidia.0));
        let two = Sys::new("two", &[("0x8086", "0x030000"), ("0x1002", "0x038000")]);
        assert!(dedicated_card(&two.0));
        // One chip, or QEMU's card: none.
        let alone = Sys::new("alone", &[("0x8086", "0x030000"), ("0x8086", "0x010601")]);
        assert!(!dedicated_card(&alone.0));
        assert!(!dedicated_card(Path::new("/nonexistent/sys")));
    }

    #[test]
    fn the_mode_is_explained_only_when_no_nvme_disk_shows() {
        let key = disk("/dev/sdb", true);
        let sata = disk("/dev/sda", false);
        let nvme = disk("/dev/nvme0n1", false);
        // Nothing but the install key, or a second SATA disk: the NVMe disk is hidden.
        assert!(hides_disks(true, &[]));
        assert!(hides_disks(true, std::slice::from_ref(&key)));
        assert!(hides_disks(true, &[sata.clone(), key.clone()]));
        // vmd showed it: nothing to say.
        assert!(!hides_disks(true, &[nvme.clone(), key.clone()]));
        // No such controller: nothing, even without a disk.
        assert!(!hides_disks(false, &[]));
        assert!(!hides_disks(false, &[sata, key]));
    }
}
