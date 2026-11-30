//! The disks of the machine, as `lsblk --json` lists them: what the installer may offer, and what
//! each one holds (an existing Windows, other systems), read without privileges.

use std::path::{Path, PathBuf};

use serde::Deserialize;

/// The columns asked of `lsblk`, in bytes (`--bytes`).
///
/// Without the NAME column lsblk has no tree column, and lists the partitions beside their disk
/// rather than as its `children`: PKNAME, the parent's kernel name, puts them back under it.
pub const LSBLK_COLUMNS: &str =
    "PATH,TYPE,SIZE,MODEL,TRAN,RM,RO,FSTYPE,LABEL,MOUNTPOINT,PARTTYPE,PKNAME";

/// A whole disk the installer could write on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disk {
    pub path: PathBuf,
    pub model: String,
    pub bytes: u64,
    /// USB, SD card: shown last, with its own icon.
    pub removable: bool,
    pub partitions: Vec<Partition>,
}

/// A partition of a disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Partition {
    pub path: PathBuf,
    pub bytes: u64,
    pub fstype: Option<String>,
    pub label: Option<String>,
    pub kind: Kind,
}

/// What a partition is, as far as the installer cares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Efi,
    /// Windows' own data (NTFS on a basic data partition).
    Windows,
    /// Windows' recovery or reserved partitions.
    WindowsSystem,
    Linux,
    Swap,
    Other,
}

const EFI: &str = "c12a7328-f81f-11d2-ba4b-00a0c93ec93b";
const MICROSOFT_DATA: &str = "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7";
const MICROSOFT_RESERVED: &str = "e3c9e316-0b5c-4db8-817d-f92df00215ae";
const WINDOWS_RECOVERY: &str = "de94bba4-06d1-4d40-a16a-bfd50179d6ac";

#[derive(Deserialize)]
struct Listing {
    blockdevices: Vec<Device>,
}

#[derive(Deserialize)]
struct Device {
    path: PathBuf,
    #[serde(rename = "type")]
    kind: String,
    size: Option<u64>,
    model: Option<String>,
    tran: Option<String>,
    #[serde(default)]
    rm: bool,
    #[serde(default)]
    ro: bool,
    fstype: Option<String>,
    label: Option<String>,
    mountpoint: Option<String>,
    parttype: Option<String>,
    /// The kernel name of the device it is part of (`vdb` for `/dev/vdb1`).
    #[serde(default)]
    pkname: Option<String>,
    #[serde(default)]
    children: Vec<Device>,
}

impl Device {
    fn in_use(&self) -> bool {
        self.mountpoint.is_some() || self.children.iter().any(Device::in_use)
    }
}

/// The disks of a listing of `lsblk --json --bytes --output LSBLK_COLUMNS`: whole disks that can
/// be written, none of whose parts is mounted. The key itself, mounted, is never among them.
pub fn parse(json: &str) -> Result<Vec<Disk>, serde_json::Error> {
    parse_with(json, &Probed::default())
}

/// What was read of a disk without udev, as root: lsblk takes the partition types and the file
/// systems from udev's database, empty while udev has not probed the disk yet (just plugged in,
/// or early in the boot), when the partition table is right all the same.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Probed {
    /// The type of each partition, by its node, from the table itself ([`table_types`]).
    pub types: Vec<(PathBuf, String)>,
    /// The file system of each partition, by its node, as `blkid --probe` reads it.
    pub filesystems: Vec<(PathBuf, String)>,
}

impl Probed {
    fn find(list: &[(PathBuf, String)], path: &Path) -> Option<String> {
        list.iter()
            .find(|(node, _)| node == path)
            .map(|(_, value)| value.clone())
    }
}

#[derive(Deserialize)]
struct Table {
    partitiontable: TableInner,
}

#[derive(Deserialize)]
struct TableInner {
    #[serde(default)]
    partitions: Vec<TableEntry>,
}

#[derive(Deserialize)]
struct TableEntry {
    node: PathBuf,
    #[serde(rename = "type")]
    kind: String,
}

/// Puts each partition listed beside its disk back among the disk's children, in its order.
fn nest(devices: &mut Vec<Device>) {
    let listed = std::mem::take(devices);
    for device in listed {
        let parent = device.pkname.as_deref().and_then(|name| {
            devices
                .iter_mut()
                .find(|d| d.path.file_name().is_some_and(|f| f == name))
        });
        match parent {
            Some(parent) if device.kind == "part" => parent.children.push(device),
            _ => devices.push(device),
        }
    }
}

