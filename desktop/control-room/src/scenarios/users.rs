//! « Utilisateurs » (lot D-26r) against a fake AccountsService and a fake file chooser portal,
//! on a private bus started by the test (its own `dbus-daemon`, never the machine's), with fake
//! `openssl` and `passwd`: the accounts listed (a system account left out), the full name
//! changed, a password given, an account added (its username suggested, a taken one refused),
//! removed with its folder, a picture chosen and taken away, the user's own password changed
//! through `passwd`, a refusal of polkit said; an account made an administrator or a standard
//! one (lot D-26u), never the last administrator. Every person is fictitious.

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};

use iced::Task;
use iced::futures::StreamExt;
use iced_runtime::Action;
use zbus::message::{Flags, Header};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

use super::*;
use crate::users::{self, Failure, Form, Msg, Setup, Target};

/// A private bus: its own `dbus-daemon`, socket in a folder of its own, killed on drop.
struct Bus {
    daemon: Child,
    address: String,
    served: Vec<zbus::blocking::Connection>,
}

impl Bus {
    fn start(dir: &Path) -> Self {
        let config = dir.join("bus.conf");
        fs::write(
            &config,
            format!(
                "<busconfig><type>system</type><listen>unix:dir={}</listen>\
                 <auth>EXTERNAL</auth><policy context=\"default\">\
                 <allow send_destination=\"*\" eavesdrop=\"true\"/><allow eavesdrop=\"true\"/>\
                 <allow own=\"*\"/></policy></busconfig>",
                dir.display()
            ),
        )
        .expect("bus.conf");
        let mut daemon = Command::new("dbus-daemon")
            .arg(format!("--config-file={}", config.display()))
            .args(["--nofork", "--print-address"])
            .stdout(Stdio::piped())
            .spawn()
            .expect("dbus-daemon (package dbus-daemon) is needed by these tests");
        let mut address = String::new();
        let stdout = daemon.stdout.take().expect("address");
        BufReader::new(stdout)
            .read_line(&mut address)
            .expect("address");
        Self {
            daemon,
            address: address.trim().to_owned(),
            served: Vec::new(),
        }
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        self.served.clear();
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
    }
}

#[derive(Debug, Clone)]
struct Person {
    login: String,
    name: String,
    admin: bool,
    icon: String,
    system: bool,
}

/// What the fake AccountsService holds and was asked, shared with the test.
#[derive(Debug, Default)]
struct State {
    people: HashMap<u64, Person>,
    /// Each call, as « Method arguments ».
    asked: Vec<String>,
    /// Calls that came without the flag that lets polkit ask the user.
    not_interactive: Vec<String>,
    /// polkit says no to everything.
    refuse: bool,
    /// Where the pictures given are copied, as AccountsService does.
    icons: PathBuf,
    /// The file the portal answers.
    chosen: Option<PathBuf>,
}

type Shared = Arc<Mutex<State>>;

fn lock(state: &Shared) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.freedesktop.Accounts.Error")]
enum Refusal {
    #[zbus(error)]
    ZBus(zbus::Error),
    PermissionDenied(String),
    UserExists(String),
}

/// Notes a call, and whether polkit lets it.
fn asked(state: &Shared, header: &Header<'_>, call: String) -> Result<(), Refusal> {
    let mut state = lock(state);
    if !header
        .primary()
        .flags()
        .contains(Flags::AllowInteractiveAuth)
    {
        state.not_interactive.push(call.clone());
    }
    if state.refuse {
        return Err(Refusal::PermissionDenied(String::from("Not authorized")));
    }
    state.asked.push(call);
    Ok(())
}

fn user_path(uid: u64) -> String {
    format!("/org/freedesktop/Accounts/User{uid}")
}

struct Accounts(Shared);

#[zbus::interface(name = "org.freedesktop.Accounts")]
impl Accounts {
    fn list_cached_users(&self) -> Vec<OwnedObjectPath> {
        let mut uids: Vec<u64> = lock(&self.0).people.keys().copied().collect();
        uids.sort_unstable();
        uids.into_iter()
            .filter_map(|uid| OwnedObjectPath::try_from(user_path(uid)).ok())
            .collect()
    }

