//! The installer's steps and the choices made in them, without the toolkit: which page follows,
//! whether it may be left, and the plan they make for the engine (`install_engine::Plan`).

use install_engine::disks::Disk;
use install_engine::plan::{Account, Encryption, Language, Layout, Plan, Shrink, System, Target};
use sherlock_ui::modules::Module;

/// The pages, in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Page {
    Welcome,
    Keyboard,
    Network,
    /// The modules installed with the base (ADR 0060, lot S-30d).
    Modules,
    Disk,
    Account,
    Summary,
    Installing,
    Done,
}

impl Page {
    pub const ALL: [Page; 9] = [
        Page::Welcome,
        Page::Keyboard,
        Page::Network,
        Page::Modules,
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
            Some(Page::Modules)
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

/// The installation needs the network: false by default, as when the key carries the system's
/// image; the window asks the engine at its start (`system::network_required`, ADR 0055).
/// « Continuer sans réseau » then goes.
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
    /// The computer's name is not a host name (`valid_hostname`).
    BadHostname,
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

/// The keyboard proposed for a language: SherlockOS is in English by default, with the US layout;
/// French proposes AZERTY. The keyboard page still offers every layout.
pub fn keyboard_for(language: Language) -> &'static str {
    match language {
        Language::En => "us",
        Language::Fr => "fr",
    }
}

/// The shortest password accepted.
pub const PASSWORD_MIN: usize = 6;

/// Everything chosen so far.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choices {
    pub language: Language,
    /// An id of `install_engine::plan::KEYBOARDS`: the language's own until the user picks one.
    pub keyboard: String,
    /// The user picked a keyboard: it no longer follows the language.
    pub keyboard_edited: bool,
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
    /// The computer's name on the network, `/etc/hostname`.
    pub hostname: String,
    /// The user typed a name of their own: it no longer follows the full name.
    pub hostname_edited: bool,
    /// The machine's model, as its firmware says it (`system::machine_model`), for the name.
    pub model: String,
    /// The modules chosen (ADR 0060), options included, in the order of `Module::ALL`: Office
    /// by default, Gaming too on a machine with a dedicated card (`set_dedicated_card`).
    pub modules: Vec<Module>,
}

