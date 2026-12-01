//! The plan of an installation: what the installer's window asked for, or what a test gives,
//! as JSON (`docs/installer.md`). Nothing is written on a disk before the plan is checked here.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The version of the plan's format this engine reads.
pub const PLAN_VERSION: u32 = 1;

/// A checked plan. Build it with [`Plan::parse`]: a value read without it was never checked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub version: u32,
    pub target: Target,
    pub system: System,
    pub account: Account,
    /// SherlockOS's partition in a LUKS2 container (ADR 0050); none when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encryption: Option<Encryption>,
    /// The modules installed with the base (ADR 0060), by id: `["office", "gaming"]`. Absent,
    /// the base alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modules: Vec<String>,
    /// The options of the modules chosen: `["office-wps"]`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
}

/// The encryption of SherlockOS's partition.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Encryption {
    /// Asked by GRUB at each start. The plan reaches the engine on its standard input and is
    /// never written on a disk; the journal never shows it.
    pub passphrase: String,
}

impl std::fmt::Debug for Encryption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Encryption").finish_non_exhaustive()
    }
}

/// The disk SherlockOS goes on, and what happens to what it holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    /// The whole disk, as `/dev/nvme0n1` or `/dev/sda`.
    pub device: PathBuf,
    pub layout: Layout,
}

/// What happens to the disk's content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Layout {
    /// Everything on the disk is erased: a new partition table, SherlockOS alone.
    Erase,
    /// Beside the systems already on the disk (ADR 0049): SherlockOS in the largest free space,
    /// once Windows' partition is shrunk if `shrink` says so; the disk's EFI partition shared.
    Beside { shrink: Option<Shrink> },
}

/// Windows' NTFS partition, shrunk to `bytes` to make room.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shrink {
    pub partition: PathBuf,
    pub bytes: u64,
}

/// The smallest size Windows' partition may be shrunk to.
pub const SHRINK_MIN_BYTES: u64 = 16 << 30;

/// The settings of the installed system.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct System {
    pub language: Language,
    /// A layout of [`KEYBOARDS`], by its XKB name.
    pub keyboard: String,
    /// A time zone of the tz database, as `Europe/Paris`.
    pub timezone: String,
    pub hostname: String,
}

/// The languages of the interface (ADR 0047).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Fr,
    En,
}

impl Language {
    /// The locale written in `/etc/locale.conf`; both are generated on the image.
    pub fn locale(self) -> &'static str {
        match self {
            Self::Fr => "fr_FR.UTF-8",
            Self::En => "en_US.UTF-8",
        }
    }
}

/// The user's account, an administrator (`wheel`).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Account {
    pub user: String,
    pub full_name: String,
    /// The password as `crypt(5)` gives it (yescrypt `$y$` or SHA-512 `$6$`): the plan never
    /// holds the password itself.
    pub password_hash: String,
    /// The same password for GRUB's superuser, as `grub-mkpasswd-pbkdf2` gives it
    /// (`grub.pbkdf2.sha512.…`, lot S-19): editing an entry or opening GRUB's console asks it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grub_password_hash: Option<String>,
}

impl std::fmt::Debug for Account {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Account")
            .field("user", &self.user)
            .field("full_name", &self.full_name)
            .finish_non_exhaustive()
    }
}

/// A keyboard layout: its XKB name and variant, and the console's keymap that matches it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Keyboard {
    pub id: &'static str,
    pub xkb_layout: &'static str,
    pub xkb_variant: &'static str,
    pub console: &'static str,
}

const fn keyboard(
    id: &'static str,
    layout: &'static str,
    variant: &'static str,
    console: &'static str,
) -> Keyboard {
    Keyboard {
        id,
        xkb_layout: layout,
        xkb_variant: variant,
        console,
    }
}

/// The layouts the installer offers. French AZERTY is the default.
pub const KEYBOARDS: &[Keyboard] = &[
    keyboard("fr", "fr", "", "fr"),
    keyboard("us", "us", "", "us"),
    keyboard("gb", "gb", "", "uk"),
    keyboard("de", "de", "", "de-latin1"),
    keyboard("be", "be", "", "be-latin1"),
    keyboard("ch-fr", "ch", "fr", "fr_CH"),
    keyboard("es", "es", "", "es"),
    keyboard("it", "it", "", "it"),
];

/// Accounts of the system that the user's account may not take.
const RESERVED_USERS: &str = "root bin daemon mail ftp http nobody dbus polkitd greeter live \
    avahi git rtkit colord uuidd alpm systemd-network systemd-resolve systemd-timesync \
    systemd-journal-remote systemd-coredump systemd-oom";

