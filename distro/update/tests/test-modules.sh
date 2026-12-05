#!/usr/bin/env bash
# Tests the modules' functions of sherlockos-update (sherlockos-update-modules, ADR 0060) on any
# machine: the functions of sherlockos-update they use (the check, the snapshots, the migrations,
# the state) and pacman, snapper, systemctl and flatpak stood in for, with the real descriptions of
# distro/modules. The list; the plans; an addition (downloaded, between two snapshots, in the
# upgrade's transaction, units started), refused while an update is held; NVIDIA's libraries with
# Gaming; a removal (units stopped, -Rs, the options' applications); WPS Office with its module.
# `just test-update`, and the `scripts` job of the CI.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=distro/packages/tests/fake-repo.sh
. "$here/../../packages/tests/fake-repo.sh"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT
export FAKE="$root" SHERLOCKOS_MODULES="$here/../../modules"
mkdir -p "$root/bin"
not() {
    ! "$@" >/dev/null 2>&1
}

# pacman: the installed packages in $FAKE/installed ("name reason"), each call in $FAKE/calls.
cat >"$root/bin/pacman" <<'STUB'
#!/usr/bin/env bash
printf 'pacman %s\n' "$*" >>"$FAKE/calls"
installed() { grep -q "^$1 " "$FAKE/installed"; }
args=()
for arg in "$@"; do
    case "$arg" in -* | /*) ;; *) args+=("$arg") ;; esac
done
case "$1" in
    -Q) installed "$2" ;;
    -Sup) for name in "${args[@]}"; do [[ "$name" == install* || "$name" == *%* ]] || echo "install $name 1.0 1000"; done ;;
    -Rsp) for name in "${args[@]}"; do [[ "$name" == remove* || "$name" == *%* ]] || echo "remove $name 1.0"; done ;;
    -Swu) ;;
    -Su) for name in "${args[@]}"; do installed "$name" || echo "$name explicit" >>"$FAKE/installed"; done ;;
    -D) sed -i "s/^${args[-1]} .*/${args[-1]} dependency/" "$FAKE/installed" ;;
    -Rs) for name in "${args[@]}"; do sed -i "/^$name /d" "$FAKE/installed"; done ;;
    *) exit 2 ;;
esac
STUB
# flatpak: the applications of the system in $FAKE/flatpaks.
cat >"$root/bin/flatpak" <<'STUB'
#!/usr/bin/env bash
printf 'flatpak %s\n' "$*" >>"$FAKE/calls"
case "$1" in
    info) grep -qx "$3" "$FAKE/flatpaks" ;;
    install) echo "${@: -1}" >>"$FAKE/flatpaks" ;;
    uninstall) sed -i "/^${*: -1}$/d" "$FAKE/flatpaks" ;;
esac
STUB
# shellcheck disable=SC2016 # expanded by the stand-ins.
printf '#!/bin/sh\nprintf "snapper %%s\\n" "$*" >>"$FAKE/calls"\n' >"$root/bin/snapper"
# systemctl: the check's service, started by a user, makes the databases when FAKE_SERVICE_SYNCS.
cat >"$root/bin/systemctl" <<'STUB'
#!/usr/bin/env bash
printf 'systemctl %s\n' "$*" >>"$FAKE/calls"
if [ -n "${FAKE_SERVICE_SYNCS:-}" ]; then
    touch "$FAKE"/state/db/sync/{sherlockos,core,extra,multilib}.db
    : >"$FAKE/state/serial"
