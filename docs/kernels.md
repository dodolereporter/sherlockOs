# The kernel set

ADR 0042: the kernels of SherlockOS, their NVIDIA modules and NVIDIA's libraries move together,
as one set carried by our `[sherlockos]` repository, and reach users only once the images booted
with them (lot J-10). No machine ever builds a module: there is no DKMS on SherlockOS.

## What is in it

`distro/kernels/set` holds three versions, as pacman writes them:

| Line | Packages |
| --- | --- |
| `linux=` | Arch's `linux` and `linux-headers`, copied unchanged |
| `linux_lts=` | Arch's `linux-lts` and `linux-lts-headers`, copied unchanged |
| `nvidia=` | Arch's `nvidia-utils`, `opencl-nvidia`, `lib32-nvidia-utils`, `lib32-opencl-nvidia`, copied unchanged; our `nvidia-open` and `nvidia-open-lts`, built for the two kernels above |

The Arch packages come from `https://archive.archlinux.org/packages/`, which keeps every version,
with their signature: `build.sh` checks each against Arch's keyring and keeps it beside the
package. The `lib32-*` packages are carried for when `[multilib]` is enabled (S-16); the images do
not install them yet.

Our modules (`distro/packages/nvidia-open/PKGBUILD`) are built as Arch builds its own: `dkms
build` on NVIDIA's sources (Arch's `nvidia-open-dkms` at the same version), against the headers
of each kernel, in the build container. Each package depends on the **exact** version of its
kernel and of `nvidia-utils`. They carry no epoch (Arch's `nvidia-open-lts` has one): the CI's
artifacts refuse a colon in a file's name, and ours win by the order of the repositories anyway.

## Why Arch's kernel never gets ahead

1. `[sherlockos]` comes before `[core]` and `[extra]` in `pacman.conf`, and pacman takes a package
   from the first repository that has it, whatever its version further down: while our
   repository carries `linux`, `pacman -Syu` keeps ours, even when Arch's is newer.
2. `nvidia-open` depends on `linux=<version of the set>`: a different `linux`, installed by hand
   from `[core]` or with `pacman -U`, breaks that dependency, and pacman refuses the transaction.

## Commands

| Command | What it does |
| --- | --- |
| `just kernels` | Downloads and checks the set, builds the modules: `distro/output/kernels/` |
| `just image`, `just disk` | Add the set to `distro/output/repo` (`distro/kernels/merge.sh`), then build |

## The test before publication

In the CI (`.github/workflows/ci-distro.yml`), the job `kernels` builds the set; the jobs `image`
and `disk` build the install key and the disk with it and boot them: the key and the disk with
`linux` (through their menus), the disk with `linux-lts` (started by QEMU with the command line of
« Démarrage de secours »). On each boot, the boot marker (`docs/image.md`) checks that the
version magic of `nvidia` is the running kernel's, loads it with `modprobe`, and reads the
kernel's log:

- `Invalid module format`, `Unknown symbol` or `disagrees about version`: the module was built for
  another kernel, no `BOOT-OK`;
- `nvidia: loading out-of-tree module` or a line of `NVRM`: the kernel accepted the module. In
  QEMU, without an NVIDIA card, its start then stops at "no device", which is expected.

Only when every boot passed does the job `repository` add the set to the repository it uploads
(`docs/packages.md`). The real start of the module on a card is tried on the author's machine
(rule 9 of `CLAUDE.md`).

## Moving the set

1. Read the new versions of `linux`, `linux-lts` and `nvidia-utils` in Arch
   (`https://archive.archlinux.org/packages/`).
2. Change the three lines of `distro/kernels/set`, in a pull request of its own.
3. The CI builds the modules and boots both kernels; once green, the author tries the card on his
   machine, then merges.

The pinned date of `distro/arch/snapshot` moves apart: everything else follows the date, the set
only follows this file.
