//! The « Utilisateurs » page's view of the accounts (lot D-26r), through AccountsService on the
//! system bus: the accounts listed with their full name, username, kind and picture; an account
//! added, renamed, given a picture or a password, made an administrator or a standard account
//! (lot D-26u), removed with or without its home folder. Every
//! change of another account goes through polkit, which AccountsService asks (an administrator's
//! password); the user's own name and picture need none. The user's own password goes through
//! `passwd`, which asks the current one, as GNOME does: AccountsService would want an
//! administrator. A password given to AccountsService is hashed first (`openssl passwd -6`, as the
//! installer does), on its standard input only. Every call runs in a task, off the interface
//! thread; the list is read again as the page opens and after each change.

use std::collections::HashMap;
use std::ffi::OsString;
use std::future::Future;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use iced::Task;
use iced::futures::StreamExt;
use iced::widget::image::Handle;
use sherlock_ui::control_room::{self as cr, texts as t};
use system_services::Problem;
use system_services::secret::Secret;
use zbus::Connection;
use zbus::proxy::{CacheProperties, MethodFlags};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

const SERVICE: &str = "org.freedesktop.Accounts";
const PATH: &str = "/org/freedesktop/Accounts";
const ACCOUNTS: &str = "org.freedesktop.Accounts";
const USER: &str = "org.freedesktop.Accounts.User";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const FILE_CHOOSER: &str = "org.freedesktop.portal.FileChooser";
const REQUEST: &str = "org.freedesktop.portal.Request";

/// Most accounts read.
pub const MAX_ACCOUNTS: usize = 64;
/// The side of the picture given to AccountsService, which refuses a file over 1 MiB.
pub const PICTURE_SIDE: u32 = 256;
/// The side a picture is read at for the page: sharp at scale 2.
const SHOWN_SIDE: u32 = 2 * cr::AVATAR_SIZE as u32;
/// The largest picture file read: a `~/.face` may be anything.
const PICTURE_MAX_BYTES: u64 = 8 << 20;
/// Longest wait for `passwd` and `openssl`, which never wait for the user.
const PROGRAM_TIMEOUT: Duration = Duration::from_secs(30);

/// An account, as AccountsService gives it; its system accounts are left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// Its object on the bus.
    pub path: String,
    pub uid: u64,
    pub login: String,
    /// The full name, empty when none was given.
    pub name: String,
    pub admin: bool,
    pub icon: Option<PathBuf>,
}

impl Account {
    /// The name shown: the full name, the username without one.
    pub fn shown(&self) -> &str {
        match self.name.is_empty() {
            true => &self.login,
            false => &self.name,
        }
    }
}

/// The accounts read, and the picture of those that have one.
#[derive(Debug, Clone, Default)]
pub struct Read {
    pub accounts: Vec<Account>,
    pub pictures: HashMap<String, Handle>,
}

/// What went wrong with a change, said under it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// polkit, or the user at its question, said no.
    Refused,
    WrongPassword,
    /// `passwd` did not take the new password: too short, too simple.
    Rejected,
    /// The username is taken.
    Taken,
    /// The picture chosen could not be read.
    Picture,
    Failed,
}

impl Failure {
    pub fn text(self) -> &'static str {
        match self {
            Self::Refused => t::USERS_REFUSED.get(),
            Self::WrongPassword => t::WRONG_PASSWORD.get(),
            Self::Rejected => t::PASSWORD_REJECTED.get(),
            Self::Taken => t::LOGIN_TAKEN.get(),
            Self::Picture => t::PICTURE_FAILED.get(),
            Self::Failed => t::USERS_FAILED.get(),
        }
    }
}

impl From<zbus::Error> for Failure {
    fn from(error: zbus::Error) -> Self {
        if let zbus::Error::MethodError(name, _, _) = &error
            && name.as_str() == "org.freedesktop.Accounts.Error.UserExists"
        {
            return Self::Taken;
        }
        tracing::warn!(%error, "AccountsService");
        match Problem::from(error) {
            Problem::Refused(_) => Self::Refused,
            _ => Self::Failed,
        }
    }
}

/// Where a change was asked: an account (its path), or the form of a new one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Account(String),
    New,
}

/// A form open on the page; one at a time.
#[derive(Debug, Clone, Default)]
pub enum Form {
    #[default]
    None,
    Name {
        path: String,
        text: String,
    },
    /// `own`: the user's own password, the current one asked.
    Password {
        path: String,
        own: bool,
        current: Secret,
        new: Secret,
        again: Secret,
    },
    Add(NewAccount),
    Remove {
        path: String,
    },
    /// The user's own account made standard, asked first: only another administrator can give
    /// the rights back.
    Demote {
        path: String,
    },
}

