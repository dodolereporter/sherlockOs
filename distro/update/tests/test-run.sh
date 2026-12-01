#!/usr/bin/env bash
# Tests `sherlockos-update run` in the Arch container, against releases of a fake signed
# repository, with snapper and systemctl stood in for: when it runs, when it waits (battery, a
# game), the snapshots before and after, what it installs, the checks after, and what it refuses.
# `just test-update`, and the `scripts` job of the CI.
set -euo pipefail

# shellcheck source=distro/update/tests/setup.sh
. /repo/distro/update/tests/setup.sh

# snapper: its calls in $root/snapper, a new number for each snapshot, broken on demand.
install -d "$root/bin"
cat >"$root/bin/snapper" <<'STUB'
#!/usr/bin/env bash
printf '%s\n' "$*" >>"$FAKE_ROOT/snapper"
# The step of the run when a snapshot is taken, for Control Room's progress.
[[ " $* " != *" create "* ]] || cat /var/lib/sherlockos-update/progress >>"$FAKE_ROOT/steps" 2>/dev/null || true
[[ ! -e "$FAKE_ROOT/snapper-broken" ]] || exit 1
[[ " $* " != *" create "* ]] || grep -c create "$FAKE_ROOT/snapper"
if [[ " $* " == *" rollback "* ]]; then
    mkdir -p "$FAKE_ROOT/snapshots/99/snapshot"
    echo 99
fi
STUB
cat >"$root/bin/sherlockos-grub-config" <<'STUB'
#!/usr/bin/env bash
touch "$FAKE_ROOT/grub"
STUB
# systemctl: dbus.service active; broken.service failed once sherlockos-hello 1.2 is installed.
cat >"$root/bin/systemctl" <<'STUB'
#!/usr/bin/env bash
case "$1" in
    is-active) [[ "${*: -1}" == dbus.service ]] ;;
    list-units)
        if pacman -Q sherlockos-hello 2>/dev/null | grep -q ' 1.2-1$'; then
            echo "broken.service loaded failed failed Broken"
        fi
        ;;
esac
STUB
# loginctl: one active Wayland session of user1; systemd-run: what would be started is logged.
cat >"$root/bin/loginctl" <<'STUB'
#!/usr/bin/env bash
case "$1 ${*: -2:1}" in
    "list-sessions "*) echo "2 1000 user1 seat0 tty2" ;;
    "show-session Name") echo user1 ;;
    "show-session Type") echo wayland ;;
    "show-session Active") echo yes ;;
esac
STUB
cat >"$root/bin/systemd-run" <<'STUB'
#!/usr/bin/env bash
printf '%s\n' "$*" >>"$FAKE_ROOT/notified"
STUB
# sherlockos-pacnew: the files of $root/review left for the user.
cat >"$root/bin/fake-pacnew" <<'STUB'
#!/usr/bin/env bash
sed 's/^/review /' "$FAKE_ROOT/review" 2>/dev/null || true
STUB
export SHERLOCKOS_UPDATE_PACNEW="$root/bin/fake-pacnew"
# fwupdmgr: its calls logged; the updates of $root/firmware.json, none (status 2) without it.
cat >"$root/bin/fwupdmgr" <<'STUB'
#!/usr/bin/env bash
printf '%s\n' "$*" >>"$FAKE_ROOT/fwupd"
case "$1" in
    refresh) exit 2 ;;
    get-updates) [[ -f "$FAKE_ROOT/firmware.json" ]] || exit 2; cat "$FAKE_ROOT/firmware.json" ;;
