//! Runs the steps of a checked plan, as root: the system's tools do the work (`sfdisk`,
//! `mkfs.fat`, `btrfstune`, `arch-chroot`, `grub-install`), each command and its output written
//! in the journal, each step announced as an event on the standard output.

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

use serde::Serialize;

use crate::{
    plan::Plan,
    steps::{self, Step},
};

/// The program of the migrations, in the installed system (package `sherlockos-update`).
const MIGRATE: &str = "/usr/lib/sherlockos/sherlockos-migrate";

/// Where things are, outside the plan: they belong to the key, not to the user's choices.
#[derive(Debug, Clone)]
pub struct Paths {
    /// The system's btrfs image, made by `distro/disk/build.sh` and carried by the key.
    pub system_image: PathBuf,
    /// Where the installed system is mounted while it is set up.
    pub target: PathBuf,
    /// The journal of the installation, copied into the installed system at the end.
    pub journal: PathBuf,
}

impl Default for Paths {
    fn default() -> Self {
        Self {
            system_image: PathBuf::from("/usr/share/sherlockos/installer/system.img"),
            target: PathBuf::from("/run/sherlockos-install/target"),
            journal: PathBuf::from("/var/log/sherlockos-install.log"),
        }
    }
}

/// What the installer's window reads, one JSON object per line.
#[derive(Debug, Serialize)]
#[serde(tag = "event", rename_all = "kebab-case")]
pub enum Event<'a> {
    Step {
        step: Step,
        index: usize,
        count: usize,
        detail: &'a str,
    },
    Progress {
        step: Step,
        fraction: f64,
    },
    Done,
    Failed {
        step: Step,
        message: &'a str,
    },
}

/// Why an installation stopped.
#[derive(Debug, thiserror::Error)]
pub enum RunError {
    #[error("{0}: {1}")]
    Io(String, io::Error),
    #[error("`{0}` failed: {1}")]
    Command(String, String),
    #[error("{0}")]
    Refused(String),
}

fn io_error(what: impl std::fmt::Display) -> impl FnOnce(io::Error) -> RunError {
    let what = what.to_string();
    move |err| RunError::Io(what, err)
}

struct Runner<'a> {
    plan: &'a Plan,
    paths: &'a Paths,
    journal: File,
    events: &'a mut dyn Write,
    step: Step,
}

/// Installs SherlockOS as the plan says. Events go to `events`.
pub fn install(plan: &Plan, paths: &Paths, events: &mut dyn Write) -> Result<(), RunError> {
    if let Some(parent) = paths.journal.parent() {
        fs::create_dir_all(parent).map_err(io_error(parent.display()))?;
    }
    let journal = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&paths.journal)
        .map_err(io_error(paths.journal.display()))?;
    let mut runner = Runner {
        plan,
        paths,
        journal,
        events,
        step: Step::Check,
    };
    let operations = steps::operations(plan);
    let count = operations.len();
    let mut state = State::default();
    for (index, operation) in operations.iter().enumerate() {
        runner.step = operation.step;
        runner.emit(&Event::Step {
            step: operation.step,
            index,
            count,
            detail: &operation.detail,
        });
        runner.note(&format!("== {:?}: {}", operation.step, operation.detail));
        if let Err(err) = runner.run_step(operation.step, &mut state) {
            let message = err.to_string();
            runner.note(&format!("!! {message}"));
            runner.emit(&Event::Failed {
                step: operation.step,
                message: &message,
            });
            if state.mounted {
                let target = paths.target.display().to_string();
                let _ = runner.command("umount", &["-R", &target]);
            }
            return Err(err);
        }
    }
    runner.emit(&Event::Done);
    Ok(())
}

/// What the steps learn and pass on.
#[derive(Debug, Default)]
struct State {
    image_bytes: u64,
    root_uuid: String,
    efi_uuid: String,
    mounted: bool,
}

