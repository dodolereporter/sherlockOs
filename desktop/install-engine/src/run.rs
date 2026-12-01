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
    disks::{self, Kind},
    plan::{Layout, Plan, Shrink},
    source::{self, Index, Source},
    steps::{self, Payload, Step, Table, WindowsState},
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
    /// Without an image (ADR 0055): where the index and the packages are read, the recipe and
    /// its data, and a folder of the key's for the index, pacman's configuration and keyring.
    pub source_conf: PathBuf,
    pub recipe: PathBuf,
    pub recipe_data: PathBuf,
    pub work: PathBuf,
    /// The drivers' packages and their lists, made by `distro/disk/drivers.sh` (lot S-23b).
    pub drivers: PathBuf,
}

impl Default for Paths {
    fn default() -> Self {
        Self {
            system_image: PathBuf::from("/usr/share/sherlockos/installer/system.img"),
            target: PathBuf::from("/run/sherlockos-install/target"),
            journal: PathBuf::from("/var/log/sherlockos-install.log"),
            drivers: PathBuf::from("/usr/share/sherlockos/installer/drivers"),
            source_conf: PathBuf::from(source::SOURCE_CONF),
            recipe: PathBuf::from(source::RECIPE),
            recipe_data: PathBuf::from(source::RECIPE_DATA),
            work: PathBuf::from("/run/sherlockos-install/network"),
        }
    }
}

impl Paths {
    /// The key's image when it carries one, else the network.
    pub fn payload(&self) -> Payload {
        if self.system_image.is_file() {
            Payload::Image
        } else {
            Payload::Network
        }
    }