    async fn create_user(
        &self,
        name: String,
        full_name: String,
        kind: i32,
        #[zbus(header)] header: Header<'_>,
        #[zbus(object_server)] server: &zbus::ObjectServer,
    ) -> Result<OwnedObjectPath, Refusal> {
        asked(
            &self.0,
            &header,
            format!("CreateUser {name} {full_name} {kind}"),
        )?;
        let uid = {
            let mut state = lock(&self.0);
            if state.people.values().any(|p| p.login == name) {
                return Err(Refusal::UserExists(name));
            }
            let uid = state.people.keys().max().copied().unwrap_or(1000) + 1;
            let person = Person {
                login: name,
                name: full_name,
                admin: kind == 1,
                icon: String::new(),
                system: false,
            };
            state.people.insert(uid, person);
            uid
        };
        let path = user_path(uid);
        let _ = server.at(path.as_str(), User(self.0.clone(), uid)).await;
        Ok(OwnedObjectPath::try_from(path).map_err(zbus::Error::from)?)
    }

    async fn delete_user(
        &self,
        id: i64,
        remove_files: bool,
        #[zbus(header)] header: Header<'_>,
        #[zbus(object_server)] server: &zbus::ObjectServer,
    ) -> Result<(), Refusal> {
        asked(&self.0, &header, format!("DeleteUser {id} {remove_files}"))?;
        let uid = u64::try_from(id).unwrap_or_default();
        lock(&self.0).people.remove(&uid);
        let _ = server.remove::<User, _>(user_path(uid).as_str()).await;
        Ok(())
    }
}

struct User(Shared, u64);

impl User {
    fn person(&self) -> Person {
        lock(&self.0)
            .people
            .get(&self.1)
            .cloned()
            .expect("a person")
    }

    fn change(&self, f: impl FnOnce(&mut Person)) {
        if let Some(person) = lock(&self.0).people.get_mut(&self.1) {
            f(person);
        }
    }
}

#[zbus::interface(name = "org.freedesktop.Accounts.User")]
impl User {
    #[zbus(property)]
    fn uid(&self) -> u64 {
        self.1
    }
    #[zbus(property)]
    fn user_name(&self) -> String {
        self.person().login
    }
    #[zbus(property)]
    fn real_name(&self) -> String {
        self.person().name
    }
    #[zbus(property)]
    fn account_type(&self) -> i32 {
        i32::from(self.person().admin)
    }
    #[zbus(property)]
    fn icon_file(&self) -> String {
        self.person().icon
    }
    #[zbus(property)]
    fn system_account(&self) -> bool {
        self.person().system
    }

