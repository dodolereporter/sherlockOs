#!/usr/bin/env bash
# Tests advance-arch-snapshot.sh against a fake archive served by file://, on any machine with
# bash, curl and GNU sed: `just test-update`, and the `scripts` job of the CI.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=distro/packages/tests/fake-repo.sh
. "$here/../../packages/tests/fake-repo.sh"
advance="$here/../advance-arch-snapshot.sh"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT
not() {
    ! "$@" >/dev/null 2>&1
}

printf '# The date (ADR 0040).\n2026/11/27\n' >"$root/snapshot"
for repository in core extra multilib; do
    mkdir -p "$root/archive/2026/12/07/$repository/os/x86_64"
    : >"$root/archive/2026/12/07/$repository/os/x86_64/$repository.db"
done
mkdir -p "$root/archive/2026/12/08/core/os/x86_64"
: >"$root/archive/2026/12/08/core/os/x86_64/core.db"
export ARCHIVE_URL="file://$root/archive"

check "a newer day the archive holds: moved" \
    test "$(SNAPSHOT_DATE=2026/12/07 "$advance" "$root/snapshot")" == 2026/12/07
check "only the date changes" test "$(cat "$root/snapshot")" == $'# The date (ADR 0040).\n2026/12/07'
check "the same day: nothing to do, nothing printed" \
    test -z "$(SNAPSHOT_DATE=2026/12/07 "$advance" "$root/snapshot")"
check "an older day: nothing to do" test -z "$(SNAPSHOT_DATE=2026/12/01 "$advance" "$root/snapshot")"
check "a day the archive does not hold whole: refused" \
    not env SNAPSHOT_DATE=2026/12/08 "$advance" "$root/snapshot"
check "and the file stays" test "$(tail -n 1 "$root/snapshot")" == 2026/12/07
check "not a date: refused" not env SNAPSHOT_DATE=2026-12-09 "$advance" "$root/snapshot"
checks_end