/// The type of each partition of `sfdisk --json <disk>`, by its node: a GUID on GPT.
pub fn table_types(json: &str) -> Result<Vec<(PathBuf, String)>, serde_json::Error> {
    let table: Table = serde_json::from_str(json)?;
    Ok(table
        .partitiontable
        .partitions
        .into_iter()
        .map(|p| (p.node, p.kind))
        .collect())
}

/// As [`parse`], the columns udev left empty filled from `probed`.
pub fn parse_with(json: &str, probed: &Probed) -> Result<Vec<Disk>, serde_json::Error> {
    let mut listing: Listing = serde_json::from_str(json)?;
    nest(&mut listing.blockdevices);
    for disk in &mut listing.blockdevices {
        for part in &mut disk.children {
            if part.parttype.as_deref().is_none_or(str::is_empty) {
                part.parttype = Probed::find(&probed.types, &part.path);
            }
            if part.fstype.as_deref().is_none_or(str::is_empty) {
                part.fstype = Probed::find(&probed.filesystems, &part.path);
            }
        }
    }
    let mut disks: Vec<Disk> = listing
        .blockdevices
        .into_iter()
        .filter(|d| d.kind == "disk" && !d.ro && !d.in_use() && d.size.unwrap_or(0) > 0)
        .map(|d| Disk {
            removable: d.rm || d.tran.as_deref() == Some("usb"),
            model: d
                .model
                .as_deref()
                .map(str::trim)
                .unwrap_or_default()
                .to_owned(),
            bytes: d.size.unwrap_or(0),
            partitions: d
                .children
                .into_iter()
                .filter(|c| c.kind == "part")
                .map(partition)
                .collect(),
            path: d.path,
        })
        .collect();
    disks.sort_by_key(|d| d.removable);
    Ok(disks)
}

fn partition(device: Device) -> Partition {
    let parttype = device
        .parttype
        .as_deref()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let fstype = device.fstype.as_deref().unwrap_or_default();
    let kind = match (parttype.as_str(), fstype) {
        (EFI, _) => Kind::Efi,
        (MICROSOFT_DATA, "ntfs" | "BitLocker") => Kind::Windows,
        (MICROSOFT_RESERVED | WINDOWS_RECOVERY, _) => Kind::WindowsSystem,
        (_, "swap") => Kind::Swap,
        (_, "ext4" | "btrfs" | "xfs" | "f2fs" | "crypto_LUKS") => Kind::Linux,
        _ => Kind::Other,
    };
    Partition {
        path: device.path,
        bytes: device.size.unwrap_or(0),
        fstype: device.fstype,
        label: device.label,
        kind,
    }
}

impl Disk {
    /// Whether Windows is on this disk.
    pub fn has_windows(&self) -> bool {
        self.partitions.iter().any(|p| p.kind == Kind::Windows)
    }