esac
STUB
cp /usr/bin/sleep "$root/bin/gamescope"
chmod +x "$root/bin/"*
export PATH="$root/bin:$PATH" FAKE_ROOT="$root"
# The power supplies: mains, and a battery.
export SHERLOCKOS_UPDATE_POWER="$root/power"
install -d "$root/power/AC" "$root/power/BAT0"
echo Mains >"$root/power/AC/type"
echo Battery >"$root/power/BAT0/type"
echo 80 >"$root/power/BAT0/capacity"
power() {
    echo "$1" >"$root/power/AC/online"
    echo "$2" >"$root/power/BAT0/capacity"
}
power 1 80
install -d "/usr/lib/modules/$(uname -r)"
version() {
    pacman -Q "$1" | awk '{ print $2 }'
}
not() {
    ! "$@" >/dev/null 2>&1
}
# told KIND: how many notifications of that kind user1 was sent.
told() {
    grep -c -- "--machine=user1@.host .* $1\( \|$\)" "$root/notified" 2>/dev/null || echo 0
}
snapshots() {
    grep -c create "$root/snapper" 2>/dev/null || echo 0
}

release repo-2026.01.01-1 sherlockos-hello-1.0 linux-1.0 nvidia-open-1.0
index repo-2026.01.01-1
settings mode=auto time=00:00
status check >/dev/null
pacman -Sy --noconfirm sherlockos-hello linux nvidia-open >/dev/null

release repo-2026.01.02-1 sherlockos-hello-1.1 linux-1.0 nvidia-open-1.0
index repo-2026.01.02-1
date +%s >/var/lib/sherlockos-update/last-run
check "after the run of the day: not yet" test "$(status run --scheduled)" == 0
check "nothing installed" test "$(version sherlockos-hello)" == 1.0-1
rm /var/lib/sherlockos-update/last-run

power 0 10
check "on battery at 10 %: a scheduled run waits" test "$(status run --scheduled)" == 0
check "and says why" grep -q 'waiting: on battery at 10 %' "$root/out"
check "nothing installed" test "$(version sherlockos-hello)" == 1.0-1
power 0 50
gamescope 120 &
game=$!
check "during a game: it waits" test "$(status run --scheduled)" == 0
check "and says why" grep -q 'waiting: gamescope is running' "$root/out"
kill "$game"
wait "$game" 2>/dev/null || true

check "on battery at 50 %, nothing running: it installs" test "$(status run --scheduled)" == 0
check "the update is installed" test "$(version sherlockos-hello)" == 1.1-1
check "with a snapshot before and one after" test "$(snapshots)" == 2
check "the progress said the snapshot, then the checks" \
    test "$(sed -n 's/^step=//p' "$root/steps" | tr '\n' ' ')" == "snapshot checks "
check "by the run's own process" grep -qx 'pid=[0-9]*' "$root/steps"
check "and is gone once it ended" test ! -e /var/lib/sherlockos-update/progress
check "the one after names the one before" grep -q 'create --cleanup-algorithm number --print-number --type post --pre-number 1' "$root/snapper"
check "pacman's databases are those of the plan" \
    cmp -s /var/lib/pacman/sync/sherlockos.db "$download/repo-2026.01.02-1/sherlockos.db"
check "the state says it" test "$(state result)" == installed
check "no restart needed" test "$(state restart)" == no
check "the user is told, in the session" test "$(told installed)" == 1
check "no .pacnew to compare" test "$(state pacnew)" == 0
check "fwupd asked: no new firmware" test "$(state firmware)" == 0
printf '%s' '{"Devices":[{"Name":"System Firmware","Version":"1.0","Releases":[{"Version":"1.2"}]},{"Name":"Touchpad","Version":"3"}]}' \
    >"$root/firmware.json"
check "a second scheduled run the same day does nothing" test "$(status run --scheduled)" == 0
check "and says so" grep -q 'not yet' "$root/out"

