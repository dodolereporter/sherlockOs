//! The « Conteneurs » page's view of Docker (lot D-26s): the engine and its version, the
//! containers (running or not) with their image and state, the room their images, containers,
//! volumes and build cache take; a container started or stopped. Everything goes through the
//! Docker Engine API on the system's socket, `/run/docker.sock` (group `docker`, ADR 0009,
//! #682): one HTTP/1.1 request per connection, bounded in time and size, as sherlockd's
//! containers server asks it (`sherlock/sherlockd/src/docker.rs`). No `docker` command, no
//! shell. Every request runs in a task, off the interface thread.
//!
//! Docker missing is a state of its own (ADR 0060): no `dockerd`, the Development module is not
//! there; its socket refusing, the service is stopped; the socket closed to this user, the
//! account is not (yet) in `docker`.

use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use iced::Task;
use serde_json::Value;

/// The API version asked for: Docker 20.10 and later.
pub const API: &str = "/v1.41";
/// Where Docker's documentation starts, opened with the default browser.
pub const DOCS: &str = "https://docs.docker.com/get-started/";
/// The longest wait for a read; for a start or a stop, which waits `STOP_SECONDS` for the
/// container to end before killing it.
const READ_TIMEOUT: Duration = Duration::from_secs(5);
const ACTION_TIMEOUT: Duration = Duration::from_secs(40);
const STOP_SECONDS: u32 = 10;
/// The longest wait for the room taken: Docker measures every volume.
const DISK_TIMEOUT: Duration = Duration::from_secs(60);
/// Bytes of a response body, of a header line, headers of a response, at most.
const MAX_BODY: usize = 8 * 1024 * 1024;
const MAX_LINE: usize = 8 * 1024;
const MAX_HEADERS: usize = 64;
/// Most containers shown, and the longest name or image kept.
pub const MAX_CONTAINERS: usize = 256;
const MAX_NAME: usize = 128;

/// Where Docker is: its socket, its daemon's program, and the `systemctl` that starts it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    pub socket: PathBuf,
    pub dockerd: PathBuf,
    pub systemctl: OsString,
}

impl Default for Paths {
    fn default() -> Self {
        Self {
            socket: PathBuf::from("/run/docker.sock"),
            dockerd: PathBuf::from("/usr/bin/dockerd"),
            systemctl: OsString::from("systemctl"),
        }
    }
}

/// What a container is doing, as Docker's `State` says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Running,
    Paused,
    Restarting,
    Exited,
    Created,
    Other,
}

impl State {
    fn parse(text: &str) -> Self {
        match text {
            "running" => Self::Running,
            "paused" => Self::Paused,
            "restarting" => Self::Restarting,
            "exited" | "dead" => Self::Exited,
            "created" => Self::Created,
            _ => Self::Other,
        }
    }

    /// It can be stopped: « Arrêter », else « Démarrer ».
    pub fn running(self) -> bool {
        matches!(self, Self::Running | Self::Paused | Self::Restarting)
    }
}

/// A container, as `GET /containers/json?all=1` gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Container {
    pub id: String,
    pub name: String,
    pub image: String,
    /// Its Compose project, when Compose made it.
    pub project: Option<String>,
    pub state: State,
}

/// The room Docker takes, in bytes (`GET /system/df`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Disk {
    pub images: u64,
    pub containers: u64,
    pub volumes: u64,
    pub cache: u64,
}

/// What a read finds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Engine {
    /// No `dockerd`: the Development module is not installed (ADR 0060).
    Absent,
    /// Installed, but its socket is not there or refuses: the service is stopped.
    Stopped,
    /// The socket is closed to this user: not in the group `docker`, or not since the login.
    Denied,
    Running {
        version: String,
        containers: Vec<Container>,
    },
}

#[derive(Debug, Clone)]
pub enum Msg {
    /// The page opens: Docker and the room it takes, read.
    Open,
    /// Read again: `READ_EVERY` of the energy page passed.
    Tick,
    Read(Box<Engine>),
    Disk(Option<Disk>),
    /// « Démarrer » or « Arrêter » of the container `id`; Docker did it, or refused.
    Toggle(String),
    Toggled(String, bool),
    /// « Démarrer » the service; systemd took it, or polkit refused.
    StartService,
    ServiceStarted(bool),
}

/// The page's state.
#[derive(Debug, Default)]
pub struct Containers {
    pub paths: Paths,
    /// Nothing read yet.
    pub read: Option<Engine>,
    pub disk: Option<Disk>,
    /// The container being started or stopped: its buttons wait.
    pub busy: Option<String>,
    /// The container Docker refused to start or stop last: its line says so.
    pub failed: Option<String>,
    /// systemd or polkit refused to start the service.
    pub start_refused: bool,
    /// The service was asked to start and has not answered yet.
    pub starting: bool,
}