    /// Whether the disk holds anything at all.
    pub fn is_blank(&self) -> bool {
        self.partitions.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTING: &str = r#"{ "blockdevices": [
        { "path": "/dev/sda", "type": "disk", "size": 32017047552, "model": "Cle USB ",
          "tran": "usb", "rm": true, "ro": false, "fstype": "iso9660", "label": "SHERLOCKOS",
          "mountpoint": null, "parttype": null, "children": [
            { "path": "/dev/sda1", "type": "part", "size": 2000000000, "model": null, "tran": null,
              "rm": true, "ro": false, "fstype": "iso9660", "label": "SHERLOCKOS",
              "mountpoint": "/run/archiso/bootmnt", "parttype": null } ] },
        { "path": "/dev/nvme0n1", "type": "disk", "size": 1024209543168, "model": "SSD 1TB",
          "tran": "nvme", "rm": false, "ro": false, "fstype": null, "label": null,
          "mountpoint": null, "parttype": null, "children": [
            { "path": "/dev/nvme0n1p1", "type": "part", "size": 104857600, "fstype": "vfat",
              "parttype": "C12A7328-F81F-11D2-BA4B-00A0C93EC93B", "mountpoint": null },
            { "path": "/dev/nvme0n1p2", "type": "part", "size": 16777216, "fstype": null,
              "parttype": "e3c9e316-0b5c-4db8-817d-f92df00215ae", "mountpoint": null },
            { "path": "/dev/nvme0n1p3", "type": "part", "size": 500000000000, "fstype": "ntfs",
              "label": "Windows", "parttype": "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7",
              "mountpoint": null } ] },
        { "path": "/dev/vdb", "type": "disk", "size": 25769803776, "ro": false,
          "mountpoint": null },
        { "path": "/dev/sr0", "type": "rom", "size": 1073741312, "ro": true, "mountpoint": null },
        { "path": "/dev/zram0", "type": "disk", "size": 4294967296, "ro": false,
          "mountpoint": "[SWAP]" }
    ] }"#;

    /// The fake Windows of the bench as the key's lsblk lists it: without NAME there is no tree,
    /// the partitions come beside their disk, and the key's own partition, mounted, too.
    #[test]
    fn partitions_listed_beside_their_disk_go_back_under_it() {
        let listing = r#"{ "blockdevices": [
            { "path": "/dev/vda", "type": "disk", "size": 4000000000, "ro": false,
              "mountpoint": null, "pkname": null },
            { "path": "/dev/vda1", "type": "part", "size": 3000000000, "fstype": "iso9660",
              "mountpoint": "/run/archiso/bootmnt", "pkname": "vda" },
            { "path": "/dev/vdb", "type": "disk", "size": 42949672960, "ro": false,
              "mountpoint": null, "parttype": null, "pkname": null },
            { "path": "/dev/vdb1", "type": "part", "size": 104857600, "fstype": "vfat",
              "label": "SYSTEM", "mountpoint": null, "pkname": "vdb",
              "parttype": "c12a7328-f81f-11d2-ba4b-00a0c93ec93b" },
            { "path": "/dev/vdb3", "type": "part", "size": 42196795392, "fstype": "ntfs",
              "label": "Windows", "mountpoint": null, "pkname": "vdb",
              "parttype": "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7" } ] }"#;
        let disks = parse(listing).unwrap();
        // The key is in use through its mounted partition; vdb holds EFI then Windows.
        assert_eq!(disks.len(), 1);
        assert_eq!(disks[0].path, PathBuf::from("/dev/vdb"));
        let kinds: Vec<_> = disks[0].partitions.iter().map(|p| p.kind).collect();
        assert_eq!(kinds, [Kind::Efi, Kind::Windows]);
    }

    /// The fake Windows of the bench as lsblk lists it before udev has probed it: no types, no
    /// file systems; the table and blkid give them.
    #[test]
    fn what_udev_has_not_probed_is_read_from_the_table() {
        let listing = r#"{ "blockdevices": [
            { "path": "/dev/vdb", "type": "disk", "size": 42949672960, "ro": false,
              "mountpoint": null, "parttype": null, "children": [
                { "path": "/dev/vdb1", "type": "part", "size": 104857600, "fstype": null,
                  "parttype": null, "mountpoint": null },
                { "path": "/dev/vdb3", "type": "part", "size": 42196795392, "fstype": null,
                  "parttype": null, "mountpoint": null } ] } ] }"#;
        let unprobed = parse(listing).unwrap();
        assert!(unprobed[0].partitions.iter().all(|p| p.kind == Kind::Other));
        let table = r#"{ "partitiontable": { "label": "gpt", "device": "/dev/vdb",
            "unit": "sectors", "partitions": [
              { "node": "/dev/vdb1", "start": 2048, "size": 204800,
                "type": "C12A7328-F81F-11D2-BA4B-00A0C93EC93B", "name": "EFI system partition" },
              { "node": "/dev/vdb3", "start": 239616, "size": 82415616,
                "type": "EBD0A0A2-B9E5-4433-87C0-68B6B72699C7" } ] } }"#;
        let probed = Probed {
            types: table_types(table).unwrap(),
            filesystems: vec![(PathBuf::from("/dev/vdb3"), "ntfs".to_owned())],
        };
        let disks = parse_with(listing, &probed).unwrap();
        let kinds: Vec<_> = disks[0].partitions.iter().map(|p| p.kind).collect();
        assert_eq!(kinds, [Kind::Efi, Kind::Windows]);
        assert!(disks[0].has_windows());
    }

    #[test]
    fn the_key_and_the_disks_in_use_are_left_out() {
        let disks = parse(LISTING).unwrap();
        let paths: Vec<_> = disks.iter().map(|d| d.path.display().to_string()).collect();
        assert_eq!(paths, ["/dev/nvme0n1", "/dev/vdb"]);
    }

    #[test]
    fn windows_is_found() {
        let disks = parse(LISTING).unwrap();
        let nvme = &disks[0];
        assert_eq!(nvme.model, "SSD 1TB");
        assert!(nvme.has_windows());
        let kinds: Vec<_> = nvme.partitions.iter().map(|p| p.kind).collect();
        assert_eq!(kinds, [Kind::Efi, Kind::WindowsSystem, Kind::Windows]);
        assert!(disks[1].is_blank());
        assert!(!disks[1].has_windows());
    }
}