settings mode=notify time=00:00
release repo-2026.01.03-1 sherlockos-hello-1.2 linux-1.0 nvidia-open-1.0
index repo-2026.01.03-1
rm /var/lib/sherlockos-update/last-run
check "mode notify: a scheduled run" test "$(status run --scheduled)" == 0
check "downloads" test -f "$root/cache/sherlockos-hello-1.2-1-any.pkg.tar.zst"
check "but does not install" test "$(version sherlockos-hello)" == 1.1-1
check "the state says it is ready" test "$(state result)" == ready
check "the user is told it is ready" test "$(told ready)" == 1
echo /etc/nanorc >"$root/review"
check "asked by the user, it installs" test "$(status run --now)" == 0
check "a .pacnew to compare: the state counts it" test "$(state pacnew)" == 1
check "and lists it" grep -qx /etc/nanorc /var/lib/sherlockos-update/pacnew
check "the user is told" test "$(told pacnew)" == 1
check "a new firmware: the state counts it" test "$(state firmware)" == 1
check "and names it" grep -qx 'System Firmware: 1.0 -> 1.2' /var/lib/sherlockos-update/firmware
check "the user is told" test "$(told firmware)" == 1
check "1.2 is installed" test "$(version sherlockos-hello)" == 1.2-1
check "a unit failed after: the state says it" test "$(state result)" == problems
check "and names it" grep -q 'broken.service failed' /var/lib/sherlockos-update/state
check "the user is told, with the snapshot" grep -q 'problems 1 [0-9]' "$root/notified"

release repo-2026.01.04-1 sherlockos-hello-1.2 linux-1.1 nvidia-open-1.1
index repo-2026.01.04-1
touch "$root/snapper-broken"
check "no snapshot possible: refused" test "$(status run --now)" == 1
check "nothing installed" test "$(version linux)" == 1.0-1
check "the user is told it failed" test "$(told error)" == 1
rm "$root/snapper-broken"
check "with snapshots: the kernel and its module" test "$(status run --now)" == 0
check "the kernel is installed" test "$(version linux)" == 1.1-1
check "with its module" test "$(version nvidia-open)" == 1.1-1
check "a restart is needed" test "$(state restart)" == yes
check "asked from this boot" test "$(state boot)" == "$(cat /proc/sys/kernel/random/boot_id)"
check "the user is asked to restart" test "$(told restart)" == 1
check "the same .pacnew is not told again" test "$(told pacnew)" == 1
check "the same firmware is not told again" test "$(told firmware)" == 1
check "and never installed" not grep -qE '^(update|install|upgrade)' "$root/fwupd"

release repo-2026.01.05-1 sherlockos-hello-1.2 linux-1.2 nvidia-open-1.1
index repo-2026.01.05-1
before="$(snapshots)"
check "a kernel without its module: held, not an error" test "$(status run --now)" == 0
check "nothing installed" test "$(version linux)" == 1.1-1
check "no snapshot taken" test "$(snapshots)" == "$before"
check "the state says it is held" test "$(state result)" == held
check "the user is told it is held" test "$(told held)" == 1
status run --now >/dev/null
check "once for the same release" test "$(told held)" == 1

# The migrations: after the packages; one that fails sends the system back to the snapshot
# taken before, at its next start.
export SHERLOCKOS_UPDATE_MIGRATE=/repo/distro/update/sherlockos-migrate \
    SHERLOCKOS_MIGRATIONS="$root/migrations" SHERLOCKOS_UPDATE_SNAPSHOTS="$root/snapshots"
install -d "$root/migrations"
"$SHERLOCKOS_UPDATE_MIGRATE" baseline >/dev/null
printf '#!/bin/sh\ntouch %s/migrated-1\n' "$root" >"$root/migrations/0001-first"
printf '#!/bin/sh\necho broken\nexit 3\n' >"$root/migrations/0002-second"
chmod 755 "$root/migrations/"*
release repo-2026.01.06-1 sherlockos-hello-1.3 linux-1.1 nvidia-open-1.1
index repo-2026.01.06-1
before="$(snapshots)"
check "a migration that fails: the run fails" test "$(status run --now)" == 1
check "the packages were installed first" test "$(version sherlockos-hello)" == 1.3-1
check "the migration before it was applied" test -e "$root/migrated-1"
check "the system goes back to the snapshot taken before" \
    grep -q "rollback --print-number .* $((before + 1))\$" "$root/snapper"