impl Containers {
    pub fn update(&mut self, message: Msg) -> Task<Msg> {
        match message {
            Msg::Open => {
                self.failed = None;
                self.start_refused = false;
                return Task::batch([self.read(), self.read_disk()]);
            }
            Msg::Tick => {
                // A change of ours on its way shows itself once done.
                if self.busy.is_none() {
                    return self.read();
                }
            }
            Msg::Read(engine) => {
                let running = matches!(*engine, Engine::Running { .. });
                let was = matches!(self.read, Some(Engine::Running { .. }));
                self.read = Some(*engine);
                // Docker just answered: the room it takes, now that it can be asked.
                if running && !was && self.disk.is_none() {
                    return self.read_disk();
                }
            }
            Msg::Disk(disk) => self.disk = disk,
            Msg::Toggle(id) => {
                let Some(Engine::Running { containers, .. }) = &self.read else {
                    return Task::none();
                };
                let Some(container) = containers.iter().find(|c| c.id == id) else {
                    return Task::none();
                };
                if self.busy.is_some() {
                    return Task::none();
                }
                let action = match container.state.running() {
                    true => format!("/containers/{id}/stop?t={STOP_SECONDS}"),
                    false => format!("/containers/{id}/start"),
                };
                self.busy = Some(id.clone());
                self.failed = None;
                let socket = self.paths.socket.clone();
                return Task::perform(
                    async move {
                        let done = matches!(
                            request(&socket, "POST", &action, ACTION_TIMEOUT),
                            Ok((204 | 304, _))
                        );
                        (id, done)
                    },
                    |(id, done)| Msg::Toggled(id, done),
                );
            }
            Msg::Toggled(id, done) => {
                self.busy = None;
                if !done {
                    tracing::warn!(container = %id, "docker refused to start or stop it");
                    self.failed = Some(id);
                }
                return self.read();
            }
            Msg::StartService => {
                self.start_refused = false;
                self.starting = true;
                let systemctl = self.paths.systemctl.clone();
                return Task::perform(
                    async move { start_service(&systemctl) },
                    Msg::ServiceStarted,
                );
            }
            Msg::ServiceStarted(done) => {
                self.start_refused = !done;
                self.starting = false;
                return self.read();
            }
        }
        Task::none()
    }

    fn read(&self) -> Task<Msg> {
        let paths = self.paths.clone();
        Task::perform(async move { read(&paths) }, |engine| {
            Msg::Read(Box::new(engine))
        })
    }

    fn read_disk(&self) -> Task<Msg> {
        let socket = self.paths.socket.clone();
        Task::perform(async move { disk(&socket) }, Msg::Disk)
    }
}

