#!/usr/bin/env bash
# Builds the disk image of an installed SherlockOS (ADR 0042): GPT, an EFI partition with GRUB,
# and btrfs in subvolumes (@, @home, @log, @cache, @snapshots) with the two kernels in /boot of
# @, snapper and grub-btrfs. Runs in the privileged Arch container (distro/arch/container.sh
# --privileged, as root), from distro/output/repo. Called by `just disk` and by the CI.
# How to use it: docs/disk.md.
#
# Writes distro/output/disk/: sherlockos.img (raw, sparse), and for the boot test of the
# fallback kernel: vmlinuz-linux-lts, initramfs-linux-lts.img and cmdline.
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
# Not its /etc/shadow either: the one of pacstrap knows the system users.
cp "$root/etc/shadow" "$work/shadow"
cp -a --no-preserve=ownership --remove-destination "$repo/distro/image/profile/airootfs/." "$root/"
rm -rf "$root/etc/mkinitcpio.conf.d/archiso.conf" "$root/etc/pacman.d/hooks" \
    "$root/etc/systemd/journald.conf.d/volatile-storage.conf"
# Nor the key's account: the installer creates the user's (S-21).
rm -rf "$root/etc/sysusers.d/sherlockos-live.conf" "$root/etc/tmpfiles.d/sherlockos-live.conf" \
    "$root/etc/systemd/system/getty@tty1.service.d" "$root/etc/sudoers.d/49-sherlockos-live" \
    "$root/usr/share/polkit-1/rules.d/49-sherlockos-live.rules"
chmod 750 "$root/etc/sudoers.d"
chmod 440 "$root/etc/sudoers.d/10-wheel"
install -m 400 "$work/shadow" "$root/etc/shadow"
chmod 755 "$root/usr/local/bin/sherlockos-boot-marker"
cp -a --no-preserve=ownership --remove-destination "$repo/distro/disk/rootfs/." "$root/"
install -m 644 /etc/pacman.d/mirrorlist "$root/etc/pacman.d/mirrorlist"

# snapper's configuration of /, from its default template; grub-btrfs names its submenu.
sed 's/^SUBVOLUME=.*/SUBVOLUME="\/"/' "$root/usr/share/snapper/config-templates/default" \
    >"$root/etc/snapper/configs/root"
# Shown in the menu, in French (check-language: allow-next-line)
sed -i 's/^#\{0,1\}GRUB_BTRFS_SUBMENUNAME=.*/GRUB_BTRFS_SUBMENUNAME="Instantanés"/' \
    "$root/etc/default/grub-btrfs/config"

# root without a password, as on the install key: this image is for the bench; the installer
# (S-21) asks for the user's account.
arch-chroot "$root" passwd -d root
arch-chroot "$root" locale-gen
arch-chroot "$root" mkinitcpio -P
arch-chroot "$root" systemctl enable snapper-timeline.timer snapper-cleanup.timer grub-btrfsd.service

# The file systems, by UUID.
root_uuid="$(cat /proc/sys/kernel/random/uuid)"
esp_id="$(od -An -N4 -tx4 /dev/urandom | tr -d ' ')"
esp_uuid="$(printf '%s-%s' "${esp_id:0:4}" "${esp_id:4:4}" | tr '[:lower:]' '[:upper:]')"
options="rw,noatime,compress=zstd:3"
{
    printf '# The file systems of SherlockOS: btrfs in subvolumes, the EFI partition on /efi.\n'
    for mount in "/@:/" "/@home:/home" "/@log:/var/log" "/@cache:/var/cache" "/@snapshots:/.snapshots"; do
        printf 'UUID=%s %s btrfs %s,subvol=%s 0 0\n' "$root_uuid" "${mount#*:}" "$options" "${mount%%:*}"
    done
    printf 'UUID=%s /efi vfat umask=0077 0 2\n' "$esp_uuid"
} >"$root/etc/fstab"

# GRUB: its menu and modules in /boot/grub of @, an EFI program that finds them by UUID.
install -d "$root/boot/grub" "$root/efi"
cp -r "$root/usr/lib/grub/x86_64-efi" "$root/boot/grub/"
sed -e "s/@ROOT_UUID@/$root_uuid/g" -e "s/@KERNEL_PARAMS@/$kernel_params/g" \
    "$repo/distro/disk/grub.cfg" >"$root/boot/grub/grub.cfg"
# shellcheck disable=SC2016 # $root and $prefix are GRUB's variables.
printf 'search --no-floppy --fs-uuid --set=root %s\nset prefix=($root)/@/boot/grub\nconfigfile $prefix/grub.cfg\n' \
    "$root_uuid" >"$work/early.cfg"
grub-mkimage -O x86_64-efi -d "$root/usr/lib/grub/x86_64-efi" -c "$work/early.cfg" -p /@/boot/grub \
    -o "$work/BOOTX64.EFI" part_gpt btrfs fat search search_fs_uuid configfile normal linux gzio \
    echo test all_video serial terminal loadenv regexp

# For the boot test of the fallback kernel, started by QEMU without GRUB.
rm -rf "$output"
install -d "$output"
cp "$root/boot/vmlinuz-linux-lts" "$root/boot/initramfs-linux-lts.img" "$output/"
printf 'root=UUID=%s rootflags=subvol=@ rw %s\n' "$root_uuid" "$kernel_params" >"$output/cmdline"

# The subvolumes: what @ holds under these folders moves to its own subvolume.
for move in "home:@home" "var/log:@log" "var/cache:@cache"; do
    install -d "$top/${move#*:}"
    if [[ -d "$root/${move%%:*}" ]]; then
        find "$root/${move%%:*}" -mindepth 1 -maxdepth 1 -exec mv -t "$top/${move#*:}" {} +
    fi
    install -d "$root/${move%%:*}"
done
install -d "$top/@snapshots" "$root/.snapshots"

# The EFI partition, written with mtools.
esp="$work/esp.img"
mkfs.fat -F 32 -n SHERLOCKOS -i "$esp_id" -C "$esp" $((esp_mib * 1024)) >/dev/null
mmd -i "$esp" ::/EFI ::/EFI/BOOT
mcopy -i "$esp" "$work/BOOTX64.EFI" ::/EFI/BOOT/BOOTX64.EFI

# btrfs, written from the folder: a third free beyond what it holds, and 1 GiB.
used_mib=$(($(du -sm "$top" | cut -f1) * 4 / 3 + 1024))
btrfs_img="$work/root.img"
truncate -s "${used_mib}M" "$btrfs_img"
mkfs.btrfs --quiet -L sherlockos -U "$root_uuid" --rootdir "$top" --compress zstd:3 \
    --subvol @ --subvol @home --subvol @log --subvol @cache --subvol @snapshots "$btrfs_img"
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
