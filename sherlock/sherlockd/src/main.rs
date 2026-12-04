//! Sherlock daemon. It has no service to provide yet: it can run a demonstration with the fake
//! model (`--demo`) or with Claude Code (`--claude-code`), serve the proxy (`--proxy`) and the
//! test MCP server (`--test-server`).

use std::io::Write;
use std::time::Duration;

use anyhow::{Context, bail};
use serde_json::json;
use sherlockd::agent::{Agent, AgentConfig};
use sherlockd::broker::{Broker, Consent, Journal, Nobody};
use sherlockd::claude_code::{ClaudeCode, ClaudeCodeConfig};
use sherlockd::games::Places as GamePlaces;
use sherlockd::mcp::{McpClient, McpServers, ServerConfig, ToolHost};
use sherlockd::model::{Message, ModelReply, ModelRequest, ToolCall};
use sherlockd::pacman::Pacman;
use sherlockd::project::Served;
use sherlockd::proxy;
use sherlockd::scripted::ScriptedProvider;
use sherlockd::test_server::{self, Mode};
use sherlockd::window::CompositorWindow;
use sherlockd::windows_server::{self, Compositor};
use sherlockd::{
    containers_server, files_server, games_server, packages_server, services_server,
    settings_server,
};
use tracing_subscriber::EnvFilter;

const USAGE: &str = "usage: sherlockd --demo | --claude-code < request | --ask < request | --proxy \
     | --test-server [case] | --windows-server <socket> \
     | --files-server [--settings <file>] [--project <folder>] \
     | --clipboard-server <socket> \
     | --containers-server [--socket <path>] | --services-server | --settings-server \
     | --system-server | --notifications-server \
     | --packages-server | --games-server [<socket>] | --watch \
     | --memory-server [--project <file>] \
     | --sandboxes-server [--home <folder>] [--bwrap <program>] [--memory-max <MiB>]";

/// The longest request read on standard input.
const MAX_REQUEST_BYTES: u64 = 64 * 1024;

/// Who Sherlock is and how he speaks, in the session's language (ADR 0047): he answers in it.
fn system() -> String {
    sherlock_ui::t!("sherlock-system")
}

