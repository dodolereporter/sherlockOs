#!/usr/bin/env bash
# Builds the disk image of an installed SherlockOS (ADR 0042): GPT, an EFI partition with GRUB,
# and btrfs in subvolumes (@, @home, @log, @cache, @snapshots) with the two kernels in /boot of
# @, snapper and grub-btrfs. Runs in the privileged Arch container (distro/arch/container.sh
# --privileged, as root), from distro/output/repo. Called by `just disk` and by the CI.
# How to use it: docs/disk.md.
#
# Writes distro/output/disk/: sherlockos.img (raw, sparse); for the boot test of the fallback
# kernel: vmlinuz-linux-lts, initramfs-linux-lts.img and cmdline; for the installer, drivers/.
# Nothing is mounted: the file systems are written from folders (mkfs.btrfs --rootdir, mtools).
set -euo pipefail

repo=/repo
packages="$repo/distro/output/repo"
output="$repo/distro/output/disk"
work=/var/tmp/sherlockos-disk
top="$work/top"
root="$top/@"
esp_mib=256
kernel_params="console=tty0 console=ttyS0,115200"

# shellcheck source=distro/arch/setup.sh
. "$repo/distro/arch/setup.sh"

fail() {
    printf 'disk: %s\n' "$*" >&2
    exit 1
}

[[ -f "$repo/distro/disk/packages.x86_64" ]] || fail "run in the Arch container, repository on /repo (just disk)"
[[ -f "$packages/sherlockos.db" ]] || fail "no repository in distro/output/repo: just packages first"

give_back() {
    chown -R "${HOST_UID:-1000}:${HOST_GID:-1000}" "$repo/distro/output" /var/cache/pacman/pkg \
        2>/dev/null || true
}
trap give_back EXIT

arch_setup arch-install-scripts btrfs-progs dosfstools mtools grub util-linux

# The kernels, their NVIDIA modules and NVIDIA's libraries come from the kernel set, in our
# repository: Arch's kernel never gets in first (ADR 0042). The CI's repository has it already.
"$repo/distro/kernels/merge.sh"

