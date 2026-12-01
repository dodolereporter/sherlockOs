#!/usr/bin/env bash
# Builds the disk image of an installed SherlockOS (ADR 0042): GPT, an EFI partition with GRUB,
# and btrfs in subvolumes (@, @home, @log, @cache, @snapshots) with the two kernels in /boot of
# @, snapper and grub-btrfs. Runs in the privileged Arch container (distro/arch/container.sh
# --privileged, as root), from distro/output/repo. Called by `just disk` and by the CI.
# How to use it: docs/disk.md.
#
# Writes distro/output/disk/: sherlockos.img (raw, sparse), sherlockos-nvidia.img (the same with
# NVIDIA's modules, for their test), for the boot test of the fallback kernel:
# vmlinuz-linux-lts, initramfs-linux-lts.img and cmdline; and drivers/ (lot S-23b).
# Nothing is mounted: the file systems are written from folders (mkfs.btrfs --rootdir, mtools).
set -euo pipefail

repo=/repo
packages="$repo/distro/output/repo"
output="$repo/distro/output/disk"
work=/var/tmp/sherlockos-disk
top="$work/top"
root="$top/@"
esp_mib=256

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
    printf '[core]\nInclude = /etc/pacman.d/mirrorlist\n\n[extra]\nInclude = /etc/pacman.d/mirrorlist\n\n'
    printf '[multilib]\nInclude = /etc/pacman.d/mirrorlist\n'
} >"$conf"

# The recipe shared with the installer's engine (ADR 0055): the initramfs's settings before the
# kernels are installed, so that theirs is not built for this machine; after pacstrap, the
# system's files and settings (distro/disk/sherlockos-install-recipe).
files="$work/files"
"$repo/distro/disk/recipe-files.sh" "$files"
recipe=("$repo/distro/disk/sherlockos-install-recipe" --files "$files")
"${recipe[@]}" prepare "$root"
mapfile -t list < <(grep -v '^#' "$repo/distro/disk/packages.x86_64" | grep -v '^$')
pacstrap -C "$conf" -c -G -M "$root" "${list[@]}"
"${recipe[@]}" configure "$root" "$(grep -v '^#' "$repo/distro/arch/snapshot" | head -n 1)"
arch-chroot "$root" mkinitcpio -P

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
    # migration 0009-containers adds them on systems installed before.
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
printf 'root=UUID=%s %s\n' "$root_uuid" "$(cat "$root/etc/kernel/cmdline")" >"$output/cmdline"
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

# write_disk FILE: btrfs written from the folder (a third free beyond what it holds, and 1 GiB),
# then the disk: GPT, the EFI partition from 1 MiB, btrfs after it, 1 MiB left for the backup
# table.
write_disk() {
    local disk="$1" used_mib btrfs_img="$work/root.img"
    used_mib=$(($(du -sm "$top" | cut -f1) * 4 / 3 + 1024))
    rm -f "$btrfs_img"
    truncate -s "${used_mib}M" "$btrfs_img"
    mkfs.btrfs --quiet -L sherlockos -U "$root_uuid" --rootdir "$top" --compress zstd:3 \
        --subvol default:@ --subvol @home --subvol @log --subvol @cache --subvol @snapshots \
        --subvol @docker --subvol @containerd "$btrfs_img"
    # mkfs.btrfs enlarges the file when the files need it: the partition takes its final size, or
    # the kernel refuses a file system larger than its device.
    used_mib=$((($(stat -c %s "$btrfs_img") + 1048575) / 1048576))
    truncate -s "$((1 + esp_mib + used_mib + 1))M" "$disk"
    sfdisk --quiet "$disk" <<EOF
label: gpt
start=1MiB, size=${esp_mib}MiB, type=uefi, name="EFI"
start=$((1 + esp_mib))MiB, size=${used_mib}MiB, type=linux, name="SherlockOS"
EOF
    dd if="$esp" of="$disk" bs=1M seek=1 conv=notrunc,sparse status=none
    dd if="$btrfs_img" of="$disk" bs=1M seek=$((1 + esp_mib)) conv=notrunc,sparse status=none
    rm -f "$btrfs_img"
}
write_disk "$output/sherlockos.img"

# The NVIDIA variant (ADR 0055, docs/kernels.md): the same disk with the modules of both kernels
# and NVIDIA's libraries, as a machine with an NVIDIA card gets them, booted by the CI with each
# kernel so that the modules it publishes load. Never the reference: the installed system has
# them only on such a machine. DISK_NVIDIA=0 leaves it out.
if [[ "${DISK_NVIDIA:-1}" == 1 ]]; then
    pacstrap -C "$conf" -c -G -M "$root" nvidia-open nvidia-open-lts
    # Said to the boot marker: on this variant, NVIDIA's packages without an NVIDIA card are the
    # point, not a fault; the modules must load all the same.
    install -D -m 644 /dev/null "$root/etc/sherlockos/nvidia-test-variant"
    write_disk "$output/sherlockos-nvidia.img"
fi

rm -rf "$work"
printf 'disk: written in distro/output/disk:\n'
ls -ls "$output"