#[derive(Debug, Clone, Default)]
pub struct NewAccount {
    pub name: String,
    pub login: String,
    /// The username was typed: it no longer follows the full name.
    pub login_typed: bool,
    pub password: Secret,
    pub again: Secret,
    pub admin: bool,
}

/// What makes a form not ready yet, said under it; `None` when it can be sent (its fields may
/// still be empty: its button then waits).
pub fn form_problem(form: &Form, accounts: &[Account]) -> Option<&'static str> {
    match form {
        Form::Name { text, .. } if !name_ok(text) => Some(t::FULL_NAME_INVALID.get()),
        Form::Password { new, again, .. } if !again.is_empty() && new != again => {
            Some(t::PASSWORDS_DIFFER.get())
        }
        Form::Add(new) => {
            if !name_ok(&new.name) {
                Some(t::FULL_NAME_INVALID.get())
            } else if !new.login.is_empty() && !login_ok(&new.login) {
                Some(t::LOGIN_INVALID.get())
            } else if accounts.iter().any(|a| a.login == new.login) {
                Some(t::LOGIN_TAKEN.get())
            } else if !new.again.is_empty() && new.password != new.again {
                Some(t::PASSWORDS_DIFFER.get())
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Whether the form can be sent: every field given, and nothing wrong.
pub fn form_ready(form: &Form, accounts: &[Account]) -> bool {
    let filled = match form {
        Form::None | Form::Remove { .. } => return false,
        Form::Name { .. } | Form::Demote { .. } => true,
        Form::Password {
            own, current, new, ..
        } => !new.is_empty() && (!*own || !current.is_empty()),
        Form::Add(new) => !new.name.trim().is_empty() && login_ok(&new.login),
    };
    let again = match form {
        Form::Password { new, again, .. } => new == again,
        Form::Add(new) => !new.password.is_empty() && new.password == new.again,
        _ => true,
    };
    filled && again && form_problem(form, accounts).is_none()
}

/// A full name `/etc/passwd` holds: no field separator, no comma (GECOS), no line break.
pub fn name_ok(name: &str) -> bool {
    !name.contains([':', ',', '\n'])
}

/// A username as useradd takes it by default: a lowercase letter or `_` first, then lowercase
/// letters, digits, `-` and `_`, `LOGIN_MAX` at most.
pub fn login_ok(login: &str) -> bool {
    let mut chars = login.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c == '_')
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
        && login.len() <= cr::LOGIN_MAX
}

/// The username a full name suggests: its first word, without case nor accents, only what a
/// username may hold. « Élodie Martin » gives « elodie ».
pub fn suggested_login(name: &str) -> String {
    let first = name.split_whitespace().next().unwrap_or_default();
    let folded = crate::search::fold(first);
    let kept: String = folded
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-' || *c == '_')
        .skip_while(|c| !c.is_ascii_lowercase())
        .take(cr::LOGIN_MAX)
        .collect();
    kept
}

#[derive(Debug, Clone)]
pub enum Msg {
    /// Read again: the page opens, or a change was made.
    Tick,
    Read(Result<Box<Read>, Problem>),
    EditName(String),
    EditPassword(String),
    StartAdd,
    AskRemove(String),
    Cancel,
    /// A field of the open form.
    Name(String),
    Login(String),
    Current(String),
    New(String),
    Again(String),
    Admin(bool),
    /// The account at `path` made an administrator, or a standard account.
    SetAdmin {
        path: String,
        admin: bool,
    },
    Submit,
    Remove {
        path: String,
        keep_home: bool,
    },
    ChoosePicture(String),
    RemovePicture(String),
    /// A change ended.
    Done(Target, Result<(), Failure>),
}

/// The programs and the bus the page goes through: the system's, or the tests'.
#[derive(Debug, Clone)]
pub struct Setup {
    pub passwd: OsString,
    pub openssl: OsString,
    /// A private bus instead of the system bus and the session bus (the tests').
    pub bus: Option<String>,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            passwd: OsString::from("passwd"),
            openssl: OsString::from("openssl"),
            bus: None,
        }
    }
}

