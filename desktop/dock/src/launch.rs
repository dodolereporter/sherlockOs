//! Starting applications from their desktop entry, without a shell.
//!
//! Unlike the bar's monitoring commands, an application must outlive the dock: it gets its own
//! process group, no death signal, and a thread reaps it when it exits. It runs in a systemd
//! scope of its own, its output in the user's journal (`mime_apps::launch`, lot D-53).

use std::ffi::OsString;
use std::io::{self, Read as _, Write as _};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

use iced_exwlshell::reexport::{ActivationTokenSink, XdgActivationTokenV1State};

use crate::entry::{self, DesktopEntry};

/// Error while starting an application.
#[derive(Debug, thiserror::Error)]
pub enum LaunchError {
    #[error("{0} has no command")]
    NoCommand(String),
    #[error("cannot start {program}: {source}")]
    Spawn { program: String, source: io::Error },
}

/// What to start: the application itself, a new window of it, or one of its actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    App,
    /// Its « new window » action when it declares one, otherwise its `Exec` again without
    /// argument. An application with a single instance decides what that does.
    NewWindow,
    /// The action of this index in `DesktopEntry::actions`.
    Action(usize),
    /// The application itself, on the dedicated card (`sherlockos-gpu-run`).
    OnDedicatedGpu,
}

/// The command line `what` runs for `app`.
pub fn command_line(app: &DesktopEntry, what: What) -> Option<Vec<String>> {
    let exec = match what {
        What::App | What::OnDedicatedGpu => app.exec.as_deref()?,
        What::NewWindow => match &app.new_window {
            Some(action) => action.exec.as_str(),
            None => app.exec.as_deref()?,
        },
        What::Action(index) => app.actions.get(index)?.exec.as_str(),
    };
    let line = entry::command_line(exec, &app.name, app.icon.as_deref(), &app.file);
    (!line.is_empty()).then_some(line)
}

/// Starts `what` for `app` and returns at once.
pub fn launch(app: &DesktopEntry, what: What) -> Result<u32, LaunchError> {
    launch_with(app, what, None)
}

/// `launch`, the application given the activation `token` of the click that starts it (lot
/// Q-52): already open, it brings its window forward with it.
pub fn launch_with(
    app: &DesktopEntry,
    what: What,
    token: Option<&str>,
) -> Result<u32, LaunchError> {
    let line = command_line(app, what).ok_or_else(|| LaunchError::NoCommand(app.id.clone()))?;
    let line = on_dedicated_card(line, app, what, dedicated_runner().as_deref());
    let (program, args) = line
        .split_first()
        .ok_or_else(|| LaunchError::NoCommand(app.id.clone()))?;
    let dir = app.path.as_deref().map(Path::new);
    spawn(Path::new(program), args, dir, token, Some(&app.id))
}

/// `line` started through `runner` (`sherlockos-gpu-run`) when the menu asked for the dedicated
/// card (`What::OnDedicatedGpu`) or the entry prefers it (`PrefersNonDefaultGPU=true`), and the
/// machine has one (`runner`): ADR 0062.
pub fn on_dedicated_card(
    mut line: Vec<String>,
    app: &DesktopEntry,
    what: What,
    runner: Option<&Path>,
) -> Vec<String> {
    if (what == What::OnDedicatedGpu || app.prefers_dedicated_gpu)
        && let Some(runner) = runner
    {
        line.insert(0, runner.to_string_lossy().into_owned());
    }
    line
}

/// `sherlockos-gpu-run`, when the machine has a dedicated card (read from `/sys/class/drm`).
pub fn dedicated_runner() -> Option<PathBuf> {
    sherlock_ui::gpu::dedicated()
        .map(|_| mime_apps::games::gpu_run_program(|key| std::env::var_os(key)))
}

/// Program of the applications view (D-41, `docs/apps.md`).
pub const APPLICATIONS: &str = "sherlockos-apps";

/// The applications view to start: in the folder `var` gives for `SHERLOCKOS_BIN` when it is
/// there, as the compositor finds the launcher, else in the `PATH`.
pub fn applications_program(var: impl Fn(&str) -> Option<OsString>) -> PathBuf {
    var("SHERLOCKOS_BIN")
        .map(|dir| Path::new(&dir).join(APPLICATIONS))
        .filter(|path| path.is_file())
        .unwrap_or_else(|| APPLICATIONS.into())
}

