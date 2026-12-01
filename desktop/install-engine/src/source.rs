//! Where the system comes from when the key carries no image (ADR 0055): the signed index of our
//! repository, which names a release of `[sherlockos]` and the date of Arch's archive the CI
//! tested, and how `pacstrap` reads them. The pure parts; `run.rs` downloads and checks.

use std::path::{Path, PathBuf};

/// The settings of the source, when the key has some: the bench's mirror (`docs/installer.md`).
/// Only root writes in `/run`.
pub const SOURCE_CONF: &str = "/run/sherlockos-install/source.conf";

/// The disk's packages, the recipe and its files, the last migration it makes: on the key, from
/// the package `sherlockos-installer` (`distro/disk`).
pub const RECIPE: &str = "/usr/lib/sherlockos/sherlockos-install-recipe";
pub const RECIPE_DATA: &str = "/usr/share/sherlockos/install-recipe";

/// What the system takes on the disk once installed, NVIDIA's packages included: pacstrap's
/// total for the disk's list is 4,226 MiB, NVIDIA's add 1,031 (ADR 0055).
pub const SYSTEM_BYTES: u64 = 6 << 30;

/// The options of btrfs's mounts, as `distro/disk/build.sh` writes them in fstab.
pub const BTRFS_OPTIONS: &str = "rw,noatime,compress=zstd:3";

/// The subvolumes beside `@`, the default one, and where they are mounted (`docs/disk.md`).
/// Docker's and containerd's data last, outside the snapshots of `@` (lot S-18), as
/// `distro/disk/build.sh` makes them and the migration of lot S-18 adds them to systems installed before.
pub const SUBVOLUMES: [(&str, &str); 6] = [
    ("@home", "/home"),
    ("@log", "/var/log"),
    ("@cache", "/var/cache"),
    ("@snapshots", "/.snapshots"),
    ("@docker", "/var/lib/docker"),
    ("@containerd", "/var/lib/containerd"),
];

/// The mode of a subvolume's top folder when it is not 755: those Docker and containerd give
/// their own folders.
pub fn subvolume_mode(subvolume: &str) -> Option<u32> {
    match subvolume {
        "@docker" => Some(0o710),
        "@containerd" => Some(0o711),
        _ => None,
    }
}

/// Where the index and the packages are read, as `sherlockos-update` reads them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub index_url: String,
    /// A release's packages are at `<releases_url>/<tag>`.
    pub releases_url: String,
    /// Arch's packages are at `<archive_url>/<date>/$repo/os/$arch`.
    pub archive_url: String,
    /// The key that signs the index, for gpgv.
    pub keyring: PathBuf,
    /// A key pacman trusts beside the keyrings of the key, armored, and its fingerprint: the
    /// bench's throwaway key, never on a real machine.
    pub trust: Option<(PathBuf, String)>,
}

impl Default for Source {
    fn default() -> Self {
        Self {
            index_url: "https://github.com/sherlock-kernel/packages/releases/download/repo-current/sherlockos-index.asc".to_owned(),
            releases_url: "https://github.com/sherlock-kernel/packages/releases/download".to_owned(),
            archive_url: "https://archive.archlinux.org/repos".to_owned(),
            keyring: PathBuf::from("/usr/share/pacman/keyrings/sherlockos.gpg"),
            trust: None,
        }
    }
}