/// The page's state.
#[derive(Debug)]
pub struct Users {
    pub setup: Setup,
    /// The user running Control Room.
    pub me: Option<u64>,
    /// Nothing read yet, the accounts, or why AccountsService does not answer.
    pub read: Option<Result<Read, Problem>>,
    pub form: Form,
    /// A change on its way.
    pub busy: Option<Target>,
    /// What the last change came to, said under its place until the next one.
    pub outcome: Option<(Target, Result<(), Failure>)>,
    /// That change was a password, and it was made.
    pub password_changed: bool,
}

impl Default for Users {
    fn default() -> Self {
        Self {
            setup: Setup::default(),
            me: me(),
            read: None,
            form: Form::None,
            busy: None,
            outcome: None,
            password_changed: false,
        }
    }
}

/// The uid of this process: the owner of its `/proc/self`.
fn me() -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata("/proc/self")
        .ok()
        .map(|m| u64::from(m.uid()))
}

impl Users {
    /// The accounts read, none before.
    pub fn accounts(&self) -> &[Account] {
        match &self.read {
            Some(Ok(read)) => &read.accounts,
            _ => &[],
        }
    }

    pub fn account(&self, path: &str) -> Option<&Account> {
        self.accounts().iter().find(|a| a.path == path)
    }