/// Why a plan is refused.
#[derive(Debug, thiserror::Error)]
pub enum PlanError {
    #[error("the plan is not valid JSON for this engine: {0}")]
    Json(#[from] serde_json::Error),
    #[error("plan version {0}, this engine reads version {PLAN_VERSION}")]
    Version(u32),
    #[error("the target must be a whole disk under /dev: {0}")]
    Device(String),
    #[error(
        "the partition to shrink must be one of the target disk's, of {SHRINK_MIN_BYTES} bytes at least: {0}"
    )]
    Shrink(String),
    #[error("the passphrase must hold 6 characters at least, on one line")]
    Passphrase,
    #[error("GRUB's password must be given as a grub-mkpasswd-pbkdf2 hash")]
    GrubHash,
    #[error("unknown keyboard layout: {0}")]
    Keyboard(String),
    #[error("not a time zone name: {0}")]
    Timezone(String),
    #[error("not a valid host name: {0}")]
    Hostname(String),
    #[error("not a valid user name: {0}")]
    User(String),
    #[error("unknown module or option, named twice, or an option without its module: {0}")]
    Module(String),
    #[error("the full name holds a character /etc/passwd cannot keep")]
    FullName,
    #[error("the password must be given as a yescrypt or SHA-512 crypt(5) hash")]
    PasswordHash,
}

impl Plan {
    /// Reads and checks a plan.
    pub fn parse(text: &str) -> Result<Self, PlanError> {
        let plan: Self = serde_json::from_str(text)?;
        plan.check()?;
        Ok(plan)
    }

    /// Each module known and named once; each option known, and its module chosen.
    fn check_modules(&self) -> Result<(), PlanError> {
        for (at, id) in self.modules.iter().enumerate() {
            let module = crate::modules::find(id).filter(|m| m.package.is_some());
            if module.is_none() || self.modules[..at].contains(id) {
                return Err(PlanError::Module(id.clone()));
            }
        }
        for (at, id) in self.options.iter().enumerate() {
            let parent = crate::modules::find(id).and_then(|m| m.option_of);
            let chosen = parent.is_some_and(|p| self.modules.iter().any(|m| m == p));
            if !chosen || self.options[..at].contains(id) {
                return Err(PlanError::Module(id.clone()));
            }
        }
        Ok(())
    }

    fn check(&self) -> Result<(), PlanError> {
        if self.version != PLAN_VERSION {
            return Err(PlanError::Version(self.version));
        }
        check_device(&self.target.device)?;
        if let Layout::Beside {
            shrink: Some(shrink),
        } = &self.target.layout
        {
            let shown = shrink.partition.display().to_string();
            let disk = self.target.device.display().to_string();
            let own = shown.strip_prefix(&disk).is_some_and(|rest| {
                let number = rest.strip_prefix('p').unwrap_or(rest);
                !number.is_empty() && number.chars().all(|c| c.is_ascii_digit())
            });
            if !own || shrink.bytes < SHRINK_MIN_BYTES {
                return Err(PlanError::Shrink(shown));
            }
        }
        if self.keyboard().is_none() {
            return Err(PlanError::Keyboard(self.system.keyboard.clone()));
        }
        check_timezone(&self.system.timezone)?;
        check_hostname(&self.system.hostname)?;
        check_user(&self.account.user)?;
        let name = &self.account.full_name;
        if name.chars().count() > 128
            || name.chars().any(|c| c == ':' || c == ',' || c.is_control())
        {
            return Err(PlanError::FullName);
        }
        self.check_modules()?;
        if let Some(encryption) = &self.encryption {
            let phrase = &encryption.passphrase;
            if phrase.chars().count() < 6 || phrase.contains(['\n', '\r']) {
                return Err(PlanError::Passphrase);
            }
        }
        if let Some(grub) = &self.account.grub_password_hash {
            let ok = grub.starts_with("grub.pbkdf2.sha512.")
                && grub.len() > 40
                && grub.chars().all(|c| c.is_ascii_alphanumeric() || c == '.');
            if !ok {
                return Err(PlanError::GrubHash);
            }
        }
        let hash = &self.account.password_hash;
        let known = hash.starts_with("$y$") || hash.starts_with("$6$");
        if !known || hash.len() < 20 || hash.chars().any(|c| c == ':' || c.is_whitespace()) {
            return Err(PlanError::PasswordHash);
        }
        Ok(())
    }