fn main() -> anyhow::Result<()> {
    // Logs on standard error: standard output carries the MCP protocol or the conversation.
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();
    // The session's language: Sherlock answers in it (ADR 0047).
    sherlock_ui::i18n::init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["--demo"] => demo(),
        // Never in the arguments: every local account reads them (`ps`, `/proc/*/cmdline`).
        ["--claude-code"] => claude_code(&read_request(std::io::stdin().lock())?),
        // The shell's panel (A-19): the request on standard input, the events as JSON lines.
        ["--ask"] => ask(&read_input(std::io::stdin().lock())?),
        ["--claude-code", _] | ["--ask", _] => {
            bail!("the request is read on standard input, never in the arguments")
        }
        ["--proxy"] => serve_proxy(CompositorWindow::of_session(), None, &Served::default()),
        // Claude Code starts the proxy without the Wayland variables: the socket of the
        // consent window is given to it (A-11c), and the session of the panel's conversation
        // its journal lines carry (A-20e), then the folder and memory of its project (A-28g).
        ["--proxy", "--consent", path] => serve_proxy(
            Some(CompositorWindow::at(std::path::Path::new(path))),
            None,
            &Served::default(),
        ),
        ["--proxy", "--session", session, project @ ..] => serve_proxy(
            CompositorWindow::of_session(),
            Some(session),
            &Served::parse(project).context(USAGE)?,
        ),
        [
            "--proxy",
            "--consent",
            path,
            "--session",
            session,
            project @ ..,
        ] => serve_proxy(
            Some(CompositorWindow::at(std::path::Path::new(path))),
            Some(session),
            &Served::parse(project).context(USAGE)?,
        ),
        // Started by the session: the watchers and their alerts (A-22).
        ["--watch"] => sherlockd::watch::run(
            &sherlockd::watch::Places::of_session(),
            &sherlockd::watch::Settings::default(),
        )
        .context("watchers"),
        ["--test-server"] => test_server::run(Mode::Normal).context("test server"),
        ["--test-server", "--trace", trace] => {
            test_server::run_traced(Mode::Normal, Some(std::path::Path::new(trace)))
                .context("test server")
        }
        ["--test-server", case] => {
            let mode = Mode::from_arg(case).with_context(|| format!("unknown case: {case}"))?;
            test_server::run(mode).context("test server")
        }
        // Started by sherlockd itself, with the compositor's windows socket (A-12).
        ["--windows-server", socket] => {
            windows_server::run(&Compositor::at(std::path::Path::new(socket)))
                .context("windows server")
        }
        // For the tests, whose fake compositor is the test itself.
        ["--windows-server", "--any-peer", socket] => {
            let compositor = Compositor::at(std::path::Path::new(socket)).trusting_any_program();
            windows_server::run(&compositor).context("windows server")
        }
        // Started by sherlockd itself, in the folders of the session's settings (A-13), and
        // the folder of the conversation's project (A-28g).
        ["--files-server"] => files_server::run(None, None).context("files server"),
        ["--files-server", "--project", folder] => {
            files_server::run(None, Some(std::path::Path::new(folder))).context("files server")
        }
        ["--files-server", "--settings", settings] => {
            files_server::run(Some(std::path::Path::new(settings)), None).context("files server")
        }
        [
            "--files-server",
            "--settings",
            settings,
            "--project",
            folder,
        ] => files_server::run(
            Some(std::path::Path::new(settings)),
            Some(std::path::Path::new(folder)),
        )
        .context("files server"),
        // Started by sherlockd itself, on the session's Docker or Podman daemon (A-14).
        ["--containers-server"] => containers_server::run(None).context("containers server"),
        ["--containers-server", "--socket", socket] => {
            containers_server::run(Some(std::path::Path::new(socket))).context("containers server")
        }
        // Started by sherlockd itself, on the machine's /proc and /sys (A-31b).
        ["--system-server"] => {
            sherlockd::system_server::run(&sherlockd::system_server::Places::default())
                .context("system server")
        }
        // Started by sherlockd itself, on the session's and the system's systemd (A-16).
        ["--services-server"] => {
            services_server::run(&services_server::Places::default()).context("services server")
        }
        // For the tests: private buses and a fake journalctl.
        [
            "--services-server",
            "--user-bus",
            user,
            "--system-bus",
            system,
            "--journalctl",
            program,
        ] => {
            let places = services_server::Places {
                user_bus: Some((*user).to_owned()),
                system_bus: Some((*system).to_owned()),
                journalctl: Some(std::path::PathBuf::from(program)),
            };
            services_server::run(&places).context("services server")
        }
        // Started by sherlockd itself, on the session's notification daemon (A-27).
        ["--notifications-server"] => sherlockd::notifications_server::run(
            &sherlockd::notifications_server::Places::default(),
        )
        .context("notifications server"),
        // For the tests: a private bus and a Do not disturb file of their own.
        [
            "--notifications-server",
            "--bus",
            bus,
            "--do-not-disturb",
            file,
        ] => {
            let places = sherlockd::notifications_server::Places {
                bus: Some((*bus).to_owned()),
                do_not_disturb: Some(std::path::PathBuf::from(file)),
            };
            sherlockd::notifications_server::run(&places).context("notifications server")
        }
        // Started by sherlockd itself, on the session's settings (A-17).
        ["--settings-server"] => {
            settings_server::run(&settings_server::Places::default()).context("settings server")
        }
        // For the tests: a configuration folder, a fake pactl and a private system bus.
        [
            "--settings-server",
            "--config-home",
            home,
            "--pactl",
            pactl,
            "--system-bus",
            bus,
        ] => {
            let places = settings_server::Places {
                config_home: Some(std::path::PathBuf::from(home)),
                pactl: Some(std::ffi::OsString::from(pactl)),
                system_bus: Some((*bus).to_owned()),
            };
            settings_server::run(&places).context("settings server")
        }
        // Started by sherlockd itself, with the compositor's windows socket for the activation
        // tokens when there is one (A-18).
        ["--games-server"] => {
            let places = GamePlaces::of_session().context("no home folder")?;
            games_server::run(&places, None).context("games server")
        }
        ["--games-server", socket] => {
            let places = GamePlaces::of_session().context("no home folder")?;
            let compositor = Compositor::at(std::path::Path::new(socket));
            games_server::run(&places, Some(&compositor)).context("games server")
        }
        // For the tests: a home, a /sys, fake launchers and a fake compositor of their own.
        [
            "--games-server",
            "--home",
            home,
            "--sys",
            sys,
            "--path",
            path,
            "--any-peer",
            socket,
        ] => {
            let places = GamePlaces::at(
                std::path::Path::new(home),
                std::path::Path::new(sys),
                std::path::Path::new(path),
            );
            let compositor = Compositor::at(std::path::Path::new(socket)).trusting_any_program();
            games_server::run(&places, Some(&compositor)).context("games server")
        }
        // Started by sherlockd itself, on the system's pacman and sherlockos-update, through
        // polkit (A-15, A-15p).
        ["--packages-server"] => {
            packages_server::run(&Pacman::default()).context("packages server")
        }
        // For the tests: a fake pacman, vercmp, pkexec and sherlockos-update.
        [
            "--packages-server",
            "--pacman",
            pacman,
            "--vercmp",
            vercmp,
            "--pkexec",
            pkexec,
            "--update",
            update,
            "--update-state",
            update_state,
        ] => {
            let pacman = Pacman {
                pacman: std::path::PathBuf::from(pacman),
                vercmp: std::path::PathBuf::from(vercmp),
                pkexec: std::path::PathBuf::from(pkexec),
                update: std::path::PathBuf::from(update),
                update_state: std::path::PathBuf::from(update_state),
            };
            packages_server::run(&pacman).context("packages server")
        }
        // Started by sherlockd itself, on the user's local memory (A-23).
        ["--memory-server"] => {
            let path = sherlockd::memory::default_path().context("no state folder")?;
            sherlockd::memory::run(&path, None).context("memory server")
        }
        // In a project's conversation (A-28g), the project's memory beside it.
        ["--memory-server", "--project", project] => {
            let path = sherlockd::memory::default_path().context("no state folder")?;
            sherlockd::memory::run(&path, Some(std::path::Path::new(project)))
                .context("memory server")
        }
        // Started by sherlockd itself, on the compositor's shell socket (A-26).
        ["--sandboxes-server", options @ ..] => {
            let places = sherlockd::sandboxes_server::Places::from_args(options).context(USAGE)?;
            sherlockd::sandboxes_server::run(&places).context("sandboxes server")
        }
        ["--clipboard-server", socket] => {
            let history = sherlockd::clipboard_server::History::at(std::path::Path::new(socket));
            sherlockd::clipboard_server::run(&history).context("clipboard server")
        }
        // For the tests: a fake compositor.
        ["--clipboard-server", "--any-peer", socket] => {
            let history = sherlockd::clipboard_server::History::at(std::path::Path::new(socket))
                .trusting_any_program();
            sherlockd::clipboard_server::run(&history).context("clipboard server")
        }
        // For the tests: a memory file of their own.
        ["--memory-server", "--file", file] => {
            sherlockd::memory::run(std::path::Path::new(file), None).context("memory server")
        }
        ["--memory-server", "--file", file, "--project", project] => sherlockd::memory::run(
            std::path::Path::new(file),
            Some(std::path::Path::new(project)),
        )
        .context("memory server"),
        _ => bail!("{USAGE}"),
    }
}