    /// Why `account` cannot be removed: it is the user's own, or the last administrator.
    pub fn cannot_remove(&self, account: &Account) -> Option<&'static str> {
        let admins = self.accounts().iter().filter(|a| a.admin).count();
        if Some(account.uid) == self.me {
            Some(t::CANNOT_REMOVE_SELF.get())
        } else if account.admin && admins <= 1 {
            Some(t::CANNOT_REMOVE_LAST_ADMIN.get())
        } else {
            None
        }
    }

    /// Why `account` cannot be made a standard account: it is the last administrator.
    pub fn cannot_demote(&self, account: &Account) -> Option<&'static str> {
        let admins = self.accounts().iter().filter(|a| a.admin).count();
        match (account.admin && admins <= 1, Some(account.uid) == self.me) {
            (false, _) => None,
            (true, true) => Some(t::LAST_ADMIN_SELF.get()),
            (true, false) => Some(t::CANNOT_REMOVE_LAST_ADMIN.get()),
        }
    }

    pub fn update(&mut self, message: Msg) -> Task<Msg> {
        match message {
            Msg::Tick => return read(self.setup.clone()),
            Msg::Read(read) => self.read = Some(read.map(|r| *r)),
            Msg::EditName(path) => {
                let text = self.account(&path).map(|a| a.name.clone());
                self.open(Form::Name {
                    path,
                    text: text.unwrap_or_default(),
                });
            }
            Msg::EditPassword(path) => {
                let own = self.account(&path).is_some_and(|a| Some(a.uid) == self.me);
                self.open(Form::Password {
                    path,
                    own,
                    current: Secret::default(),
                    new: Secret::default(),
                    again: Secret::default(),
                });
            }
            Msg::StartAdd => self.open(Form::Add(NewAccount::default())),
            Msg::AskRemove(path) => {
                let removable = self
                    .account(&path)
                    .is_some_and(|a| self.cannot_remove(a).is_none());
                if removable {
                    self.open(Form::Remove { path });
                }
            }
            Msg::Cancel => self.form = Form::None,
            Msg::Name(text) => {
                let text: String = text.chars().take(cr::FULL_NAME_MAX).collect();
                match &mut self.form {
                    Form::Name { text: shown, .. } => *shown = text,
                    Form::Add(new) => {
                        if !new.login_typed {
                            new.login = suggested_login(&text);
                        }
                        new.name = text;
                    }
                    _ => {}
                }
            }
            Msg::Login(login) => {
                if let Form::Add(new) = &mut self.form {
                    new.login = login.chars().take(cr::LOGIN_MAX).collect();
                    new.login_typed = !new.login.is_empty();
                }
            }
            Msg::Current(text) => {
                if let Form::Password { current, .. } = &mut self.form {
                    *current = Secret::new(text);
                }
            }
            Msg::New(text) => match &mut self.form {
                Form::Password { new, .. } => *new = Secret::new(text),
                Form::Add(account) => account.password = Secret::new(text),
                _ => {}
            },
            Msg::Again(text) => match &mut self.form {
                Form::Password { again, .. } => *again = Secret::new(text),
                Form::Add(account) => account.again = Secret::new(text),
                _ => {}
            },
            Msg::Admin(on) => {
                if let Form::Add(new) = &mut self.form {
                    new.admin = on;
                }
            }
            Msg::SetAdmin { path, admin } => {
                let Some(account) = self.account(&path) else {
                    return Task::none();
                };
                // The page never offers it; checked again on what was read last.
                if self.busy.is_some()
                    || account.admin == admin
                    || (!admin && self.cannot_demote(account).is_some())
                {
                    return Task::none();
                }
                if !admin && Some(account.uid) == self.me {
                    self.open(Form::Demote { path });
                    return Task::none();
                }
                return self.set_admin(path, admin);
            }
            Msg::Submit => return self.submit(),
            Msg::Remove { path, keep_home } => {
                let Some(account) = self.account(&path) else {
                    return Task::none();
                };
                // The page never offers it; checked again on what was read last.
                if self.busy.is_some() || self.cannot_remove(account).is_some() {
                    return Task::none();
                }
                let (uid, address) = (account.uid, self.setup.bus.clone());
                return self.run(Target::Account(path), async move {
                    remove(&action_bus(address.as_deref()).await?, uid, !keep_home).await
                });
            }
            Msg::ChoosePicture(path) => {
                if self.busy.is_some() {
                    return Task::none();
                }
                let target = Target::Account(path.clone());
                return self.run(target, choose_picture(self.setup.bus.clone(), path));
            }
            Msg::RemovePicture(path) => {
                if self.busy.is_some() {
                    return Task::none();
                }
                let address = self.setup.bus.clone();
                return self.run(Target::Account(path.clone()), async move {
                    let bus = action_bus(address.as_deref()).await?;
                    set_picture(&bus, &path, Path::new("")).await
                });
            }
            Msg::Done(target, result) => {
                self.busy = None;
                let done = result.is_ok();
                let removed = matches!(self.form, Form::Remove { .. });
                self.password_changed = done && matches!(self.form, Form::Password { .. });
                if done || removed {
                    self.form = Form::None;
                }
                self.outcome = Some((target, result));
                return read(self.setup.clone());
            }
        }
        Task::none()
    }

    fn open(&mut self, form: Form) {
        if self.busy.is_none() {
            self.form = form;
            self.outcome = None;
        }
    }

    /// Sends the open form.
    fn submit(&mut self) -> Task<Msg> {
        if self.busy.is_some() || !form_ready(&self.form, self.accounts()) {
            return Task::none();
        }
        let setup = self.setup.clone();
        match self.form.clone() {
            Form::Name { path, text } => {
                let target = Target::Account(path.clone());
                self.run(target, async move {
                    let bus = action_bus(setup.bus.as_deref()).await?;
                    set_name(&bus, &path, text.trim()).await
                })
            }
            Form::Password {
                path,
                own: true,
                current,
                new,
                ..
            } => self.run(Target::Account(path), async move {
                change_own_password(&setup.passwd, &current, &new)
            }),
            Form::Password { path, new, .. } => {
                let target = Target::Account(path.clone());
                self.run(target, async move {
                    let hash = hash(&setup.openssl, &new)?;
                    let bus = action_bus(setup.bus.as_deref()).await?;
                    set_password(&bus, &path, &hash).await
                })
            }
            Form::Add(new) => self.run(Target::New, async move {
                let hash = hash(&setup.openssl, &new.password)?;
                let bus = action_bus(setup.bus.as_deref()).await?;
                add(&bus, &new.login, new.name.trim(), new.admin, &hash).await
            }),
            Form::Demote { path } => {
                let demotable = self
                    .account(&path)
                    .is_some_and(|a| a.admin && self.cannot_demote(a).is_none());
                match demotable {
                    true => self.set_admin(path, false),
                    false => Task::none(),
                }
            }
            Form::None | Form::Remove { .. } => Task::none(),
        }
    }

    /// Makes the account at `path` an administrator, or a standard account.
    fn set_admin(&mut self, path: String, admin: bool) -> Task<Msg> {
        let address = self.setup.bus.clone();
        self.run(Target::Account(path.clone()), async move {
            let bus = action_bus(address.as_deref()).await?;
            set_account_type(&bus, &path, admin).await
        })
    }

    /// Runs a change of `target`; the page waits for it.
    fn run(
        &mut self,
        target: Target,
        change: impl Future<Output = Result<(), Failure>> + Send + 'static,
    ) -> Task<Msg> {
        self.busy = Some(target.clone());
        self.outcome = None;
        self.password_changed = false;
        Task::perform(change, move |done| Msg::Done(target.clone(), done))
    }
}

/// Reads the accounts and their pictures, off the interface thread.
pub fn read(setup: Setup) -> Task<Msg> {
    Task::perform(read_all(setup), Msg::Read)
}

