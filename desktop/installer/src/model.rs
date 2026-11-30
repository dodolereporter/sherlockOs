//! The installer's steps and the choices made in them, without the toolkit: which page follows,
//! whether it may be left, and the plan they make for the engine (`install_engine::Plan`).

use install_engine::disks::Disk;
use install_engine::plan::{Account, Encryption, Language, Layout, Plan, Shrink, System, Target};

/// The pages, in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Page {
    Welcome,
    Keyboard,
    Network,
    Disk,
    Account,
    Summary,
    Installing,
    Done,
}

impl Page {
    pub const ALL: [Page; 8] = [
        Page::Welcome,
        Page::Keyboard,
        Page::Network,
        Page::Disk,
        Page::Account,
        Page::Summary,
        Page::Installing,
        Page::Done,
    ];

    /// The page after this one, `Network` left out when a cable already links the machine.
    pub fn next(self, link: Link) -> Option<Page> {
        let index = Page::ALL.iter().position(|p| *p == self)?;
        let next = *Page::ALL.get(index + 1)?;
        if next == Page::Network && link == Link::Wired {
            Some(Page::Disk)
        } else {
            Some(next)
        }
    }

    /// The page before this one; none once the installation started.
    pub fn back(self, link: Link) -> Option<Page> {
        if self >= Page::Installing || self == Page::Welcome {
            return None;
        }
        let index = Page::ALL.iter().position(|p| *p == self)?;
        let back = *Page::ALL.get(index.checked_sub(1)?)?;
        if back == Page::Network && link == Link::Wired {
            Some(Page::Keyboard)
        } else {
            Some(back)
        }
    }
}

/// How the machine reaches the network, as NetworkManager says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Link {
    #[default]
    Offline,
    /// A cable, or any link that is not Wi-Fi (a phone shared over USB): the network page is
    /// left out.
    Wired,
    Wireless,
}

/// NetworkManager's `NM_STATE_CONNECTED_SITE`: a default route, the Internet perhaps behind it.
const CONNECTED_SITE: u32 = 60;

impl Link {
    /// From NetworkManager's `State` and `PrimaryConnectionType`.
    pub fn from_manager(state: u32, primary: &str) -> Link {
        match (state >= CONNECTED_SITE, primary) {
            (false, _) => Link::Offline,
            (true, "802-11-wireless") => Link::Wireless,
            (true, _) => Link::Wired,
        }
    }

    pub fn online(self) -> bool {
        self != Link::Offline
    }
}

/// The installation needs the network: false while the key carries the system, true once it
/// installs from the network (ADR 0055, proposed). « Continuer sans réseau » then goes.
pub const NETWORK_REQUIRED: bool = false;

/// Whether the network page may be left forward, by « Suivant ».
pub fn leave_network(link: Link, required: bool) -> Result<(), Problem> {
    if required && !link.online() {
        Err(Problem::NoNetwork)
    } else {
        Ok(())
    }
}

/// Why a page cannot be left yet; the window says it under the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// The installation needs the network, and there is none (`NETWORK_REQUIRED`).
    NoNetwork,
    NoDisk,
    DiskTooSmall,
    NoFullName,
    BadUser,
    ShortPassword,
    PasswordsDiffer,
    /// Beside Windows, but no size chosen yet (Windows not read, or refused).
    NoWindowsSize,
}

/// How SherlockOS goes on the disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DiskMode {
    #[default]
    Erase,
    /// Beside Windows, shrunk to make room (ADR 0049).
    Beside,
}

/// The shortest password accepted.
pub const PASSWORD_MIN: usize = 6;

/// Everything chosen so far.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choices {
    pub language: Language,
    /// An id of `install_engine::plan::KEYBOARDS`.
    pub keyboard: String,
    pub timezone: String,
    pub disk: Option<Disk>,
    pub mode: DiskMode,
    /// SherlockOS's partition encrypted, its passphrase the account's password (ADR 0050).
    pub encrypt: bool,
    /// Beside Windows: its partition and the size it keeps.
    pub windows: Option<(std::path::PathBuf, u64)>,
    pub full_name: String,
    pub user: String,
    /// The user typed a user name of their own: it no longer follows the full name.
    pub user_edited: bool,
    pub password: String,
    pub confirm: String,
}

impl Default for Choices {
    fn default() -> Self {
        Self {
            language: Language::Fr,
            keyboard: "fr".to_owned(),
            timezone: "Europe/Paris".to_owned(),
            disk: None,
            mode: DiskMode::Erase,
            encrypt: false,
            windows: None,
            full_name: String::new(),
            user: String::new(),
            user_edited: false,
            password: String::new(),
            confirm: String::new(),
        }
    }
}