fi
STUB
# pacman-conf: the repositories of pacman.conf.
printf '#!/bin/sh\nprintf "%%s\\n" sherlockos core extra multilib\n' >"$root/bin/pacman-conf"
chmod 755 "$root"/bin/*
export PATH="$root/bin:$PATH"

# modules ARGS...: the functions, with stand-ins of sherlockos-update's own, in a shell of their own.
# FAKE_CHECK is what the check answers (0 up to date, 10 an update, 20 held, 30 no release).
# shellcheck disable=SC2317 # The stand-ins are called by the modules' functions.
modules() {
    (
        # shellcheck disable=SC2034 # read by the modules' functions.
        state="$FAKE/state" migrated=no restart_packages='^(linux|systemd)$'
        mkdir -p "$state/db/sync"
        if [[ "$1" == module_plan && -z "${FAKE_NO_DATABASES:-}" ]]; then
            touch "$state"/db/sync/{sherlockos,core,extra,multilib}.db
        fi
        log() { printf '%s\n' "$*"; }
        record() { printf '%s\n' "$*" >>"$FAKE/update-state"; }
        take_lock() { :; }
        check() { : >"$state/plan"; return "${FAKE_CHECK:-0}"; }
        snapshot() { printf 'snapshot %s\n' "$*" >>"$FAKE/calls"; echo 7; }
        apply_migrations() { printf 'migrations after %s\n' "$1" >>"$FAKE/calls"; }
        handle_pacnew() { :; }
        # shellcheck source=distro/update/sherlockos-update-modules
        . "$here/../sherlockos-update-modules"
        # shellcheck disable=SC2034 # read by the modules' functions.
        module_action="${1#module_}"
        module_id="${2:-}"
        trap module_exit EXIT
        "$@"
    )
}
fresh() {
    printf '%s\n' 'sherlockos-base explicit' 'sherlockos-module-office explicit' >"$root/installed"
    : >"$root/flatpaks"
    : >"$root/calls"
    rm -f "$root/state/module" "$root/update-state" "$root"/state/db/sync/*.db
}
called() {
    grep -qx -- "$1" "$root/calls"
}
module_state() {
    grep -qx -- "$1" "$root/state/module"
}

fresh
modules module_list >"$root/out"
check "the list: Office installed" grep -qx 'office installed' "$root/out"
check "the others absent" grep -qx 'development absent' "$root/out"
check "WPS Office, an option of Office" grep -qx 'office-wps absent option-of=office' "$root/out"

modules module_plan add development >"$root/out"
check "the plan of an addition: what pacman would install, upgrade included" \
    called 'pacman -Sup --dbpath '"$root"'/state/db --noconfirm --print-format install %n %v %s sherlockos-module-development'
check "the units it starts" grep -qx 'start docker.service' "$root/out"
check "the data it keeps" grep -qx 'keep /var/lib/docker' "$root/out"
check "the databases there: the check's service is not started" not called 'systemctl start --no-ask-password sherlockos-update-check.service'
# A repository turned on since the last check (0010-multilib) has no database in the plan's copy:
# the check's service makes it first, as any user.
fresh
export FAKE_NO_DATABASES=1 FAKE_SERVICE_SYNCS=1
rm -rf "$root/state"
modules module_plan add development >"$root/out"
check "a database missing: the check's service is started, nothing else" \
    called 'systemctl start --no-ask-password sherlockos-update-check.service'
check "and the plan follows" grep -qx 'start docker.service' "$root/out"
unset FAKE_SERVICE_SYNCS
rm -rf "$root/state"
modules module_plan add development >"$root/out" 2>"$root/err" || true
check "the service failing to make them: the plan says so" \
    grep -qx 'error: the package databases are not synced (sherlockos core extra multilib)' "$root/err"
check "and gives no plan" not grep -q '^install' "$root/out"
unset FAKE_NO_DATABASES
fresh
modules module_plan add office >"$root/out"
check "a module installed: nothing to add" grep -qx 'installed=yes' "$root/out"
modules module_plan remove office >"$root/out"
check "the plan of a removal: pacman -Rsp" called 'pacman -Rsp --noconfirm --print-format remove %n %v %s sherlockos-module-office'

fresh
modules module_add development >"$root/out"
check "added: downloaded first" called 'pacman -Swu --dbpath '"$root"'/state/db --noconfirm sherlockos-module-development'
# check-language: allow-next-line
check "a snapshot before, named" grep -q "^snapshot --type pre --description Avant l'ajout du module D" "$root/calls"
check "the upgrade and the module in one transaction" \
    called 'pacman -Su --noconfirm --needed sherlockos-module-development'
check "the migrations after, with the snapshot" called 'migrations after 7'
check "its units started" called 'systemctl start docker.service'
check "a snapshot after" grep -q '^snapshot --type post --pre-number 7 ' "$root/calls"
check "its state: done" module_state 'result=done'
check "installed" grep -qx 'sherlockos-module-development explicit' "$root/installed"
check "the order: download, snapshot, transaction" test "$(grep -n -E '^(pacman -Swu|snapshot --type pre|pacman -Su )' "$root/calls" | cut -d: -f1 | tr '\n' ' ')" == "2 4 5 "

fresh
FAKE_CHECK=20 modules module_add gaming >"$root/out" 2>&1 || true
check "held back: refused" module_state 'result=failed'
check "said why" grep -q '^reason=an update is held back' "$root/state/module"
check "nothing installed" not called 'pacman -Su --noconfirm --needed sherlockos-module-gaming'
fresh
FAKE_CHECK=30 modules module_add gaming >/dev/null 2>&1 || true
check "no release followed: refused" module_state 'result=failed'

fresh
echo 'nvidia-utils dependency' >>"$root/installed"
modules module_add gaming >/dev/null
check "Gaming on NVIDIA: its 32-bit libraries in the same transaction" \
    called 'pacman -Su --noconfirm --needed sherlockos-module-gaming lib32-nvidia-utils'
check "as a dependency, to go with the module" grep -qx 'lib32-nvidia-utils dependency' "$root/installed"
: >"$root/calls"
modules module_remove gaming >/dev/null
check "removed with it" called 'pacman -Rs --noconfirm sherlockos-module-gaming lib32-nvidia-utils'

fresh
echo 'sherlockos-module-development explicit' >>"$root/installed"
modules module_remove development >/dev/null
check "removed: its units stopped first" called 'systemctl stop docker.service'
check "the meta-package and what it alone brought, never -c nor -n" \
    called 'pacman -Rs --noconfirm sherlockos-module-development'
# check-language: allow-next-line
check "between two snapshots" grep -q "^snapshot --type pre --description Avant le retrait du module D" "$root/calls"
check "its state: done" module_state 'result=done'
check "the base stays" grep -qx 'sherlockos-base explicit' "$root/installed"

fresh
sed -i '/^sherlockos-module-office /d' "$root/installed"
modules module_add office-wps >/dev/null
check "WPS Office: its module added first" grep -qx 'sherlockos-module-office explicit' "$root/installed"
check "then from Flathub, for the system" called 'flatpak install --system --noninteractive --assumeyes flathub com.wps.Office'
check "its state: done" module_state 'result=done'
: >"$root/calls"
modules module_remove office >/dev/null
check "Office removed: WPS Office with it" called 'flatpak uninstall --system --noninteractive --assumeyes com.wps.Office'
check "and the meta-package" called 'pacman -Rs --noconfirm sherlockos-module-office'

fresh
# shellcheck disable=SC2016 # expanded by the stand-in.
printf '#!/bin/sh\nprintf "pacman %%s\\n" "$*" >>"$FAKE/calls"\ncase "$1" in -Q) grep -q "^$2 " "$FAKE/installed" ;; -Su) exit 1 ;; esac\n' \
    >"$root/bin/pacman"
modules module_add creation >/dev/null 2>&1 || true
check "pacman failing: the state says so, with the snapshot" grep -q '^reason=pacman failed: the system can go back to snapshot 7' "$root/state/module"

check "an unknown module: refused" not modules module_main add photo
if [[ "$(id -u)" != 0 ]]; then
    check "an addition, not as root: refused" not modules module_main unit add-office
fi
check "a verb not known: refused" not modules module_main unit install-office
checks_end