async fn read_all(setup: Setup) -> Result<Box<Read>, Problem> {
    let bus = match &setup.bus {
        Some(address) => private(address, system_services::bus::READ_TIMEOUT).await,
        None => system_services::bus::system().await,
    }?;
    let accounts = accounts(&bus).await?;
    let pictures = accounts
        .iter()
        .filter_map(|a| {
            let picture = shown_picture(a.icon.as_deref()?)?;
            Some((a.path.clone(), picture))
        })
        .collect();
    Ok(Box::new(Read { accounts, pictures }))
}

/// A connection to the tests' private bus.
async fn private(address: &str, timeout: Duration) -> system_services::Result<Connection> {
    Ok(zbus::connection::Builder::address(address)?
        .method_timeout(timeout)
        .build()
        .await?)
}

/// The bus of actions, with time for polkit to ask.
async fn action_bus(address: Option<&str>) -> Result<Connection, Failure> {
    let bus = match address {
        Some(address) => private(address, system_services::bus::ACTION_TIMEOUT).await,
        None => system_services::bus::system_for_actions().await,
    };
    bus.map_err(|problem| {
        tracing::warn!(%problem, "system bus");
        Failure::Failed
    })
}

/// The session bus, where the desktop's portal is; no time limit: the user chooses a file.
async fn portal_bus(address: Option<&str>) -> Result<Connection, Failure> {
    let bus = match address {
        Some(address) => zbus::connection::Builder::address(address)?.build().await,
        None => Connection::session().await,
    };
    Ok(bus?)
}

/// The accounts AccountsService lists, its system accounts left out, by uid.
pub async fn accounts(bus: &Connection) -> system_services::Result<Vec<Account>> {
    let reply = bus
        .call_method(Some(SERVICE), PATH, Some(ACCOUNTS), "ListCachedUsers", &())
        .await?;
    let paths: Vec<OwnedObjectPath> = reply.body().deserialize()?;
    let mut accounts = Vec::new();
    for path in paths.iter().take(MAX_ACCOUNTS) {
        let reply = bus
            .call_method(
                Some(SERVICE),
                path.as_str(),
                Some(PROPERTIES),
                "GetAll",
                &(USER,),
            )
            .await?;
        let properties: HashMap<String, OwnedValue> = reply.body().deserialize()?;
        if property(&properties, "SystemAccount").unwrap_or(false) {
            continue;
        }
        let (Some(uid), Some(login)) = (
            property::<u64>(&properties, "Uid"),
            property::<String>(&properties, "UserName"),
        ) else {
            continue;
        };
        let name: String = property(&properties, "RealName").unwrap_or_default();
        let icon: String = property(&properties, "IconFile").unwrap_or_default();
        accounts.push(Account {
            path: path.to_string(),
            uid,
            login,
            name: system_services::names::shown(&name),
            admin: property::<i32>(&properties, "AccountType") == Some(1),
            icon: (!icon.is_empty()).then(|| PathBuf::from(icon)),
        });
    }
    accounts.sort_by_key(|a| a.uid);
    Ok(accounts)
}

fn property<T: TryFrom<OwnedValue>>(
    properties: &HashMap<String, OwnedValue>,
    name: &str,
) -> Option<T> {
    properties
        .get(name)
        .and_then(|v| v.try_clone().ok())
        .and_then(|v| T::try_from(v).ok())
}

async fn proxy<'a>(
    bus: &Connection,
    path: &'a str,
    interface: &'a str,
) -> zbus::Result<zbus::Proxy<'a>> {
    zbus::proxy::Builder::new(bus)
        .destination(SERVICE)?
        .path(path)?
        .interface(interface)?
        .cache_properties(CacheProperties::No)
        .build()
        .await
}

/// Sets the full name of the account at `path`.
pub async fn set_name(bus: &Connection, path: &str, name: &str) -> Result<(), Failure> {
    let user = proxy(bus, path, USER).await?;
    user.call_with_flags::<_, _, ()>(
        "SetRealName",
        MethodFlags::AllowInteractiveAuth.into(),
        &(name,),
    )
    .await?;
    Ok(())
}

/// Sets the password of the account at `path`, given hashed by crypt(5).
pub async fn set_password(bus: &Connection, path: &str, hash: &str) -> Result<(), Failure> {
    let user = proxy(bus, path, USER).await?;
    let body = (hash, "");
    user.call_with_flags::<_, _, ()>(
        "SetPassword",
        MethodFlags::AllowInteractiveAuth.into(),
        &body,
    )
    .await?;
    Ok(())
}

