#!/usr/bin/env bash
# Moves the date of the Arch Linux Archive in distro/arch/snapshot to the last day the archive
# has complete (yesterday, UTC), for the weekly pull request of .github/workflows/arch-snapshot.yml
# (docs/updates.md). Changes only the line of the date; prints the new date, or nothing when the
# file is already at it or later.
#
#   advance-arch-snapshot.sh [FILE]     distro/arch/snapshot by default
#
# Environment variables, for the tests: ARCHIVE_URL (https://archive.archlinux.org/repos), and
# SNAPSHOT_DATE (YYYY/MM/DD) to move to another day than yesterday.
set -euo pipefail

file="${1:-$(dirname "${BASH_SOURCE[0]}")/../arch/snapshot}"
archive="${ARCHIVE_URL:-https://archive.archlinux.org/repos}"
date_pattern='^20[0-9]{2}/[01][0-9]/[0-3][0-9]$'

fail() {
    printf 'advance-arch-snapshot: %s\n' "$*" >&2
    exit 1
}

current="$(grep -v '^#' "$file" | head -n 1)"
[[ "$current" =~ $date_pattern ]] || fail "$file holds no date"
new="${SNAPSHOT_DATE:-$(date -u -d yesterday +%Y/%m/%d)}"
[[ "$new" =~ $date_pattern ]] || fail "not a date: $new"
if [[ "${new//\//}" -le "${current//\//}" ]]; then
    exit 0
fi
# The archive of that day must hold the databases of the three repositories we read.
for repository in core extra multilib; do
    curl -fsS --max-time 60 --retry 2 -o /dev/null "$archive/$new/$repository/os/x86_64/$repository.db" ||
        fail "the archive of $new has no $repository database yet"
done
sed -i "0,\\|^${current//\//\\/}\$|s||$new|" "$file"
[[ "$(grep -v '^#' "$file" | head -n 1)" == "$new" ]] || fail "$file could not be changed"
printf '%s\n' "$new"
