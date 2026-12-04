#!/usr/bin/env bash
# Tests the panel's brightness across the restart (lot Q-164, docs/splash.md), on any machine
# with bash and a POSIX sh: sherlockos-backlight-save writes the level in GRUB's block, in steps
# of 5; GRUB's theme.cfg takes only those steps to the command line; the initramfs's script
# reads sherlockos.backlight=<percent> there and sets the panel. Stand-ins for /sys/class/backlight
# and for grub-editenv. `just test-update`, and the `scripts` job of the CI.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=distro/packages/tests/fake-repo.sh
. "$here/../../../tests/fake-repo.sh"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# A panel of the given type, maximum and level.
panel() {
    install -d "$work/sys/$1"
    printf '%s\n' "$2" >"$work/sys/$1/type"
    printf '%s\n' "$3" >"$work/sys/$1/max_brightness"
    printf '%s\n' "$4" >"$work/sys/$1/brightness"
}
level() { cat "$work/sys/$1/brightness"; }

# grub-editenv, standing in: "list" prints the block, "set k=v" writes it.
install -d "$work/bin"
cat >"$work/bin/grub-editenv" <<'STUB'
#!/bin/sh
env="$1"; shift
case "$1" in
    list) cat "$env" ;;
    set) shift; for pair in "$@"; do grep -v "^${pair%%=*}=" "$env" >"$env.new" || true; printf '%s\n' "$pair" >>"$env.new"; mv "$env.new" "$env"; done ;;
esac
STUB
chmod +x "$work/bin/grub-editenv"
export PATH="$work/bin:$PATH"
printf 'boot_success=1\n' >"$work/grubenv"
export SHERLOCKOS_GRUBENV="$work/grubenv" SHERLOCKOS_BACKLIGHT="$work/sys"
save="$here/../../boot-theme/sherlockos-backlight-save"
saved() { sed -n 's/^sherlockos_backlight=//p' "$work/grubenv"; }

# The save: the nearest step of 5, never below 5, the driver's own panel first.
panel acpi_video0 firmware 10 10
panel amdgpu_bl1 raw 255 102
"$save"
check "40 % of 255 saved as 40" test "$(saved)" == 40
check "the other keys of the block kept" grep -qx 'boot_success=1' "$work/grubenv"
printf '%s\n' 138 >"$work/sys/amdgpu_bl1/brightness"
"$save"
check "138 of 255 (54 %) saved as 55" test "$(saved)" == 55
printf '%s\n' 0 >"$work/sys/amdgpu_bl1/brightness"
"$save"
check "a dark panel saved as 5, not 0" test "$(saved)" == 5
printf '%s\n' 255 >"$work/sys/amdgpu_bl1/brightness"
"$save"
check "full brightness saved as 100" test "$(saved)" == 100
check "written once: one line" test "$(grep -c '^sherlockos_backlight=' "$work/grubenv")" == 1
rm "$work/grubenv"
# shellcheck disable=SC2016
check "no block of GRUB's: nothing written" bash -c '"$0" && test ! -e "$1"' "$save" "$work/grubenv"
printf 'boot_success=1\n' >"$work/grubenv"
rm -r "$work/sys"
install -d "$work/sys"
# shellcheck disable=SC2016
check "no panel: nothing written" bash -c '"$0" && test -z "$(sed -n "s/^sherlockos_backlight=//p" "$1")"' "$save" "$work/grubenv"

# GRUB's side: only a step of the list reaches the command line, whatever the block holds.
# shellcheck disable=SC2016 # GRUB's variables.
loop="$(sed -n '/^for level in /,/^done/p' "$here/../../boot-theme/theme.cfg")"
check "theme.cfg has the loop over the steps" test -n "$loop"
check "20 steps, from 5 to 100" grep -q 'for level in 5 10 15 20 25 30 35 40 45 50 55 60 65 70 75 80 85 90 95 100;' <<<"$loop"
check "theme.cfg loads the level from the block" grep -q 'load_env --skip-sig boot_success sherlockos_backlight' "$here/../../boot-theme/theme.cfg"

# The initramfs's script: the level of the command line on the panel, in /sys's own unit.
restore="$here/../backlight"
restore_with() {
    printf 'rw quiet splash %s root=UUID=x\n' "$1" >"$work/cmdline"
    SHERLOCKOS_CMDLINE="$work/cmdline" SHERLOCKOS_BACKLIGHT_WAIT="${2:-0}" sh "$restore"
}
panel acpi_video0 firmware 10 10
panel amdgpu_bl1 raw 255 255
restore_with sherlockos.backlight=40
check "40 % of 255 set to 102" test "$(level amdgpu_bl1)" == 102
check "the firmware's panel untouched" test "$(level acpi_video0)" == 10
restore_with sherlockos.backlight=100
check "100 % set to the maximum" test "$(level amdgpu_bl1)" == 255
restore_with sherlockos.backlight=1
check "1 % never set to 0" test "$(level amdgpu_bl1)" == 2
for bad in sherlockos.backlight=0 sherlockos.backlight=101 sherlockos.backlight=abc 'sherlockos.backlight=' sherlockos.backlight=1000 sherlockos.backlight=-5 'quiet'; do
    printf '%s\n' 77 >"$work/sys/amdgpu_bl1/brightness"
    restore_with "$bad"
    check "refused ($bad): level kept" test "$(level amdgpu_bl1)" == 77
done
rm -r "$work/sys"
install -d "$work/sys"
check "no panel: waits, then gives up without failing" restore_with sherlockos.backlight=40 2
# The panel registered while the script waits.
( sleep 0.3; panel late_bl raw 100 100 ) &
restore_with sherlockos.backlight=30 20
wait
check "a panel that comes late is set" test "$(level late_bl)" == 30

# The unit and the hook.
# shellcheck disable=SC2016
check "the unit waits for the modules and goes before plymouth" bash -c \
    'grep -q "^After=systemd-modules-load.service" "$0" && grep -q "^Before=plymouth-start.service" "$0"' "$here/../sherlockos-backlight.service"
check "the unit never fails the boot" grep -q '^ExecStart=-/usr/lib/sherlockos/backlight' "$here/../sherlockos-backlight.service"
(
    calls="$work/calls"
    add_file() { printf 'file %s\n' "$*" >>"$calls"; }
    add_symlink() { printf 'symlink %s\n' "$*" >>"$calls"; }
    # shellcheck source=distro/packages/sherlockos/plymouth/backlight.install
    . "$here/../backlight.install"
    build
)
check "the script in the initramfs" grep -qx 'file /usr/lib/initcpio/sherlockos/backlight /usr/lib/sherlockos/backlight 755' "$work/calls"
check "started by sysinit.target" grep -q '^symlink /usr/lib/systemd/system/sysinit.target.wants/sherlockos-backlight.service ' "$work/calls"
checks_end