    /// The room the system takes: its image, or what its packages take installed.
    pub fn system_bytes(&self) -> u64 {
        match self.payload() {
            Payload::Image => fs::metadata(&self.system_image).map_or(0, |m| m.len()),
            Payload::Network => source::SYSTEM_BYTES,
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
    /// The encrypted disk's recovery key, to show once (ADR 0050).
    RecoveryKey {
        key: &'a str,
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
    payload: Payload,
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
        payload: paths.payload(),
    };
    runner.note(&format!("== installed from {:?}", runner.payload));
    let operations = steps::operations_from(plan, runner.payload);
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
            if state.luks.is_some() {
                let _ = runner.command("cryptsetup", &["close", steps::LUKS_NAME]);
            }
            runner.stop_keyring_agents();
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
    /// The EFI partition and SherlockOS's, once known.
    efi: String,
    root: String,
    /// The disk's table beside another system, read by the check.
    table: Option<Table>,
    /// The disk's EFI partition is too full to share: SherlockOS makes its own.
    new_efi: bool,
    /// The LUKS container's partition and UUID, once made.
    luks: Option<(String, String)>,
    /// The clear /boot partition of an encrypted system, and its file system's UUID.
    boot: Option<String>,
    boot_uuid: Option<String>,
    root_uuid: String,
    efi_uuid: String,
    mounted: bool,
    /// From the network: what the signed index names.
    index: Option<Index>,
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

    fn beside(&self) -> Option<Option<&Shrink>> {
        match &self.plan.target.layout {
            Layout::Erase => None,
            Layout::Beside { shrink } => Some(shrink.as_ref()),
        }
    }

    fn read_table(&mut self) -> Result<Table, RunError> {
        let device = self.device().display().to_string();
        let json = self.command("sfdisk", &["--json", &device])?;
        steps::table(&json).map_err(|err| RunError::Refused(format!("sfdisk --json: {err}")))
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

    /// Runs a program that may fail, for what it says: its success and both its outputs.
    fn ask(&mut self, program: &str, args: &[&str]) -> Result<(bool, String), RunError> {
        let shown = format!("{program} {}", args.join(" "));
        self.note(&format!("$ {shown}"));
        let output = Command::new(program)
            .args(args)
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .output()
            .map_err(io_error(&shown))?;
        let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
        text.push_str(&String::from_utf8_lossy(&output.stderr));
        let _ = self.journal.write_all(text.as_bytes());
        Ok((output.status.success(), text))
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
            Step::Index => self.index(state),
            Step::Shrink => self.shrink(state),
            Step::Partition if self.beside().is_some() => self.add_partition(state),
            Step::Partition => {
                let device = self.device().display().to_string();
                self.command("wipefs", &["--all", "--force", &device])?;
                let encrypted = self.plan.encryption.is_some();
                let table = steps::erase_table(encrypted);
                self.command_with_input("sfdisk", &["--wipe", "always", &device], Some(&table))?;
                self.command("udevadm", &["settle"])?;
                let count = if encrypted { 3 } else { 2 };
                for number in 1..=count {
                    wait_for(&steps::partition_path(self.device(), number))?;
                }
                state.efi = self.partition(1);
                if encrypted {
                    let boot = self.partition(2);
                    self.command("mkfs.ext4", &["-q", "-F", "-L", "sherlockos-boot", &boot])?;
                    state.boot = Some(boot);
                }
                state.root = self.partition(count);
                Ok(())
            }
            Step::FormatEfi => {
                let efi = state.efi.clone();
                self.command("mkfs.fat", &["-F", "32", "-n", "SHERLOCKOS", &efi])
                    .map(drop)
            }
            Step::Encrypt => self.encrypt(state),
            Step::WriteSystem if self.payload == Payload::Network => self.install_packages(),
            Step::WriteSystem => self.write_system(state),
            Step::Identity => {
                let root = state.root.clone();
                state.root_uuid = fs::read_to_string("/proc/sys/kernel/random/uuid")
                    .map_err(io_error("/proc/sys/kernel/random/uuid"))?
                    .trim()
                    .to_owned();
                // The image's UUID is the same on every installed disk: two of them in one
                // machine, or a key beside its install, would be mistaken for each other.
                self.command("btrfstune", &["-f", "-U", &state.root_uuid, &root])?;
                let efi = state.efi.clone();
                state.efi_uuid = self
                    .command("blkid", &["-s", "UUID", "-o", "value", &efi])?
                    .trim()
                    .to_owned();
                Ok(())
            }
            Step::Mount if self.payload == Payload::Network => self.make_filesystem(state),
            Step::Mount => self.mount(state),
            Step::Configure => {
                if self.payload == Payload::Network {
                    self.recipe(state)?;
                }
                self.configure()?;
                if state.luks.is_some() {
                    self.configure_luks(state)?;
                }
                self.grub_password()
            }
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
            Step::Drivers => self.drivers(),
            Step::Initramfs => {
                // linux's initramfs for this machine, the rescue kernel's for any (lot S-31).
                self.write(
                    steps::AUTODETECT_INITRAMFS_DROP_IN,
                    steps::AUTODETECT_INITRAMFS,
                )?;
                self.write(steps::LTS_PRESET, steps::LTS_PRESET_TEXT)?;
                self.chroot(&["mkinitcpio", "-P"]).map(drop)
            }
            Step::Bootloader => self.bootloader(state),
            Step::Finish => {
                let copy = self.target("/var/log/sherlockos-install.log");
                self.note("== the journal ends here, copied into the installed system");
                fs::copy(&self.paths.journal, &copy).map_err(io_error(copy.display()))?;
                self.stop_keyring_agents();
                self.command("sync", &[])?;
                let target = self.paths.target.display().to_string();
                self.command("umount", &["-R", &target])?;
                state.mounted = false;
                if state.luks.is_some() {
                    self.close_luks();
                }
                Ok(())
            }
        }
    }

    /// Closes the encrypted volume once the target is unmounted (lot S-29). Something else may
    /// still hold it: on the first beta's key, the desktop session mounted the new file system as
    /// it appeared, and `cryptsetup close` failed, « device is still in use ». Every other mount
    /// of the volume goes first, then the close is tried again for a few seconds. If it still
    /// fails, the installation is complete all the same (everything is written, synced and
    /// unmounted from the target): said in the journal, not an error.
    fn close_luks(&mut self) {
        let device = format!("/dev/mapper/{}", steps::LUKS_NAME);
        for _ in 0..5 {
            // findmnt fails when nothing is mounted: nothing to unmount then.
            if let Ok(mounts) = self.command("findmnt", &["-rn", "-S", &device, "-o", "TARGET"]) {
                let mounts: Vec<String> = mounts.lines().map(str::to_owned).collect();
                for mount in mounts.iter().rev() {
                    let _ = self.command("umount", &["-R", mount.trim()]);
                }
            }
            let _ = self.command("udevadm", &["settle"]);
            if self
                .command("cryptsetup", &["close", steps::LUKS_NAME])
                .is_ok()
            {
                return;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        self.note(
            "warning: the encrypted volume stays open until the machine restarts; \
             the installation is complete",
        );
    }

    fn check(&mut self, state: &mut State) -> Result<(), RunError> {
        let image = &self.paths.system_image;
        // The modules come from the network only: the key's image holds what it holds.
        if self.payload == Payload::Image && !self.plan.modules.is_empty() {
            return Err(RunError::Refused(
                "modules are installed from the network, and this key carries an image".into(),
            ));
        }
        state.image_bytes = match self.payload {
            Payload::Network => {
                source::SYSTEM_BYTES + crate::modules::extra_bytes(&self.plan.modules)
            }
            Payload::Image => fs::metadata(image)
                .map_err(|_| RunError::Refused(format!("no system image at {}", image.display())))?
                .len(),
        };
        let device = self.device().to_path_buf();
        let size = block_size(&device)?;
        let needed = steps::minimum_disk(state.image_bytes);
        if self.beside().is_none() && size < needed {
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
        match self.beside() {
            None => Ok(()),
            Some(shrink) => {
                let shrink = shrink.cloned();
                self.check_beside(state, shrink.as_ref())
            }
        }
    }

    /// Beside another system: the disk's EFI partition, Windows' partition shrinkable as asked,
    /// then room enough for SherlockOS; the firmware's entries writable, since the disk's
    /// fallback path stays Windows'.
    fn check_beside(&mut self, state: &mut State, shrink: Option<&Shrink>) -> Result<(), RunError> {
        if !Path::new("/sys/firmware/efi/efivars").is_dir() {
            return Err(RunError::Refused(
                "beside another system, the firmware's boot entries must be writable (UEFI)"
                    .to_owned(),
            ));
        }
        let shown = self.device().display().to_string();
        // lsblk reads udev's database, which may not have probed the disk yet: what it leaves
        // empty is read from the partition table and the partitions themselves.
        self.command("udevadm", &["settle", "--timeout=30"])?;
        let listing = self.command(
            "lsblk",
            &[
                "--json",
                "--bytes",
                "--output",
                disks::LSBLK_COLUMNS,
                &shown,
            ],
        )?;
        let table = self.command("sfdisk", &["--json", &shown])?;
        let types = disks::table_types(&table).map_err(|err| {
            RunError::Refused(format!("{shown}: unreadable partition table: {err}"))
        })?;
        let mut filesystems = Vec::new();
        for (node, _) in &types {
            let part = node.display().to_string();
            // blkid --probe says nothing, and fails, on a partition without a file system.
            let (found, said) = self.ask(
                "blkid",
                &["--probe", "--match-tag", "TYPE", "--output", "value", &part],
            )?;
            if found && !said.trim().is_empty() {
                filesystems.push((node.clone(), said.trim().to_owned()));
            }
        }
        let probed = disks::Probed { types, filesystems };
        let disk = disks::parse_with(&listing, &probed)
            .ok()
            .and_then(|list| list.into_iter().next())
            .ok_or_else(|| RunError::Refused(format!("{shown} cannot be read")))?;
        let efi = disk
            .partitions
            .iter()
            .find(|p| p.kind == Kind::Efi)
            .ok_or_else(|| RunError::Refused(format!("{shown} has no EFI partition to share")))?;
        state.efi = efi.path.display().to_string();
        // Shared when it has room for GRUB, else SherlockOS gets one of its own.
        state.new_efi = self.efi_free(&state.efi.clone())? < steps::EFI_FREE_MIN_MIB * 1024 * 1024;
        let mut table = self.read_table()?;
        if let Some(shrink) = shrink {
            let part = shrink.partition.display().to_string();
            let windows = disk.partitions.iter().find(|p| p.path == shrink.partition);
            let windows_state = match windows.and_then(|p| p.fstype.as_deref()) {
                Some("ntfs") => {
                    let (succeeded, said) = self.ask("ntfsfix", &["--no-action", &part])?;
                    WindowsState::from_ntfsfix(&said, succeeded)
                }
                Some("BitLocker") => WindowsState::BitLocker,
                _ => {
                    return Err(RunError::Refused(format!(
                        "{part} is not an NTFS partition"
                    )));
                }
            };
            if let Some(why) = windows_state.refusal() {
                return Err(RunError::Refused(format!("{part}: {why}")));
            }
            // A dry run, never with --force: ntfsresize refuses a volume Windows left hibernated
            // or marked for its check, and so does the installer, before writing anything.
            let bytes = shrink.bytes.to_string();
            let (dry_ok, dry_said) = self.ask(
                "ntfsresize",
                &["--no-action", "--no-progress-bar", "--size", &bytes, &part],
            )?;
            if let Some(why) = steps::dry_run_refusal(&dry_said, dry_ok) {
                return Err(RunError::Refused(format!("{part}: {why}")));
            }
            table = table.shrunk(
                &shrink.partition,
                steps::sectors_for(shrink.bytes, table.sectorsize),
            );
        }
        let room = table.largest_gap_bytes();
        let efi_bytes = if state.new_efi {
            steps::EFI_MIB * 1024 * 1024
        } else {
            0
        };
        let needed = state.image_bytes + steps::FREE_MIB * 1024 * 1024 + efi_bytes;
        if room < needed {
            return Err(RunError::Refused(format!(
                "{room} bytes free on {shown}, SherlockOS needs {needed}"
            )));
        }
        state.table = Some(table);
        Ok(())
    }

    /// The free bytes of an EFI partition, mounted read-only a moment.
    fn efi_free(&mut self, efi: &str) -> Result<u64, RunError> {
        let probe = self.paths.target.with_extension("efi");
        let shown = probe.display().to_string();
        fs::create_dir_all(&probe).map_err(io_error(&shown))?;
        self.command("mount", &["-o", "ro", efi, &shown])?;
        let free = self.command("df", &["--output=avail", "--block-size=1", &shown]);
        self.command("umount", &[&shown])?;
        Ok(free?
            .lines()
            .filter_map(|l| l.trim().parse().ok())
            .next()
            .unwrap_or(0))
    }

    /// Shrinks NTFS, then its partition, keeping its start (ADR 0049).
    fn shrink(&mut self, state: &mut State) -> Result<(), RunError> {
        let Some(Some(shrink)) = self.beside().map(|s| s.cloned()) else {
            return Ok(());
        };
        let part = shrink.partition.display().to_string();
        let bytes = shrink.bytes.to_string();
        // ntfsresize asks before it writes.
        self.command_with_input(
            "ntfsresize",
            &["--no-progress-bar", "--size", &bytes, &part],
            Some("y\n"),
        )?;
        let table = self.read_table()?;
        let sectors = steps::sectors_for(shrink.bytes, table.sectorsize);
        let number = steps::partition_number(&shrink.partition)
            .ok_or_else(|| RunError::Refused(format!("no number in {part}")))?
            .to_string();
        let device = self.device().display().to_string();
        self.command_with_input(
            "sfdisk",
            &["-N", &number, &device],
            Some(&format!(",{sectors}\n")),
        )?;
        self.command("udevadm", &["settle"])?;
        // Read again, as a check that Windows' file system is whole and fits its partition.
        // ntfsresize has just marked the volume for Windows' check at its next start, as it
        // always does: --force reads it all the same.
        self.command(
            "ntfsresize",
            &["--info", "--force", "--no-progress-bar", &part],
        )?;
        state.table = Some(self.read_table()?);
        Ok(())
    }

    /// A partition for SherlockOS in the largest free space, numbered by sfdisk.
    fn add_partition(&mut self, state: &mut State) -> Result<(), RunError> {
        let table = match state.table.take() {
            Some(table) => table,
            None => self.read_table()?,
        };
        let (start, count) = table
            .largest_gap()
            .ok_or_else(|| RunError::Refused("no free space on the disk".to_owned()))?;
        let device = self.device().display().to_string();
        let align = (1024 * 1024 / table.sectorsize.max(1)).max(1);
        let (start, count) = if state.new_efi {
            // SherlockOS's own EFI partition first, at the start of the free space.
            let efi_sectors = steps::EFI_MIB * align;
            let line = format!("start={start}, size={efi_sectors}, type=uefi, name=\"EFI\"\n");
            self.command_with_input("sfdisk", &["--append", &device], Some(&line))?;
            self.command("udevadm", &["settle"])?;
            let efi = self.node_at(start)?;
            self.command("mkfs.fat", &["-F", "32", "-n", "SHERLOCKOS", &efi])?;
            state.efi = efi;
            (start + efi_sectors, count - efi_sectors)
        } else {
            (start, count)
        };
        let (start, count) = if self.plan.encryption.is_some() {
            // The clear /boot of an encrypted system, before its container (ADR 0050).
            let boot_sectors = steps::BOOT_MIB * align;
            let line = format!(
                "start={start}, size={boot_sectors}, type=linux, name=\"SherlockOS boot\"\n"
            );
            self.command_with_input("sfdisk", &["--append", &device], Some(&line))?;
            self.command("udevadm", &["settle"])?;
            let boot = self.node_at(start)?;
            self.command("mkfs.ext4", &["-q", "-F", "-L", "sherlockos-boot", &boot])?;
            state.boot = Some(boot);
            (start + boot_sectors, count - boot_sectors)
        } else {
            (start, count)
        };
        let line = format!("start={start}, size={count}, type=linux, name=\"SherlockOS\"\n");
        self.command_with_input("sfdisk", &["--append", &device], Some(&line))?;
        self.command("udevadm", &["settle"])?;
        state.root = self.node_at(start)?;
        Ok(())
    }

    /// The node of the partition that starts at `start`, once udev made it.
    fn node_at(&mut self, start: u64) -> Result<String, RunError> {
        let node = self
            .read_table()?
            .partitions
            .into_iter()
            .find(|p| p.start == start)
            .map(|p| p.node)
            .ok_or_else(|| RunError::Refused("the new partition is not in the table".to_owned()))?;
        wait_for(&node)?;
        Ok(node.display().to_string())
    }

    /// Makes SherlockOS's partition a LUKS2 container and opens it: the system is then written
    /// inside, never in clear (ADR 0050). The passphrase goes on the standard input only.
    fn encrypt(&mut self, state: &mut State) -> Result<(), RunError> {
        let Some(encryption) = self.plan.encryption.clone() else {
            return Ok(());
        };
        let part = state.root.clone();
        self.command_with_input(
            "cryptsetup",
            &[
                "luksFormat",
                "--batch-mode",
                "--type",
                "luks2",
                "--pbkdf",
                "argon2id",
                "--cipher",
                "aes-xts-plain64",
                "--key-size",
                "512",
                "--hash",
                "sha512",
                "--label",
                "SHERLOCKOS-LUKS",
                "--key-file",
                "-",
                &part,
            ],
            Some(&encryption.passphrase),
        )?;
        self.command_with_input(
            "cryptsetup",
            &["open", "--key-file", "-", &part, steps::LUKS_NAME],
            Some(&encryption.passphrase),
        )?;
        let uuid = self.command("blkid", &["-s", "UUID", "-o", "value", &part])?;
        state.luks = Some((part, uuid.trim().to_owned()));
        state.root = format!("/dev/mapper/{}", steps::LUKS_NAME);
        Ok(())
    }

    /// The installed system opens its container: `/boot` moved to its clear partition, the
    /// `encrypt` hook, the kernel's command line, GRUB's menu reading the kernels there, and a
    /// recovery key given once to the window (ADR 0050).
    fn configure_luks(&mut self, state: &mut State) -> Result<(), RunError> {
        let (Some((part, uuid)), Some(boot), Some(encryption)) =
            (&state.luks, &state.boot, &self.plan.encryption)
        else {
            return Ok(());
        };
        let (part, uuid, boot, phrase) = (
            part.clone(),
            uuid.clone(),
            boot.clone(),
            encryption.passphrase.clone(),
        );
        // The image's /boot, moved onto its partition, which is then mounted in its place.
        let probe = self.paths.target.with_extension("boot");
        let probe_shown = probe.display().to_string();
        fs::create_dir_all(&probe).map_err(io_error(&probe_shown))?;
        self.command("mount", &[&boot, &probe_shown])?;
        let inside = self.target("/boot").display().to_string();
        self.command("cp", &["-a", &format!("{inside}/."), &probe_shown])?;
        self.command("umount", &[&probe_shown])?;
        self.command("find", &[&inside, "-mindepth", "1", "-delete"])?;
        self.command("mount", &[&boot, &inside])?;
        let boot_uuid = self.command("blkid", &["-s", "UUID", "-o", "value", &boot])?;
        let boot_uuid = boot_uuid.trim().to_owned();
        let fstab = fs::read_to_string(self.target("/etc/fstab")).unwrap_or_default();
        self.write(
            "/etc/fstab",
            &format!("{fstab}UUID={boot_uuid} /boot ext4 rw,relatime 0 2\n"),
        )?;
        self.write(steps::LUKS_INITRAMFS_DROP_IN, &steps::luks_initramfs())?;
        let params = steps::luks_cmdline(&uuid);
        // GRUB's menu reads the kernels on this partition (bootloader step).
        state.boot_uuid = Some(boot_uuid);
        if let Ok(text) = fs::read_to_string(self.target("/etc/kernel/cmdline")) {
            self.write(
                "/etc/kernel/cmdline",
                &format!("{} {params}\n", text.trim()),
            )?;
        }
        // The recovery key: a second slot, shown once by the window, never in the journal.
        let mut random = [0u8; 24];
        File::open("/dev/urandom")
            .and_then(|mut f| f.read_exact(&mut random))
            .map_err(io_error("/dev/urandom"))?;
        let key = steps::recovery_key(&random);
        let file = self.paths.target.with_extension("recovery");
        fs::write(&file, &key).map_err(io_error(file.display()))?;
        fs::set_permissions(&file, std::os::unix::fs::PermissionsExt::from_mode(0o600))
            .map_err(io_error(file.display()))?;
        let file_shown = file.display().to_string();
        let added = self.command_with_input(
            "cryptsetup",
            &[
                "luksAddKey",
                "--batch-mode",
                "--key-file",
                "-",
                &part,
                &file_shown,
            ],
            Some(&phrase),
        );
        let _ = fs::remove_file(&file);
        added?;
        self.emit(&Event::RecoveryKey { key: &key });
        Ok(())
    }

    /// GRUB's superuser password, where `sherlockos-grub-config` reads it (lot S-19).
    fn grub_password(&mut self) -> Result<(), RunError> {
        let Some(hash) = self.plan.account.grub_password_hash.clone() else {
            return Ok(());
        };
        let file = self.target("/etc/sherlockos/grub-password");
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir).map_err(io_error(dir.display()))?;
        }
        fs::write(&file, format!("{hash}\n")).map_err(io_error(file.display()))?;
        fs::set_permissions(&file, std::os::unix::fs::PermissionsExt::from_mode(0o600))
            .map_err(io_error(file.display()))?;
        self.note("> /etc/sherlockos/grub-password (0600)");
        Ok(())
    }

    fn write_system(&mut self, state: &State) -> Result<(), RunError> {
        let root = state.root.clone();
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
        let root = state.root.clone();
        let efi = state.efi.clone();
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

    fn work(&self, name: &str) -> PathBuf {
        self.paths.work.join(name)
    }

    /// The signed index, checked as `sherlockos-update` checks it, then pacman's keyring of the
    /// installation: the key's keyrings (Arch's and ours), and the bench's throwaway key when its
    /// settings name one (ADR 0055). Nothing is written on the disk yet.
    fn index(&mut self, state: &mut State) -> Result<(), RunError> {
        let source = Source::load(&self.paths.source_conf).map_err(RunError::Refused)?;
        let work = self.paths.work.clone();
        let _ = fs::remove_dir_all(&work);
        fs::create_dir_all(&work).map_err(io_error(work.display()))?;
        let signed = self.work("sherlockos-index.asc").display().to_string();
        let index = self.work("sherlockos-index").display().to_string();
        self.command(
            "curl",
            &[
                "-fsSL",
                "--proto",
                "=https,file",
                "--proto-redir",
                "=https",
                "--max-redirs",
                "5",
                "--max-time",
                "60",
                "--max-filesize",
                "16384",
                "--retry",
                "2",
                "-o",
                &signed,
                &source.index_url,
            ],
        )
        .map_err(|err| RunError::Refused(format!("the index cannot be downloaded: {err}")))?;
        let keyring = source.keyring.display().to_string();
        self.command(
            "gpgv",
            &[
                "--quiet",
                "--keyring",
                &keyring,
                "--output",
                &index,
                &signed,
            ],
        )
        .map_err(|_| {
            RunError::Refused("the index is not signed by the project's key".to_owned())
        })?;
        let text = fs::read_to_string(&index).map_err(io_error(&index))?;
        let read = source::parse_index(&text).map_err(RunError::Refused)?;
        self.note(&format!(
            "index {}: release {}, Arch of {}",
            read.serial, read.tag, read.arch_snapshot
        ));
        let gpgdir = self.work("gnupg");
        let gpg = gpgdir.display().to_string();
        self.command("pacman-key", &["--gpgdir", &gpg, "--init"])?;
        self.command("pacman-key", &["--gpgdir", &gpg, "--populate"])?;
        if let Some((key, fingerprint)) = &source.trust {
            let key = key.display().to_string();
            self.command("pacman-key", &["--gpgdir", &gpg, "--add", &key])?;
            self.command(
                "pacman-key",
                &["--gpgdir", &gpg, "--lsign-key", fingerprint],
            )?;
        }
        let conf = self.work("pacman.conf");
        fs::write(&conf, source::pacman_conf(&source, &read, &gpgdir))
            .map_err(io_error(conf.display()))?;
        state.index = Some(read);
        Ok(())
    }

    /// gpg's agents of the installation's keyring would outlive it.
    fn stop_keyring_agents(&mut self) {
        let gpgdir = self.work("gnupg");
        if gpgdir.is_dir() {
            let gpg = gpgdir.display().to_string();
            let _ = self.command("gpgconf", &["--homedir", &gpg, "--kill", "all"]);
        }
    }

    /// btrfs and its subvolumes, as `distro/disk/build.sh` makes them (`docs/disk.md`): `@` the
    /// default one, mounted on the target with the others and the EFI partition.
    fn make_filesystem(&mut self, state: &mut State) -> Result<(), RunError> {
        let root = state.root.clone();
        let efi = state.efi.clone();
        self.command("mkfs.btrfs", &["-q", "-f", "-L", "sherlockos", &root])?;
        let top = self.paths.target.with_extension("top");
        let top_shown = top.display().to_string();
        fs::create_dir_all(&top).map_err(io_error(&top_shown))?;
        self.command("mount", &[&root, &top_shown])?;
        let made = (|| {
            let at = |name: &str| top.join(name).display().to_string();
            self.command("btrfs", &["subvolume", "create", &at("@")])?;
            for (subvolume, _) in source::SUBVOLUMES {
                self.command("btrfs", &["subvolume", "create", &at(subvolume)])?;
                if let Some(mode) = source::subvolume_mode(subvolume) {
                    let path = top.join(subvolume);
                    fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(mode))
                        .map_err(io_error(path.display()))?;
                }
            }
            self.command("btrfs", &["subvolume", "set-default", &at("@")])
        })();
        self.command("umount", &[&top_shown])?;
        made?;
        state.root_uuid = self
            .command("blkid", &["-s", "UUID", "-o", "value", &root])?
            .trim()
            .to_owned();
        state.efi_uuid = self
            .command("blkid", &["-s", "UUID", "-o", "value", &efi])?
            .trim()
            .to_owned();
        let target = self.paths.target.display().to_string();
        fs::create_dir_all(&self.paths.target).map_err(io_error(&target))?;
        // `/` without subvol=: the default subvolume, as the installed fstab mounts it.
        self.command("mount", &["-o", source::BTRFS_OPTIONS, &root, &target])?;
        state.mounted = true;
        for (subvolume, path) in source::SUBVOLUMES {
            let at = self.target(path).display().to_string();
            fs::create_dir_all(&at).map_err(io_error(&at))?;
            let options = format!("{},subvol=/{subvolume}", source::BTRFS_OPTIONS);
            self.command("mount", &["-o", &options, &root, &at])?;
        }
        let at = self.target("/efi").display().to_string();
        fs::create_dir_all(&at).map_err(io_error(&at))?;
        self.command("mount", &["-t", "vfat", "-o", "umask=0077", &efi, &at])
            .map(drop)
    }

    /// The disk's packages, and those of this machine's hardware (NVIDIA's modules), from the
    /// index's release and Arch's archive at its date, in one transaction of `pacstrap`; the
    /// recipe's initramfs settings put first. The packages downloaded are not kept.
    fn install_packages(&mut self) -> Result<(), RunError> {
        let target = self.paths.target.display().to_string();
        let files = self.paths.recipe_data.join("files").display().to_string();
        let recipe = self.paths.recipe.display().to_string();
        self.command(&recipe, &["--files", &files, "prepare", &target])?;
        let list_path = self.paths.recipe_data.join("packages.x86_64");
        let list = fs::read_to_string(&list_path).map_err(io_error(list_path.display()))?;
        // The packages this machine needs beyond the common ones (docs/hardware.md).
        let hardware = match self.ask("sherlockos-hardware-packages", &[]) {
            Ok((true, said)) => source::package_list(&said),
            _ => Vec::new(),
        };
        // The base, the modules chosen in place of those the list names (ADR 0060).
        let packages =
            crate::modules::packages(&source::package_list(&list), &self.plan.modules, &hardware);
        let conf = self.work("pacman.conf").display().to_string();
        let mut args = vec!["-C", conf.as_str(), "-G", "-M", target.as_str()];
        args.extend(packages.iter().map(String::as_str));
        let cache = self.target("/var/cache/pacman/pkg");
        self.pacstrap(&args, &cache)?;
        // The packages' files, about 1.6 GiB: the cache of the installed system starts empty.
        if let Ok(entries) = fs::read_dir(&cache) {
            for entry in entries.flatten() {
                let _ = fs::remove_file(entry.path());
            }
        }
        self.install_options();
        Ok(())
    }

    /// The options chosen from Flathub (WPS Office, ADR 0060), in the new system once its
    /// packages are there. Flathub not answering never stops the installation: the journal says
    /// it, and Control Room offers it again.
    fn install_options(&mut self) {
        let apps: Vec<&'static str> = self
            .plan
            .options
            .iter()
            .filter_map(|id| crate::modules::find(id)?.flatpak)
            .collect();
        for app in apps {
            let args = [
                "flatpak",
                "install",
                "--system",
                "--noninteractive",
                "--assumeyes",
                "flathub",
                app,
            ];
            if let Err(error) = self.chroot(&args) {
                self.note(&format!(
                    "warning: {app} not installed from Flathub: {error}"
                ));
            }
        }
    }

    /// Runs pacstrap, its progress read from what pacman says and from the bytes in its cache.
    fn pacstrap(&mut self, args: &[&str], cache: &Path) -> Result<(), RunError> {
        let shown = format!("pacstrap {}", args.join(" "));
        self.note(&format!("$ {shown}"));
        let mut child = Command::new("pacstrap")
            .args(args)
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(io_error(&shown))?;
        let (sender, lines) = std::sync::mpsc::channel::<String>();
        let readers: Vec<_> = [
            child
                .stdout
                .take()
                .map(|o| Box::new(o) as Box<dyn Read + Send>),
            child
                .stderr
                .take()
                .map(|e| Box::new(e) as Box<dyn Read + Send>),
        ]
        .into_iter()
        .flatten()
        .map(|stream| {
            let sender = sender.clone();
            std::thread::spawn(move || {
                for line in io::BufRead::lines(io::BufReader::new(stream)).map_while(Result::ok) {
                    if sender.send(line).is_err() {
                        break;
                    }
                }
            })
        })
        .collect();
        drop(sender);
        let (mut total, mut installed, mut last) = (0u64, None, String::new());
        let mut shown_fraction = -1.0;
        loop {
            match lines.recv_timeout(Duration::from_secs(1)) {
                Ok(line) => {
                    let _ = writeln!(self.journal, "{line}");
                    total = source::download_size(&line).unwrap_or(total);
                    installed = source::installing(&line).or(installed);
                    if !line.trim().is_empty() {
                        last = line;
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            }
            let fraction = source::packages_fraction(folder_bytes(cache), total, installed);
            if fraction - shown_fraction >= 0.005 {
                shown_fraction = fraction;
                self.emit(&Event::Progress {
                    step: Step::WriteSystem,
                    fraction,
                });
            }
        }
        for reader in readers {
            let _ = reader.join();
        }
        let status = child.wait().map_err(io_error(&shown))?;
        if status.success() {
            Ok(())
        } else {
            Err(RunError::Command(shown, format!("{status} {last}")))
        }
    }

    /// The recipe shared with `distro/disk/build.sh` (ADR 0055): the system's files and
    /// settings, the migrations it knows marked applied; then this disk's fstab.
    fn recipe(&mut self, state: &State) -> Result<(), RunError> {
        let index = state
            .index
            .clone()
            .ok_or_else(|| RunError::Refused("no index read".to_owned()))?;
        let target = self.paths.target.display().to_string();
        let files = self.paths.recipe_data.join("files").display().to_string();
        let recipe = self.paths.recipe.display().to_string();
        let through = fs::read_to_string(self.paths.recipe_data.join("migration"))
            .unwrap_or_default()
            .trim()
            .to_owned();
        let mut args = vec![
            "--files",
            files.as_str(),
            "configure",
            target.as_str(),
            index.arch_snapshot.as_str(),
        ];
        if through.len() == 4 && through.chars().all(|c| c.is_ascii_digit()) {
            args.push(through.as_str());
        }
        self.command(&recipe, &args)?;
        self.write(
            "/etc/fstab",
            &source::fstab(&state.root_uuid, &state.efi_uuid),
        )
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
        // grub-btrfs's submenu in the system's language (the image's is English).
        let grub_btrfs = "/etc/default/grub-btrfs/config";
        if let Ok(text) = fs::read_to_string(self.target(grub_btrfs)) {
            self.write(
                grub_btrfs,
                &steps::grub_btrfs_config(&text, system.language),
            )?;
        }
        let localtime = self.target("/etc/localtime");
        let _ = fs::remove_file(&localtime);
        std::os::unix::fs::symlink(&zone, &localtime).map_err(io_error(localtime.display()))?;
        // The image's machine id would be the same on every installed disk.
        let _ = fs::remove_file(self.target("/etc/machine-id"));
        let target = self.paths.target.display().to_string();
        self.command("systemd-machine-id-setup", &["--root", &target])?;
        // A new system has nothing to migrate: every migration it ships is marked applied, so
        // that its updates apply only those that come after (docs/updates.md). From the network,
        // the recipe marked those it knows; the newer ones the packages bring run now, as an
        // update would run them (ADR 0055).
        if self.target(MIGRATE).is_file() {
            let command = match self.payload {
                Payload::Image => "baseline",
                Payload::Network => "run",
            };
            self.chroot(&[MIGRATE, command])?;
        }
        Ok(())
    }

    /// What `sherlockos-hardware-packages` names for this machine, installed from the key's
    /// packages, put in the system's cache as if downloaded. A machine that needs nothing (QEMU, a
    /// machine without an NVIDIA card or a known maker) gets nothing. Never a reason to stop: a
    /// system without them starts on its other chip, and proposes them at its first session.
    fn drivers(&mut self) -> Result<(), RunError> {
        let named = self
            .command("sherlockos-hardware-packages", &[])
            .unwrap_or_else(|err| {
                self.note(&format!("!! the machine's drivers are not known: {err}"));
                String::new()
            });
        let folder = self.paths.drivers.clone();
        let lists = |package: &str| fs::read_to_string(folder.join(format!("{package}.list"))).ok();
        let (files, missing) = steps::driver_files(&named, lists);
        if !missing.is_empty() {
            self.note(&format!(
                "!! no package on the key for {}",
                missing.join(", ")
            ));
        }
        if files.is_empty() {
            self.note("no driver to install for this machine");
            return Ok(());
        }
        let cache = self.target("/var/cache/pacman/pkg");
        fs::create_dir_all(&cache).map_err(io_error(cache.display()))?;
        // No snapshot of snap-pac in a system not yet started: nothing to go back to.
        let mut args = vec![
            "env",
            "SNAP_PAC_SKIP=y",
            "pacman",
            "-U",
            "--noconfirm",
            "--needed",
        ];
        let inner: Vec<String> = files
            .iter()
            .map(|f| format!("/var/cache/pacman/pkg/{f}"))
            .collect();
        for file in &files {
            for name in [file.clone(), format!("{file}.sig")] {
                let from = self.paths.drivers.join(&name);
                if from.is_file() {
                    fs::copy(&from, cache.join(&name)).map_err(io_error(from.display()))?;
                }
            }
        }
        args.extend(inner.iter().map(String::as_str));
        if let Err(err) = self.chroot(&args) {
            self.note(&format!("!! the drivers are not installed: {err}"));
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
        let mut menu = vec![
            "sherlockos-grub-config",
            "--root-uuid",
            &root_uuid,
            "--subvol",
            &subvol,
        ];
        // Encrypted, GRUB reads the kernels on the clear /boot (ADR 0050).
        if let Some(boot_uuid) = &state.boot_uuid {
            menu.extend(["--boot-uuid", boot_uuid]);
        }
        self.chroot(&menu)?;
        // The firmware's own entry, when its variables can be written.
        let nvram = Path::new("/sys/firmware/efi/efivars").is_dir();
        self.chroot(&steps::grub_install(steps::GrubInstall::Entry { nvram }))?;
        if self.beside().is_none() {
            // The fallback path, which every firmware boots: the disk is SherlockOS's alone.
            self.chroot(&steps::grub_install(steps::GrubInstall::Removable))?;
        } else {
            self.other_systems(state)?;
        }
        // The menu's theme (lot S-19), as the disk image puts it: its pacman hook did nothing
        // while the key was built, GRUB having no EFI partition then. A theme not put leaves
        // GRUB's plain menu, which boots: said, not fatal.
        let theme = self.paths.target.join("usr/bin/sherlockos-boot-theme");
        if theme.exists()
            && let Err(error) = self.chroot(&["sherlockos-boot-theme"])
        {
            self.note(&format!("warning: the boot menu's theme not put: {error}"));
        }
        Ok(())
    }

    /// Beside Windows: its fallback path stays its own, also when GRUB is written again; the
    /// other systems go into `/efi/grub/other-systems.cfg`, the only file of them, which the
    /// menu's `entries.cfg` reads and counts (it shows the menu when there is one, lot S-19) and
    /// that neither `sherlockos-grub-config` nor `sherlockos-boot-theme` rewrites.
    fn other_systems(&mut self, state: &State) -> Result<(), RunError> {
        self.write(
            steps::NOT_FALLBACK_MARK,
            "# EFI/BOOT/BOOTX64.EFI is Windows' (installed beside it): never written by SherlockOS.\n",
        )?;
        let (_, found) = self.ask("os-prober", &[])?;
        let efi = PathBuf::from(&state.efi);
        let windows = self
            .target("/efi")
            .join(steps::WINDOWS_BOOT_MANAGER.trim_start_matches('/'));
        let windows_on_efi = find_ignoring_case(&windows);
        let mut entries = String::from(steps::OTHER_SYSTEMS_HEADER);
        for (partition, path, name) in steps::systems_beside(&found, &efi, windows_on_efi) {
            let shown = partition.display().to_string();
            let uuid = self.command("blkid", &["-s", "UUID", "-o", "value", &shown])?;
            entries.push_str(&steps::efi_entry(&name, uuid.trim(), &path));
        }
        self.write(steps::OTHER_SYSTEMS_MENU, &entries)
    }
}

/// Whether a file exists, its path read without case as FAT does (Windows writes `EFI/Microsoft`,
/// others `EFI/microsoft`).
fn find_ignoring_case(path: &Path) -> bool {
    if path.exists() {
        return true;
    }
    let mut here = PathBuf::from("/");
    for part in path.components().skip(1) {
        let wanted = part.as_os_str().to_string_lossy().to_lowercase();
        let Ok(entries) = fs::read_dir(&here) else {
            return false;
        };
        let next = entries.flatten().map(|e| e.path()).find(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().to_lowercase() == wanted)
        });
        match next {
            Some(next) => here = next,
            None => return false,
        }
    }
    here.is_file()
}

/// The bytes of a folder's files, and of those of its folders: pacman downloads into a folder of
/// its cache before it moves each file.
fn folder_bytes(folder: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(folder) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => folder_bytes(&entry.path()),
            Ok(kind) if kind.is_file() => entry.metadata().map_or(0, |m| m.len()),
            _ => 0,
        })
        .sum()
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