/// Starts `docker.service` without waiting for it: polkit asks an administrator's password
/// (systemd's `manage-units`), and a refusal is said at once.
fn start_service(systemctl: &OsString) -> bool {
    let status = Command::new(systemctl)
        .args(["start", "--no-block", "docker.service"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .status();
    match status {
        Ok(status) => status.success(),
        Err(error) => {
            tracing::warn!(%error, "systemctl did not run");
            false
        }
    }
}

/// Docker as it is now: missing, stopped, closed to this user, or running with its containers.
pub fn read(paths: &Paths) -> Engine {
    use std::io::ErrorKind;
    let version = match request(&paths.socket, "GET", "/version", READ_TIMEOUT) {
        Ok((200, body)) => serde_json::from_slice::<Value>(&body)
            .ok()
            .and_then(|v| v.get("Version")?.as_str().map(|s| clip(s, 32)))
            .unwrap_or_default(),
        Ok((status, _)) => {
            tracing::warn!(status, "docker answered /version with an error");
            String::new()
        }
        Err(error) => {
            return match error.kind() {
                _ if !paths.dockerd.exists() => Engine::Absent,
                ErrorKind::PermissionDenied => Engine::Denied,
                _ => Engine::Stopped,
            };
        }
    };
    let containers = match request(&paths.socket, "GET", "/containers/json?all=1", READ_TIMEOUT) {
        Ok((200, body)) => containers(&body),
        other => {
            tracing::warn!(?other, "docker did not list the containers");
            Vec::new()
        }
    };
    Engine::Running {
        version,
        containers,
    }
}

/// The containers of a `/containers/json` answer, running first, then by name.
pub fn containers(body: &[u8]) -> Vec<Container> {
    let Ok(Value::Array(list)) = serde_json::from_slice::<Value>(body) else {
        return Vec::new();
    };
    let mut found: Vec<Container> = list
        .iter()
        .filter_map(|c| {
            let id = c.get("Id")?.as_str()?;
            if !valid_id(id) {
                return None;
            }
            let name = c
                .get("Names")
                .and_then(|n| n.get(0))
                .and_then(Value::as_str)
                .map_or_else(
                    || id[..12].to_owned(),
                    |n| n.trim_start_matches('/').to_owned(),
                );
            let image = c.get("Image").and_then(Value::as_str).unwrap_or_default();
            // An image without a tag is named by its digest: its first twelve digits.
            let image = match image.strip_prefix("sha256:") {
                Some(digest) => digest.chars().take(12).collect(),
                None => image.to_owned(),
            };
            let project = c
                .get("Labels")
                .and_then(|l| l.get("com.docker.compose.project"))
                .and_then(Value::as_str)
                .map(|p| clip(p, MAX_NAME));
            Some(Container {
                id: id.to_owned(),
                name: clip(&name, MAX_NAME),
                image: clip(&image, MAX_NAME),
                project,
                state: State::parse(c.get("State").and_then(Value::as_str).unwrap_or("")),
            })
        })
        .take(MAX_CONTAINERS)
        .collect();
    found.sort_by(|a, b| (!a.state.running(), &a.name).cmp(&(!b.state.running(), &b.name)));
    found
}

/// The room Docker takes: `None` when it does not answer.
pub fn disk(socket: &Path) -> Option<Disk> {
    match request(socket, "GET", "/system/df", DISK_TIMEOUT) {
        Ok((200, body)) => disk_of(&body),
        _ => None,
    }
}

/// The room of a `/system/df` answer: the images' layers, each container's own layer, each
/// volume Docker could measure (`-1` otherwise), the build cache not shared with an image.
pub fn disk_of(body: &[u8]) -> Option<Disk> {
    let value: Value = serde_json::from_slice(body).ok()?;
    let size = |v: Option<&Value>| v.and_then(Value::as_i64).map_or(0, |n| n.max(0) as u64);
    let sum = |list: &str, of: &dyn Fn(&Value) -> u64| -> u64 {
        value
            .get(list)
            .and_then(Value::as_array)
            .map_or(0, |items| items.iter().map(of).sum())
    };
    Some(Disk {
        images: size(value.get("LayersSize")),
        containers: sum("Containers", &|c| size(c.get("SizeRw"))),
        volumes: sum("Volumes", &|v| {
            size(v.get("UsageData").and_then(|u| u.get("Size")))
        }),
        cache: sum(
            "BuildCache",
            &|b| match b.get("Shared").and_then(Value::as_bool) {
                Some(true) => 0,
                _ => size(b.get("Size")),
            },
        ),
    })
}

/// A container's id as Docker gives it: 64 lowercase hexadecimal digits. Only such an id goes
/// into a request's path.
fn valid_id(id: &str) -> bool {
    id.len() == 64
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// `text` cut to `max` characters.
fn clip(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// `method` on `path` (under [`API`]) through the socket, without a body: the status and the
/// body. An error says why the socket could not be asked: absent, refused, closed to this user.
pub fn request(
    socket: &Path,
    method: &str,
    path: &str,
    timeout: Duration,
) -> std::io::Result<(u16, Vec<u8>)> {
    let mut stream = UnixStream::connect(socket)?;
    stream.set_read_timeout(Some(timeout))?;
    stream.set_write_timeout(Some(timeout))?;
    let head = format!(
        "{method} {API}{path} HTTP/1.1\r\nHost: docker\r\nUser-Agent: control-room\r\n\
         Connection: close\r\nContent-Length: 0\r\n\r\n"
    );
    stream.write_all(head.as_bytes())?;
    read_response(BufReader::new(stream))
        .map_err(|why| std::io::Error::new(std::io::ErrorKind::InvalidData, why))
}

/// One line, CRLF or LF, of `MAX_LINE` bytes at most.
fn line(reader: &mut impl BufRead) -> Result<String, &'static str> {
    let mut bytes = Vec::new();
    reader
        .take(MAX_LINE as u64 + 1)
        .read_until(b'\n', &mut bytes)
        .map_err(|_| "read interrupted")?;
    if bytes.len() > MAX_LINE || !bytes.ends_with(b"\n") {
        return Err("line too long or cut");
    }
    let text = String::from_utf8(bytes).map_err(|_| "not text")?;
    Ok(text.trim_end_matches(['\r', '\n']).to_owned())
}

/// A response: its status line, its headers, its body (`Content-Length`, chunked, or up to
/// the end) within `MAX_BODY`.
pub fn read_response(mut reader: impl BufRead) -> Result<(u16, Vec<u8>), &'static str> {
    let status = line(&mut reader)?;
    let mut parts = status.splitn(3, ' ');
    let (Some(version), Some(code)) = (parts.next(), parts.next()) else {
        return Err("no status");
    };
    if !version.starts_with("HTTP/1.") {
        return Err("not HTTP/1");
    }
    let status: u16 = code.parse().map_err(|_| "invalid status")?;
    let (mut length, mut chunked) = (None, false);
    for n in 0.. {
        if n == MAX_HEADERS {
            return Err("too many headers");
        }
        let header = line(&mut reader)?;
        if header.is_empty() {
            break;
        }
        let Some((name, value)) = header.split_once(':') else {
            return Err("invalid header");
        };
        let value = value.trim();
        if name.eq_ignore_ascii_case("content-length") {
            let n: usize = value.parse().map_err(|_| "invalid length")?;
            if n > MAX_BODY {
                return Err("response too large");
            }
            length = Some(n);
        } else if name.eq_ignore_ascii_case("transfer-encoding") {
            chunked = value.eq_ignore_ascii_case("chunked");
        }
    }
    let mut body = Vec::new();
    if chunked {
        loop {
            let size = line(&mut reader)?;
            let size = size.split(';').next().unwrap_or("").trim();
            if size.len() > 8 {
                return Err("chunk too large");
            }
            let size = usize::from_str_radix(size, 16).map_err(|_| "invalid chunk")?;
            if size == 0 {
                break;
            }
            if body.len() + size > MAX_BODY {
                return Err("response too large");
            }
            let start = body.len();
            body.resize(start + size, 0);
            reader
                .read_exact(&mut body[start..])
                .map_err(|_| "chunk cut")?;
            line(&mut reader)?;
        }
    } else if let Some(length) = length {
        body.resize(length, 0);
        reader.read_exact(&mut body).map_err(|_| "response cut")?;
    } else if status != 204 && status != 304 {
        reader
            .take(MAX_BODY as u64 + 1)
            .read_to_end(&mut body)
            .map_err(|_| "response cut")?;
        if body.len() > MAX_BODY {
            return Err("response too large");
        }
    }
    Ok((status, body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_response_is_read_whole_chunked_or_bounded() {
        let read = |text: &[u8]| read_response(BufReader::new(text));
        assert_eq!(
            read(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nOK").unwrap(),
            (200, b"OK".to_vec())
        );
        assert_eq!(
            read(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\n[]\r\n0\r\n\r\n")
                .unwrap(),
            (200, b"[]".to_vec())
        );
        assert_eq!(
            read(b"HTTP/1.1 204 No Content\r\n\r\n").unwrap(),
            (204, Vec::new())
        );
        assert!(read(b"SSH-2.0\r\n\r\n").is_err());
        assert!(read(b"HTTP/1.1 200 OK\r\nContent-Length: 99999999999\r\n\r\n").is_err());
        assert!(read(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\nOK").is_err());
    }

    #[test]
    fn the_containers_and_the_room_are_read_from_docker_s_answers() {
        let id = |c: char| c.to_string().repeat(64);
        let body = format!(
            r#"[{{"Id":"{}","Names":["/shop-db-1"],"Image":"postgres:16","State":"exited",
                "Labels":{{"com.docker.compose.project":"shop"}}}},
               {{"Id":"{}","Names":["/front-next"],"Image":"sha256:0123456789abcdef0123","State":"running","Labels":{{}}}},
               {{"Id":"../../x","Names":["/evil"],"Image":"x","State":"running"}}]"#,
            id('a'),
            id('b')
        );
        let found = containers(body.as_bytes());
        assert_eq!(found.len(), 2, "an id that is not Docker's is left out");
        assert_eq!(found[0].name, "front-next", "running first");
        assert_eq!(found[0].image, "0123456789ab");
        assert_eq!(found[0].state, State::Running);
        assert_eq!(found[1].project.as_deref(), Some("shop"));
        assert_eq!(found[1].state, State::Exited);
        assert!(containers(b"{}").is_empty());

        let df = br#"{"LayersSize":4200000000,"Containers":[{"SizeRw":1000},{"SizeRw":500}],
            "Volumes":[{"UsageData":{"Size":2000}},{"UsageData":{"Size":-1}}],
            "BuildCache":[{"Size":300,"Shared":false},{"Size":900,"Shared":true}]}"#;
        assert_eq!(
            disk_of(df),
            Some(Disk {
                images: 4_200_000_000,
                containers: 1500,
                volumes: 2000,
                cache: 300,
            })
        );
        assert_eq!(disk_of(b"nope"), None);
    }
}