fn runtime() -> anyhow::Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("creating the runtime")
}

fn exe() -> anyhow::Result<String> {
    let exe = std::env::current_exe().context("path of sherlockd")?;
    let exe = exe
        .to_str()
        .context("path of sherlockd is not valid UTF-8")?;
    Ok(exe.to_owned())
}

/// Sherlock's MCP servers: the test server, the files (A-13), containers (A-14), packages (A-15),
/// services (A-16), settings (A-17), games (A-18) and sandboxes (A-29) servers and, in a Wayland
/// session, the
/// windows (A-12) and clipboard (A-26) servers, all ours: their annotations are trusted
/// (ADR 0015).
async fn servers(
    window: Option<CompositorWindow>,
    session: Option<&str>,
    project: &Served,
) -> anyhow::Result<McpServers> {
    let exe = exe()?;
    // The windows of the session (A-12), through the compositor's windows socket.
    let windows = window.as_ref().and_then(CompositorWindow::windows_socket);
    // What the user copied (A-26), through the compositor's shell socket.
    let shell = window.as_ref().and_then(CompositorWindow::shell_socket);
    let config = ServerConfig::new("test", &exe, &["--test-server"])
        .timeout(Duration::from_secs(5))
        .ours();
    let client = McpClient::spawn(&config).await?;
    // The compositor's consent window asks the user (A-11c); outside a Wayland session, nobody
    // is asked and only reads run. Every decision is journaled; without a journal, reads still
    // run, actions never.
    let journal = match Journal::default_path().map(|path| Journal::open(&path)) {
        Some(Ok(journal)) => journal,
        Some(Err(error)) => {
            tracing::error!(%error, "consent journal unavailable: actions refused");
            Journal::none()
        }
        None => Journal::none(),
    };
    let journal = match session {
        Some(session) => journal.for_session(session),
        None => journal,
    };
    let consent: Box<dyn Consent> = match window {
        Some(window) => Box::new(window),
        None => Box::new(Nobody),
    };
    // A plan proposed by the model is accepted at once (A-21).
    let mut servers = McpServers::with_broker(Broker::new(consent, journal)).offering_plans();
    servers.add(client).await.context("tool discovery")?;
    // The files of the allowed folders (A-13), and of the conversation's project (A-28g).
    let config = ServerConfig::new("files", &exe, &project.files_args())
        .timeout(Duration::from_secs(30))
        .ours();
    match McpClient::spawn(&config).await {
        Ok(client) => servers.add(client).await.context("files tools")?,
        Err(error) => tracing::warn!(%error, "no files server"),
    }
    // The containers of the Docker or Podman daemon (A-14).
    let config = ServerConfig::new("containers", &exe, &["--containers-server"])
        .timeout(Duration::from_secs(60))
        .ours();
    match McpClient::spawn(&config).await {
        Ok(client) => servers.add(client).await.context("containers tools")?,
        Err(error) => tracing::warn!(%error, "no containers server"),
    }
    // The packages of the system, on pacman (A-15, A-15p): applying a plan waits for polkit's
    // password, the downloads and pacman's transaction, 30 minutes at most.
    let config = ServerConfig::new("packages", &exe, &["--packages-server"])
        .timeout(Duration::from_secs(32 * 60))
        .ours();
    match McpClient::spawn(&config).await {
        Ok(client) => servers.add(client).await.context("packages tools")?,
        Err(error) => tracing::warn!(%error, "no packages server"),
    }
    // The systemd units of the user and of the system, and their journal (A-16).
    let config = ServerConfig::new("services", &exe, &["--services-server"])
        .timeout(Duration::from_secs(120))
        .ours();
    match McpClient::spawn(&config).await {
        Ok(client) => servers.add(client).await.context("services tools")?,
        Err(error) => tracing::warn!(%error, "no services server"),
    }
    // The machine's state and its programs (A-31b): a program stopped with a consent.
    let config = ServerConfig::new("system", &exe, &["--system-server"])
        .timeout(Duration::from_secs(10))
        .ours();
    match McpClient::spawn(&config).await {
        Ok(client) => servers.add(client).await.context("system tools")?,
        Err(error) => tracing::warn!(%error, "no system server"),
    }
    // The user's local memory (A-23): read freely, a fact kept with a consent; and the
    // project's (A-28g).
    let config = ServerConfig::new("memory", &exe, &project.memory_args())
        .timeout(Duration::from_secs(10))
        .ours();
    match McpClient::spawn(&config).await {
        Ok(client) => servers.add(client).await.context("memory tools")?,
        Err(error) => tracing::warn!(%error, "no memory server"),
    }
    // The notifications (A-27): read and sent, each with a consent.
    let config = ServerConfig::new("notifications", &exe, &["--notifications-server"])
        .timeout(Duration::from_secs(10))
        .ours();
    match McpClient::spawn(&config).await {
        Ok(client) => servers.add(client).await.context("notifications tools")?,
        Err(error) => tracing::warn!(%error, "no notifications server"),
    }
    // The throwaway sandboxes (A-29): a command runs 600 s at most, then its sandbox is killed.
    let config = ServerConfig::new("sandboxes", &exe, &["--sandboxes-server"])
        .timeout(Duration::from_secs(
            sherlockd::sandboxes_server::MAX_DELAY + 30,
        ))
        .ours();
    match McpClient::spawn(&config).await {
        Ok(client) => servers.add(client).await.context("sandboxes tools")?,
        Err(error) => tracing::warn!(%error, "no sandboxes server"),
    }
    // Every setting of Control Room, by its functions (A-17).
    let config = ServerConfig::new("settings", &exe, &["--settings-server"])
        .timeout(Duration::from_secs(90))
        .ours();
    match McpClient::spawn(&config).await {
        Ok(client) => servers.add(client).await.context("settings tools")?,
        Err(error) => tracing::warn!(%error, "no settings server"),
    }
    // The games and their launchers (A-18), the windows socket giving the activation tokens.
    let socket = windows.as_deref().and_then(std::path::Path::to_str);
    let args: Vec<&str> = std::iter::once("--games-server").chain(socket).collect();
    let config = ServerConfig::new("games", &exe, &args)
        .timeout(Duration::from_secs(60))
        .ours();
    match McpClient::spawn(&config).await {
        Ok(client) => servers.add(client).await.context("games tools")?,
        Err(error) => tracing::warn!(%error, "no games server"),
    }
    // What the user copied (A-26): each call asked.
    if let Some(socket) = shell.as_deref().and_then(std::path::Path::to_str) {
        let config = ServerConfig::new("clipboard", &exe, &["--clipboard-server", socket])
            .timeout(Duration::from_secs(10))
            .ours();
        match McpClient::spawn(&config).await {
            Ok(client) => servers.add(client).await.context("clipboard tools")?,
            Err(error) => tracing::warn!(%error, "no clipboard server"),
        }
    }
    if let Some(socket) = windows.as_deref().and_then(std::path::Path::to_str) {
        let config = ServerConfig::new("windows", &exe, &["--windows-server", socket])
            .timeout(Duration::from_secs(10))
            .ours();
        match McpClient::spawn(&config).await {
            Ok(client) => servers.add(client).await.context("windows tools")?,
            Err(error) => tracing::warn!(%error, "no windows server"),
        }
    }
    Ok(servers)
}