check "no snapshot after" test "$(snapshots)" == "$((before + 1))"
check "the boot menu is written again" test -e "$root/grub"
check "the state says it went back" test "$(state result)" == rolled-back
check "and names the migration" grep -q '^reason=the migration 0002-second failed' /var/lib/sherlockos-update/state
check "the state is also in the system the next start boots" \
    cmp -s /var/lib/sherlockos-update/state "$root/snapshots/99/snapshot/var/lib/sherlockos-update/state"
check "the user is asked to restart" test "$(told rolled-back)" == 1
settings mode=auto time=00:00
rm -f /var/lib/sherlockos-update/last-run
status run --scheduled >/dev/null
check "the timer does not try that release again" test "$(snapshots)" == "$((before + 1))"
printf '#!/bin/sh\ntouch %s/migrated-2\n' "$root" >"$root/migrations/0002-second"
release repo-2026.01.07-1 sherlockos-hello-1.3 linux-1.1 nvidia-open-1.1
index repo-2026.01.07-1
check "the next release, nothing to install: the migration left is applied" \
    test "$(status run --now)" == 0
check "it ran" test -e "$root/migrated-2"
check "between a snapshot before and one after" test "$(snapshots)" == "$((before + 3))"
check "a restart is asked" test "$(state restart)" == yes
check "nothing is left to migrate" test "$("$SHERLOCKOS_UPDATE_MIGRATE" status)" == applied=0002

settings mode=never time=00:00
rm -f /var/lib/sherlockos-update/last-run
check "mode never: a scheduled run does nothing" test "$(status run --scheduled)" == 0
check "and says so" grep -q 'mode never' "$root/out"

# Flatpak: the applications of the system and of each user, after the system, in its window. The
# stand-in is in /usr/local/bin and logs in /tmp: a user's runuser may reset PATH and the rest.
cat >/usr/local/bin/flatpak <<'STUB'
#!/usr/bin/env bash
printf '%s %s\n' "$(id -un)" "$*" >>/tmp/flatpak-calls
[[ ! -e /tmp/flatpak-broken ]]
STUB
chmod 755 /usr/local/bin/flatpak
install -m 666 /dev/null /tmp/flatpak-calls
useradd -m flatuser
runuser -u flatuser -- mkdir -p /home/flatuser/.local/share/flatpak
useradd -m noflatpak
flatpak_run() {
    : >/tmp/flatpak-calls
    rm -f /var/lib/sherlockos-update/last-run
    status run "$@" >/dev/null
}
settings mode=auto time=00:00
flatpak_run --scheduled
check "the system's applications are updated" \
    grep -qx 'root update --system --noninteractive --assumeyes' /tmp/flatpak-calls
check "and those of a user, as that user" \
    grep -qx 'flatuser update --user --noninteractive --assumeyes' /tmp/flatpak-calls
check "not for a user without applications of their own" not grep -q '^noflatpak ' /tmp/flatpak-calls
check "the state says it" test "$(state flatpak)" == updated
# The system's result, whatever the tests before left it: Flatpak never changes it.
system_result="$(state result)"
check "beside the system's result" test -n "$system_result" -a "$system_result" != error
touch /tmp/flatpak-broken
check "Flatpak fails: the run of the system does not" \
    test "$(flatpak_run --scheduled; state result)" == "$system_result"
check "the state says Flatpak failed" test "$(state flatpak)" == failed
rm /tmp/flatpak-broken
power 0 10
flatpak_run --scheduled
check "on battery: no Flatpak update" test ! -s /tmp/flatpak-calls
check "and the journal says why" grep -q 'flatpak: waiting: on battery' "$root/out"
power 1 80
settings mode=notify time=00:00
flatpak_run --scheduled
check "mode notify: nothing without the user" test ! -s /tmp/flatpak-calls
flatpak_run --now
check "asked by the user: updated" grep -q 'update --system' /tmp/flatpak-calls
date +%s >/var/lib/sherlockos-update/last-run
: >/tmp/flatpak-calls
settings mode=auto time=00:00
status run --scheduled >/dev/null
check "not yet the time of the system: nor of Flatpak" test ! -s /tmp/flatpak-calls
checks_end