/// Makes the account at `path` an administrator (type 1, the `wheel` group) or a standard
/// account (type 0).
pub async fn set_account_type(bus: &Connection, path: &str, admin: bool) -> Result<(), Failure> {
    let user = proxy(bus, path, USER).await?;
    user.call_with_flags::<_, _, ()>(
        "SetAccountType",
        MethodFlags::AllowInteractiveAuth.into(),
        &(i32::from(admin),),
    )
    .await?;
    Ok(())
}

/// Gives the account at `path` the picture `file`, which AccountsService copies; an empty path
/// takes its picture away.
pub async fn set_picture(bus: &Connection, path: &str, file: &Path) -> Result<(), Failure> {
    let file = file.to_str().ok_or(Failure::Picture)?;
    let user = proxy(bus, path, USER).await?;
    user.call_with_flags::<_, _, ()>(
        "SetIconFile",
        MethodFlags::AllowInteractiveAuth.into(),
        &(file,),
    )
    .await?;
    Ok(())
}

/// Adds the account `login`, an administrator when `admin`, with the password `hash`.
pub async fn add(
    bus: &Connection,
    login: &str,
    name: &str,
    admin: bool,
    hash: &str,
) -> Result<(), Failure> {
    let body = (login, name, i32::from(admin));
    let created: OwnedObjectPath = proxy(bus, PATH, ACCOUNTS)
        .await?
        .call_with_flags(
            "CreateUser",
            MethodFlags::AllowInteractiveAuth.into(),
            &body,
        )
        .await?
        .ok_or(Failure::Failed)?;
    set_password(bus, created.as_str(), hash).await
}

/// Removes the account `uid`, its home folder too when `files`.
pub async fn remove(bus: &Connection, uid: u64, files: bool) -> Result<(), Failure> {
    let uid = i64::try_from(uid).map_err(|_| Failure::Failed)?;
    let accounts = proxy(bus, PATH, ACCOUNTS).await?;
    accounts
        .call_with_flags::<_, _, ()>(
            "DeleteUser",
            MethodFlags::AllowInteractiveAuth.into(),
            &(uid, files),
        )
        .await?;
    Ok(())
}

/// Asks the portal for a picture, then gives it to the account at `path`; nothing when the user
/// cancels.
async fn choose_picture(address: Option<String>, path: String) -> Result<(), Failure> {
    let portal = portal_bus(address.as_deref()).await?;
    let title = t::PICTURE_TITLE.get();
    let Some(chosen) = choose_image(&portal, title, t::IMAGES.get()).await? else {
        return Ok(());
    };
    let file = prepared_picture(&chosen)?;
    let bus = action_bus(address.as_deref()).await?;
    set_picture(&bus, &path, &file.0).await
}

/// A picture file read for the page, square, `SHOWN_SIDE` wide; `None` when it cannot be read.
fn shown_picture(path: &Path) -> Option<Handle> {
    let mut picture = square_picture(path, SHOWN_SIDE).ok()?;
    round(&mut picture);
    let (width, height) = picture.dimensions();
    Some(Handle::from_rgba(width, height, picture.into_raw()))
}