/// Opens the applications view, or closes it when it is open: a second one closes the first.
pub fn toggle_applications() -> Result<u32, LaunchError> {
    let program = applications_program(|key| std::env::var_os(key));
    spawn::<&str>(&program, &[], None, None, None)
}

/// Opens the trash in Evidence (`trash:///`, lot D-21j), found beside the session's programs or
/// in the `PATH`.
pub fn open_trash() -> Result<u32, LaunchError> {
    open_in_evidence("trash:///")
}

/// Opens `what` in Evidence, a folder or `trash:///`.
pub fn open_in_evidence(what: &str) -> Result<u32, LaunchError> {
    let program = std::env::var_os("SHERLOCKOS_BIN")
        .map(|dir| Path::new(&dir).join("evidence"))
        .filter(|path| path.is_file())
        .unwrap_or_else(|| "evidence".into());
    spawn(&program, &[what.to_owned()], None, None, Some(EVIDENCE))
}

/// The file manager: « Afficher dans Evidence » (lot D-21i).
pub const EVIDENCE: &str = "evidence";

/// Opens Evidence on `folder`, found beside the session's programs or in the `PATH`.
pub fn show_in_evidence(folder: &Path) -> Result<u32, LaunchError> {
    let program = std::env::var_os("SHERLOCKOS_BIN")
        .map(|dir| Path::new(&dir).join(EVIDENCE))
        .filter(|path| path.is_file())
        .unwrap_or_else(|| EVIDENCE.into());
    spawn(
        &program,
        &[folder.display().to_string()],
        None,
        None,
        Some(EVIDENCE),
    )
}

/// Program of the launcher, Super + Space (`docs/launcher.md`).
pub const LAUNCHER: &str = "launcher";

/// The launcher to start, found as the compositor finds it: beside the session's programs
/// (`SHERLOCKOS_BIN`), else in the `PATH`.
pub fn launcher_program(var: impl Fn(&str) -> Option<OsString>) -> PathBuf {
    var("SHERLOCKOS_BIN")
        .map(|dir| Path::new(&dir).join(LAUNCHER))
        .filter(|path| path.is_file())
        .unwrap_or_else(|| LAUNCHER.into())
}

/// Opens the launcher, as Super + Space does (lot D-21m). Started again while open, the
/// launcher closes, as with the shortcut.
pub fn open_launcher() -> Result<u32, LaunchError> {
    let program = launcher_program(|key| std::env::var_os(key));
    spawn::<&str>(&program, &[], None, None, None)
}

/// Sherlock's application, found as the launcher is: beside the session's programs, else in
/// the `PATH`.
pub fn sherlock_app_program(var: impl Fn(&str) -> Option<OsString>) -> PathBuf {
    var("SHERLOCKOS_BIN")
        .map(|dir| Path::new(&dir).join(crate::items::SHERLOCK_APP))
        .filter(|path| path.is_file())
        .unwrap_or_else(|| crate::items::SHERLOCK_APP.into())
}

/// Opens Sherlock's application (ADR 0058, lot A-28h) with the activation `token` of the click:
/// started again while open, it hands `show` to the one open and leaves. Without it (not
/// installed), his panel in the launcher, as before (`open_sherlock`, lot D-21o).
pub fn open_sherlock_app(token: Option<&str>) {
    let program = sherlock_app_program(|key| std::env::var_os(key));
    let id = Some(crate::items::SHERLOCK_APP);
    match spawn::<&str>(&program, &[], None, token, id) {
        Ok(pid) => tracing::info!(pid, "Sherlock's application"),
        Err(error) => {
            tracing::warn!(%error, "no Sherlock's application: his panel instead");
            open_sherlock();
        }
    }
}

/// What a click on Sherlock did.
#[derive(Debug, PartialEq, Eq)]
pub enum Opened {
    /// The launcher's service was asked for Sherlock's panel.
    Service,
    /// No service listens: a launcher was started, this process.
    Started(u32),
}

