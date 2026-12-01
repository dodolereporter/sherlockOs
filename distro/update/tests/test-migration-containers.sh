#!/usr/bin/env bash
# Tests the migration 0009-containers on a throwaway folder standing for /, with findmnt, mount,
# umount, btrfs and systemctl stood in for, on any machine with bash and the coreutils: the two
# subvolumes made and mounted from the line of @log, run twice; Docker's data moved with Docker
# stopped then started again; a root that is not btrfs, or not SherlockOS's layout, left.
# `just test-update`, and the `scripts` job of the CI.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=distro/packages/tests/fake-repo.sh
. "$here/../../packages/tests/fake-repo.sh"
migration="$here/../migrations/0009-containers"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
not() {
    ! "$@" >/dev/null 2>&1
}

# The stand-ins: the top of the file system is $FAKE_TOP, linked where it is mounted.
install -d "$work/bin"
stub() {
    printf '#!/bin/sh\n%s\n' "$2" >"$work/bin/$1"
    chmod 755 "$work/bin/$1"
}
# shellcheck disable=SC2016 # expanded by the stand-ins.
{
    stub findmnt 'case "$*" in *FSTYPE*) echo "$FAKE_FSTYPE" ;; *SOURCE*) echo /dev/vda2 ;; esac'
    stub mount 'echo "mount $*" >>"$FAKE_CALLS"
if [ "$4" = subvolid=5 ]; then rmdir "$6" && ln -s "$FAKE_TOP" "$6"; fi'
    stub umount 'echo "umount" >>"$FAKE_CALLS"; [ -L "$1" ] && rm "$1"'
    stub btrfs '[ "$1 $2" = "subvolume create" ] && mkdir "$3"'
    stub systemctl 'echo "systemctl $*" >>"$FAKE_CALLS"
if [ "$1" = is-active ]; then case " $FAKE_ACTIVE " in *" $3 "*) exit 0 ;; esac; exit 3; fi'
}
export PATH="$work/bin:$PATH" FAKE_CALLS="$work/calls"

# system NAME: a folder for / with the fstab of a disk built by distro/disk/build.sh before S-18.
system() {
    root="$work/$1"
    export SHERLOCKOS_ROOT="$root" FAKE_TOP="$work/$1-top"
    install -d "$root/etc" "$root/run" "$root/var/lib" "$FAKE_TOP/@" "$FAKE_TOP/@log"
    cat >"$root/etc/fstab" <<'FSTAB'
# The file systems of SherlockOS: btrfs in subvolumes, the EFI partition on /efi.
UUID=0f0e0d0c-0b0a-4908-8706-050403020100 / btrfs rw,noatime,compress=zstd:3 0 0
UUID=0f0e0d0c-0b0a-4908-8706-050403020100 /home btrfs rw,noatime,compress=zstd:3,subvol=/@home 0 0
UUID=0f0e0d0c-0b0a-4908-8706-050403020100 /var/log btrfs rw,noatime,compress=zstd:3,subvol=/@log 0 0
UUID=0f0e0d0c-0b0a-4908-8706-050403020100 /var/cache btrfs rw,noatime,compress=zstd:3,subvol=/@cache 0 0
UUID=0f0e0d0c-0b0a-4908-8706-050403020100 /.snapshots btrfs rw,noatime,compress=zstd:3,subvol=/@snapshots 0 0
UUID=ABCD-1234 /efi vfat umask=0077 0 2
FSTAB
    cp "$root/etc/fstab" "$work/$1.fstab"
    rm -f "$FAKE_CALLS"
}
run() {
    sh "$migration" >"$work/out"
}
added() {
    grep -c '/var/lib/\(docker\|containerd\)' "$root/etc/fstab" || true
}

# A system updated by the service: Docker just installed, never started.
export FAKE_FSTYPE=btrfs FAKE_ACTIVE=""
system updated
run
check "the line of /var/lib/docker, as the disk's build writes it" grep -qx \
    'UUID=0f0e0d0c-0b0a-4908-8706-050403020100 /var/lib/docker btrfs rw,noatime,compress=zstd:3,subvol=/@docker 0 0' \
    "$root/etc/fstab"
check "and of /var/lib/containerd" grep -qx \
    'UUID=0f0e0d0c-0b0a-4908-8706-050403020100 /var/lib/containerd btrfs rw,noatime,compress=zstd:3,subvol=/@containerd 0 0' \
    "$root/etc/fstab"
check "the lines before kept, the two added after them" cmp -s <(head -n 7 "$root/etc/fstab") "$work/updated.fstab"
check "both subvolumes made at the top, with Docker's modes" \
    test "$(stat -c '%a' "$FAKE_TOP/@docker" "$FAKE_TOP/@containerd" | tr '\n' ' ')" == "710 711 "
check "the top mounted from the root's device, then unmounted" grep -q '^mount -t btrfs -o subvolid=5 /dev/vda2 ' "$FAKE_CALLS"
check "and its folder removed" test -z "$(ls "$root/run")"
check "both mounted" test "$(grep -c '^mount /var/lib/' "$FAKE_CALLS")" == 2
check "Docker not stopped: it was not running" not grep -q 'systemctl stop' "$FAKE_CALLS"
check "the mount points made" test -d "$root/var/lib/docker" -a -d "$root/var/lib/containerd"
cp "$root/etc/fstab" "$work/fstab.first"
rm -f "$FAKE_CALLS"
run
check "a second run changes nothing" cmp -s "$root/etc/fstab" "$work/fstab.first"
check "and mounts nothing" not grep -q mount "$FAKE_CALLS"

# Updated by hand, then started: what Docker wrote is moved, Docker stopped and started again.
system started
install -d "$root/var/lib/docker/volumes/db"
printf 'rows\n' >"$root/var/lib/docker/volumes/db/data"
export FAKE_ACTIVE="docker.socket docker.service containerd.service"
run
check "the volume moved into @docker" test "$(cat "$FAKE_TOP/@docker/volumes/db/data")" == rows
check "and no longer under @" test ! -e "$root/var/lib/docker/volumes"
check "Docker stopped before, started after" test "$(grep -E 'systemctl (stop|start)' "$FAKE_CALLS")" == \
    "$(printf 'systemctl stop docker.socket docker.service containerd.service\nsystemctl start docker.socket docker.service containerd.service')"
check "both lines added" test "$(added)" == 2
export FAKE_ACTIVE=""

# A folder fstab mounts already, by the user: left; the other one added.
system custom
printf '/dev/sdb1 /var/lib/docker ext4 defaults 0 2\n' >>"$root/etc/fstab"
run
check "a mount of the user's left, the other added" test "$(added)" == 2
check "no @docker made" test ! -e "$FAKE_TOP/@docker"

# Not SherlockOS's layout, or not btrfs: nothing.
system other
sed -i '/@log/d' "$root/etc/fstab"
run
check "without @log: nothing" test "$(added)" == 0
check "and said" grep -q "not SherlockOS's layout" "$work/out"
system ext4
FAKE_FSTYPE=ext4 run
check "a root that is not btrfs: nothing" test "$(added)" == 0
checks_end
