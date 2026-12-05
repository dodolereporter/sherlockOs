#!/usr/bin/env bash
# Tests the systemd initramfs of linux (lot S-31d, docs/splash.md), on any machine with bash and a
# POSIX sh: zz-sherlockos-systemd.conf turns busybox's hooks into systemd's for linux only, the
# install hook brings the agent and masks plymouth's own, and the agent asks the disk's question
# through plymouth in the system's language, then answers systemd-ask-password's socket.
# `just test-update`, and the `scripts` job of the CI.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
plymouth_dir="$here/.."
# shellcheck source=distro/packages/tests/fake-repo.sh
. "$here/../../../tests/fake-repo.sh"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT

# The drop-ins as mkinitcpio reads them, after the image's HOOKS and the installer's encrypt, each
# twice (a system's drop-in may be read again by another).
hooks() {
    # shellcheck disable=SC2016 # expanded by the inner bash.
    KERNELVERSION="$1" bash -c 'HOOKS=('"$2"'); for f in "$@" "$@"; do . "$f"; done; printf "%s " "${HOOKS[@]}"' \
        sh "$plymouth_dir/zz-sherlockos-plymouth.conf" "$plymouth_dir/zz-sherlockos-systemd.conf"
}
image='base udev keyboard autodetect microcode modconf kms keymap block encrypt filesystems grub-btrfs-overlayfs'
check "linux: systemd's hooks, the agent before sd-encrypt" test "$(hooks 7.3.6-arch1-1 "$image")" == \
    "base systemd plymouth sherlockos-backlight keyboard autodetect microcode modconf kms sd-vconsole block sherlockos-crypt-prompt sherlockos-ask-password sd-encrypt filesystems sd-volatile "
check "linux-lts: busybox's hooks, as before" test "$(hooks 6.18.65-1-lts "$image")" == \
    "base udev plymouth keyboard autodetect microcode modconf kms keymap block sherlockos-crypt-prompt encrypt filesystems grub-btrfs-overlayfs "
check "linux without encryption: no agent" test "$(hooks 7.3.6-arch1-1 'base udev keymap consolefont block filesystems')" == \
    "base systemd plymouth sherlockos-backlight sd-vconsole block filesystems "
check "the key's archiso left as it is" test "$(hooks 7.3.6-arch1-1 'base udev archiso block')" == "base udev archiso block "

# The install hook, with mkinitcpio's functions stood in for by a record of their calls.
(
    calls="$root/calls"
    add_binary() { printf 'binary %s\n' "$*" >>"$calls"; }
    add_file() {
        printf 'file %s\n' "$*" >>"$calls"
        [[ $1 != - ]] || sed 's/^/content /' >>"$calls"
    }
    add_symlink() { printf 'symlink %s\n' "$*" >>"$calls"; }
    printf 'rw cryptdevice=UUID=0f3c-77aa:sherlockos rd.luks.options=x\n' >"$root/cmdline"
    export SHERLOCKOS_CMDLINE="$root/cmdline"
    # shellcheck source=distro/packages/sherlockos/plymouth/ask-password.install
    . "$plymouth_dir/ask-password.install"
    build
)
check "the agent in the initramfs" grep -qx 'file /usr/lib/initcpio/sherlockos/ask-password /usr/lib/sherlockos/ask-password 755' "$root/calls"
check "started by its path unit" grep -q '^symlink /usr/lib/systemd/system/sysinit.target.wants/sherlockos-ask-password.path ' "$root/calls"
check "plymouth's own agent masked" grep -qx 'symlink /etc/systemd/system/systemd-ask-password-plymouth.path /dev/null' "$root/calls"
check "the disk named for sd-encrypt, from cryptdevice=" grep -qx 'content sherlockos UUID=0f3c-77aa none luks' "$root/calls"
check "systemd-reply-password brought" grep -qx 'binary /usr/lib/systemd/systemd-reply-password' "$root/calls"
for unit in sherlockos-ask-password.path sherlockos-ask-password.service; do
    check "$unit: a unit file" grep -q '^\[Unit\]' "$plymouth_dir/$unit"
done

