#!/usr/bin/env bash
# Tests the migration 0007-modules on any machine, with pacman stood in for (a file of the
# packages installed, each with its reason): a system of before the modules keeps the base, Office,
# Development and the game scheduler, marked explicitly installed, and loses sherlockos-desktop
# alone; run twice; a system without it, or with the sherlockos-desktop of before, left. `just
# test-update`, and the `scripts` job of the CI.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=distro/packages/tests/fake-repo.sh
. "$here/../../packages/tests/fake-repo.sh"
migration="$here/../migrations/0007-modules"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
export FAKE_PACMAN_DB="$work/installed" FAKE_PACMAN_LOG="$work/log"

# pacman: -Q <name>, -D --asexplicit <name>..., -R --noconfirm <name>, on FAKE_PACMAN_DB, whose
# lines are "<name> explicit|dependency".
mkdir -p "$work/bin"
cat >"$work/bin/pacman" <<'FAKE'
#!/usr/bin/env bash
set -eu
printf '%s SNAP_PAC_SKIP=%s\n' "$*" "${SNAP_PAC_SKIP:-}" >>"$FAKE_PACMAN_LOG"
case "$1" in
-Q) grep -q "^$2 " "$FAKE_PACMAN_DB" ;;
-D)
    shift 2
    for name in "$@"; do
        grep -q "^$name " "$FAKE_PACMAN_DB" || exit 1
        sed -i "s/^$name .*/$name explicit/" "$FAKE_PACMAN_DB"
    done
    ;;
-R)
    grep -q "^$3 " "$FAKE_PACMAN_DB" || exit 1
    sed -i "/^$3 /d" "$FAKE_PACMAN_DB"
    ;;
*) exit 2 ;;
esac
FAKE
chmod +x "$work/bin/pacman"
export PATH="$work/bin:$PATH"

# A system of before the modules, once the update installed the sherlockos-desktop of transition.
updated() {
    cat >"$FAKE_PACMAN_DB" <<'DB'
sherlockos-desktop explicit
sherlockos-base dependency
sherlockos-module-office dependency
sherlockos-module-development dependency
sherlockos-game-scheduler dependency
sherlockos-update explicit
firefox dependency
DB
    : >"$FAKE_PACMAN_LOG"
}

updated
sh "$migration" >"$work/out"
for name in sherlockos-base sherlockos-module-office sherlockos-module-development \
    sherlockos-game-scheduler; do
    check "$name kept, explicitly installed" grep -qx "$name explicit" "$FAKE_PACMAN_DB"
done
check "sherlockos-desktop removed" bash -c "! grep -q '^sherlockos-desktop ' '$FAKE_PACMAN_DB'"
check "alone, without its dependencies" grep -qx 'firefox dependency' "$FAKE_PACMAN_DB"
check "without -s" grep -qx -- '-R --noconfirm sherlockos-desktop SNAP_PAC_SKIP=y' "$FAKE_PACMAN_LOG"
check "and said" grep -q 'sherlockos-desktop removed' "$work/out"
cp "$FAKE_PACMAN_DB" "$work/first"
sh "$migration" >"$work/out"
check "a second run changes nothing" cmp -s "$work/first" "$FAKE_PACMAN_DB"
check "and says nothing" test ! -s "$work/out"

# The module Office removed by hand before the migration ran: the rest is kept all the same.
updated
sed -i '/^sherlockos-module-office /d' "$FAKE_PACMAN_DB"
check "a package missing does not stop it" sh -c "sh '$migration' >/dev/null"
check "the others kept" grep -qx 'sherlockos-module-development explicit' "$FAKE_PACMAN_DB"

# The sherlockos-desktop of before the modules (its update not there): left.
updated
sed -i '/^sherlockos-base /d' "$FAKE_PACMAN_DB"
cp "$FAKE_PACMAN_DB" "$work/before"
sh "$migration" >"$work/out"
check "the sherlockos-desktop of before left" cmp -s "$work/before" "$FAKE_PACMAN_DB"
check "and said" grep -q 'left as it is' "$work/out"

# A new system: no sherlockos-desktop, nothing done.
updated
sed -i '/^sherlockos-desktop /d' "$FAKE_PACMAN_DB"
cp "$FAKE_PACMAN_DB" "$work/before"
sh "$migration"
check "a system without sherlockos-desktop left" cmp -s "$work/before" "$FAKE_PACMAN_DB"
checks_end
