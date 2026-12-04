# CI Rust

The CI fails any pull request that does not pass `just verify`. It runs on GitHub Actions,
described in `.github/workflows/ci-rust.yml`, in two jobs side by side since lot Q-18b.

## When it runs

| Event | What happens |
| --- | --- |
| Pull request, opened or updated | One run. A new commit cancels the one in progress |
| Commit on `main` | One run, carried to the end, which also saves the cache |

## What it checks

Two jobs run side by side, each on its machine:

- `checks` runs `just checks`: `fmt-check`, `check-language`, `lint`, then `check-tokens`,
  stopping at the first one that fails. The two checks that compile nothing come first, so they fail in seconds.
- `verify` runs `just test-ci`: the tests through `cargo-nextest`, then the doc tests; then
  `just check-screenshots`, the visual tests (below).

| Recipe | Command | Fails if |
| --- | --- | --- |
| `just fmt-check` | `cargo fmt --all -- --check` | A file does not follow `rustfmt.toml` |
| `just check-language` | `distro/tests/check-language.py --self-test`, then `distro/tests/check-language.py` | One of the checker's own cases fails, or French is left in development text (ADR 0017) |
| `just lint` | `cargo clippy --workspace --all-targets --all-features -- -D warnings` | Clippy or rustc emits a warning, or a lint of `[workspace.lints]` is broken |
| `just check-tokens` | `cargo check -p sherlock-ui --no-default-features --lib` | sherlock-ui does not build without its `iced` feature, as the compositor and the configuration crates take it: `lint` builds every feature and does not see it (lot Q-53) |
| `just test-ci` | `cargo nextest run --workspace --all-features --profile ci`, then `cargo test --workspace --all-features --doc` | A test fails or does not compile |

Locally, `just verify` runs `just checks` then `just test`, the same tests through `cargo test`:
nothing more to install. The CI has no command list of its own: it runs the recipes of the
`justfile`.