# Our packages come from this repository only. The shared package cache may hold a file of the same
# name built and signed by another run (sherlockos-keyring keeps its version from one build to the
# next): pacman would take it, with its signature, instead of this repository's.
for package in "$packages"/*.pkg.tar.*; do
    rm -f "/var/cache/pacman/pkg/${package##*/}" "/var/cache/pacman/pkg/${package##*/}.sig"
done
# A repository signed on main is checked against the project's key, trusted here for the build;
# a development build of a pull request has no signatures, which the build's SigLevel allows.
trusted="$(sed -n 's/^\([0-9A-F]\{40\}\):4:$/\1/p' "$repo/distro/packages/sherlockos-keyring/sherlockos-trusted" | head -n 1)"
if ! pacman-key --add "$repo/distro/packages/sherlockos-keyring/sherlockos.key" >/dev/null 2>&1 ||
    ! pacman-key --lsign-key "$trusted" >/dev/null 2>&1; then
    fail "the project's key cannot be trusted for the build"
fi

# Our repository first, as on an installed system (ADR 0040), read from the disk.
conf="$work/pacman.conf"
rm -rf "$work"
install -d "$work" "$root"
{
    # As the key's: Arch's databases are not signed, its packages are.
    printf '[options]\nHoldPkg = pacman glibc\nArchitecture = auto\n%s\n' "$SHERLOCKOS_XFER"
    printf 'SigLevel = Required DatabaseOptional\nLocalFileSigLevel = Optional\n\n'
    printf '[sherlockos]\nSigLevel = Optional TrustAll\nServer = file://%s\n\n' "$packages"
    printf '[core]\nInclude = /etc/pacman.d/mirrorlist\n\n[extra]\nInclude = /etc/pacman.d/mirrorlist\n'
} >"$conf"

# Before the kernels are installed: their initramfs must not be built for this machine.
install -D -m 644 "$repo/distro/disk/rootfs/etc/mkinitcpio.conf.d/sherlockos.conf" \
    "$root/etc/mkinitcpio.conf.d/sherlockos.conf"
mapfile -t list < <(grep -v '^#' "$repo/distro/disk/packages.x86_64" | grep -v '^$')
pacstrap -C "$conf" -c -G -M "$root" "${list[@]}"

# The settings shared with the install key (language, keyboard, network, the boot marker), then
# those of an installed system. Not the key's own: archiso's initramfs, the journal in memory,
# the pacman hooks of its build.
# Not its /etc/shadow either: the one of pacstrap knows the system users. Its /etc/fstab (the
# key's Docker in memory) is written over below.
cp "$root/etc/shadow" "$work/shadow"
cp -a --no-preserve=ownership --remove-destination "$repo/distro/image/profile/airootfs/." "$root/"
rm -rf "$root/etc/mkinitcpio.conf.d/archiso.conf" "$root/etc/pacman.d/hooks" \
    "$root/etc/systemd/journald.conf.d/volatile-storage.conf"
# Nor the key's account: the installer creates the user's (S-21).
rm -rf "$root/etc/sysusers.d/sherlockos-live.conf" "$root/etc/tmpfiles.d/sherlockos-live.conf" \
    "$root/etc/sudoers.d/49-sherlockos-live" \
    "$root/usr/share/polkit-1/rules.d/49-sherlockos-live.rules" \
    "$root/etc/systemd/system/sherlockos-live-password.service" \
    "$root/etc/systemd/system/multi-user.target.wants/sherlockos-live-password.service"
# Nor its session opened without a login (S-28): greetd's file of the package, the login screen.
install -m 644 "$repo/distro/packages/sherlockos/greeter/sherlockos.toml" "$root/etc/greetd/sherlockos.toml"
# Nor the key's mask of systemd-networkd-wait-online: an installed system does not enable it.
rm -f "$root/etc/systemd/system/systemd-networkd-wait-online.service"
chmod 750 "$root/etc/sudoers.d"
chmod 440 "$root/etc/sudoers.d/10-wheel"
install -m 400 "$work/shadow" "$root/etc/shadow"
chmod 755 "$root/usr/local/bin/sherlockos-boot-marker"
cp -a --no-preserve=ownership --remove-destination "$repo/distro/disk/rootfs/." "$root/"
install -m 644 /etc/pacman.d/mirrorlist "$root/etc/pacman.d/mirrorlist"

# pacman reads our repository first, then Arch's, through the two mirrorlists the update service
# writes from the signed index, behind one link (ADR 0045, docs/updates.md). Until a first index
# is read, ours names no release, and Arch's is the archive at the date this disk was built from.
sed -i -e '/^\[core\]$/i [sherlockos]\nSigLevel = Required DatabaseRequired\nInclude = /etc/pacman.d/sherlockos-mirrors/sherlockos\n' \
    -e 's|^\(#\{0,1\}\)Include = /etc/pacman.d/mirrorlist$|\1Include = /etc/pacman.d/sherlockos-mirrors/arch|' \
    "$root/etc/pacman.conf"
grep -q '^\[sherlockos\]$' "$root/etc/pacman.conf" || fail "the disk's pacman.conf has no [core] to put [sherlockos] before"
mirrors="$root/etc/pacman.d/sherlockos-mirrors"
install -d "$mirrors.d/0"
printf '# No release followed yet: sherlockos-update writes it from the first signed index.\n' \
    >"$mirrors.d/0/sherlockos"
# shellcheck disable=SC2016 # $repo and $arch are pacman's variables.
printf '# Arch at the date this system was built from, until the first index.\nServer = https://archive.archlinux.org/repos/%s/$repo/os/$arch\n' \
    "$(grep -v '^#' "$repo/distro/arch/snapshot" | head -n 1)" >"$mirrors.d/0/arch"
ln -sfn sherlockos-mirrors.d/0 "$mirrors"

# snapper's configuration of /, from its default template; grub-btrfs names its submenu in the
# system's language, English by default (the installer writes the user's, steps.rs).
sed 's/^SUBVOLUME=.*/SUBVOLUME="\/"/' "$root/usr/share/snapper/config-templates/default" \
    >"$root/etc/snapper/configs/root"
sed -i -e 's/^#\{0,1\}GRUB_BTRFS_SUBMENUNAME=.*/GRUB_BTRFS_SUBMENUNAME="Snapshots"/' \
    -e 's|^#\{0,1\}GRUB_BTRFS_GRUB_DIRNAME=.*|GRUB_BTRFS_GRUB_DIRNAME="/efi/grub"|' \
    -e 's|^#\{0,1\}GRUB_BTRFS_GBTRFS_DIRNAME=.*|GRUB_BTRFS_GBTRFS_DIRNAME="/efi/grub"|' \
    "$root/etc/default/grub-btrfs/config"
# The kernel's command line, without a subvolume: the kernel mounts the default one (S-11c).
printf 'rw %s\n' "$kernel_params" | install -D -m 644 /dev/stdin "$root/etc/kernel/cmdline"

# root locked: no login, and the rescue and emergency targets give no shell (sulogin refuses a
# locked root), so that the boot menu's lock is not undone from there (lot S-19). The installer
# (S-21) asks for the user's account, an administrator through sudo.
arch-chroot "$root" passwd -l root
arch-chroot "$root" locale-gen
arch-chroot "$root" mkinitcpio -P
# A new system: every migration it ships is applied already (docs/updates.md).
if [[ -x "$root/usr/lib/sherlockos/sherlockos-migrate" ]]; then
    arch-chroot "$root" /usr/lib/sherlockos/sherlockos-migrate baseline
fi
arch-chroot "$root" systemctl enable snapper-timeline.timer snapper-cleanup.timer grub-btrfsd.service \
    greetd.service

# The file systems, by UUID.
root_uuid="$(cat /proc/sys/kernel/random/uuid)"
esp_id="$(od -An -N4 -tx4 /dev/urandom | tr -d ' ')"
esp_uuid="$(printf '%s-%s' "${esp_id:0:4}" "${esp_id:4:4}" | tr '[:lower:]' '[:upper:]')"
options="rw,noatime,compress=zstd:3"
{
    printf '# The file systems of SherlockOS: btrfs in subvolumes, the EFI partition on /efi.\n'
    # / without subvol=: the default subvolume, which `snapper rollback` changes (S-11c).
    printf 'UUID=%s / btrfs %s 0 0\n' "$root_uuid" "$options"
    for mount in "/@home:/home" "/@log:/var/log" "/@cache:/var/cache" "/@snapshots:/.snapshots"; do
        printf 'UUID=%s %s btrfs %s,subvol=%s 0 0\n' "$root_uuid" "${mount#*:}" "$options" "${mount%%:*}"
    done
    printf 'UUID=%s /efi vfat umask=0077 0 2\n' "$esp_uuid"
    # Docker's data (lot S-18): outside the snapshots of @, so that a rollback keeps the images
    # and the volumes, and the timeline does not keep every image ever pulled. Last, as the
    # migration 0005-containers adds them on systems installed before.
    for mount in "/@docker:/var/lib/docker" "/@containerd:/var/lib/containerd"; do
        printf 'UUID=%s %s btrfs %s,subvol=%s 0 0\n' "$root_uuid" "${mount#*:}" "$options" "${mount%%:*}"
    done
} >"$root/etc/fstab"

# GRUB on the EFI partition, its menu and modules in /grub (mounted on /efi/grub), so that it
# survives a rollback; the menu, written by sherlockos-grub-config, takes the kernels from the
# default subvolume, @ for now (S-11c).
install -d "$root/efi" "$work/esp/grub"
cp -r "$root/usr/lib/grub/x86_64-efi" "$work/esp/grub/"
"$repo/distro/packages/sherlockos/boot/sherlockos-grub-config" --root-uuid "$root_uuid" --subvol @ \
    --template "$repo/distro/packages/sherlockos/boot/grub.cfg.in" --cmdline "$root/etc/kernel/cmdline" \
    "$work/esp/grub/grub.cfg"
# Its theme beside it, at scale 1 on the bench's 1920 by 1080 screen (lot S-19). The installer
# lets sherlockos-boot-theme read the machine's screen.
"$root/usr/bin/sherlockos-boot-theme" --root "$root" --grub-dir "$work/esp/grub" --scale 1 \
    --gfxmode 1920x1080,auto --no-probe
# shellcheck disable=SC2016 # $root and $prefix are GRUB's variables.
printf 'search --no-floppy --fs-uuid --set=root %s\nset prefix=($root)/grub\nconfigfile $prefix/grub.cfg\n' \
    "$esp_uuid" >"$work/early.cfg"
grub-mkimage -O x86_64-efi -d "$root/usr/lib/grub/x86_64-efi" -c "$work/early.cfg" -p /grub \
    -o "$work/BOOTX64.EFI" part_gpt btrfs fat search search_fs_uuid configfile normal linux gzio \
    echo test all_video serial terminal loadenv regexp

# For the boot test of the fallback kernel, started by QEMU without GRUB.
rm -rf "$output"
install -d "$output"
cp "$root/boot/vmlinuz-linux-lts" "$root/boot/initramfs-linux-lts.img" "$output/"
printf 'root=UUID=%s rw %s\n' "$root_uuid" "$kernel_params" >"$output/cmdline"
# The drivers the installer adds on a machine that needs them, from the key (lot S-23b).
"$repo/distro/disk/drivers.sh" "$conf" "$root" "$output/drivers"

# The subvolumes: what @ holds under these folders moves to its own subvolume.
for move in "home:@home" "var/log:@log" "var/cache:@cache" "var/lib/docker:@docker" \
    "var/lib/containerd:@containerd"; do
    install -d "$top/${move#*:}"
    if [[ -d "$root/${move%%:*}" ]]; then
        find "$root/${move%%:*}" -mindepth 1 -maxdepth 1 -exec mv -t "$top/${move#*:}" {} +
    fi
    install -d "$root/${move%%:*}"
done
install -d "$top/@snapshots" "$root/.snapshots"
# As Docker and containerd make their folders.
chmod 710 "$top/@docker"
chmod 711 "$top/@containerd"

# The EFI partition, written with mtools.
esp="$work/esp.img"
mkfs.fat -F 32 -n SHERLOCKOS -i "$esp_id" -C "$esp" $((esp_mib * 1024)) >/dev/null
mmd -i "$esp" ::/EFI ::/EFI/BOOT
mcopy -i "$esp" "$work/BOOTX64.EFI" ::/EFI/BOOT/BOOTX64.EFI
mcopy -s -i "$esp" "$work/esp/grub" ::/

# btrfs, written from the folder: a third free beyond what it holds, and 1 GiB.
used_mib=$(($(du -sm "$top" | cut -f1) * 4 / 3 + 1024))
btrfs_img="$work/root.img"
truncate -s "${used_mib}M" "$btrfs_img"
mkfs.btrfs --quiet -L sherlockos -U "$root_uuid" --rootdir "$top" --compress zstd:3 \
    --subvol default:@ --subvol @home --subvol @log --subvol @cache --subvol @snapshots \
    --subvol @docker --subvol @containerd "$btrfs_img"
# mkfs.btrfs enlarges the file when the files need it: the partition takes its final size, or
# the kernel refuses a file system larger than its device.
used_mib=$((($(stat -c %s "$btrfs_img") + 1048575) / 1048576))

# The disk: GPT, the EFI partition from 1 MiB, btrfs after it, 1 MiB left for the backup table.
disk="$output/sherlockos.img"
truncate -s "$((1 + esp_mib + used_mib + 1))M" "$disk"
sfdisk --quiet "$disk" <<EOF
label: gpt
start=1MiB, size=${esp_mib}MiB, type=uefi, name="EFI"
start=$((1 + esp_mib))MiB, size=${used_mib}MiB, type=linux, name="SherlockOS"
EOF
dd if="$esp" of="$disk" bs=1M seek=1 conv=notrunc,sparse status=none
dd if="$btrfs_img" of="$disk" bs=1M seek=$((1 + esp_mib)) conv=notrunc,sparse status=none

rm -rf "$work"
printf 'disk: written in distro/output/disk:\n'
ls -ls "$output"