/// The request on `input`, to its end: `MAX_REQUEST_BYTES` at most, in UTF-8, not empty.
fn read_request(input: impl std::io::Read) -> anyhow::Result<String> {
    use std::io::Read as _;
    let mut bytes = Vec::new();
    input
        .take(MAX_REQUEST_BYTES + 1)
        .read_to_end(&mut bytes)
        .context("reading the request")?;
    if bytes.len() as u64 > MAX_REQUEST_BYTES {
        bail!("request longer than {MAX_REQUEST_BYTES} bytes");
    }
    let request = String::from_utf8(bytes).context("request not in UTF-8")?;
    let request = request.trim();
    if request.is_empty() {
        bail!("empty request on standard input");
    }
    Ok(request.to_owned())
}

/// The shell's input on `input`: `shell::MAX_INPUT_BYTES` at most.
fn read_input(input: impl std::io::Read) -> anyhow::Result<sherlockd::shell::Input> {
    use std::io::Read as _;
    let mut bytes = Vec::new();
    let max = sherlockd::shell::MAX_INPUT_BYTES as u64;
    input
        .take(max + 1)
        .read_to_end(&mut bytes)
        .context("reading the request")?;
    sherlockd::shell::Input::parse(&bytes).context("empty, too long or not UTF-8 request")
}