/// Opens Sherlock's panel through the launcher's resident service, `sherlock` (lot D-21o): the
/// click on Sherlock's icon when his application is missing (ADR 0058). Each
/// click used to start a new launcher (lot P-02 made it resident), which handed `toggle` to
/// the service and left; the panel of the search showed, or nothing when two clicks crossed.
/// A second click closes the panel. On a thread: a click never waits for the service.
pub fn open_sherlock() {
    let socket = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(LAUNCHER_SOCKET));
    let spawned = std::thread::Builder::new()
        .name(String::from("open-sherlock"))
        .spawn(
            move || match sherlock_through(socket.as_deref(), open_launcher) {
                Ok(Opened::Service) => tracing::info!("Sherlock's panel, through the launcher"),
                Ok(Opened::Started(pid)) => tracing::info!(pid, "no launcher service: started"),
                Err(error) => tracing::warn!(%error, "cannot open the launcher"),
            },
        );
    if let Err(error) = spawned {
        tracing::warn!(%error, "cannot ask for Sherlock's panel");
    }
}

/// Asks the service at `socket` for Sherlock's panel; `start` runs only when nobody answers.
pub fn sherlock_through(
    socket: Option<&Path>,
    start: impl FnOnce() -> Result<u32, LaunchError>,
) -> Result<Opened, LaunchError> {
    if let Some(socket) = socket {
        match ask_service(socket, "sherlock") {
            Ok(()) => return Ok(Opened::Service),
            Err(error) => tracing::debug!(%error, "the launcher's service did not answer"),
        }
    }
    start().map(Opened::Started)
}

/// The socket of the launcher's resident service in `$XDG_RUNTIME_DIR` (`docs/launcher.md`,
/// Resident service): one line per request, which it answers with `ok`.
pub const LAUNCHER_SOCKET: &str = "launcher.sock";

/// How long the dock waits for the launcher's service, as the launcher's own clients do.
const SERVICE_TIMEOUT: Duration = Duration::from_secs(1);

/// Hides the launcher if its service shows it (lot D-51): `hide`, which leaves a hidden
/// launcher hidden. On a thread: a press never waits for the service. Without a service (none
/// started, a launcher run on its own, another session), nothing happens.
pub fn hide_launcher() {
    let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
    else {
        return;
    };
    let path = dir.join(LAUNCHER_SOCKET);
    let spawned = std::thread::Builder::new()
        .name(String::from("hide-launcher"))
        .spawn(move || {
            if let Err(error) = ask_service(&path, "hide") {
                tracing::debug!(%error, "the launcher was not asked to hide");
            }
        });
    if let Err(error) = spawned {
        tracing::warn!(%error, "cannot ask the launcher to hide");
    }
}

/// Sends `line` to the service listening at `path`; `Ok` once it answered `ok`.
pub fn ask_service(path: &Path, line: &str) -> io::Result<()> {
    let mut stream = UnixStream::connect(path)?;
    stream.set_read_timeout(Some(SERVICE_TIMEOUT))?;
    stream.set_write_timeout(Some(SERVICE_TIMEOUT))?;
    stream.write_all(format!("{line}\n").as_bytes())?;
    let mut reply = String::new();
    stream.take(64).read_to_string(&mut reply)?;
    match reply.trim() {
        "ok" => Ok(()),
        other => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("the service answered {other:?}"),
        )),
    }
}

/// Starts `program` with `args`, in `dir`, and returns at once. `app`: the application's id,
/// for its scope and its journal (`mime_apps::launch`); without one (the launcher and the
/// applications view, which hand the request to the one open and leave), no output.
pub(crate) fn spawn<S: AsRef<std::ffi::OsStr>>(
    program: &Path,
    args: &[S],
    dir: Option<&Path>,
    token: Option<&str>,
    app: Option<&str>,
) -> Result<u32, LaunchError> {
    let mut command = match app {
        Some(id) => mime_apps::launch::command(id, program),
        None => {
            let mut command = Command::new(program);
            command.stdout(Stdio::null()).stderr(Stdio::null());
            command
        }
    };
    give_token(&mut command, token);
    // The application gets the environment the dock started with, not its renderer choice:
    // a game launched from the dock must still see the NVIDIA card (ADR 0018).
    sherlock_ui::gpu::for_child(&mut command);
    command
        .args(args)
        .stdin(Stdio::null())
        // Its own group: a Ctrl+C or a signal sent to the dock's group spares it.
        .process_group(0);
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    let mut child = command.spawn().map_err(|source| LaunchError::Spawn {
        program: program.display().to_string(),
        source,
    })?;
    let pid = child.id();
    let reaper = std::thread::Builder::new()
        .name(String::from("reap"))
        .spawn(move || {
            let _ = child.wait();
        });
    if let Err(error) = reaper {
        tracing::warn!(%error, pid, "cannot watch the application: it will stay a zombie");
    }
    Ok(pid)
}