**Why nextest** (lot Q-18b). `cargo test` runs the test binaries one after the other, each with
its tests side by side: the whole was the sum of the binaries, about three minutes once D-25d
optimized the software renderer, and one test of a single binary (the lock screen's captures)
held a minute alone. `cargo-nextest` runs every test in a process of its own, the tests of all
binaries side by side on the four processors of the machine. Its settings are in
`.config/nextest.toml`, profile `ci`: every failure reported, a test slower than a minute named
(and killed, failed, after five: lot Q-59),
and the tests that measure time against a fake service (the media keys, the session lock and
logind, the frame cycle, the watchers of `system-services`) running alone, so that the drawing
tests beside them do not slow those services down. A test that keeps a global of the process
(the color theme of the captures) is safe there, each process having its own; under `cargo test`
those tests still take a lock, as before.

The image build and the boot in QEMU, required by rule 3 of `CONTRIBUTING.md`, run in a second workflow,
`.github/workflows/ci-boot.yml`, a single job since lot Q-141, the required check `test-boot`,
described in `docs/boot-tests.md`. It adds two
official actions, `actions/cache` and `actions/upload-artifact`, pinned by digest like the others.
A pull request is green only if `checks`, `verify` and `test-boot` all are.

Our packages and the `[sherlockos]` pacman repository are built by a third workflow,
`.github/workflows/ci-distro.yml`, job `packages`, described in `docs/packages.md`, beside its job
`kernels`, which builds the kernel set (`docs/kernels.md`); its job `repository` puts both
together and signs them on `main`; then its job `image` builds and boots the disk of an installed
system and the install key (`docs/disk.md`, `docs/image.md`), and `install` installs from that
key (`docs/installer.md`), then uses the installed system as a user would (`docs/user-journey.md`),
and `install-hardware` again on NVMe, SATA and USB disks and with
virtio-gpu, one machine each (lot S-36). It is heavy, so it
only runs on a pull request that changes what the packages and the images are made of, on the
commits of `main` that do, every Monday and by hand; when it runs, it must be green too.
Its job `scripts` checks the scripts of the publication with shellcheck and runs their tests in
the Arch container, `publish.sh` against a fake GitHub, `reuse.sh` against a fake release; its job
`repository` reuses each package published unchanged (lot S-37); its job `publish`, on `main` only,
publishes the signed repository as a release of `sherlock-kernel/packages`, with the secret
`PACKAGES_TOKEN`, and fails without it (`docs/publishing.md`). The workflow Release
(`.github/workflows/release.yml`, by hand) cuts a beta, a release candidate or a version from a
commit of `main` that CI distro passed, with that run's ISO (`docs/releases.md`).

## The watch over Arch

Since lot Q-06, the workflow `Arch watch` (`.github/workflows/arch-watch.yml`) runs every Monday
at 06:41 UTC, after `Arch snapshot` (`docs/updates.md`, « Moving Arch's date »), and by hand.
`.github/watch/arch-watch.py check` takes our packages, those named by the images' package lists
(`distro/image/profile/packages.x86_64`, `distro/disk/packages.x86_64`) and by the `depends` of
our PKGBUILDs, with all they depend on, from the databases of `core`, `extra` and `multilib` at
the date of `distro/arch/snapshot` in the Arch Linux Archive. It compares them with Arch's
current databases (`geo.mirror.pkgbuild.com`) and with the security tracker's public list
(`https://security.archlinux.org/all.json`), versions compared as pacman does, and writes one
report:

| Section | What | To act on |
| --- | --- | --- |
| The date | How old `distro/arch/snapshot` is | Over 14 days: the weekly pull request was not merged |
| Advisories fixed in Arch, not at our date | A group whose fixed version is newer than ours | Yes: merge the pull request of `Arch snapshot`, or start it by hand |
| Advisories open in Arch | A group still « Vulnerable », without a fix, that touches a version of ours | No: nothing to take yet; some groups of the tracker are years old |
| Named by us, not found | A package of our lists gone from Arch since our date, or never in it | Yes: rename or remove it |
| Newer in Arch | Each package of ours whose version moved since our date | No: the next date takes them |

The workflow keeps **one** issue, « Arch : versions et avis de sécurité »: it opens it when
something is to act on, and updates the open one every week whatever the report says; closing it
is the author's, and the next report to act on opens it again. It never opens a pull request and
never pushes: its token may read the repository and write issues, nothing more
(`issues: write`). The addresses can be changed by `ARCHIVE_URL`, `MIRROR_URL` and `TRACKER_URL`,
`file://` included. The client names itself `sherlockos-arch-watch`, never a person.

Its self-test (`python3 -I .github/watch/arch-watch.py --self-test`, offline: pacman's version
order, the PKGBUILDs' arrays, the dependencies, the advisories, the whole check against a fake
archive, mirror and tracker) runs before each watch, and on the pull requests that change the
script or the workflow, in the same workflow: the heavy jobs do not read `.github/watch/`.
The packages that `sherlockos-hardware-packages` installs on a machine as its hardware asks (the
NVIDIA driver) are not in the closure, nor the version of `supergfxctl` that we build from its
upstream.

## What a pull request runs

Since lot Q-94, the heavy jobs run only for the pull requests that need them. Each of the two
heavy workflows starts with a light job, `changes`, on GitHub's machines: it runs
`.github/scripts/changes.sh`, which compares the merge commit of the pull request with its base
(`git diff --no-renames --name-only`, no third-party action) and says what the pull request
touches.

Since lot Q-140, the real tests of the distribution (the packages, the kernels, the install key,
the installation, the upgrade, the publication) run on `main`, and a pull request runs them only
when it changes the distribution itself: its recipes, its boot (GRUB, the initramfs, the
encryption, Plymouth), its migrations, its installation, or what builds them. A pull request that
only changes the desktop, Sherlock or the docs gets `checks`, `verify` and `test-boot`: about ten
minutes instead of one and a half to three hours, and six jobs instead of fourteen (`changes` twice,
`test-boot` and the migrations' `check` among them, under a minute each).

| Workflow | Its heavy jobs run when the pull request changes |
| --- | --- |
| `ci-distro.yml`: `scripts`, `packages`, `kernels`, `repository`, `image`, `install`, `upgrade` | `distro/`, `desktop/installer/`, `desktop/install-engine/`, `assets/`, `third_party/`, `TRADEMARKS.md`, `rust-toolchain.toml`, `.cargo/`, `VERSION`, `justfile`, `ci-distro.yml`, `.github/scripts/` |
| `ci-boot.yml`: the bench steps of `test-boot` | `distro/builder/`, `distro/tests/`, `justfile`, `ci-boot.yml`, `.github/scripts/` |

The first list is `full_paths` of `changes.sh`. What it leaves out is compiled and tested by
`checks` and `verify` on every pull request: the rest of `desktop/` and `sherlock/`, `Cargo.toml`
and `Cargo.lock`, `docs/` (`docs/design/images/` included: Rust builds it in), the Markdown files
at the root. Those changes reach the packages, the key and the installed system on `main`, whose
run builds, boots, installs and upgrades everything before it publishes: a failure there is
`main`'s, and the next pull request fixes it. The user's journey of lot Q-110, which runs in
`install`, therefore checks a change of the desktop on `main` only.

`changes.sh` keeps a second list, `distro_paths`, wider: what the packages and the images are made
of, the `push` paths of `ci-distro.yml` on `main` (a commit of `main` that only changes the docs
builds nothing). Its self-test checks that each path of the first list is in the second, and the
second in the workflow.

- On `main`, every Monday and by hand, `changes.sh` says yes to everything: `main` builds the
  image and publishes. `ci-distro.yml` still runs on `main` only for the commits that change what
  the packages and the images are made of, and `ci-boot.yml` only for those that change the bench
  (their `push` paths, which the script's self-test checks against its lists): the disk and the
  key of every other commit boot through the same bench in the job `image`.
- A skipped job shows as skipped, never as waiting. `checks` and `verify` run on every pull
  request, as before.
- When `changes.sh` cannot tell (no merge commit), the heavy jobs run: one too many, never one
  missing. When its self-test fails, the job that ran it fails.
- A new path that the packages or the bench read goes into the lists of `changes.sh`, and into
  the `push` paths of `ci-distro.yml` or `ci-boot.yml`; `changes.sh --self-test` runs before each
  use.

**The required check `test-boot`** is the whole of `ci-boot.yml` since lot Q-141: one job, where
three (`changes`, `boot-bench`, then `test-boot` to report) took three machines from the queue for
every pull request. Its first steps run `changes.sh`; when the pull request does not change the
bench, the step « Nothing to boot » says so and every step of the bench shows as skipped in the
log, and the check is green in a few seconds on GitHub's machines.

| What happens | `test-boot` |
| --- | --- |
| The pull request changes the bench, which boots | Green |
| The pull request does not change the bench | Green: « Nothing to boot », the bench's steps skipped |
| The bench fails, or the job goes over its time limit | Red |
| The job is cancelled (a newer push) | Cancelled; the newer run reports |
| `changes.sh --self-test` fails | Red |

## How it sets up

- **Rust.** `rustup toolchain install`, without an argument, installs the version and the
  components written in `rust-toolchain.toml`. No version is written in the workflow: changing
  `rust-toolchain.toml` is enough.
- **System libraries.** `libxkbcommon-dev`, `libwayland-dev`, `libudev-dev`, `libinput-dev`,
  `libseat-dev`, `libgbm-dev` and `libdrm-dev`, installed by `apt-get` on every run, because the
  CI machine is new every time. The compositor (smithay) links to libxkbcommon, and to udev,
  libinput, libseat and GBM for the real session (lot D-14); its integration test loads
  libwayland-client. `xwayland` provides the `Xwayland` binary,
  which the XWayland integration test (`tests/xwayland.rs`) starts, and `libegl1` the
  `libEGL.so.1` without which Xwayland stops at startup: libepoxy loads it at run time, and the
  `xwayland` package does not pull it in. `libegl-mesa0` is Mesa's EGL, whose software device
  (llvmpipe) draws the genie of the compositor without a GPU (`tests/genie.rs`, lot D-19): the
  test fails on the CI without it. `dbus-daemon` runs the private session buses of the
  notification daemon's tests (`desktop/notifications/tests/dbus.rs`). `mesa-vulkan-drivers`
  gives Mesa's software Vulkan driver (lavapipe), on which `sherlock-3d` renders the mascot off
  screen (lot D-30). `bubblewrap` gives `bwrap`, which the sandboxes server's tests run
  (`sherlock/sherlockd/tests/sandboxes_server.rs`, lot A-29), the user namespaces that Ubuntu
  24.04's AppArmor restricts being allowed by `sysctl` first. Any system library added here is also added to the prerequisites of the
  local machine.
- **Mascot.** `just mascot` downloads the 3D model of Sherlock (`sherlock.glb`, 1.4 MiB) from
  the public repository `dodolereporter/sherlock`, at the revision and SHA-256 pinned in the
  `justfile`: it is not in this repository (ADR 0024). `just verify` then runs with
  `SHERLOCK_3D_REQUIRE=1`, so the tests of `sherlock-3d` fail instead of skipping when the
  model or the Vulkan driver is missing.
- **Python.** `check-language` runs with the `python3` of the image (3.12 on `ubuntu-24.04`) and
  only uses its standard library. The workflow prints its version before `just verify`.
- **just and cargo-nextest.** Installed by `taiki-e/install-action`, which checks their
  release files: just 1.59.0 in both jobs, cargo-nextest 0.9.151 in `verify`, pinned in the
  workflow.
- **Cargo cache.** `Swatinem/rust-cache` keeps the Cargo registry and the `target` folder. Its key
  contains the rustc version and `Cargo.lock`: a change to either starts from a fresh cache. Only
  runs on `main` save the cache. Pull requests read it without overwriting it. Each job keeps a
  cache of its own: clippy's for `checks`, the tests' build for `verify`.
- **Third-party actions.** Each one is pinned by the full digest of its commit, with the version in
  a comment. To upgrade one, replace the digest and the comment together.
- **Machine.** `ubuntu-24.04`, named explicitly rather than `ubuntu-latest`, so that an image change
  does not break the CI by surprise.
- **Disk.** The `target` folder of the whole workspace no longer fits on the runner's disk with
  full debug information (lot D-14 brought the real session's dependencies: `ld` died with a bus
  error, the next run with `No space left on device`). The CI builds with
  `CARGO_PROFILE_DEV_DEBUG=line-tables-only`, which keeps file and line in backtraces, and
  `CARGO_INCREMENTAL=0`.
- **Maximum duration.** 30 minutes per job (15 for the single job before Q-24). Beyond that, the
  run is stopped and counts as a failure.

## The caches of the distribution

The GitHub Actions cache of the repository holds 10 GB; the oldest entry read goes first. Since lot
Q-142, `ci-distro.yml` keeps two things there besides the Cargo caches of `checks` and `verify`, and
only `main` writes them: a pull request reads `main`'s entries and never writes one that another
pull request or `main` could read (GitHub's own rule for the caches of a branch).

| Entry | Key | Written by | Read by | What it saves |
| --- | --- | --- | --- | --- |
| `arch-packages-<hash>` | `distro/arch/snapshot`: Arch's packages at that date never change | `image` on `main`, once per date | `packages` and `image` on GitHub's machines | The disk downloaded 1.6 GiB from `archive.archlinux.org`, about 16 of the 29 minutes of `image`, and the key 360 MiB more; `packages` 220 MiB |
| `kernels-<hash>` | `distro/kernels/`, `distro/packages/nvidia-open/`, `distro/packages/broadcom-wl/`, `distro/arch/` | `kernels` on `main`, when its key is missing | `kernels` on a pull request | About 12 minutes of a machine: the kernels downloaded and their signatures checked, the NVIDIA modules built |

Nothing is published from a cache. `main` always builds its kernel set and downloads what its own
machines miss: the repository it signs and publishes holds only what that run built, checked and
booted (`docs/publishing.md`). The entry of Arch's packages holds Arch's packages only: those of our
repository, the kernel set's included, are left out when it is written, and the disk's and the
key's builds remove any file of our repository's names from pacman's cache before they install
(`distro/disk/build.sh`, `distro/image/build.sh`). pacman checks every package it installs from
the cache against Arch's keys, as it does a download.

The author's machines keep their own caches (`ARCH_CACHE`, below): they do not restore these
entries. When `main`'s `image` runs on one of them, it copies Arch's packages from its cache into
`../sherlockos-arch-cache/pacman` and uploads them once per date of the archive (a few minutes,
once a week when the date moves). The path is relative to the workspace on purpose: the cache's
version includes it, and it must be the same on every machine.

The bench's build image (`builder-<hash>`) is saved by `ci-boot.yml` on `main` only when it runs on
GitHub's machines, which it no longer does since lot Q-80: the jobs that miss it build it again, in
about 35 seconds.

## The author's machines

Since lot Q-80, the heavy jobs run on the author's own runners for `main` and the runs by hand,
and since lot Q-95 on GitHub's machines for every pull request, so that both add up: `packages`, `image` and `install` of `ci-distro.yml`, and `test-boot` of
`ci-boot.yml` (Docker, KVM, a release build). `checks` and `verify` stay on GitHub's machines:
they install their libraries with `sudo apt-get`; so do `kernels` and `repository` of
`ci-distro.yml`, which keep nothing on a runner (no cargo target) and start no virtual machine.

| Event | Machine of a heavy job |
| --- | --- |
| Commit on `main`, the Monday run, a run by hand | `[self-hosted, Linux, X64]`; the jobs that start a virtual machine (`test-boot`, `image`, `install`) too |
| Pull request, from a branch of this repository or from a fork | `ubuntu-24.04` (lot Q-95): up to 20 at once on GitHub's machines, and never a pull request's code on the author's machines (`upgrade` included since lot Q-140) |
| Repository variable `CI_SELF_HOSTED` set to `off` | `ubuntu-24.04`, everything (machines off, or full) |

A fork's pull request can change the workflows themselves, so the routing alone does not protect
the machines: the repository requires approval before running the workflows of outside
contributors (Settings, Actions, General, « Require approval for all external contributors »).
Read a fork's changes to `.github/` before approving its run.

The runners, as the workflow `Runner check` (`.github/workflows/runner-check.yml`, by hand) saw
them on 2026-11-28:

| | `laptop`: `LP-DEB-01` to `04` | `docker`: `W11-DOCKER-1` to `4` |
| --- | --- | --- |
| Where | The laptop, Debian 13, as the user's services | Containers on the desktop computer (Docker Desktop, WSL 2), Ubuntu 24.04 |
| Processors, memory | 16, 15 GB, shared by the 4 | 24, 23 GB (WSL 2's machine), shared by the 4 |
| Disk | 181 GB free | 952 GB free (WSL 2's disk) |
| Docker | 29.10, one daemon for the 4 runners | 29.9, a daemon inside each runner (images not shared) |
| Privileged containers, mount, loop devices | Yes | Yes |
| `/dev/kvm` on the runner and in a container | Yes | Yes (WSL 2's nested virtualisation) |
| The workspace seen by Docker at its own path | Yes | Yes |
| `sudo` | No | Yes, not used |
| `/tmp` | Shared by the 4 | One per container |

Both kinds build (`packages`) and start virtual machines (lot Q-90). From lot Q-86 to Q-90,
only the laptops started them: the red `test-boot` of the self-hosted runs had come from the
`W11-DOCKER` runners (no `BOOT-OK` after 90 s, or OVMF stopping on a general protection
fault). `Runner check` then proved them: its step « OVMF under KVM » starts OVMF three times
with 2048 MiB and each processor model, 90 s each at most (`docs/boot-tests.md`), and passed
on all eight. If a boot fails on one of them again, its log names the runner. Run
`Runner check` again after changing a machine.

**Waiting for a slot** (lot Q-88): the step « Prepare the machine » waits for a heavy slot with
a ceiling of its own, 90 minutes; the job's timeout is that ceiling plus the former budget of its
work (30 minutes for `test-boot`, 75 for `image`, 60 for `install`, 90 for `packages`), so that a job
queued behind others on the four laptop runners no longer times out before it starts.

**Tools of a runner** (lot Q-89): `taiki-e/install-action` works in `$HOME`
(`~/.install-action`, its downloads and its `bin`). The runners of one machine share that home,
and two jobs installing `just` at once broke each other's (« (deleted) », tar and mv errors). On
the author's machines, the step « A tools folder of this runner » gives install-action a home of
its own, `$RUNNER_TOOL_CACHE/sherlockos-tools/$RUNNER_NAME`; GitHub's machines keep theirs.

**Files left as root** (lot Q-93): the Arch container (`distro/arch/container.sh`) runs as root;
its scripts give their files back at their end, but a container stopped from outside (a job
cancelled, a timeout) never got there, and its root-owned files in `distro/output` broke the next
job's checkout on the same runner. `container.sh` now removes its container and gives
`distro/output` and `distro/tests/output` back to the runner's user from the host side, whatever
ended it; and each heavy job removes such leftovers through a container before its checkout,
inside the workspace only.

**Each heavy job, on these machines** (`.github/scripts/ci-host.sh`):

- *prepare*, after the checkout: refuses to start, with a clear error, under 15 GB free on the
  workspace's or Docker's file system; points `ARCH_CACHE` at the runner's tool cache; skips the
  restore of the bench's build image when Docker already has it; then takes a **heavy slot** of
  the machine, 2 by default, waiting for one if needed. The slot is a lock file shared by the
  runners of the machine (`/tmp/sherlockos-ci-slots`), held until the job ends: GitHub's
  concurrency groups cancel a job that waits beyond the first one, so they cannot count to two;
- *cleanup*, at the end, even on failure or cancellation: gives the slot back; removes
  `distro/output` and `distro/tests/output` (through a container if root left files there) and
  the build image's archive; removes stopped containers, untagged images and the build cache over
  2 GB; trims the pacman and cargo caches of the runner to 3 GB (packages not read for 3 days
  first, then all of it); removes the runner's cargo target (below) when it is over its limit. The
  two base images stay: the bench's build image and the pinned
  `archlinux` image, replaced when their definition changes (the old one is then pruned);
- *KVM*: the step that opens `/dev/kvm` with `sudo` runs on GitHub's machines only.

**One build per run, a cargo target per runner** (lot Q-94). Only `packages` compiles: `image`
and `install` take its repository and its ISO as artifacts, and the bench's build image comes from
Docker or the cache. `image` builds the disk of an installed system once, boots it, then builds
the key whose installer carries it: before, a job `disk` built the same disk a second time beside
`image`. And *prepare* points `ARCH_CARGO_TARGET` at `$RUNNER_TOOL_CACHE/sherlockos-target`: the
release build of the workspace stays on the runner for its next `packages` job, which compiles
again only the workspace's crates, not their dependencies (`docs/packages.md`). It is bounded by
`SHERLOCKOS_CI_TARGET_GB`, checked by *cleanup*: over it, the whole folder goes, and the next
build compiles everything once. The default is 4 GB on a bare machine (the laptop) and 0, no
target kept, for a runner in a container (`/.dockerenv`): the `W11-DOCKER` runners keep their
files in the virtual disk of Docker Desktop, on a `C:` of the desktop computer with about 20 GB
free. Set the variable on a runner to choose otherwise.

Nothing is installed on the machine by the jobs, apart from `just` in `~/.cargo/bin` by
`taiki-e/install-action`, without `sudo`; everything else runs in containers.

**What the machine must have** (Debian 13 for the laptop):

- the GitHub Actions runner, as a service, its user without `sudo`;
- Docker (29 on the laptop), the runner's user in the `docker` group, privileged containers
  allowed (`mkarchiso` and the disk's build mount file systems and use loop devices), and
  `docker buildx` (`docker builder prune`);
- `/dev/kvm` that the runner's user can open (its `kvm` group): without it QEMU emulates, and
  the boots time out;
- `bash`, `git` 2.18 or later, `coreutils`, `util-linux` (`flock`, `df`), `procps` (`pkill`),
  `findutils`, `tar`, `zstd`, `curl`;
- network access to github.com, Docker Hub, `archive.archlinux.org`, `snapshot.debian.org` and
  crates.io;
- 15 GB free at the start of a job, more is better: `packages` writes several GB (the release
  build in its container, the packages), `image` a disk and an image of a few GB each, before
  cleanup, and the runner's cargo target stays (up to 4 GB, none in a container by default);
- the runners of one machine as the same user, or at least sharing `/tmp`, for the slots.

Settings of a machine, in the `.env` file of each of its runners (then restart the runner), or
as `--env` of a runner's container:

| Variable | Default | What |
| --- | --- | --- |
| `SHERLOCKOS_CI_HEAVY_SLOTS` | 2 | Heavy jobs at the same time on the machine (laptop: 15 GB of memory, 2) |
| `SHERLOCKOS_CI_MIN_FREE_GB` | 15 | Free space a heavy job needs to start |
| `SHERLOCKOS_CI_CACHE_GB` | 3 | Size kept of the pacman and cargo caches, per runner |
| `SHERLOCKOS_CI_TARGET_GB` | 4, 0 in a container | Size kept of the cargo target of `packages`, per runner; 0 keeps none |
| `SHERLOCKOS_CI_SLOTS_DIR` | `/tmp/sherlockos-ci-slots` | Folder of the slots' locks, shared by the runners of the machine |

**Runners in containers.** Each container has its own `/tmp`: the heavy slots count the jobs of
all the runners only when the folder of their locks is a volume they share, named in
`SHERLOCKOS_CI_SLOTS_DIR` (a runner in a container without it gets a warning, and its slots count
its own jobs only). Without that volume, the limit is the number of runner containers, one job
each, and the `--cpus` and `--memory` of each container are what protects the computer. With a
Docker daemon inside each runner, as `W11-DOCKER-*` have, the images and the build cache live in
that container: give it a volume of its own so that they survive a restart, bounded by the
cleanup of each job. Recommended, on the desktop computer, which also compiles (24 processors,
23 GB for WSL 2):

```sh
docker volume create sherlockos-ci-slots
for i in 1 2 3 4; do
  docker run --detach --name "W11-DOCKER-$i" --restart unless-stopped \
    --privileged --device /dev/kvm \
    --cpus 6 --memory 8g --memory-swap 8g \
    --volume sherlockos-ci-slots:/var/lib/sherlockos-ci-slots \
    --volume "W11-DOCKER-$i-docker:/var/lib/docker" \
    --env SHERLOCKOS_CI_SLOTS_DIR=/var/lib/sherlockos-ci-slots \
    --env SHERLOCKOS_CI_HEAVY_SLOTS=2 \
    <the runner image, with its registration settings>
done
```

`--privileged` for the daemon inside, which itself runs `mkarchiso` and the disk's build in
privileged containers; `--device /dev/kvm` for QEMU; 6 processors and 8 GB each, at most 2 heavy
jobs at once: 12 processors and 16 GB at most for the CI, the rest for the computer. A runner
that uses the computer's Docker through its socket instead (`--volume
/var/run/docker.sock:/var/run/docker.sock`) needs its work folder mounted at the same path in the
container and on the computer, or the containers of the jobs see an empty `/repo`.

## Visual tests

Since lot Q-05, a rendering regression of the desktop fails `verify`. The headless rendering
tests already write their captures, `<name>-tiny-skia.png` in the cargo target's `tmp` folder
(iced's simulator, the software renderer tiny-skia, the fonts of `sherlock-ui` built in). After
`just test-ci`, `just check-screenshots` runs `visual-check check`
(`desktop/visual-check`): each picture `desktop/visual-check/references/<name>.png` is compared
with the capture of the same name, pixel by pixel. A pixel differs when one of its channels moves
by more than 24 out of 255, the shade of an anti-aliased edge; a capture fails when more than
0.05 % of its pixels differ, when its size changed, or when no test wrote it.
`references/tolerances.txt` gives a reference a larger share, at most 1 %, with the reason: only
Evidence's three, whose listing shows the time of the run (0.3 %).

The first references, 23 pictures (2.9 MB), cover what is used every day and holds still:

| Program | References |
| --- | --- |
| Bar (`desktop/bar/tests/render.rs`) | `bar`, `bar-light`, `bar-attached`, `sherlock-menu`, `sherlock-menu-light`, `control-centre`, `control-centre-light`, `calendar` |
| Dock (`desktop/dock/tests/render.rs`) | `dock-rest`, `dock-rest-light`, `dock-hover`, `dock-open`, `dock-menu` |
| Launcher (`desktop/launcher/tests/screens.rs`) | `launcher-screen-1366x768`, `launcher-screen-1920x1080` |
| Control Room (`desktop/control-room/src/scenarios.rs`) | `control-room-sound-wide-dark`, `control-room-bluetooth-wide-dark`, `control-room-keyboard-narrow-dark`, `control-room-touchpad-wide-dark`, `control-room-sherlock-wide-light` |
| Evidence (`desktop/evidence/src/scenarios.rs`) | `evidence`, `evidence-light`, `evidence-menu-selection-dark` |
| Games (`desktop/games-app/src/captures.rs`, lot J-27) | `games-home-dark`, `games-home-light`, `games-grid-dark`, `games-grid-light`, `games-page-dark`, `games-page-light` |

**Stability, measured** before choosing them: the five crates' capture tests run twice, a process
per test as nextest does, wrote 161 captures; 153 were the same bytes. `control-room-search`
is left out: its results fade in with the time of the run (up to 953 pixels moved by 54 from one
run to the next). Evidence's seven differed by 459 to 1 086
pixels (up to 0.05 %), the minute of the run in its dates. Run as `cargo test` does, several tests
of a binary in threads, 5 captures of the bar changed by 89 to 99 % of their pixels: the theme
of a capture is global to the process, and another test changed it meanwhile. The references are
therefore checked after nextest only (`just test-ci`, `just test-visual`), never after
`just test`. A theme's accent changed in `sherlock-ui` makes `bar` and `bar-light` fail (2.9 % and
3.3 % of their pixels). The CI's machine renders the same pixels as the development machine:
the bar, the dock, the launcher and Evidence matched their references at its first run.

**When it fails**, the job's log names each reference, the share of its pixels that differ and
by how much. The artifact `screenshots-diff` of the run holds, for each failing one, the capture
(`<name>-tiny-skia.png`) and the picture of the difference (`<name>-diff.png`: the reference
dimmed to grey, each differing pixel in red). Locally, `just test-visual` runs the capture tests
then the check (cargo-nextest needed), and leaves the same files in `target/visual-check/`.

**Accepting a change.** When the new rendering is the wanted one, in the same pull request:

```sh
just test-visual                     # writes the captures, shows what differs
just accept-screenshots              # every reference takes its current capture
just accept-screenshots bar dock-menu        # only those, or a new one added by its name
just accept-screenshots --captures <folder>  # from the CI's artifact, unzipped
```

Then look at the new references before committing them. A reference whose test is gone is
removed with its file. The pictures in each program's `screenshots/` folder stay the docs'
illustrations: they are not compared.

## Running it locally

Before opening a pull request:

```sh
just verify
```

This is exactly what the CI runs, with the same Rust version, read from `rust-toolchain.toml`.
Prerequisites of the local machine: `rustup`, `just`, `python3`, a C compiler (`gcc` and `libc6-dev` on
Debian), the compositor libraries (`libxkbcommon-dev`, `libwayland-dev`, `libudev-dev`,
`libinput-dev`, `libseat-dev`, `libgbm-dev` and `libdrm-dev` on Debian), the `Xwayland` server
(`xwayland` package on Debian), Mesa's EGL (`libegl-mesa0`, without which the genie test only
says it has nothing to draw with), `dbus-daemon` (package of the same name), `bwrap` (`bubblewrap`; without it the sandboxes
server's tests say so and pass) and, for the
mascot's off-screen render on a machine without an AMD chip, Mesa's Vulkan drivers
(`mesa-vulkan-drivers`). The tests of `sherlock-3d` need `just mascot` first; without the model
they say so and pass.

To run a single step:

```sh
just fmt-check       # format only
just check-language  # French left in development text
just fmt             # fixes the format
just lint            # clippy only
just checks          # the above and check-tokens: the CI's `checks` job
just test            # tests only, through cargo test
just test-ci         # tests as the CI runs them (needs cargo-nextest)
just test-visual     # the tests that write the captures, then the visual tests (needs cargo-nextest)
```

`just check-language` runs `distro/tests/check-language.py`, which reports French left in
development text (ADR 0017), after its own test cases (`--self-test`). It skips Rust string
literals, interface labels quoted « … » in docs and Rust comments, and data files. A French name
kept on purpose in a script or configuration file is announced by a comment containing
`check-language: allow-next-line` on the line above. It is part of `just verify`, so the CI fails
a pull request that leaves French in development text. To check only some paths:
`just check-language docs/ci.md justfile`.

## Reading a failure

In the pull request, the `CI Rust / checks`, `CI Rust / verify` or `CI boot / test-boot` check
turns red. The
"Details" link opens the log: the last recipe started by `just` is the one that failed, and its
output gives the file and line at fault. Fix it, run the same recipe locally (`just verify`, or
`just test-boot` and `just test-bench`), push. For `test-boot`, the log of the bench is in its own
steps, and the `boot-screenshots` artifact keeps the screenshot and the serial log.

Never disable a lint or a test to get the CI to pass.

## Making the check blocking

The workflow marks the pull request as failed, but it does not remove the merge button. For GitHub
to refuse the merge, the `verify` check must be declared required on `main`, by a branch protection
rule or a ruleset ("Require status checks to pass").

As of 24 November 2026, this setting is not available on this repository: it is private, and
GitHub reserves branch protection of private repositories to the Pro plan. The API answers
"Upgrade to GitHub Pro or make this repository public to enable this feature". Meanwhile, rule 1
of `CONTRIBUTING.md` holds by discipline: never merge a pull request unless `CI Rust / checks`,
`CI Rust / verify` and `CI boot / test-boot` are all green.