/// Writes `events` as JSON lines, at once: the lock of standard output keeps lines whole.
fn emit(events: Vec<serde_json::Value>) {
    let mut stdout = std::io::stdout().lock();
    for event in events {
        let _ = writeln!(stdout, "{event}");
        // The state its presences show (A-24).
        if let Some(state) = sherlockd::shell::mascot(&event)
            && let Err(error) = sherlock_state::publish_session(state)
        {
            tracing::debug!(%error, "state not published");
        }
    }
    let _ = stdout.flush();
}

/// The shell's request (A-19): the conversation as JSON lines, as it happens, the steps
/// following the consent journal, then the answer or why there is none.
fn ask(input: &sherlockd::shell::Input) -> anyhow::Result<()> {
    use sherlockd::shell::{Events, Follower, reason};
    use std::sync::{Arc, Mutex, PoisonError};
    runtime()?.block_on(async {
        // The project of the conversation (A-28g): its instructions in the system's, its
        // folder and memory for the proxy's servers.
        let places = sherlockd::folders::Places::of_session();
        let project = input
            .project
            .clone()
            .zip(places.as_ref())
            .map(|(project, places)| project.checked(places))
            .unwrap_or_default();
        // The plan announced first, for the shell's panel (lot A-19e).
        let system = format!(
            "{} {}{}",
            system(),
            sherlockd::shell::PLAN_INSTRUCTIONS,
            project.system()
        );
        let mut config = ClaudeCodeConfig::new(&exe()?, &system);
        // The words as they are written, for the application and the launcher (lot A-28c).
        config.partial = true;
        if let Some(path) =
            CompositorWindow::of_session().and_then(|w| w.path().to_str().map(String::from))
        {
            config.proxy_args = vec!["--proxy".into(), "--consent".into(), path];
        }
        // The conversation's session, the panel's, or one of this request's own: the proxy
        // writes it on each journal line, and only those lines count here (A-20e).
        let session = input
            .session
            .clone()
            .unwrap_or_else(sherlockd::broker::new_session);
        config
            .proxy_args
            .extend(["--session".into(), session.clone()]);
        config.proxy_args.extend(project.proxy_args());
        let mut claude = ClaudeCode::new(config);
        // The user's local memory and the project's, as data before the request (A-23).
        if let Some(path) = sherlockd::memory::default_path() {
            let project = project.memory.as_deref();
            claude.with_memory(sherlockd::memory::both_as_data(&path, project));
        }
        // The files the user attached (A-28f), read here, noted in the journal, as data.
        if !input.attachments.is_empty()
            && let Some(places) = &places
        {
            let mut journal = Journal::default_path()
                .and_then(|path| Journal::open(&path).ok())
                .map(|journal| journal.for_session(&session));
            let read = sherlockd::attachments::read_all(
                places,
                &input.attachments,
                &mut |path, size, read| {
                    if let Some(journal) = &mut journal
                        && let Err(error) =
                            journal.attached(&path.display().to_string(), size, read)
                    {
                        tracing::warn!(%error, "an attached file not noted");
                    }
                },
            );
            claude.with_attachments(sherlockd::attachments::as_data(&read));
        }
        for (request, answer) in &input.history {
            claude.remember(request, answer);
        }
        let events = Arc::new(Mutex::new(Events::default().for_session(&session)));
        let mut follower = Follower::new(Journal::default_path());
        let journal = {
            let events = events.clone();
            tokio::spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_millis(150)).await;
                    for line in follower.lines() {
                        let shown = events
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .journal(&line);
                        emit(shown);
                    }
                }
            })
        };
        emit(vec![json!({ "event": "started" })]);
        let shown = events.clone();
        let mut each = |message: &sherlockd::model::Message| {
            let lines = shown
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .message(message);
            emit(lines);
        };
        let mut delta = |text: &str| emit(vec![json!({ "event": "delta", "text": text })]);
        let answer = claude
            .ask_streaming(&input.request, &mut each, &mut delta)
            .await;
        journal.abort();
        let last = match answer {
            Ok(text) => json!({ "event": "answer", "text": text }),
            Err(error) => {
                tracing::warn!(%error, "no answer");
                json!({ "event": "failed", "reason": reason(&error), "message": error.to_string() })
            }
        };
        emit(vec![last]);
        Ok(())
    })
}

