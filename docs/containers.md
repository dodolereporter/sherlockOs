# Containers: Docker Engine and Compose

SherlockOS ships Docker Engine and Compose, started with the system (ADR 0009, lot S-18). The
Lab, the sandboxes (ADR 0010) and Sherlock's containers server (ADR 0034) use the daemon's API.

## What is installed

The `sherlockos-containers` package brings Arch's packages as they are, and three files of its
own. It belongs to the module Development (ADR 0060): until the modules' packages are there (lot
S-30a), it is a dependency of `sherlockos-desktop`, so that systems installed before get it at
their next update; they keep it, as the transition of ADR 0060 keeps Development for them. The
subvolumes `@docker` and `@containerd` are part of every system, Docker installed or not: a module
added later never touches `/etc/fstab`, and a module removed leaves Docker's data where it was.

| Item | Choice |
| --- | --- |
| Packages | `docker` (the daemon, the `docker` command, `containerd`, `runc`), `docker-compose` (`docker compose`), `docker-buildx` (`docker build` with BuildKit) |
| The daemon | The system's, as root: `docker.service` started with the system by a link the package ships (`multi-user.target.wants`), so that a container that restarts by itself comes back after a boot. Its socket `/run/docker.sock` belongs to the group `docker`, mode 0660 |
| cgroups | v2 only, systemd's default on Arch: the daemon uses the `systemd` driver, each container has its own cgroup namespace (`docker info`: `Cgroup Version: 2`) |
| The group `docker` | Made by Arch's package (`sysusers.d`). `sherlockos-docker-group.service`, before the logins, puts each member of `wheel` in it, once: the account the installer creates gets it at its first boot, as an administrator added later; one taken out of `docker` by hand stays out (`/var/lib/sherlockos/docker-group` lists those done) |
| Data | `/var/lib/docker` and `/var/lib/containerd`: on an installed system, the btrfs subvolumes `@docker` and `@containerd`, outside the snapshots of `@` (`docs/disk.md`); on the install key, in memory (`tmpfs`, the key's `/etc/fstab`), as Docker cannot build its layers on the key's overlayfs root |

**Not rootless.** Rootless Docker runs one daemon per user, started with the session, not with the
system; ADR 0009 asks for Docker active from the boot. The containers server reads rootless
Docker's socket first when a user sets one up (`docs/sherlockd.md`).

**The group `docker` is root on the machine**: whoever reaches the socket can start a privileged
container. It is given to the administrators only, who already are root through sudo; with it,
`docker` runs without their password. To give it up: `sudo gpasswd -d <user> docker`.

## Systems installed before

The packages come as dependencies of `sherlockos-desktop`; the group is given by the unit at the
next boot. The migration `0005-containers` (`docs/updates.md`) makes the subvolumes `@docker` and
`@containerd`, adds their lines to `/etc/fstab` after the others, as a new installation has them,
and mounts them; what Docker wrote before (a system updated by hand, then started) is moved into
them, Docker stopped meanwhile. A folder `/etc/fstab` already mounts, or a root that is not
SherlockOS's layout, is left as it is.

## The tests

| Test | What it checks |
| --- | --- |
| `distro/packages/sherlockos/containers/tests/test-docker-group.sh` | The administrators put in `docker` once each, the others never; one taken out stays out |
| `distro/update/tests/test-migration-containers.sh` | The migration, with `findmnt`, `mount`, `btrfs` and `systemctl` stood in for: both subvolumes made and mounted from the line of `@log`, twice; Docker's data moved; other layouts left |
| The boot marker (`docs/image.md`) | When Docker is installed: `docker.service` active, cgroups v2 (`cgroup2fs`, `docker info`), `docker compose` and `docker buildx` answer; an image made on the spot from the system's `cat` and its libraries (`docker import`, nothing downloaded) runs without network (`--network none`) and sees only its own cgroup (`0::/`); every member of `wheel` is in `docker`. Always: the data on `@docker` and `@containerd` (installed system) or in memory (key) |

Both scripts run in `just test-update`, and in the `scripts` job of the CI. The marker checks the
key, the disk and the installed system of the install test; the upgrade test checks that a system
updated from the last preview has the same packages, units and subvolumes as a new installation.