    fn set_real_name(
        &self,
        name: String,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<(), Refusal> {
        asked(&self.0, &header, format!("SetRealName {} {name}", self.1))?;
        self.change(|p| p.name = name);
        Ok(())
    }

    fn set_password(
        &self,
        hash: String,
        hint: String,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<(), Refusal> {
        asked(
            &self.0,
            &header,
            format!("SetPassword {} {hash} {hint}", self.1),
        )?;
        Ok(())
    }

    fn set_account_type(
        &self,
        kind: i32,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<(), Refusal> {
        asked(
            &self.0,
            &header,
            format!("SetAccountType {} {kind}", self.1),
        )?;
        self.change(|p| p.admin = kind == 1);
        Ok(())
    }

    /// Copies the file at once, as AccountsService: the caller may remove it afterwards.
    fn set_icon_file(
        &self,
        file: String,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<(), Refusal> {
        asked(&self.0, &header, format!("SetIconFile {}", self.1))?;
        let icon = match file.is_empty() {
            true => String::new(),
            false => {
                let icons = lock(&self.0).icons.clone();
                let copy = icons.join(self.person().login);
                fs::copy(&file, &copy)
                    .map_err(|e| Refusal::ZBus(zbus::Error::Failure(e.to_string())))?;
                copy.display().to_string()
            }
        };
        self.change(|p| p.icon = icon);
        Ok(())
    }
}

/// The file chooser of the desktop's portal: it answers the file of `State::chosen` at once,
/// on the request object the caller computed, or « cancelled » without one.
struct Portal(Shared);

#[zbus::interface(name = "org.freedesktop.portal.FileChooser")]
impl Portal {
    async fn open_file(
        &self,
        _parent: String,
        _title: String,
        options: HashMap<String, OwnedValue>,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &zbus::Connection,
    ) -> zbus::fdo::Result<OwnedObjectPath> {
        let token: String = options
            .get("handle_token")
            .and_then(|v| v.try_clone().ok())
            .and_then(|v| String::try_from(v).ok())
            .unwrap_or_default();
        let sender = header.sender().map(|s| s.to_string()).unwrap_or_default();
        let request = format!(
            "/org/freedesktop/portal/desktop/request/{}/{token}",
            sender.trim_start_matches(':').replace('.', "_")
        );
        let chosen = lock(&self.0).chosen.clone();
        let mut results: HashMap<&str, Value<'_>> = HashMap::new();
        let response = match &chosen {
            Some(file) => {
                let uri = format!("file://{}", file.display()).replace(' ', "%20");
                results.insert("uris", Value::from(vec![uri]));
                0_u32
            }
            None => 1,
        };
        connection
            .emit_signal(
                Some(sender.as_str()),
                request.as_str(),
                "org.freedesktop.portal.Request",
                "Response",
                &(response, results),
            )
            .await?;
        Ok(OwnedObjectPath::try_from(request).map_err(zbus::Error::from)?)
    }
}

/// Serves the fake AccountsService and portal on `bus`, with `people`.
fn serve(bus: &mut Bus, state: &Shared) {
    let people: Vec<u64> = lock(state).people.keys().copied().collect();
    let mut accounts = zbus::blocking::connection::Builder::address(bus.address.as_str())
        .expect("address")
        .name("org.freedesktop.Accounts")
        .expect("name")
        .serve_at("/org/freedesktop/Accounts", Accounts(state.clone()))
        .expect("accounts");
    for uid in people {
        accounts = accounts
            .serve_at(user_path(uid), User(state.clone(), uid))
            .expect("user");
    }
    bus.served.push(accounts.build().expect("AccountsService"));
    let portal = zbus::blocking::connection::Builder::address(bus.address.as_str())
        .expect("address")
        .name("org.freedesktop.portal.Desktop")
        .expect("name")
        .serve_at("/org/freedesktop/portal/desktop", Portal(state.clone()))
        .expect("portal")
        .build()
        .expect("portal");
    bus.served.push(portal);
}

/// Runs the tasks as iced would, until none is left.
pub(super) fn drain(app: &mut App, task: Task<Message>) {
    let mut queue = vec![task];
    while let Some(task) = queue.pop() {
        let Some(stream) = iced_runtime::task::into_stream(task) else {
            continue;
        };
        let messages: Vec<Message> = zbus::block_on(
            stream
                .filter_map(|action| async move {
                    match action {
                        Action::Output(message) => Some(message),
                        _ => None,
                    }
                })
                .collect(),
        );
        for message in messages {
            queue.push(app.update(message));
        }
    }
}

fn act(app: &mut App, message: Msg) {
    let task = app.update(Message::Users(message));
    drain(app, task);
}

/// An executable script of the tests.
fn script(path: &Path, text: &str) {
    use std::os::unix::fs::PermissionsExt;
    fs::write(path, text).expect("script");
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("executable");
}

/// A fake `openssl passwd -6 -stdin`: its arguments and its input logged, a hash of its own.
fn fake_openssl(path: &Path) {
    let p = path.display();
    script(
        path,
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" >'{p}.args'\ncat >'{p}.stdin'\n\
             printf '%s\\n' '$6$fakesalt$fakehash'\n"
        ),
    );
}

/// A fake `passwd`: asks as pam_unix does, refuses a current password other than
/// « ancien-secret » and a new one shorter than 6 characters (asking again first).
fn fake_passwd(path: &Path) {
    let p = path.display();
    script(
        path,
        &format!(
            "#!/bin/sh\nprintf 'Changing password for camille.\\n'\n\
             printf 'Current password: ' >&2\nread -r current\n\
             [ \"$current\" = ancien-secret ] || {{ printf 'passwd: Authentication token manipulation error\\n' >&2; exit 10; }}\n\
             printf 'New password: ' >&2\nread -r new\n\
             if [ ${{#new}} -lt 6 ]; then printf 'You must choose a longer password.\\nNew password: ' >&2; read -r new; exit 10; fi\n\
             printf 'Retype new password: ' >&2\nread -r again\n[ \"$new\" = \"$again\" ] || exit 10\n\
             printf '%s\\n' \"$new\" >'{p}.changed'\n"
        ),
    );
}

/// A picture of `width` by `height`, two colours, written at `path`: PNG without an extension.
fn picture(path: &Path, width: u32, height: u32) {
    image::RgbImage::from_fn(width, height, |x, _| match x < width / 2 {
        true => image::Rgb([91, 163, 208]),
        false => image::Rgb([133, 197, 149]),
    })
    .save_with_format(
        path,
        image::ImageFormat::from_path(path).unwrap_or(image::ImageFormat::Png),
    )
    .expect("picture");
}

fn person(login: &str, name: &str, admin: bool) -> Person {
    Person {
        login: login.to_owned(),
        name: name.to_owned(),
        admin,
        icon: String::new(),
        system: false,
    }
}

/// The page on the fake services: Camille (1000, administrator, with a picture, the user),
/// Lucas (1001), and a system account left out.
fn users_bench(name: &str) -> (TempDir, Bus, Shared, App) {
    let (tmp, mut app) = bench(name, Vec::new());
    let icons = tmp.0.join("icons");
    fs::create_dir_all(&icons).expect("icons");
    picture(&icons.join("camille"), 64, 64);
    let mut camille = person("camille", "Camille Martin", true);
    camille.icon = icons.join("camille").display().to_string();
    let mut system = person("colord", "Color daemon", false);
    system.system = true;
    let state: Shared = Arc::new(Mutex::new(State {
        people: HashMap::from([
            (1000, camille),
            (1001, person("lucas", "Lucas Bernard", false)),
            (964, system),
        ]),
        icons,
        ..State::default()
    }));
    let mut bus = Bus::start(&tmp.0);
    serve(&mut bus, &state);
    fake_openssl(&tmp.0.join("openssl"));
    fake_passwd(&tmp.0.join("passwd"));
    app.users.setup = Setup {
        passwd: tmp.0.join("passwd").into_os_string(),
        openssl: tmp.0.join("openssl").into_os_string(),
        bus: Some(bus.address.clone()),
    };
    app.users.me = Some(1000);
    let task = app.update(Message::Go(Page::Users));
    drain(&mut app, task);
    (tmp, bus, state, app)
}

fn path_of(app: &App, login: &str) -> String {
    let account = app.users.accounts().iter().find(|a| a.login == login);
    account.expect(login).path.clone()
}

fn clicked(app: &App, label: &str) -> Vec<Message> {
    let mut ui = simulator(app, SIZES[0].0);
    ui.click(label).expect(label);
    ui.into_messages().collect()
}

#[test]
fn the_users_page_lists_the_accounts_and_changes_them() {
    let (tmp, _bus, state, mut app) = users_bench("users");
    let logins: Vec<&str> = app
        .users
        .accounts()
        .iter()
        .map(|a| a.login.as_str())
        .collect();
    assert_eq!(
        logins,
        ["camille", "lucas"],
        "the system account is left out"
    );
    let camille = path_of(&app, "camille");
    let lucas = path_of(&app, "lucas");
    let Some(Ok(read)) = &app.users.read else {
        panic!("read")
    };
    assert!(read.pictures.contains_key(&camille) && !read.pictures.contains_key(&lucas));

    // The captures, before anything changes.
    for (which, theme_name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let _theme = in_theme(which);
        app.settle();
        for &(size, size_name) in &SIZES {
            let path = capture(&app, &format!("users-{size_name}-{theme_name}"), size);
            assert!(path.exists(), "{}", path.display());
        }
    }
    {
        use sherlock_ui::i18n::{Language, set_thread_language};
        let _theme = in_theme(Theme::Light);
        set_thread_language(Some(Language::English));
        capture(&app, "users-en-wide-light", SIZES[0].0);
        set_thread_language(None);
    }

    // The other captures, dark.
    let _theme = in_theme(Theme::Dark);
    // The buttons ask what they say.
    let messages = clicked(&app, t::EDIT.get());
    assert!(
        matches!(messages.as_slice(), [Message::Users(Msg::EditName(p))] if *p == camille),
        "{messages:?}"
    );
    let messages = clicked(&app, t::ADD_ELLIPSIS.get());
    assert!(matches!(
        messages.as_slice(),
        [Message::Users(Msg::StartAdd)]
    ));

    // The full name.
    act(&mut app, Msg::EditName(camille.clone()));
    act(
        &mut app,
        Msg::Name(String::from("Camille Martin, la grande")),
    );
    assert!(!users::form_ready(&app.users.form, app.users.accounts()));
    act(&mut app, Msg::Name(String::from("Camille Martin-Durand ")));
    act(&mut app, Msg::Submit);
    assert!(matches!(app.users.form, Form::None));
    assert_eq!(app.users.accounts()[0].name, "Camille Martin-Durand");

    // Another account's password, hashed by openssl, given on its input only.
    act(&mut app, Msg::EditPassword(lucas.clone()));
    act(&mut app, Msg::New(String::from("nouveau-secret")));
    act(&mut app, Msg::Again(String::from("autre-secret")));
    assert_eq!(
        users::form_problem(&app.users.form, app.users.accounts()),
        Some(t::PASSWORDS_DIFFER.get())
    );
    act(&mut app, Msg::Submit);
    act(&mut app, Msg::Again(String::from("nouveau-secret")));
    app.settle();
    capture(&app, "users-password-wide-dark", SIZES[0].0);
    act(&mut app, Msg::Submit);
    let stdin = fs::read_to_string(tmp.0.join("openssl.stdin")).expect("openssl's input");
    assert_eq!(stdin, "nouveau-secret\n");
    let args = fs::read_to_string(tmp.0.join("openssl.args")).expect("openssl's arguments");
    assert_eq!(args, "passwd\n-6\n-stdin\n");

    // A new account: its username follows its name until typed; a taken one is refused.
    act(&mut app, Msg::StartAdd);
    act(&mut app, Msg::Name(String::from("Lucas")));
    assert_eq!(
        users::form_problem(&app.users.form, app.users.accounts()),
        Some(t::LOGIN_TAKEN.get())
    );
    act(&mut app, Msg::Name(String::from("Zoé Lambert")));
    act(&mut app, Msg::New(String::from("premier-secret")));
    act(&mut app, Msg::Again(String::from("premier-secret")));
    act(&mut app, Msg::Admin(true));
    let Form::Add(new) = &app.users.form else {
        panic!("the form of a new account")
    };
    assert_eq!(new.login, "zoe");
    app.settle();
    capture(&app, "users-add-wide-dark", SIZES[0].0);
    act(&mut app, Msg::Submit);
    let logins: Vec<&str> = app
        .users
        .accounts()
        .iter()
        .map(|a| a.login.as_str())
        .collect();
    assert_eq!(logins, ["camille", "lucas", "zoe"]);
    assert!(app.users.accounts()[2].admin);

    // Removed: never the user's own account; Lucas, with his folder.
    act(&mut app, Msg::AskRemove(camille.clone()));
    assert!(matches!(app.users.form, Form::None));
    act(&mut app, Msg::AskRemove(lucas.clone()));
    app.settle();
    capture(&app, "users-remove-wide-dark", SIZES[0].0);
    act(
        &mut app,
        Msg::Remove {
            path: lucas.clone(),
            keep_home: false,
        },
    );
    assert!(app.users.account(&lucas).is_none());

    // A picture chosen in the portal: square, 256 pixels, copied by AccountsService; then
    // taken away.
    let chosen = tmp.0.join("plage d'été.jpg");
    picture(&chosen, 1200, 800);
    lock(&state).chosen = Some(chosen);
    act(&mut app, Msg::ChoosePicture(camille.clone()));
    let copy = image::ImageReader::open(tmp.0.join("icons/camille"))
        .and_then(|r| r.with_guessed_format())
        .expect("the picture copied");
    assert_eq!(copy.format(), Some(image::ImageFormat::Png));
    let copy = copy.decode().expect("the picture copied");
    assert_eq!(
        (copy.width(), copy.height()),
        (users::PICTURE_SIDE, users::PICTURE_SIDE)
    );
    let leftovers = fs::read_dir(
        std::env::var_os("XDG_RUNTIME_DIR").map_or(std::env::temp_dir(), PathBuf::from),
    )
    .into_iter()
    .flatten()
    .flatten()
    .filter(|e| {
        e.file_name()
            .to_string_lossy()
            .starts_with(&format!("control-room-picture-{}-", std::process::id()))
    })
    .count();
    assert_eq!(leftovers, 0, "the picture prepared is removed once given");
    lock(&state).chosen = None;
    act(&mut app, Msg::ChoosePicture(camille.clone()));
    act(&mut app, Msg::RemovePicture(camille.clone()));
    assert_eq!(app.users.accounts()[0].icon, None);

    let state = lock(&state);
    assert_eq!(
        state.asked,
        [
            "SetRealName 1000 Camille Martin-Durand",
            "SetPassword 1001 $6$fakesalt$fakehash ",
            "CreateUser zoe Zoé Lambert 1",
            "SetPassword 1002 $6$fakesalt$fakehash ",
            "DeleteUser 1001 true",
            "SetIconFile 1000",
            "SetIconFile 1000",
        ]
    );
    assert!(
        state.not_interactive.is_empty(),
        "{:?}",
        state.not_interactive
    );
}

#[test]
fn the_user_s_own_password_goes_through_passwd() {
    let (tmp, _bus, state, mut app) = users_bench("users-own");
    let camille = path_of(&app, "camille");
    let change = |app: &mut App, current: &str, new: &str| {
        act(app, Msg::EditPassword(camille.clone()));
        assert!(matches!(app.users.form, Form::Password { own: true, .. }));
        act(app, Msg::Current(current.to_owned()));
        act(app, Msg::New(new.to_owned()));
        act(app, Msg::Again(new.to_owned()));
        act(app, Msg::Submit);
    };
    change(&mut app, "pas-le-bon", "tout-nouveau");
    let failed = Some((
        Target::Account(camille.clone()),
        Err(Failure::WrongPassword),
    ));
    assert_eq!(app.users.outcome, failed);
    change(&mut app, "ancien-secret", "court");
    let failed = Some((Target::Account(camille.clone()), Err(Failure::Rejected)));
    assert_eq!(app.users.outcome, failed);
    assert!(!tmp.0.join("passwd.changed").exists());
    change(&mut app, "ancien-secret", "tout-nouveau");
    assert_eq!(
        app.users.outcome,
        Some((Target::Account(camille.clone()), Ok(())))
    );
    assert!(app.users.password_changed && matches!(app.users.form, Form::None));
    let changed = fs::read_to_string(tmp.0.join("passwd.changed")).expect("changed");
    assert_eq!(changed, "tout-nouveau\n");
    // AccountsService was never asked.
    assert!(lock(&state).asked.is_empty());

    // polkit says no: said under the account, the form stays.
    lock(&state).refuse = true;
    act(&mut app, Msg::EditName(camille.clone()));
    act(&mut app, Msg::Submit);
    let refused = Some((Target::Account(camille.clone()), Err(Failure::Refused)));
    assert_eq!(app.users.outcome, refused);
    assert!(matches!(app.users.form, Form::Name { .. }));
    let messages = {
        let mut ui = simulator(&app, SIZES[0].0);
        ui.find(t::USERS_REFUSED.get()).is_ok()
    };
    assert!(messages, "the refusal is said");
}

#[test]
fn the_last_administrator_and_the_user_stay() {
    let account = |uid, login: &str, admin| crate::users::Account {
        path: format!("/u/{uid}"),
        uid,
        login: login.to_owned(),
        name: String::new(),
        admin,
        icon: None,
    };
    let mut page = crate::users::Users {
        me: Some(1001),
        ..crate::users::Users::default()
    };
    page.read = Some(Ok(crate::users::Read {
        accounts: vec![
            account(1000, "camille", true),
            account(1001, "lucas", false),
        ],
        pictures: HashMap::new(),
    }));
    let accounts = page.accounts().to_vec();
    assert_eq!(
        page.cannot_remove(&accounts[0]),
        Some(t::CANNOT_REMOVE_LAST_ADMIN.get())
    );
    assert_eq!(
        page.cannot_remove(&accounts[1]),
        Some(t::CANNOT_REMOVE_SELF.get())
    );
    let _ = page.update(Msg::AskRemove(String::from("/u/1000")));
    assert!(matches!(page.form, Form::None));
    // Removing it anyway does nothing: no task, nothing under way.
    let _ = page.update(Msg::Remove {
        path: String::from("/u/1000"),
        keep_home: true,
    });
    assert!(page.busy.is_none());
    // The search finds the page's settings.
    assert_eq!(
        crate::search::search("mot de passe")[0].setting,
        Setting::AccountPassword
    );
    assert_eq!(
        crate::search::search("avatar")[0].setting,
        Setting::AccountPicture
    );
    assert!(
        crate::search::search("ajouter compte")
            .iter()
            .any(|h| h.setting == Setting::AddAccount)
    );
    // Without AccountsService, the page says so.
    let (_tmp, mut app) = bench("users-absent", Vec::new());
    app.users.setup.bus = Some(String::from("unix:path=/nonexistent/bus"));
    let task = app.update(Message::Go(Page::Users));
    drain(&mut app, task);
    assert!(matches!(app.users.read, Some(Err(_))));
    let mut ui = simulator(&app, SIZES[0].0);
    assert!(ui.find(t::USERS_UNAVAILABLE.get()).is_ok());
}

#[test]
fn an_account_becomes_an_administrator_or_a_standard_one() {
    let (_tmp, _bus, state, mut app) = users_bench("users-type");
    let camille = path_of(&app, "camille");
    let lucas = path_of(&app, "lucas");
    let admin = |app: &App, path: &str| app.users.account(path).expect("an account").admin;

    // Camille, the user, is the only administrator: she stays one.
    let me = app.users.account(&camille).cloned().expect("Camille");
    assert_eq!(app.users.cannot_demote(&me), Some(t::LAST_ADMIN_SELF.get()));
    act(
        &mut app,
        Msg::SetAdmin {
            path: camille.clone(),
            admin: false,
        },
    );
    assert!(matches!(app.users.form, Form::None) && admin(&app, &camille));

    // The button asks what it says; Lucas becomes an administrator at once, polkit asking.
    let messages = clicked(&app, t::MAKE_ADMINISTRATOR.get());
    assert!(
        matches!(messages.as_slice(),
            [Message::Users(Msg::SetAdmin { path, admin: true })] if *path == lucas),
        "{messages:?}"
    );
    act(
        &mut app,
        Msg::SetAdmin {
            path: lucas.clone(),
            admin: true,
        },
    );
    assert!(admin(&app, &lucas));

    // Now Camille can become standard, asked first; cancelled, then confirmed.
    let demote = Msg::SetAdmin {
        path: camille.clone(),
        admin: false,
    };
    act(&mut app, demote.clone());
    assert!(matches!(&app.users.form, Form::Demote { path } if *path == camille));
    assert!(admin(&app, &camille), "nothing changes before the answer");
    {
        let _theme = in_theme(Theme::Dark);
        app.settle();
        capture(&app, "users-demote-wide-dark", SIZES[0].0);
    }
    act(&mut app, Msg::Cancel);
    assert!(matches!(app.users.form, Form::None) && admin(&app, &camille));
    act(&mut app, demote);
    let messages = clicked(&app, t::DEMOTE.get());
    assert!(matches!(messages.as_slice(), [Message::Users(Msg::Submit)]));
    act(&mut app, Msg::Submit);
    assert!(matches!(app.users.form, Form::None) && !admin(&app, &camille));

    // Lucas is the last administrator now: he stays one, whoever asks.
    let last = app.users.account(&lucas).cloned().expect("Lucas");
    assert_eq!(
        app.users.cannot_demote(&last),
        Some(t::CANNOT_REMOVE_LAST_ADMIN.get())
    );
    act(
        &mut app,
        Msg::SetAdmin {
            path: lucas.clone(),
            admin: false,
        },
    );
    assert!(app.users.busy.is_none() && admin(&app, &lucas));

    // Becoming an administrator again asks nothing more than polkit.
    act(
        &mut app,
        Msg::SetAdmin {
            path: camille.clone(),
            admin: true,
        },
    );
    assert!(matches!(app.users.form, Form::None) && admin(&app, &camille));

    // polkit says no: said under the account, nothing changes.
    lock(&state).refuse = true;
    act(
        &mut app,
        Msg::SetAdmin {
            path: lucas.clone(),
            admin: false,
        },
    );
    let refused = Some((Target::Account(lucas.clone()), Err(Failure::Refused)));
    assert_eq!(app.users.outcome, refused);
    assert!(admin(&app, &lucas));

    // The search finds the type.
    assert_eq!(
        crate::search::search("type de compte")[0].setting,
        Setting::AccountType
    );
    assert!(
        crate::search::search("sudo")
            .iter()
            .any(|h| h.setting == Setting::AccountType)
    );
    let state = lock(&state);
    assert_eq!(
        state.asked,
        [
            "SetAccountType 1001 1",
            "SetAccountType 1000 0",
            "SetAccountType 1000 1",
        ]
    );
    assert!(
        state.not_interactive.is_empty(),
        "{:?}",
        state.not_interactive
    );
}