# The agent: plymouth stood in for by a program that prints its question and answers a password,
# systemd-reply-password by one that writes what it received; the socket is a real one.
install -d "$root/bin" "$root/ask"
# shellcheck disable=SC2016 # expanded by the stand-ins.
printf '#!/bin/sh\nprintf "%%s\\n" "$*" >>"%s/plymouth.log"\necho sherlock-bench\n' "$root" >"$root/bin/plymouth"
# shellcheck disable=SC2016
printf '#!/bin/sh\nprintf "%%s %%s %%s\\n" "$1" "$2" "$(cat)" >>"%s/reply.log"\n' "$root" >"$root/bin/reply"
chmod +x "$root/bin/plymouth" "$root/bin/reply"
socket="$root/ask/sck.1"
python3 -c 'import socket, sys; socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM).bind(sys.argv[1])' "$socket"
ask() {
    printf '[Ask]\nPID=1\nSocket=%s\nAcceptCached=1\nEcho=0\nNotAfter=0\nMessage=%s\nId=%s\n' "$socket" "$2" "$3" \
        >"$root/ask/ask.$1"
}
ask disk 'Please enter passphrase for disk sherlockos:' 'cryptsetup:/dev/disk/by-uuid/0000'
ask other 'Enter the key of something else:' 'other:thing'
# The French text (check-language: allow-next-line)
printf "SHERLOCKOS_CRYPT_PROMPT='Mot de passe du disque chiffré'\n" >"$root/prompt"
run_agent() {
    PATH="$root/bin:$PATH" SHERLOCKOS_ASK_DIR="$root/ask" SHERLOCKOS_ASK_REPLY="$root/bin/reply" \
        SHERLOCKOS_ASK_ONCE=1 SHERLOCKOS_CRYPT_RECORD="$root/record" \
        sh -c ". '$root/prompt'; export SHERLOCKOS_CRYPT_PROMPT; exec sh '$plymouth_dir/ask-password'" >/dev/null
}
run_agent
# The French text (check-language: allow-next-line)
check "the disk's question in the system's language" grep -qx 'ask-for-password --prompt=Mot de passe du disque chiffré' "$root/plymouth.log"
check "another question with its own text" grep -qx 'ask-for-password --prompt=Enter the key of something else:' "$root/plymouth.log"
check "the password sent to the socket" grep -qx "1 $socket sherlock-bench" "$root/reply.log"
check "how it was asked, recorded once" test "$(grep -c '^sherlockos-crypt-prompt: asked=plymouth ' "$root/record")" == 1
run_agent
check "a question is asked once per run" test "$(wc -l <"$root/plymouth.log")" -eq 4

# The screen's KMS driver in MODULES (lot Q-161, zz-sherlockos-kms.conf), against a stand-in for
# /sys/class/drm: a card is a folder with a `device/driver` link and its connectors.
drm="$root/drm"
install -d "$root/drivers"
card() { # card <name> <driver> <boot_vga> [connector]
    install -d "$drm/$1/device"
    install -d "$root/drivers/$2"
    ln -sfn "$root/drivers/$2" "$drm/$1/device/driver"
    printf '%s\n' "$3" >"$drm/$1/device/boot_vga"
    [[ -z ${4:-} ]] || install -d "$drm/$1/$1-$4"
}
modules() { # modules <hooks> [MODULES]
    # shellcheck disable=SC2016 # expanded by the inner bash.
    SHERLOCKOS_DRM_SYSFS="$drm" bash -c 'HOOKS=('"$1"'); MODULES=('"${2:-}"'); for f in "$@" "$@"; do . "$f"; done; printf "%s " "${MODULES[@]}"' \
        sh "$plymouth_dir/zz-sherlockos-kms.conf"
}
machine='base systemd keyboard autodetect modconf kms block filesystems'
# The reference laptop: simpledrm, the iGPU with the panel, the NVIDIA card with none.
card card0 simple-framebuffer 0
card card1 amdgpu 1 eDP-1
card card2 nvidia 0
check "hybrid laptop: the panel's card, amdgpu, not nvidia" test "$(modules "$machine")" == "amdgpu "
check "a driver already in MODULES not repeated" test "$(modules "$machine" amdgpu)" == "amdgpu "
check "another module of MODULES kept" test "$(modules "$machine" btrfs)" == "btrfs amdgpu "
check "the image's initramfs (no autodetect): nothing" test -z "$(modules 'base udev kms block filesystems' | tr -d ' ')"
check "the key's archiso: nothing" test -z "$(modules "$machine archiso" | tr -d ' ')"
rm -rf "$drm"
card card0 simple-framebuffer 0
card card1 nvidia 1 DP-1
check "the NVIDIA modules never" test -z "$(modules "$machine" | tr -d ' ')"
rm -rf "$drm"
card card0 i915 1
check "no panel connector: the firmware's card, i915" test "$(modules "$machine")" == "i915 "
rm -rf "$drm"
card card0 xe 0 eDP-1
card card1 nouveau 1
check "the panel before boot_vga, xe" test "$(modules "$machine")" == "xe "
rm -rf "$drm"
check "no card (a container): nothing" test -z "$(modules "$machine" | tr -d ' ')"

# plymouth starts after the modules are loaded.
check "plymouth-start waits for systemd-modules-load" grep -q 'content After=systemd-modules-load.service' "$root/calls"
check "...in a drop-in of plymouth-start.service" grep -q '^file - /etc/systemd/system/plymouth-start.service.d/sherlockos-kms.conf 644' "$root/calls"
checks_end