impl Source {
    /// The settings of `SOURCE_CONF` over the defaults: `key=value` lines, `#` for a comment.
    /// A key not known, or an address that is not https or file, is refused.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut source = Self::default();
        let (mut trust_key, mut trust_fingerprint) = (None, None);
        for line in text.lines().map(str::trim) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (key, value) = line
                .split_once('=')
                .map(|(k, v)| (k.trim(), v.trim().to_owned()))
                .ok_or_else(|| format!("not key=value: {line}"))?;
            match key {
                "index_url" | "releases_url" | "archive_url" => {
                    if !(value.starts_with("https://") || value.starts_with("file:///"))
                        || value.chars().any(char::is_whitespace)
                    {
                        return Err(format!("{key}: https:// or file:/// only, not {value}"));
                    }
                    let value = value.trim_end_matches('/').to_owned();
                    match key {
                        "index_url" => source.index_url = value,
                        "releases_url" => source.releases_url = value,
                        _ => source.archive_url = value,
                    }
                }
                "keyring" => source.keyring = PathBuf::from(value),
                "trust_key" => trust_key = Some(PathBuf::from(value)),
                "trust_fingerprint" => {
                    if value.len() != 40 || !value.chars().all(|c| c.is_ascii_hexdigit()) {
                        return Err(format!(
                            "trust_fingerprint: 40 hexadecimal digits, not {value}"
                        ));
                    }
                    trust_fingerprint = Some(value);
                }
                _ => return Err(format!("unknown setting {key}")),
            }
        }
        source.trust = match (trust_key, trust_fingerprint) {
            (Some(key), Some(fingerprint)) => Some((key, fingerprint)),
            (None, None) => None,
            _ => return Err("trust_key and trust_fingerprint go together".to_owned()),
        };
        Ok(source)
    }

    /// The settings of a file, the defaults when there is none.
    pub fn load(path: &Path) -> Result<Self, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::parse(&text).map_err(|err| format!("{}: {err}", path.display())),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(err) => Err(format!("{}: {err}", path.display())),
        }
    }
}

/// What the signed index says, once its signature is checked (`docs/updates.md`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Index {
    pub serial: String,
    /// The release of `[sherlockos]`: `repo-YYYY.MM.DD-N`.
    pub tag: String,
    /// The date of Arch's archive: `YYYY/MM/DD`.
    pub arch_snapshot: String,
}

/// Reads an index as `sherlockos-update` does: `format=1`, a serial of 14 digits, a tag and a
/// date of the right shape. Anything else is an index this engine does not know.
pub fn parse_index(text: &str) -> Result<Index, String> {
    let field = |name: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix('='))
            .map(str::to_owned)
    };
    if field("format").as_deref() != Some("1") {
        return Err("the index is not of format 1".to_owned());
    }
    let serial = field("serial").filter(|s| s.len() == 14 && digits(s));
    let tag = field("tag").filter(|t| is_tag(t));
    let date = field("arch_snapshot").filter(|d| is_date(d));
    match (serial, tag, date) {
        (Some(serial), Some(tag), Some(arch_snapshot)) => Ok(Index {
            serial,
            tag,
            arch_snapshot,
        }),
        _ => Err("the index lacks a serial, a tag or a date of the right shape".to_owned()),
    }
}

fn digits(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_digit())
}

/// `repo-YYYY.MM.DD-N`.
fn is_tag(tag: &str) -> bool {
    let Some(rest) = tag.strip_prefix("repo-") else {
        return false;
    };
    let Some((date, number)) = rest.split_once('-') else {
        return false;
    };
    let parts: Vec<&str> = date.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .zip([4, 2, 2])
            .all(|(p, n)| p.len() == n && digits(p))
        && digits(number)
}

/// `YYYY/MM/DD`, from 2000.
fn is_date(date: &str) -> bool {
    let parts: Vec<&str> = date.split('/').collect();
    parts.len() == 3
        && parts
            .iter()
            .zip([4, 2, 2])
            .all(|(p, n)| p.len() == n && digits(p))
        && date.starts_with("20")
}

/// The configuration `pacstrap` reads: our release first, then Arch's archive at the index's
/// date, every package signed and checked against the engine's own keyring (`gpgdir`); our
/// database signed too, Arch's not being signed in the archive.
pub fn pacman_conf(source: &Source, index: &Index, gpgdir: &Path) -> String {
    let arch = format!(
        "{}/{}/$repo/os/$arch",
        source.archive_url, index.arch_snapshot
    );
    format!(
        "[options]\nHoldPkg = pacman glibc\nArchitecture = auto\nParallelDownloads = 5\n\
         GPGDir = {}\nSigLevel = Required DatabaseOptional\nLocalFileSigLevel = Required\n\n\
         [sherlockos]\nSigLevel = Required DatabaseRequired\nServer = {}/{}\n\n\
         [core]\nServer = {arch}\n\n[extra]\nServer = {arch}\n",
        gpgdir.display(),
        source.releases_url,
        index.tag,
    )
}