/// Makes the corners of a square picture transparent, a disc left, its edge smoothed over a
/// pixel: every renderer draws it round, whatever its own clipping.
fn round(picture: &mut image::RgbaImage) {
    let radius = picture.width() as f32 / 2.0;
    for (x, y, pixel) in picture.enumerate_pixels_mut() {
        let (dx, dy) = (x as f32 + 0.5 - radius, y as f32 + 0.5 - radius);
        let inside = (radius - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
        pixel[3] = (f32::from(pixel[3]) * inside).round() as u8;
    }
}

/// The image at `path`, cropped square around its middle and brought to `side`.
fn square_picture(path: &Path, side: u32) -> Result<image::RgbaImage, Failure> {
    let size = std::fs::metadata(path).map_err(|_| Failure::Picture)?.len();
    if size > PICTURE_MAX_BYTES {
        return Err(Failure::Picture);
    }
    let picture = image::ImageReader::open(path)
        .and_then(|r| r.with_guessed_format())
        .map_err(|_| Failure::Picture)?
        .decode()
        .map_err(|_| Failure::Picture)?;
    let square = picture.resize_to_fill(side, side, image::imageops::FilterType::CatmullRom);
    Ok(square.to_rgba8())
}

/// A file removed when dropped.
pub struct Scratch(pub PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// The picture chosen, square, `PICTURE_SIDE` wide, as PNG in the user's runtime folder, for
/// AccountsService to copy: a photo straight from a camera is over its 1 MiB.
pub fn prepared_picture(chosen: &Path) -> Result<Scratch, Failure> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let picture = square_picture(chosen, PICTURE_SIDE)?;
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let file = Scratch(dir.join(format!(
        "control-room-picture-{}-{n}.png",
        std::process::id()
    )));
    picture
        .save_with_format(&file.0, image::ImageFormat::Png)
        .map_err(|error| {
            tracing::warn!(%error, "the picture could not be written");
            Failure::Failed
        })?;
    Ok(file)
}

/// Asks the desktop's file chooser (xdg-desktop-portal) for a PNG or JPEG image; `None` when the
/// user cancels.
pub async fn choose_image(
    bus: &Connection,
    title: &str,
    filter: &str,
) -> Result<Option<PathBuf>, Failure> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let token = format!(
        "control_room_{}_{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    // The request's object, known before the call: its answer is listened to first.
    let sender = bus
        .unique_name()
        .map(|n| n.trim_start_matches(':').replace('.', "_"))
        .ok_or(Failure::Failed)?;
    let request = format!("{PORTAL_PATH}/request/{sender}/{token}");
    let rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface(REQUEST)?
        .member("Response")?
        .path(request.as_str())?
        .build();
    let mut answers = zbus::MessageStream::for_match_rule(rule, bus, Some(1)).await?;
    let mut options: HashMap<&str, Value<'_>> = HashMap::new();
    options.insert("handle_token", Value::from(token.as_str()));
    options.insert("modal", Value::from(true));
    let types = vec![(1_u32, "image/png"), (1_u32, "image/jpeg")];
    options.insert("filters", Value::from(vec![(filter, types)]));
    bus.call_method(
        Some(PORTAL),
        PORTAL_PATH,
        Some(FILE_CHOOSER),
        "OpenFile",
        &("", title, options),
    )
    .await?;
    let answer = answers.next().await.ok_or(Failure::Failed)??;
    let (response, results): (u32, HashMap<String, OwnedValue>) =
        answer.body().deserialize().map_err(|_| Failure::Failed)?;
    if response != 0 {
        return Ok(None);
    }
    let uris: Vec<String> = property(&results, "uris").unwrap_or_default();
    Ok(uris.first().and_then(|uri| file_path(uri)))
}

/// The path of a local `file://` URI, its escapes decoded.
pub fn file_path(uri: &str) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    let rest = uri.strip_prefix("file://")?;
    // A host may stand before the path: only this machine's.
    let path = match rest.strip_prefix("localhost") {
        Some(path) => path,
        None => rest,
    };
    if !path.starts_with('/') {
        return None;
    }
    let mut bytes = Vec::with_capacity(path.len());
    let mut chars = path.bytes();
    while let Some(b) = chars.next() {
        if b == b'%' {
            let high = chars.next().and_then(|c| (c as char).to_digit(16))?;
            let low = chars.next().and_then(|c| (c as char).to_digit(16))?;
            bytes.push(u8::try_from(high * 16 + low).ok()?);
        } else {
            bytes.push(b);
        }
    }
    Some(PathBuf::from(OsString::from_vec(bytes)))
}

/// `program`, its standard error read while it runs, killed after `PROGRAM_TIMEOUT`.
struct Watched {
    child: Arc<Mutex<std::process::Child>>,
    done: Arc<AtomicBool>,
}