    /// The keyboard of the plan, from [`KEYBOARDS`].
    pub fn keyboard(&self) -> Option<&'static Keyboard> {
        KEYBOARDS.iter().find(|k| k.id == self.system.keyboard)
    }
}

fn check_device(device: &Path) -> Result<(), PlanError> {
    let shown = device.display().to_string();
    let name = device
        .strip_prefix("/dev")
        .ok()
        .and_then(|rest| rest.to_str())
        .filter(|rest| !rest.is_empty() && !rest.contains(".."));
    match name {
        Some(rest)
            if rest
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "/-_".contains(c)) =>
        {
            Ok(())
        }
        _ => Err(PlanError::Device(shown)),
    }
}

fn check_timezone(zone: &str) -> Result<(), PlanError> {
    let parts_ok = zone.split('/').all(|part| {
        !part.is_empty()
            && part != "."
            && part != ".."
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_+-".contains(c))
    });
    if zone.is_empty() || zone.len() > 64 || !parts_ok {
        return Err(PlanError::Timezone(zone.to_owned()));
    }
    Ok(())
}

fn check_hostname(name: &str) -> Result<(), PlanError> {
    let ok = !name.is_empty()
        && name.len() <= 63
        && !name.starts_with('-')
        && !name.ends_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if ok {
        Ok(())
    } else {
        Err(PlanError::Hostname(name.to_owned()))
    }
}

fn check_user(name: &str) -> Result<(), PlanError> {
    let mut chars = name.chars();
    let first_ok = chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c == '_');
    let rest_ok =
        chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-');
    if first_ok
        && rest_ok
        && name.len() <= 32
        && !RESERVED_USERS.split_whitespace().any(|r| r == name)
    {
        Ok(())
    } else {
        Err(PlanError::User(name.to_owned()))
    }
}

/// A plan for the tests.
#[cfg(test)]
pub(crate) const EXAMPLE: &str = r#"{
        "version": 1,
        "target": { "device": "/dev/vdb", "layout": { "kind": "erase" } },
        "system": { "language": "fr", "keyboard": "fr", "timezone": "Europe/Paris",
                    "hostname": "sherlockos" },
        "account": { "user": "alice", "full_name": "Alice",
                     "password_hash": "$6$abcdefgh$0123456789abcdefghijklmnopqrstuvwxyz" }
    }"#;

#[cfg(test)]
mod tests {
    use super::*;

    fn with(change: impl FnOnce(&mut serde_json::Value)) -> Result<Plan, PlanError> {
        let mut value: serde_json::Value = serde_json::from_str(EXAMPLE).unwrap();
        change(&mut value);
        Plan::parse(&value.to_string())
    }

    #[test]
    fn the_example_is_read() {
        let plan = Plan::parse(EXAMPLE).unwrap();
        assert_eq!(plan.target.layout, Layout::Erase);
        assert_eq!(plan.system.language.locale(), "fr_FR.UTF-8");
        assert_eq!(plan.keyboard().unwrap().console, "fr");
    }

    #[test]
    fn unknown_fields_and_versions_are_refused() {
        assert!(matches!(
            with(|v| v["extra"] = 1.into()),
            Err(PlanError::Json(_))
        ));
        assert!(matches!(
            with(|v| v["version"] = 2.into()),
            Err(PlanError::Version(2))
        ));
        let layout = serde_json::json!({ "kind": "shrink-everything" });
        assert!(matches!(
            with(|v| v["target"]["layout"] = layout),
            Err(PlanError::Json(_))
        ));
    }