/// The packages of a list as `distro/disk/packages.x86_64` writes them: one a line, `#` for a
/// comment.
pub fn package_list(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

/// `/etc/fstab` as `distro/disk/build.sh` writes it: `/` without `subvol=`, the default
/// subvolume, which a rollback changes (S-11c).
pub fn fstab(root_uuid: &str, efi_uuid: &str) -> String {
    let mut text = String::from(
        "# The file systems of SherlockOS: btrfs in subvolumes, the EFI partition on /efi.\n",
    );
    text.push_str(&format!("UUID={root_uuid} / btrfs {BTRFS_OPTIONS} 0 0\n"));
    for (subvolume, path) in SUBVOLUMES {
        text.push_str(&format!(
            "UUID={root_uuid} {path} btrfs {BTRFS_OPTIONS},subvol=/{subvolume} 0 0\n"
        ));
    }
    text.push_str(&format!("UUID={efi_uuid} /efi vfat umask=0077 0 2\n"));
    text
}

/// pacman's « Total Download Size:   1617.00 MiB », in bytes.
pub fn download_size(line: &str) -> Option<u64> {
    let rest = line.trim().strip_prefix("Total Download Size:")?;
    let mut words = rest.split_whitespace();
    let number: f64 = words.next()?.parse().ok()?;
    let unit = match words.next()? {
        "B" => 1.0,
        "KiB" => 1024.0,
        "MiB" => 1024.0 * 1024.0,
        "GiB" => 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    Some((number * unit) as u64)
}

/// pacman's « (  12/578) installing name »: 12 of 578.
pub fn installing(line: &str) -> Option<(u64, u64)> {
    let rest = line.trim().strip_prefix('(')?;
    let (counts, after) = rest.split_once(')')?;
    if !after.trim_start().starts_with("installing ") {
        return None;
    }
    let (done, total) = counts.split_once('/')?;
    Some((done.trim().parse().ok()?, total.trim().parse().ok()?))
}

/// Of the step that downloads and installs the packages, from 0 to 1: the download weighs
/// `DOWNLOAD_SHARE`, the installation the rest.
pub const DOWNLOAD_SHARE: f64 = 0.6;

pub fn packages_fraction(downloaded: u64, total: u64, installed: Option<(u64, u64)>) -> f64 {
    match installed {
        Some((done, all)) if all > 0 => {
            DOWNLOAD_SHARE + (1.0 - DOWNLOAD_SHARE) * (done as f64 / all as f64).min(1.0)
        }
        _ if total > 0 => DOWNLOAD_SHARE * (downloaded as f64 / total as f64).min(1.0),
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INDEX: &str = "format=1\nserial=20261130120000\ntag=repo-2026.11.30-2\ncommit=abc\narch_snapshot=2026/11/27\n";

    #[test]
    fn an_index_is_read() {
        let index = parse_index(INDEX).unwrap();
        assert_eq!(index.serial, "20261130120000");
        assert_eq!(index.tag, "repo-2026.11.30-2");
        assert_eq!(index.arch_snapshot, "2026/11/27");
    }

    #[test]
    fn an_index_of_another_shape_is_refused() {
        assert!(parse_index(&INDEX.replace("format=1", "format=2")).is_err());
        assert!(parse_index(&INDEX.replace("serial=20261130120000", "serial=2026")).is_err());
        assert!(parse_index(&INDEX.replace("repo-2026.11.30-2", "v2027.0.0")).is_err());
        assert!(parse_index(&INDEX.replace("repo-2026.11.30-2", "repo-2026.11.30-")).is_err());
        assert!(parse_index(&INDEX.replace("2026/11/27", "2026-11-27")).is_err());
        assert!(parse_index(&INDEX.replace("2026/11/27", "../../etc")).is_err());
        assert!(parse_index("").is_err());
    }

    #[test]
    fn the_defaults_are_those_of_the_updates() {
        let source = Source::parse("").unwrap();
        assert_eq!(source, Source::default());
        assert!(
            source
                .index_url
                .starts_with("https://github.com/sherlock-kernel/packages/")
        );
        assert_eq!(source.trust, None);
    }

    #[test]
    fn the_bench_names_its_mirror_and_its_key() {
        let source = Source::parse(
            "# the bench\nindex_url = file:///run/mirror/repo-current/sherlockos-index.asc\n\
             releases_url=file:///run/mirror/\narchive_url=file:///run/mirror/arch\n\
             keyring=/run/mirror/test.gpg\ntrust_key=/run/mirror/test.asc\n\
             trust_fingerprint=0123456789ABCDEF0123456789ABCDEF01234567\n",
        )
        .unwrap();
        assert_eq!(source.releases_url, "file:///run/mirror");
        assert_eq!(source.keyring, PathBuf::from("/run/mirror/test.gpg"));
        assert_eq!(
            source.trust,
            Some((
                PathBuf::from("/run/mirror/test.asc"),
                "0123456789ABCDEF0123456789ABCDEF01234567".to_owned()
            ))
        );
    }

    #[test]
    fn settings_out_of_bounds_are_refused() {
        assert!(Source::parse("index_url=http://example.org/index").is_err());
        assert!(Source::parse("archive_url=file://relative").is_err());
        assert!(Source::parse("mirror=https://example.org").is_err());
        assert!(Source::parse("no equal sign").is_err());
        assert!(Source::parse("trust_key=/run/test.asc").is_err());
        assert!(Source::parse("trust_key=/a\ntrust_fingerprint=0123").is_err());
    }

    #[test]
    fn pacstrap_reads_the_release_then_arch_at_the_date() {
        let index = parse_index(INDEX).unwrap();
        let conf = pacman_conf(
            &Source::default(),
            &index,
            Path::new("/run/sherlockos-install/gnupg"),
        );
        let sherlockos = conf.find("[sherlockos]").unwrap();
        assert!(sherlockos < conf.find("[core]").unwrap());
        assert!(conf.contains(
            "Server = https://github.com/sherlock-kernel/packages/releases/download/repo-2026.11.30-2\n"
        ));
        assert!(
            conf.contains(
                "Server = https://archive.archlinux.org/repos/2026/11/27/$repo/os/$arch\n"
            )
        );
        assert!(conf.contains("GPGDir = /run/sherlockos-install/gnupg\n"));
        assert!(conf.contains("SigLevel = Required DatabaseRequired\n"));
        assert!(!conf.contains("Optional TrustAll"));
    }

    #[test]
    fn the_list_of_the_disk_is_read() {
        let list = package_list("# a comment\nbase\n\n  linux  \n# ours\nsherlockos-desktop\n");
        assert_eq!(list, ["base", "linux", "sherlockos-desktop"]);
    }

    #[test]
    fn fstab_is_the_one_of_the_disk() {
        let text = fstab("1111", "AB12-CD34");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[1], "UUID=1111 / btrfs rw,noatime,compress=zstd:3 0 0");
        assert_eq!(
            lines[2],
            "UUID=1111 /home btrfs rw,noatime,compress=zstd:3,subvol=/@home 0 0"
        );
        assert_eq!(
            lines[6],
            "UUID=1111 /var/lib/docker btrfs rw,noatime,compress=zstd:3,subvol=/@docker 0 0"
        );
        assert_eq!(
            lines[7],
            "UUID=1111 /var/lib/containerd btrfs rw,noatime,compress=zstd:3,subvol=/@containerd 0 0"
        );
        assert_eq!(lines[8], "UUID=AB12-CD34 /efi vfat umask=0077 0 2");
        assert_eq!(lines.len(), 9);
        assert_eq!(subvolume_mode("@docker"), Some(0o710));
        assert_eq!(subvolume_mode("@containerd"), Some(0o711));
        assert_eq!(subvolume_mode("@home"), None);
    }

    #[test]
    fn pacman_says_what_it_downloads_and_installs() {
        assert_eq!(
            download_size("Total Download Size:   1617.50 MiB"),
            Some(1_696_071_680)
        );
        assert_eq!(
            download_size("Total Download Size:  2.00 GiB"),
            Some(2 << 30)
        );
        assert_eq!(download_size("Total Installed Size:  4226.00 MiB"), None);
        assert_eq!(installing("(  12/578) installing linux"), Some((12, 578)));
        assert_eq!(installing("(578/578) checking keys in keyring"), None);
        assert_eq!(installing("installing"), None);
    }

    #[test]
    fn the_download_then_the_installation() {
        assert_eq!(packages_fraction(0, 0, None), 0.0);
        assert!((packages_fraction(50, 100, None) - 0.3).abs() < 1e-9);
        assert!((packages_fraction(200, 100, None) - DOWNLOAD_SHARE).abs() < 1e-9);
        assert!((packages_fraction(100, 100, Some((289, 578))) - 0.8).abs() < 1e-9);
        assert!((packages_fraction(100, 100, Some((578, 578))) - 1.0).abs() < 1e-9);
    }
}