impl Watched {
    fn spawn(command: &mut Command) -> Result<Self, Failure> {
        let child = command.spawn().map_err(|error| {
            tracing::warn!(%error, "a program could not be started");
            Failure::Failed
        })?;
        let child = Arc::new(Mutex::new(child));
        let done = Arc::new(AtomicBool::new(false));
        let (watched, over) = (child.clone(), done.clone());
        let deadline = Instant::now() + PROGRAM_TIMEOUT;
        let started = std::thread::Builder::new()
            .name("users-program".into())
            .spawn(move || {
                while !over.load(Ordering::Relaxed) {
                    if Instant::now() >= deadline {
                        let mut child = watched.lock().unwrap_or_else(PoisonError::into_inner);
                        let _ = child.kill();
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            });
        if let Err(error) = started {
            tracing::warn!(%error, "a program runs without its time limit");
        }
        Ok(Self { child, done })
    }

    fn take<T>(&self, part: impl FnOnce(&mut std::process::Child) -> Option<T>) -> Option<T> {
        part(&mut self.child.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Waits for its end: whether it succeeded.
    fn wait(self) -> bool {
        let status = self.take(|c| c.wait().ok());
        self.done.store(true, Ordering::Relaxed);
        status.is_some_and(|s| s.success())
    }
}

/// Writes `secret` and a line break to `input`.
fn answer(input: &mut impl std::io::Write, secret: &Secret) -> bool {
    input.write_all(secret.as_str().as_bytes()).is_ok() && input.write_all(b"\n").is_ok()
}

/// The password hashed by crypt(5) (SHA-512), by `openssl passwd -6`, the password on its
/// standard input only.
pub fn hash(openssl: &OsString, password: &Secret) -> Result<String, Failure> {
    let program = Watched::spawn(
        Command::new(openssl)
            .args(["passwd", "-6", "-stdin"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null()),
    )?;
    let (input, output) = program
        .take(|c| Some((c.stdin.take()?, c.stdout.take()?)))
        .ok_or(Failure::Failed)?;
    let mut input = input;
    let written = answer(&mut input, password);
    drop(input);
    let mut text = String::new();
    let read = output.take(4096).read_to_string(&mut text).is_ok();
    let hash = text.trim().to_owned();
    if program.wait() && written && read && hash.starts_with("$6$") {
        Ok(hash)
    } else {
        tracing::warn!("openssl did not hash the password");
        Err(Failure::Failed)
    }
}

/// Changes the user's own password with `passwd`, which asks the current one: each answer is
/// written once its question shows (a prompt ending with « : » on its standard error, in the
/// C locale), so that none is read with the one before. A question asked once more than
/// expected means the new password was refused.
pub fn change_own_password(
    passwd: &OsString,
    current: &Secret,
    new: &Secret,
) -> Result<(), Failure> {
    let program = Watched::spawn(
        Command::new(passwd)
            .env("LC_ALL", "C")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped()),
    )?;
    let (input, mut errors) = program
        .take(|c| Some((c.stdin.take()?, c.stderr.take()?)))
        .ok_or(Failure::Failed)?;
    let mut input = Some(input);
    let (mut current_sent, mut new_sent, mut refused) = (false, 0, false);
    let mut said = Vec::new();
    let mut chunk = [0_u8; 256];
    while let Ok(n) = errors.read(&mut chunk) {
        if n == 0 {
            break;
        }
        said.extend_from_slice(&chunk[..n]);
        if said.len() > 4096 {
            said.drain(..said.len() - 4096);
        }
        if !said.ends_with(b": ") {
            continue;
        }
        let prompt = String::from_utf8_lossy(&said).to_lowercase();
        said.clear();
        let Some(stdin) = input.as_mut() else { break };
        let written = if prompt.contains("current") && !current_sent {
            current_sent = true;
            answer(stdin, current)
        } else if !prompt.contains("current") && new_sent < 2 {
            new_sent += 1;
            answer(stdin, new)
        } else {
            refused = new_sent > 0;
            false
        };
        if !written {
            // The end of its input ends its questions.
            input = None;
        }
    }
    drop(input);
    let succeeded = program.wait();
    match (succeeded && !refused, current_sent, new_sent) {
        (true, _, 2) => Ok(()),
        (false, true, 0) => Err(Failure::WrongPassword),
        (false, _, 1..) => Err(Failure::Rejected),
        _ => Err(Failure::Failed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_username_is_suggested_and_checked() {
        assert_eq!(suggested_login("Élodie Martin"), "elodie");
        assert_eq!(suggested_login("  Zoé "), "zoe");
        assert_eq!(suggested_login("3D Studio"), "d");
        assert_eq!(suggested_login(""), "");
        assert!(login_ok("elodie") && login_ok("_build") && login_ok("a-b_9"));
        for wrong in ["", "Elodie", "9lives", "-x", "é", "a b", &"a".repeat(33)] {
            assert!(!login_ok(wrong), "{wrong}");
        }
        assert!(name_ok("Élodie Martin") && !name_ok("a:b") && !name_ok("a,b"));
    }

    #[test]
    fn a_file_uri_gives_its_path() {
        assert_eq!(
            file_path("file:///home/camille/Images/plage%20d%27%C3%A9t%C3%A9.jpg"),
            Some(PathBuf::from("/home/camille/Images/plage d'été.jpg"))
        );
        assert_eq!(
            file_path("file://localhost/tmp/a.png"),
            Some(PathBuf::from("/tmp/a.png"))
        );
        assert_eq!(file_path("https://example.org/a.png"), None);
        assert_eq!(file_path("file://elsewhere/a.png"), None);
        assert_eq!(file_path("file:///a%2"), None);
    }
}