    /// Lot S-30d: the modules and their options (ADR 0060).
    #[test]
    fn the_modules_are_known_once_and_an_option_comes_with_its_module() {
        let plan = Plan::parse(EXAMPLE).unwrap();
        assert!(
            plan.modules.is_empty() && plan.options.is_empty(),
            "the base alone"
        );
        let chosen = with(|v| {
            v["modules"] = serde_json::json!(["office", "gaming"]);
            v["options"] = serde_json::json!(["office-wps"]);
        })
        .unwrap();
        assert_eq!(chosen.modules, ["office", "gaming"]);
        let text = serde_json::to_string(&chosen).unwrap();
        assert!(text.contains(r#""options":["office-wps"]"#));
        for (modules, options) in [
            (
                serde_json::json!(["office", "games"]),
                serde_json::json!([]),
            ),
            (
                serde_json::json!(["office", "office"]),
                serde_json::json!([]),
            ),
            (serde_json::json!(["office-wps"]), serde_json::json!([])),
            (
                serde_json::json!(["gaming"]),
                serde_json::json!(["office-wps"]),
            ),
            (serde_json::json!([]), serde_json::json!(["office"])),
        ] {
            let refused = with(|v| {
                v["modules"] = modules.clone();
                v["options"] = options.clone();
            });
            assert!(
                matches!(refused, Err(PlanError::Module(_))),
                "{modules} {options}"
            );
        }
    }

    #[test]
    fn beside_shrinks_a_partition_of_the_disk_only() {
        let beside = |partition: &str, bytes: u64| serde_json::json!({ "kind": "beside", "shrink": { "partition": partition, "bytes": bytes } });
        let ok = with(|v| v["target"]["layout"] = beside("/dev/vdb3", 20 << 30)).unwrap();
        assert!(matches!(
            ok.target.layout,
            Layout::Beside { shrink: Some(_) }
        ));
        for (partition, bytes) in [
            ("/dev/vda3", 20 << 30),
            ("/dev/vdb", 20 << 30),
            ("/dev/vdb3", 1 << 30),
        ] {
            let result = with(|v| v["target"]["layout"] = beside(partition, bytes));
            assert!(matches!(result, Err(PlanError::Shrink(_))), "{partition}");
        }
        let free = serde_json::json!({ "kind": "beside", "shrink": null });
        assert!(with(|v| v["target"]["layout"] = free).is_ok());
    }

    #[test]
    fn encryption_and_grubs_password_are_checked() {
        let encrypted =
            |phrase: &str| with(|v| v["encryption"] = serde_json::json!({ "passphrase": phrase }));
        let plan = encrypted("correct horse").unwrap();
        assert!(!format!("{plan:?}").contains("horse"));
        assert!(matches!(encrypted("abc"), Err(PlanError::Passphrase)));
        assert!(matches!(encrypted("abcdef\nx"), Err(PlanError::Passphrase)));
        let grub = |hash: &str| with(|v| v["account"]["grub_password_hash"] = hash.into());
        let good = format!(
            "grub.pbkdf2.sha512.10000.{}.{}",
            "A1".repeat(32),
            "B2".repeat(32)
        );
        assert!(grub(&good).is_ok());
        assert!(matches!(grub("plain"), Err(PlanError::GrubHash)));
        assert!(matches!(
            grub("grub.pbkdf2.sha512.1 2"),
            Err(PlanError::GrubHash)
        ));
    }

    #[test]
    fn the_device_must_be_under_dev() {
        for device in [
            "/home/disk.img",
            "/dev/../etc/passwd",
            "/dev",
            "vdb",
            "/dev/sd a",
        ] {
            let result = with(|v| v["target"]["device"] = device.into());
            assert!(matches!(result, Err(PlanError::Device(_))), "{device}");
        }
        assert!(with(|v| v["target"]["device"] = "/dev/nvme0n1".into()).is_ok());
    }

    #[test]
    fn names_are_checked() {
        for user in ["root", "Alice", "1abc", "a:b", "", "live"] {
            assert!(matches!(
                with(|v| v["account"]["user"] = user.into()),
                Err(PlanError::User(_))
            ));
        }
        for host in ["-a", "a b", "UPPER", ""] {
            let result = with(|v| v["system"]["hostname"] = host.into());
            assert!(matches!(result, Err(PlanError::Hostname(_))));
        }
        for zone in ["../../etc/shadow", "Europe/", "Europe Paris"] {
            let result = with(|v| v["system"]["timezone"] = zone.into());
            assert!(matches!(result, Err(PlanError::Timezone(_))));
        }
        let result = with(|v| v["account"]["full_name"] = "A:B".into());
        assert!(matches!(result, Err(PlanError::FullName)));
        let result = with(|v| v["system"]["keyboard"] = "dvorak-klingon".into());
        assert!(matches!(result, Err(PlanError::Keyboard(_))));
    }

    #[test]
    fn the_password_is_only_taken_hashed() {
        for hash in ["hunter2", "$1$short", "$6$abc def ghijklmnopqrstuvwxyz"] {
            let result = with(|v| v["account"]["password_hash"] = hash.into());
            assert!(matches!(result, Err(PlanError::PasswordHash)), "{hash}");
        }
        let plan = Plan::parse(EXAMPLE).unwrap();
        assert!(!format!("{plan:?}").contains("$6$"));
    }
}
