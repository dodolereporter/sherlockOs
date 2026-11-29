#!/usr/bin/env bash
# Tests check-migrations.sh in a throwaway git repository, on any machine with bash and git: a
# change the installation writes refused alone, let through with a migration or a reason, and the
# migrations added checked. `just test-update`, and the `scripts` job of the CI.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=distro/packages/tests/fake-repo.sh
. "$here/../../packages/tests/fake-repo.sh"
script="$here/../check-migrations.sh"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT
not() {
    ! "$@" >/dev/null 2>&1
}
mkdir "$root/repo"
cd "$root/repo"
git init -q -b main .
git config user.name test
git config user.email test@example.invalid
mkdir -p desktop/install-engine/src distro/disk/rootfs/etc distro/update/migrations docs
echo run >desktop/install-engine/src/run.rs
echo build >distro/disk/build.sh
printf '#!/bin/sh\n' >distro/update/migrations/0003-old
chmod 755 distro/update/migrations/0003-old
echo doc >docs/page.md
git add -A
git commit -q -m base
base="$(git rev-parse HEAD)"

# branch NAME: a branch from the base.
branch() {
    git checkout -q -B "$1" "$base"
}
commit() {
    git add -A
    git commit -q -m change
}
passes() {
    PR_BODY="${PR_BODY:-}" "$script" "$base" HEAD >"$root/out" 2>&1
}

branch docs
echo more >>docs/page.md
commit
check "nothing the installation writes: passes" passes
check "and says so" grep -q 'nothing the installation writes changes' "$root/out"

branch alone
echo change >>desktop/install-engine/src/run.rs
echo 'x' >distro/disk/rootfs/etc/new.conf
commit
check "the installer's steps changed alone: refused" not passes
check "the paths are named" grep -q 'distro/disk/rootfs/etc/new.conf' "$root/out"
check "with a reason in the pull request: passes" env PR_BODY=$'Text.\r\nno-migration: only new systems need it\r\n' "$script" "$base" HEAD
check "an empty reason: refused" not env PR_BODY='no-migration:' "$script" "$base" HEAD
git commit -q --allow-empty -m $'Explain\n\nNo-migration: the image only'
check "with a reason in a commit message: passes" passes
check "and says it" grep -q 'because: the image only' "$root/out"

branch migrated
echo change >>distro/disk/build.sh
printf '#!/bin/sh\n' >distro/update/migrations/0004-new
chmod 755 distro/update/migrations/0004-new
commit
check "with a migration: passes" passes
check "and names it" grep -q '0004-new' "$root/out"

branch old-number
echo change >>distro/disk/build.sh
printf '#!/bin/sh\n' >distro/update/migrations/0003-again
chmod 755 distro/update/migrations/0003-again
commit
check "a migration numbered as one main has: refused" not passes

branch not-executable
printf '#!/bin/sh\n' >distro/update/migrations/0004-plain
chmod 644 distro/update/migrations/0004-plain
commit
check "a migration not executable: refused" not passes

branch badly-named
printf '#!/bin/sh\n' >distro/update/migrations/4-Bad
chmod 755 distro/update/migrations/4-Bad
commit
check "a migration badly named: refused" not passes

branch twins
for name in 0005-one 0005-two; do
    printf '#!/bin/sh\n' >"distro/update/migrations/$name"
    chmod 755 "distro/update/migrations/$name"
done
commit
check "two migrations of one number: refused" not passes
checks_end