/// Serves the proxy on standard input and output, for Claude Code.
fn serve_proxy(
    window: Option<CompositorWindow>,
    session: Option<&str>,
    project: &Served,
) -> anyhow::Result<()> {
    // Started by Claude Code: never outlives it, even killed.
    sherlockd::process::die_with_own_parent().context("tying the proxy to Claude Code")?;
    runtime()?.block_on(async {
        let mut servers = servers(window, session, project).await?;
        let input = tokio::io::BufReader::new(tokio::io::stdin());
        let served = proxy::serve(input, tokio::io::stdout(), &mut servers).await;
        servers.shutdown().await;
        served.context("serving the proxy")
    })
}

/// Hands the request to Claude Code, plugged into the proxy, and prints the conversation.
fn claude_code(request: &str) -> anyhow::Result<()> {
    runtime()?.block_on(async {
        let mut config = ClaudeCodeConfig::new(&exe()?, &system());
        // The proxy asks the session's consent window: Claude Code does not pass it the
        // Wayland variables, so its socket goes in the proxy's arguments (A-11c).
        if let Some(path) =
            CompositorWindow::of_session().and_then(|w| w.path().to_str().map(String::from))
        {
            config.proxy_args = vec!["--proxy".into(), "--consent".into(), path];
        }
        let mut claude = ClaudeCode::new(config);
        let answer = claude.ask(request).await;
        print_history(claude.history())?;
        answer?;
        Ok(())
    })
}