impl Choices {
    /// Whether `page` may be left forward. `minimum` is the smallest disk the system fits on.
    pub fn check(&self, page: Page, minimum: u64) -> Result<(), Problem> {
        match page {
            Page::Disk => match &self.disk {
                None => Err(Problem::NoDisk),
                Some(disk) if disk.bytes < minimum => Err(Problem::DiskTooSmall),
                Some(_) if self.mode == DiskMode::Beside && self.windows.is_none() => {
                    Err(Problem::NoWindowsSize)
                }
                Some(_) => Ok(()),
            },
            Page::Account => {
                if self.full_name.trim().is_empty() {
                    Err(Problem::NoFullName)
                } else if !valid_user(&self.user) {
                    Err(Problem::BadUser)
                } else if self.password.chars().count() < PASSWORD_MIN {
                    Err(Problem::ShortPassword)
                } else if self.password != self.confirm {
                    Err(Problem::PasswordsDiffer)
                } else {
                    Ok(())
                }
            }
            _ => Ok(()),
        }
    }

    /// Sets the full name; the user name follows it until the user types one.
    pub fn set_full_name(&mut self, name: String) {
        if !self.user_edited {
            self.user = user_from(&name);
        }
        self.full_name = name;
    }

    pub fn set_user(&mut self, user: String) {
        self.user_edited = !user.is_empty();
        self.user = user;
    }

    /// The plan for the engine, with the password already hashed.
    /// `grub_hash`: the same password for GRUB's superuser (lot S-19), when it could be made.
    pub fn plan(&self, password_hash: String, grub_hash: Option<String>) -> Option<Plan> {
        let disk = self.disk.as_ref()?;
        Some(Plan {
            version: install_engine::plan::PLAN_VERSION,
            target: Target {
                device: disk.path.clone(),
                layout: match self.mode {
                    DiskMode::Erase => Layout::Erase,
                    DiskMode::Beside => Layout::Beside {
                        shrink: self
                            .windows
                            .clone()
                            .map(|(partition, bytes)| Shrink { partition, bytes }),
                    },
                },
            },
            system: System {
                language: self.language,
                keyboard: self.keyboard.clone(),
                timezone: self.timezone.clone(),
                hostname: hostname(&self.user),
            },
            account: Account {
                user: self.user.clone(),
                full_name: self.full_name.trim().to_owned(),
                password_hash,
                grub_password_hash: grub_hash,
            },
            encryption: self.encrypt.then(|| Encryption {
                passphrase: self.password.clone(),
            }),
        })
    }
}

/// A user name from a full name: « Hélène Dupont-Marie » gives `helene`.
pub fn user_from(full_name: &str) -> String {
    let first = full_name.split_whitespace().next().unwrap_or_default();
    let mut user: String = first
        .chars()
        .filter_map(fold)
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-')
        .take(32)
        .collect();
    if user.starts_with(|c: char| !c.is_ascii_lowercase()) {
        user.insert(0, 'u');
        user.truncate(32);
    }
    user
}

/// A letter without its accent, in lower case.
fn fold(c: char) -> Option<char> {
    let lower = c.to_lowercase().next()?;
    Some(match lower {
        'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' => 'a',
        'ç' => 'c',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'ö' | 'õ' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ý' | 'ÿ' => 'y',
        other => other,
    })
}

fn valid_user(user: &str) -> bool {
    let mut chars = user.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
        && user.len() <= 32
}