/// A sink for the activation token the compositor gives on behalf of the surface where the user
/// clicked (lot Q-52): `then` runs once with it, or without one when none comes (no
/// `xdg-activation-v1`, the surface gone, the request dropped).
pub fn after_token(then: impl FnOnce(Option<String>) + Send + 'static) -> ActivationTokenSink {
    type Then = Box<dyn FnOnce(Option<String>) + Send>;
    struct Once(Mutex<Option<Then>>);
    impl Once {
        fn run(&self, token: Option<String>) {
            let then = self.0.lock().ok().and_then(|mut then| then.take());
            if let Some(then) = then {
                then(token);
            }
        }
    }
    impl Drop for Once {
        fn drop(&mut self) {
            self.run(None);
        }
    }
    let once = Once(Mutex::new(Some(Box::new(then))));
    ActivationTokenSink::callback(move |state| {
        let token = match state {
            XdgActivationTokenV1State::Ready(token) => Some(token.token().to_owned()),
            XdgActivationTokenV1State::Unsupported | XdgActivationTokenV1State::NoSurface => None,
        };
        once.run(token);
    })
}

/// Gives a started program the activation `token`, Wayland's and X11's names for it: an
/// application already open that gets the launch can bring its window forward with it.
pub fn give_token(process: &mut Command, token: Option<&str>) {
    if let Some(token) = token {
        process
            .env("XDG_ACTIVATION_TOKEN", token)
            .env("DESKTOP_STARTUP_ID", token);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_launcher_is_asked_to_hide_through_its_service() {
        let dir = std::env::temp_dir().join(format!("dock-hide-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch folder");
        let path = dir.join(LAUNCHER_SOCKET);
        assert!(ask_service(&path, "hide").is_err(), "nobody listening");
        let listener = std::os::unix::net::UnixListener::bind(&path).expect("listening");
        let service = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("a client");
            let mut line = [0; 5];
            stream.read_exact(&mut line).expect("its line");
            stream.write_all(b"ok\n").expect("answered");
            line
        });
        assert!(ask_service(&path, "hide").is_ok(), "answered ok");
        assert_eq!(&service.join().expect("the service"), b"hide\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Lot D-21o: a click on Sherlock asks the resident launcher for his panel, and starts a
    /// launcher only when no service answers.
    #[test]
    fn a_click_on_sherlock_asks_the_service_and_starts_nothing() {
        let dir = std::env::temp_dir().join(format!("dock-sherlock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch folder");
        let path = dir.join(LAUNCHER_SOCKET);
        let listener = std::os::unix::net::UnixListener::bind(&path).expect("listening");
        let service = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("a client");
            let mut line = [0; 9];
            stream.read_exact(&mut line).expect("its line");
            stream.write_all(b"ok\n").expect("answered");
            line
        });
        let started = std::cell::Cell::new(0);
        let start = || {
            started.set(started.get() + 1);
            Ok(42)
        };
        assert!(matches!(
            sherlock_through(Some(&path), start),
            Ok(Opened::Service)
        ));
        assert_eq!(&service.join().expect("the service"), b"sherlock\n");
        assert_eq!(started.get(), 0, "no launcher started");
        // Nobody listens any more, or no runtime folder: a launcher is started.
        let start = || {
            started.set(started.get() + 1);
            Ok(42)
        };
        assert!(matches!(
            sherlock_through(Some(&path), start),
            Ok(Opened::Started(42))
        ));
        assert!(matches!(
            sherlock_through(None, || Ok(7)),
            Ok(Opened::Started(7))
        ));
        assert_eq!(started.get(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn app(exec: &str) -> DesktopEntry {
        let text = format!(
            "[Desktop Entry]\nType=Application\nName=Sample\nExec={exec}\nActions=new-window;\n\
             [Desktop Action new-window]\nExec={exec} --new\n"
        );
        DesktopEntry::parse("sample", std::path::Path::new("sample.desktop"), &text)
            .expect("application")
    }

    #[test]
    fn the_dedicated_card_is_asked_for_by_the_menu_or_the_entry() {
        let runner = Path::new("/usr/lib/sherlockos/sherlockos-gpu-run");
        let line = |app: &DesktopEntry, what, runner| {
            let line = command_line(app, what).expect("command");
            on_dedicated_card(line, app, what, runner)
        };
        let plain = app("sample --flag");
        assert_eq!(line(&plain, What::App, Some(runner)), ["sample", "--flag"]);
        assert_eq!(
            line(&plain, What::OnDedicatedGpu, Some(runner)),
            [&runner.to_string_lossy(), "sample", "--flag"]
        );
        // Without a dedicated card, the same command.
        assert_eq!(
            line(&plain, What::OnDedicatedGpu, None),
            ["sample", "--flag"]
        );
        let text = "[Desktop Entry]\nType=Application\nName=Sample\nExec=sample\n\
                    PrefersNonDefaultGPU=true\n";
        let prefers = DesktopEntry::parse("s", Path::new("s.desktop"), text).expect("entry");
        assert!(prefers.prefers_dedicated_gpu);
        assert_eq!(line(&prefers, What::App, Some(runner))[1..], ["sample"]);
        assert_eq!(line(&prefers, What::App, None), ["sample"]);
    }

    #[test]
    fn the_new_window_runs_its_own_command() {
        let app = app("sample %U");
        assert_eq!(
            command_line(&app, What::App),
            Some(vec!["sample".to_owned()])
        );
        // `sample %U --new`: the field code goes, the action's own argument stays.
        assert_eq!(
            command_line(&app, What::NewWindow),
            Some(vec!["sample".to_owned(), "--new".to_owned()])
        );
        assert_eq!(
            command_line(&app, What::Action(0)),
            command_line(&app, What::NewWindow)
        );
        assert_eq!(command_line(&app, What::Action(1)), None);
    }

    #[test]
    fn without_a_new_window_action_the_application_is_started_again() {
        let text = "[Desktop Entry]\nType=Application\nName=Single\nExec=single %F\n";
        let app =
            DesktopEntry::parse("single", Path::new("single.desktop"), text).expect("application");
        assert_eq!(
            command_line(&app, What::NewWindow),
            Some(vec!["single".to_owned()]),
            "its Exec, without argument"
        );
    }

    #[test]
    fn a_launched_application_runs_without_a_shell() {
        let dir = std::env::temp_dir().join(format!("dock-launch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("directory");
        let marker = dir.join("lance; echo injecte");
        // A shell would run the second command; without one, `touch` gets one odd file name.
        let touch = app(&format!("touch \"{}\"", marker.display()));
        launch(&touch, What::App).expect("started");
        for _ in 0..100 {
            if marker.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(marker.exists());
        assert_eq!(std::fs::read_dir(&dir).expect("listed").count(), 1);
        let missing = app("/nonexistent/program");
        assert!(matches!(
            launch(&missing, What::App),
            Err(LaunchError::Spawn { .. })
        ));
    }

    #[test]
    fn the_applications_view_is_found_beside_the_programs_then_in_the_path() {
        let dir = std::env::temp_dir().join(format!("dock-apps-bin-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("directory");
        let var = |key: &str| (key == "SHERLOCKOS_BIN").then(|| dir.clone().into_os_string());
        assert_eq!(applications_program(var), PathBuf::from(APPLICATIONS));
        std::fs::write(dir.join(APPLICATIONS), b"").expect("program");
        assert_eq!(applications_program(var), dir.join(APPLICATIONS));
        assert_eq!(applications_program(|_| None), PathBuf::from(APPLICATIONS));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_launcher_is_found_beside_the_programs_then_in_the_path() {
        let dir = std::env::temp_dir().join(format!("dock-launcher-bin-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("directory");
        let var = |key: &str| (key == "SHERLOCKOS_BIN").then(|| dir.clone().into_os_string());
        assert_eq!(launcher_program(var), PathBuf::from(LAUNCHER));
        std::fs::write(dir.join(LAUNCHER), b"").expect("program");
        assert_eq!(launcher_program(var), dir.join(LAUNCHER));
        assert_eq!(launcher_program(|_| None), PathBuf::from(LAUNCHER));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