impl Default for Choices {
    fn default() -> Self {
        Self {
            language: Language::En,
            keyboard: keyboard_for(Language::En).to_owned(),
            keyboard_edited: false,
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
            hostname: computer_name("", ""),
            hostname_edited: false,
            model: String::new(),
            modules: vec![Module::Office],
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
                } else if !valid_hostname(&self.hostname) {
                    Err(Problem::BadHostname)
                } else {
                    Ok(())
                }
            }
            _ => Ok(()),
        }
    }

    /// Sets the full name; the user name and the computer's name follow it until typed.
    pub fn set_full_name(&mut self, name: String) {
        if !self.user_edited {
            self.user = user_from(&name);
        }
        if !self.hostname_edited {
            self.hostname = computer_name(&name, &self.model);
        }
        self.full_name = name;
    }

    /// The machine's model, read once the window is up: the computer's name follows it.
    pub fn set_model(&mut self, model: String) {
        self.model = model;
        if !self.hostname_edited {
            self.hostname = computer_name(&self.full_name, &self.model);
        }
    }

    /// The computer's name as typed, in lower case (a host name has no capitals); an empty
    /// field gives the proposed name back.
    pub fn set_hostname(&mut self, name: String) {
        self.hostname_edited = !name.is_empty();
        self.hostname = match name.is_empty() {
            true => computer_name(&self.full_name, &self.model),
            false => name.to_lowercase(),
        };
    }

    /// Checks or unchecks a module. An option checks its module; a module unchecked takes its
    /// options with it.
    pub fn toggle_module(&mut self, module: Module) {
        if self.modules.contains(&module) {
            self.modules
                .retain(|m| *m != module && m.parent() != Some(module));
        } else {
            self.modules.push(module);
            if let Some(parent) = module.parent().filter(|p| !self.modules.contains(p)) {
                self.modules.push(parent);
            }
        }
        self.modules.sort();
    }

    /// The machine has a dedicated graphics card: Gaming is checked (ADR 0060), once, before the
    /// page is shown.
    pub fn set_dedicated_card(&mut self, dedicated: bool) {
        if dedicated && !self.modules.contains(&Module::Gaming) {
            self.toggle_module(Module::Gaming);
        }
    }

    /// The ids of the modules chosen, and of their options, as the plan names them.
    pub fn module_ids(&self) -> (Vec<String>, Vec<String>) {
        let ids = |options: bool| {
            self.modules
                .iter()
                .filter(|m| m.parent().is_some() == options)
                .map(|m| m.id().to_owned())
                .collect()
        };
        (ids(false), ids(true))
    }

    pub fn set_user(&mut self, user: String) {
        self.user_edited = !user.is_empty();
        self.user = user;
    }

    /// The plan for the engine, with the password already hashed.
    /// `grub_hash`: the same password for GRUB's superuser (lot S-19), when it could be made.
    /// `network`: the system comes from the network, and the modules with it; from the key's
    /// image, the plan names none (the engine would refuse them).
    pub fn plan(
        &self,
        password_hash: String,
        grub_hash: Option<String>,
        network: bool,
    ) -> Option<Plan> {
        let disk = self.disk.as_ref()?;
        let (modules, options) = match network {
            true => self.module_ids(),
            false => (Vec::new(), Vec::new()),
        };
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
                hostname: self.hostname.clone(),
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
            modules,
            options,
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

/// The longest piece of the model kept in the computer's name.
const MODEL_MAX: usize = 24;

/// The computer's name proposed, as macOS does: the first name and the model,
/// `alex-rog-strix-g17`; `alex-sherlockos` without a model; `sherlockos` without a name.
pub fn computer_name(full_name: &str, model: &str) -> String {
    let first = slug(full_name.split_whitespace().next().unwrap_or_default());
    // Each word once: firmwares repeat the product (« G713IM_G713IM »).
    let mut words: Vec<&str> = Vec::new();
    let model = slug(model);
    for word in model.split('-') {
        if !words.contains(&word) {
            words.push(word);
        }
    }
    let mut model = words.join("-");
    // Cut at a dash, never in a word.
    while model.len() > MODEL_MAX {
        match model.rfind('-') {
            Some(at) => model.truncate(at),
            None => model.truncate(MODEL_MAX),
        }
    }
    let name = match (first.is_empty(), model.is_empty()) {
        (true, _) => String::from("sherlockos"),
        (false, true) => format!("{first}-sherlockos"),
        (false, false) => format!("{first}-{model}"),
    };
    let mut name = name;
    name.truncate(63);
    name.trim_end_matches('-').to_owned()
}

/// Lower case letters without accents and digits, anything else one dash.
fn slug(text: &str) -> String {
    let mut slug = String::new();
    for c in text.chars().filter_map(fold) {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            slug.push(c);
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    slug.trim_matches('-').to_owned()
}

/// A host name, as the engine takes it: lower case letters, digits and dashes, 1 to 63, no
/// dash at either end.
pub fn valid_hostname(name: &str) -> bool {
    (1..=63).contains(&name.len())
        && !name.starts_with('-')
        && !name.ends_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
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
        assert_eq!(Page::Keyboard.next(Link::Wired), Some(Page::Modules));
        assert_eq!(Page::Keyboard.next(Link::Offline), Some(Page::Network));
        // On Wi-Fi the page stays, to change the network.
        assert_eq!(Page::Keyboard.next(Link::Wireless), Some(Page::Network));
        assert_eq!(Page::Modules.back(Link::Wired), Some(Page::Keyboard));
        assert_eq!(Page::Modules.back(Link::Offline), Some(Page::Network));
        assert_eq!(Page::Disk.back(Link::Offline), Some(Page::Modules));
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

    /// English and the US layout by default, as every system; French proposes AZERTY.
    #[test]
    fn english_and_the_us_keyboard_by_default() {
        let choices = Choices::default();
        assert_eq!(choices.language, Language::En);
        assert_eq!(choices.keyboard, "us");
        assert!(!choices.keyboard_edited);
        assert_eq!(keyboard_for(Language::Fr), "fr");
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
    fn the_computers_name_is_proposed_then_checked() {
        let mut choices = Choices::default();
        assert_eq!(choices.hostname, "sherlockos");
        choices.set_model("ROG Strix G713IM_G713IM".into());
        assert_eq!(choices.hostname, "sherlockos");
        choices.set_full_name("Zoé Martin".into());
        assert_eq!(choices.hostname, "zoe-rog-strix-g713im");
        assert_eq!(computer_name("Alex", ""), "alex-sherlockos");
        assert_eq!(computer_name("Alex", "  "), "alex-sherlockos");
        assert_eq!(computer_name("", "ThinkPad"), "sherlockos");
        // Typed, it no longer follows; emptied, the proposal comes back.
        choices.set_hostname("Mon PC".into());
        assert_eq!(choices.hostname, "mon pc");
        choices.set_full_name("Alex".into());
        assert_eq!(choices.hostname, "mon pc");
        choices.password = "abcdefgh".into();
        choices.confirm = "abcdefgh".into();
        assert_eq!(choices.check(Page::Account, 0), Err(Problem::BadHostname));
        for bad in ["", "-pc", "pc-", "pc_1", "pc.local", &"a".repeat(64)] {
            assert!(!valid_hostname(bad), "{bad}");
        }
        assert!(valid_hostname("pc-de-zoe-2") && valid_hostname(&"a".repeat(63)));
        choices.set_hostname(String::new());
        assert_eq!(choices.hostname, "alex-rog-strix-g713im");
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
        let plan = choices.plan(hash, None, false).unwrap();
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
        let plan = choices.plan(hash, None, false).unwrap();
        assert_eq!(plan.system.hostname, "alex-sherlockos");
        assert!(plan.modules.is_empty(), "from the key's image, no module");

        assert!(plan.encryption.is_none());
        let json = serde_json::to_string(&plan).unwrap();
        assert_eq!(Plan::parse(&json).unwrap(), plan);
        // The computer's name typed is the one the engine writes.
        choices.set_hostname("Bureau-2".into());
        let hash = "$6$saltsalt$0123456789abcdefghijklmnopqrstuvwxyz".to_owned();
        let renamed = choices.plan(hash.clone(), None, false).unwrap();
        assert_eq!(renamed.system.hostname, "bureau-2");
        // From the network, the modules chosen: Office by default, Gaming with a dedicated card,
        // WPS Office with its module.
        choices.set_dedicated_card(true);
        choices.toggle_module(Module::OfficeWps);
        let network = choices.plan(hash, None, true).unwrap();
        assert_eq!(network.modules, ["office", "gaming"]);
        assert_eq!(network.options, ["office-wps"]);
        let json = serde_json::to_string(&network).unwrap();
        assert_eq!(Plan::parse(&json).unwrap(), network);
    }

    /// Lot S-30d: the defaults of ADR 0060, an option and its module.
    #[test]
    fn the_modules_have_their_defaults_and_an_option_its_module() {
        let mut choices = Choices::default();
        assert_eq!(choices.modules, [Module::Office]);
        choices.set_dedicated_card(false);
        assert_eq!(choices.modules, [Module::Office]);
        choices.toggle_module(Module::Office);
        assert!(choices.modules.is_empty(), "the base alone");
        choices.toggle_module(Module::OfficeWps);
        assert_eq!(choices.modules, [Module::Office, Module::OfficeWps]);
        choices.toggle_module(Module::Office);
        assert!(choices.modules.is_empty(), "WPS Office goes with Office");
        choices.toggle_module(Module::Creation);
        choices.set_dedicated_card(true);
        assert_eq!(choices.modules, [Module::Gaming, Module::Creation]);
        assert_eq!(
            choices.module_ids(),
            (vec!["gaming".to_owned(), "creation".to_owned()], Vec::new())
        );
    }
}