/// The machine's name, from its user's: `alex-sherlockos`.
pub fn hostname(user: &str) -> String {
    let mut name: String = format!("{user}-sherlockos").replace('_', "-");
    name.truncate(63);
    name.trim_matches('-').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn disk(bytes: u64) -> Disk {
        Disk {
            path: PathBuf::from("/dev/nvme0n1"),
            model: "SSD".into(),
            bytes,
            removable: false,
            partitions: Vec::new(),
        }
    }

    #[test]
    fn the_network_page_is_skipped_by_cable_only() {
        assert_eq!(Page::Keyboard.next(Link::Wired), Some(Page::Disk));
        assert_eq!(Page::Keyboard.next(Link::Offline), Some(Page::Network));
        // On Wi-Fi the page stays, to change the network.
        assert_eq!(Page::Keyboard.next(Link::Wireless), Some(Page::Network));
        assert_eq!(Page::Disk.back(Link::Wired), Some(Page::Keyboard));
        assert_eq!(Page::Disk.back(Link::Offline), Some(Page::Network));
        assert_eq!(Page::Installing.back(Link::Offline), None);
        assert_eq!(Page::Welcome.back(Link::Offline), None);
        assert_eq!(Page::Done.next(Link::Offline), None);
    }

    #[test]
    fn the_link_comes_from_networkmanager() {
        assert_eq!(Link::from_manager(20, ""), Link::Offline);
        // Local only: no way out, offline for the installation.
        assert_eq!(Link::from_manager(50, "802-3-ethernet"), Link::Offline);
        assert_eq!(Link::from_manager(70, "802-3-ethernet"), Link::Wired);
        assert_eq!(Link::from_manager(60, "802-11-wireless"), Link::Wireless);
        assert_eq!(Link::from_manager(70, "gsm"), Link::Wired);
    }

    #[test]
    fn the_network_is_needed_only_once_required() {
        assert_eq!(leave_network(Link::Offline, false), Ok(()));
        assert_eq!(leave_network(Link::Offline, true), Err(Problem::NoNetwork));
        assert_eq!(leave_network(Link::Wireless, true), Ok(()));
        assert_eq!(leave_network(Link::Wired, true), Ok(()));
    }

    #[test]
    fn the_user_name_follows_the_full_name_until_typed() {
        let mut choices = Choices::default();
        choices.set_full_name("Hélène Dupont".into());
        assert_eq!(choices.user, "helene");
        choices.set_user("hd".into());
        choices.set_full_name("Hélène D.".into());
        assert_eq!(choices.user, "hd");
        assert_eq!(user_from("42 Zoé"), "u42");
        assert_eq!(user_from(""), "");
    }

    #[test]
    fn pages_check_their_fields() {
        let mut choices = Choices::default();
        let gib = 1 << 30;
        assert_eq!(choices.check(Page::Disk, 10 * gib), Err(Problem::NoDisk));
        choices.disk = Some(disk(8 * gib));
        assert_eq!(
            choices.check(Page::Disk, 10 * gib),
            Err(Problem::DiskTooSmall)
        );
        choices.disk = Some(disk(500 * gib));
        assert_eq!(choices.check(Page::Disk, 10 * gib), Ok(()));
        assert_eq!(choices.check(Page::Account, 0), Err(Problem::NoFullName));
        choices.set_full_name("Alex".into());
        choices.password = "abc".into();
        assert_eq!(choices.check(Page::Account, 0), Err(Problem::ShortPassword));
        choices.password = "abcdefgh".into();
        assert_eq!(
            choices.check(Page::Account, 0),
            Err(Problem::PasswordsDiffer)
        );
        choices.confirm = "abcdefgh".into();
        assert_eq!(choices.check(Page::Account, 0), Ok(()));
    }

    #[test]
    fn beside_windows_needs_a_size() {
        let mut choices = Choices {
            disk: Some(disk(500 << 30)),
            mode: DiskMode::Beside,
            ..Choices::default()
        };
        assert_eq!(
            choices.check(Page::Disk, 10 << 30),
            Err(Problem::NoWindowsSize)
        );
        choices.windows = Some((PathBuf::from("/dev/nvme0n1p3"), 300 << 30));
        assert_eq!(choices.check(Page::Disk, 10 << 30), Ok(()));
        choices.set_full_name("Alex".into());
        let hash = "$6$saltsalt$0123456789abcdefghijklmnopqrstuvwxyz".to_owned();
        let plan = choices.plan(hash, None).unwrap();
        let json = serde_json::to_string(&plan).unwrap();
        assert!(matches!(
            Plan::parse(&json).unwrap().target.layout,
            Layout::Beside { shrink: Some(Shrink { bytes, .. }) } if bytes == 300 << 30
        ));
    }

    #[test]
    fn the_plan_is_one_the_engine_accepts() {
        let mut choices = Choices {
            disk: Some(disk(500 << 30)),
            ..Choices::default()
        };
        choices.set_full_name("Alex Martin".into());
        let hash = "$6$saltsalt$0123456789abcdefghijklmnopqrstuvwxyz".to_owned();
        let plan = choices.plan(hash, None).unwrap();
        assert_eq!(plan.system.hostname, "alex-sherlockos");
        assert!(plan.encryption.is_none());
        let json = serde_json::to_string(&plan).unwrap();
        assert_eq!(Plan::parse(&json).unwrap(), plan);
    }
}