/// Runs a fake model script against the test server and prints the conversation.
fn demo() -> anyhow::Result<()> {
    runtime()?.block_on(async {
        let servers = servers(CompositorWindow::of_session(), None, &Served::default()).await?;
        let mut out = std::io::stdout().lock();
        // The conversation is the command's output, not a log: it goes to stdout.
        writeln!(out, "Outils du serveur de test :")?;
        for tool in servers.tools() {
            writeln!(
                out,
                "  {} ({}) : {}",
                tool.name, tool.level, tool.description
            )?;
        }
        writeln!(out)?;
        drop(out);

        let mut agent = Agent::new(script(), servers, system(), AgentConfig::default());
        agent
            .ask("Répète « Bonjour » avec l'outil echo, puis vide la corbeille.")
            .await
            .context("conversation")?;
        print_history(agent.history())
    })
}

/// Prints the conversation on standard output: it is the command's output.
fn print_history(history: &[Message]) -> anyhow::Result<()> {
    let mut out = std::io::stdout().lock();
    for message in history {
        match message {
            Message::User(text) => writeln!(out, "Toi : {text}")?,
            Message::Assistant(ModelReply::Text(text)) => writeln!(out, "Sherlock : {text}")?,
            Message::Assistant(ModelReply::ToolCalls(calls)) => {
                for call in calls {
                    writeln!(out, "Sherlock appelle {} {}", call.name, call.arguments)?;
                }
            }
            Message::ToolResult {
                content,
                is_error: false,
                ..
            } => writeln!(out, "  résultat : {content}")?,
            Message::ToolResult {
                content,
                is_error: true,
                ..
            } => writeln!(out, "  refus : {content}")?,
        }
    }
    Ok(())
}

/// The fake model calls `echo`, then the unleveled tool, then answers with `echo`'s result.
fn script() -> ScriptedProvider {
    let call = |id: &str, name: &str, arguments| {
        ModelReply::ToolCalls(vec![ToolCall {
            id: id.into(),
            name: name.into(),
            arguments,
        }])
    };
    ScriptedProvider::new()
        .reply(call("1", "echo", json!({ "texte": "Bonjour" })))
        .reply(call("2", "vider_corbeille", json!({})))
        .then(|request: &ModelRequest<'_>| {
            let result = |id: &str| {
                request.messages.iter().find_map(|m| match m {
                    Message::ToolResult {
                        call_id, content, ..
                    } if call_id == id => Some(content.clone()),
                    _ => None,
                })
            };
            let echo = result("1").unwrap_or_default();
            let refusal = result("2").unwrap_or_default();
            ModelReply::Text(format!(
                "Le serveur de test répond « {echo} ». Je n'ai pas vidé la corbeille ({refusal})."
            ))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_request_comes_whole_and_bounded() {
        assert_eq!(
            read_request("  Range mes photos\n".as_bytes()).unwrap(),
            "Range mes photos"
        );
        assert!(read_request("\n".as_bytes()).is_err());
        assert!(read_request(&b"caf\xe9"[..]).is_err());
        let long = "a".repeat(MAX_REQUEST_BYTES as usize + 1);
        assert!(read_request(long.as_bytes()).is_err());
    }

    /// Lot I-09: Sherlock answers in the session's language.
    #[test]
    fn sherlock_is_told_to_answer_in_the_session_language() {
        use sherlock_ui::i18n::{Language, set_thread_language};
        assert!(system().contains("Réponds en français"));
        set_thread_language(Some(Language::English));
        assert!(system().contains("Answer in English"));
        set_thread_language(None);
    }
}
