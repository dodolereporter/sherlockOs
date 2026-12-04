#!/usr/bin/env bash
# Tests sherlockos-hardware-offer and sherlockos-hardware-install with notify-send, pkexec,
# pacman, systemctl and sherlockos-hardware-packages stood in for, on any machine with sh: nothing
# on the key nor when nothing lacks; the NVIDIA driver named; « Plus tard » silent until the list
# changes; « Installer » through pkexec, then the restart; the helper refuses to bring a kernel
# and installs the list it reads itself. `just test-update`, and the `scripts` job of the CI.
# shellcheck disable=SC2016 # The stand-ins' code expands when they run.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT
bin="$root/bin"
log="$root/log"
install -d "$bin"
# Each stand-in writes its name and arguments in the log; the notifications answer the lines of
# answers in turn, MISSING is what lacks, KERNEL what pacman -Sp adds.
stub() { printf '#!/bin/sh\nprintf "%%s\\n" "%s $*" >>"%s"\n%s\n' "$1" "$log" "${2:-}" >"$bin/$1"; chmod +x "$bin/$1"; }
stub notify-send "case \"\$*\" in *--wait*) head -n 1 $root/answers; sed -i 1d $root/answers ;; esac"
stub pkexec 'exit "${PKEXEC:-0}"'
stub systemctl
stub sherlockos-hardware-packages 'printf "%s" "${MISSING:-}" | tr " " "\n"'
stub pacman '[ "$1" = -Sp ] && printf "%s\n" ${KERNEL:-} nvidia-open; exit 0'
export PATH="$bin:$PATH" XDG_STATE_HOME="$root/state" SHERLOCKOS_KEY="$root/no-key"

fail() { printf 'test-hardware-offer: %s\n' "$*" >&2; cat "$log" >&2 2>/dev/null; exit 1; }
# offer ANSWER...: runs it, the notifications answering these.
offer() { : >"$log"; printf '%s\n' "$@" >"$root/answers"; sh "$here/../sherlockos-hardware-offer"; }
has() { grep -q -- "$1" "$log" || fail "$2"; }
hasnt() { ! grep -q -- "$1" "$log" || fail "$2"; }

MISSING="" offer
hasnt notify-send "a notification with nothing missing"
SHERLOCKOS_KEY="$root" MISSING="nvidia-open nvidia-open-lts" offer
hasnt notify-send "a notification on the key"

export MISSING="nvidia-open nvidia-open-lts"
offer later
has "carte NVIDIA" "the NVIDIA driver not named"
hasnt pkexec "installed after « Plus tard »"
offer install
hasnt notify-send "asked again after « Plus tard » for the same list"
MISSING="sherlockos-hw-asus nvidia-open nvidia-open-lts" offer install
has "ASUS" "a new list not said"
has "pkexec /usr/lib/sherlockos/sherlockos-hardware-install" "« Installer » does not run the helper"
has "Pilotes install" "the end of the install not said"
rm -rf "$root/state"
offer install restart
has "systemctl reboot" "the restart button does not restart"
rm -rf "$root/state"
PKEXEC=126 offer install
hasnt "Pilotes install" "said installed when the password was not given"
hasnt "urgency=critical" "an error when the password was not given"

# Lot S-32: each driver and firmware named.
rm -rf "$root/state"
MISSING="broadcom-wl broadcom-wl-lts linux-firmware-marvell" offer later
has "carte Wi-Fi Broadcom" "Broadcom's driver not named"
has "carte Wi-Fi Marvell" "Marvell's firmware not named"
MISSING="linux-firmware-nvidia" offer later
has "firmware de ta carte NVIDIA" "nouveau's firmware not named"
hasnt "pilote de ta carte NVIDIA" "NVIDIA's driver named for nouveau's firmware"

# Lot H-10: the tools of a device or a maker, proposed beside the drivers.
rm -rf "$root/state"
MISSING="openrgb framework-system" offer later
has "OpenRGB" "OpenRGB not named"
has "Framework" "Framework's tool not named"

: >"$log"
KERNEL=linux sh "$here/../sherlockos-hardware-install" 2>/dev/null && fail "the helper brings a kernel"
hasnt "pacman -S --needed" "pacman ran with a kernel to bring"
sh "$here/../sherlockos-hardware-install"
has "pacman -S --needed --noconfirm nvidia-open nvidia-open-lts" "the helper does not install its list"
printf 'test-hardware-offer: passed\n'