impl Runner<'_> {
    fn emit(&mut self, event: &Event<'_>) {
        // The window may have gone: the installation goes on, the journal keeps everything.
        if let Ok(line) = serde_json::to_string(event) {
            let _ = writeln!(self.events, "{line}");
            let _ = self.events.flush();
        }
    }

    fn note(&mut self, line: &str) {
        let _ = writeln!(self.journal, "{line}");
        tracing::info!("{line}");
    }

    fn device(&self) -> &Path {
        &self.plan.target.device
    }

    fn partition(&self, number: u32) -> String {
        steps::partition_path(self.device(), number)
            .display()
            .to_string()
    }

    fn target(&self, inner: &str) -> PathBuf {
        self.paths.target.join(inner.trim_start_matches('/'))
    }

    /// Runs a program, nothing through a shell; its output goes to the journal.
    fn command(&mut self, program: &str, args: &[&str]) -> Result<String, RunError> {
        self.command_with_input(program, args, None)
    }

    fn command_with_input(
        &mut self,
        program: &str,
        args: &[&str],
        input: Option<&str>,
    ) -> Result<String, RunError> {
        let shown = format!("{program} {}", args.join(" "));
        self.note(&format!("$ {shown}"));
        let mut child = Command::new(program)
            .args(args)
            .env("LC_ALL", "C")
            .stdin(if input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(io_error(&shown))?;
        if let (Some(text), Some(mut stdin)) = (input, child.stdin.take()) {
            stdin.write_all(text.as_bytes()).map_err(io_error(&shown))?;
        }
        let output = child.wait_with_output().map_err(io_error(&shown))?;
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        let _ = self.journal.write_all(output.stdout.as_slice());
        let _ = self.journal.write_all(output.stderr.as_slice());
        if output.status.success() {
            Ok(stdout)
        } else {
            let last = stderr
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .unwrap_or_default();
            Err(RunError::Command(
                shown,
                format!("{} {last}", output.status),
            ))
        }
    }

    fn chroot(&mut self, args: &[&str]) -> Result<String, RunError> {
        let target = self.paths.target.display().to_string();
        let mut all = vec![target.as_str()];
        all.extend_from_slice(args);
        self.command("arch-chroot", &all)
    }

    fn write(&mut self, inner: &str, text: &str) -> Result<(), RunError> {
        let path = self.target(inner);
        self.note(&format!("> {inner}"));
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(io_error(parent.display()))?;
        }
        fs::write(&path, text).map_err(io_error(path.display()))
    }

    fn run_step(&mut self, step: Step, state: &mut State) -> Result<(), RunError> {
        match step {
            Step::Check => self.check(state),
            Step::Partition => {
                let device = self.device().display().to_string();
                self.command("wipefs", &["--all", "--force", &device])?;
                let table = steps::erase_table();
                self.command_with_input("sfdisk", &["--wipe", "always", &device], Some(&table))?;
                self.command("udevadm", &["settle"])?;
                for number in [1, 2] {
                    wait_for(&steps::partition_path(self.device(), number))?;
                }
                Ok(())
            }
            Step::FormatEfi => {
                let efi = self.partition(1);
                self.command("mkfs.fat", &["-F", "32", "-n", "SHERLOCKOS", &efi])
                    .map(drop)
            }
            Step::WriteSystem => self.write_system(state),
            Step::Identity => {
                let root = self.partition(2);
                state.root_uuid = fs::read_to_string("/proc/sys/kernel/random/uuid")
                    .map_err(io_error("/proc/sys/kernel/random/uuid"))?
                    .trim()
                    .to_owned();
                // The image's UUID is the same on every installed disk: two of them in one
                // machine, or a key beside its install, would be mistaken for each other.
                self.command("btrfstune", &["-f", "-U", &state.root_uuid, &root])?;
                let efi = self.partition(1);
                state.efi_uuid = self
                    .command("blkid", &["-s", "UUID", "-o", "value", &efi])?
                    .trim()
                    .to_owned();
                Ok(())
            }
            Step::Mount => self.mount(state),
            Step::Configure => self.configure(),
            Step::Account => self.account(),
            Step::Keyring => {
                self.chroot(&["pacman-key", "--init"])?;
                self.chroot(&["pacman-key", "--populate"])?;
                // gpg's agents would keep the target busy, and its unmounting would fail.
                self.chroot(&[
                    "gpgconf",
                    "--homedir",
                    "/etc/pacman.d/gnupg",
                    "--kill",
                    "all",
                ])
                .map(drop)
            }
            Step::Initramfs => self.chroot(&["mkinitcpio", "-P"]).map(drop),
            Step::Bootloader => self.bootloader(state),
            Step::Finish => {
                let copy = self.target("/var/log/sherlockos-install.log");
                self.note("== the journal ends here, copied into the installed system");
                fs::copy(&self.paths.journal, &copy).map_err(io_error(copy.display()))?;
                self.command("sync", &[])?;
                let target = self.paths.target.display().to_string();
                self.command("umount", &["-R", &target])?;
                state.mounted = false;
                Ok(())
            }
        }
    }

    fn check(&mut self, state: &mut State) -> Result<(), RunError> {
        let image = &self.paths.system_image;
        state.image_bytes = fs::metadata(image)
            .map_err(|_| RunError::Refused(format!("no system image at {}", image.display())))?
            .len();
        let device = self.device().to_path_buf();
        let size = block_size(&device)?;
        let needed = steps::minimum_disk(state.image_bytes);
        if size < needed {
            return Err(RunError::Refused(format!(
                "{} holds {size} bytes, SherlockOS needs {needed}",
                device.display()
            )));
        }
        // Nothing of the disk may be in use: the key itself, a swap, a mounted partition.
        let shown = device.display().to_string();
        let mounted = self.command(
            "lsblk",
            &["--noheadings", "--raw", "-o", "MOUNTPOINT", &shown],
        )?;
        if mounted.lines().any(|line| !line.trim().is_empty()) {
            return Err(RunError::Refused(format!(
                "{shown} is in use (mounted or swap)"
            )));
        }
        Ok(())
    }

    fn write_system(&mut self, state: &State) -> Result<(), RunError> {
        let root = self.partition(2);
        let image_path = self.paths.system_image.clone();
        let size = block_size(Path::new(&root))?;
        if size < state.image_bytes {
            return Err(RunError::Refused(format!(
                "{root} is smaller than the system's image"
            )));
        }
        self.note(&format!(
            "copy {} ({} bytes) to {root}",
            image_path.display(),
            state.image_bytes
        ));
        let mut image = File::open(&image_path).map_err(io_error(image_path.display()))?;
        let mut out = OpenOptions::new()
            .write(true)
            .open(&root)
            .map_err(io_error(&root))?;
        let mut buffer = vec![0u8; 4 * 1024 * 1024];
        let mut written = 0u64;
        let mut shown = 0u64;
        loop {
            let read = image
                .read(&mut buffer)
                .map_err(io_error(image_path.display()))?;
            if read == 0 {
                break;
            }
            out.write_all(&buffer[..read]).map_err(io_error(&root))?;
            written += read as u64;
            let percent = written * 100 / state.image_bytes.max(1);
            if percent > shown {
                shown = percent;
                let fraction = written as f64 / state.image_bytes.max(1) as f64;
                self.emit(&Event::Progress {
                    step: Step::WriteSystem,
                    fraction,
                });
            }
        }
        out.sync_all().map_err(io_error(&root))
    }

    fn mount(&mut self, state: &mut State) -> Result<(), RunError> {
        let root = self.partition(2);
        let efi = self.partition(1);
        let target = self.paths.target.display().to_string();
        fs::create_dir_all(&self.paths.target).map_err(io_error(&target))?;
        // The image's own fstab says which subvolume goes where (docs/disk.md); it is read from
        // the root first mounted with the options of its `/` line.
        let probe = self.paths.target.with_extension("top");
        let probe_shown = probe.display().to_string();
        fs::create_dir_all(&probe).map_err(io_error(&probe_shown))?;
        self.command("mount", &["-o", "ro", &root, &probe_shown])?;
        let fstab = fs::read_to_string(probe.join("@/etc/fstab"))
            .or_else(|_| fs::read_to_string(probe.join("etc/fstab")));
        self.command("umount", &[&probe_shown])?;
        let fstab = fstab.map_err(io_error("the image's /etc/fstab"))?;
        let mut mounts = steps::mounts(&fstab);
        mounts.sort_by_key(|m| m.path.matches('/').count() - usize::from(m.path == "/"));
        if mounts.first().map(|m| m.path.as_str()) != Some("/") {
            return Err(RunError::Refused(
                "the image's fstab mounts nothing on /".to_owned(),
            ));
        }
        for mount in &mounts {
            let device = if mount.fstype == "vfat" { &efi } else { &root };
            let path = self.target(&mount.path).display().to_string();
            fs::create_dir_all(&path).map_err(io_error(&path))?;
            self.command(
                "mount",
                &["-t", &mount.fstype, "-o", &mount.options, device, &path],
            )?;
            state.mounted = true;
            if mount.path == "/" {
                self.command("btrfs", &["filesystem", "resize", "max", &path])?;
            }
        }
        // The pairs of UUIDs, read before fstab is rewritten.
        let old_root = mounts
            .iter()
            .find(|m| m.path == "/")
            .map(|m| m.uuid.clone());
        let old_efi = mounts
            .iter()
            .find(|m| m.fstype == "vfat")
            .map(|m| m.uuid.clone());
        let pairs = [
            (old_root.unwrap_or_default(), state.root_uuid.clone()),
            (old_efi.unwrap_or_default(), state.efi_uuid.clone()),
        ];
        let pairs: Vec<(&str, &str)> = pairs
            .iter()
            .map(|(a, b)| (a.as_str(), b.as_str()))
            .collect();
        // GRUB's menu is written by the bootloader step, for this disk's UUIDs.
        for file in ["/etc/fstab", "/etc/kernel/cmdline"] {
            let path = self.target(file);
            if let Ok(text) = fs::read_to_string(&path) {
                self.write(file, &steps::replace_uuids(&text, &pairs))?;
            }
        }
        Ok(())
    }

    fn configure(&mut self) -> Result<(), RunError> {
        let system = &self.plan.system;
        let keyboard = self
            .plan
            .keyboard()
            .ok_or_else(|| RunError::Refused("unknown keyboard".to_owned()))?;
        let zone = format!("/usr/share/zoneinfo/{}", system.timezone);
        if !self.target(&zone).is_file() {
            return Err(RunError::Refused(format!(
                "unknown time zone {}",
                system.timezone
            )));
        }
        self.write("/etc/hostname", &format!("{}\n", system.hostname))?;
        self.write(
            "/etc/locale.conf",
            &format!("LANG={}\n", system.language.locale()),
        )?;
        let vconsole = fs::read_to_string(self.target("/etc/vconsole.conf")).unwrap_or_default();
        self.write(
            "/etc/vconsole.conf",
            &steps::vconsole(&vconsole, keyboard.console),
        )?;
        self.write(
            "/etc/X11/xorg.conf.d/00-keyboard.conf",
            &steps::x11_keyboard(keyboard.xkb_layout, keyboard.xkb_variant),
        )?;
        let localtime = self.target("/etc/localtime");
        let _ = fs::remove_file(&localtime);
        std::os::unix::fs::symlink(&zone, &localtime).map_err(io_error(localtime.display()))?;
        // The image's machine id would be the same on every installed disk.
        let _ = fs::remove_file(self.target("/etc/machine-id"));
        let target = self.paths.target.display().to_string();
        self.command("systemd-machine-id-setup", &["--root", &target])?;
        // A new system has nothing to migrate: every migration it ships is marked applied, so
        // that its updates apply only those that come after (docs/updates.md).
        if self.target(MIGRATE).is_file() {
            self.chroot(&[MIGRATE, "baseline"])?;
        }
        Ok(())
    }

    fn account(&mut self) -> Result<(), RunError> {
        let account = self.plan.account.clone();
        // The image leaves root without a password, for the bench: no one logs in as root.
        self.chroot(&["passwd", "--lock", "root"])?;
        self.chroot(&[
            "useradd",
            "--create-home",
            "--groups",
            "wheel",
            "--shell",
            "/bin/bash",
            "--comment",
            &account.full_name,
            &account.user,
        ])?;
        // Through the standard input: never on a command line, which any process can read.
        let target = self.paths.target.display().to_string();
        let line = format!("{}:{}\n", account.user, account.password_hash);
        self.note("$ chpasswd --encrypted (the hash is not written here)");
        let mut child = Command::new("arch-chroot")
            .args([target.as_str(), "chpasswd", "--encrypted"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(io_error("chpasswd"))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(line.as_bytes())
                .map_err(io_error("chpasswd"))?;
        }
        let output = child.wait_with_output().map_err(io_error("chpasswd"))?;
        if !output.status.success() {
            let message = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            return Err(RunError::Command("chpasswd".to_owned(), message));
        }
        Ok(())
    }

    fn bootloader(&mut self, state: &State) -> Result<(), RunError> {
        // The menu, on the EFI partition (/efi/grub/grub.cfg), by the installed system's own
        // writer, for the default subvolume (lot S-11c): the kernels are read from it.
        let target = self.paths.target.display().to_string();
        let said = self.command("btrfs", &["subvolume", "get-default", &target])?;
        let subvol = steps::default_subvolume(&said).ok_or_else(|| {
            RunError::Refused(format!("no default subvolume on {target}: {}", said.trim()))
        })?;
        let root_uuid = state.root_uuid.clone();
        self.chroot(&[
            "sherlockos-grub-config",
            "--root-uuid",
            &root_uuid,
            "--subvol",
            &subvol,
        ])?;
        // The firmware's own entry, when its variables can be written; then the fallback path,
        // which every firmware boots, the disk being SherlockOS's alone.
        let nvram = Path::new("/sys/firmware/efi/efivars").is_dir();
        self.chroot(&steps::grub_install(steps::GrubInstall::Entry { nvram }))?;
        self.chroot(&steps::grub_install(steps::GrubInstall::Removable))?;
        // The menu's theme (lot S-19), as the disk image puts it: its pacman hook did nothing
        // while the key was built, GRUB having no EFI partition then. Without probing: the key
        // itself would be found as another system; the first boot that reaches the login screen
        // probes. A theme not put leaves GRUB's plain menu, which boots: said, not fatal.
        let theme = self.paths.target.join("usr/bin/sherlockos-boot-theme");
        if theme.exists()
            && let Err(error) = self.chroot(&["sherlockos-boot-theme", "--no-probe"])
        {
            self.note(&format!("warning: the boot menu's theme not put: {error}"));
        }
        Ok(())
    }
}

/// The size of a block device, in bytes.
fn block_size(device: &Path) -> Result<u64, RunError> {
    let shown = device.display().to_string();
    let mut file = File::open(device).map_err(io_error(&shown))?;
    file.seek(SeekFrom::End(0)).map_err(io_error(&shown))
}

/// Waits for udev to make a partition's node.
fn wait_for(path: &Path) -> Result<(), RunError> {
    for _ in 0..50 {
        if path.exists() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Err(RunError::Refused(format!(
        "{} did not appear",
        path.display()
    )))
}
