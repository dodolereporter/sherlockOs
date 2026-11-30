#!/usr/bin/env bash
# Reads what was just published as an installed system reads it, over the network (lot Q-100):
# the index at the address sherlockos-update has by default, over https with GitHub's
# redirections, its signature by the project's key, then the release it names: its database and
# the database's signature. Run by the job publish of CI distro after publish.sh, so that a
# publication no installed system could follow turns main red (docs/publishing.md).
#
#   check-published.sh [TAG]
#
# TAG: the release the index must name (the one publish.sh just made); any release otherwise.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$here/../.."
expected="${1:-}"

fail() {
    printf '::error::check-published: %s\n' "$*"
    exit 1
}
say() {
    printf 'check-published: %s\n' "$*"
}

# The addresses of installed systems, read from sherlockos-update itself: one source of truth.
update="$repo/distro/update/sherlockos-update"
index_url="$(sed -n 's/^ *\[index_url\]=\(https:[^ ]*\)$/\1/p' "$update" | head -n 1)"
releases_url="$(sed -n 's/^ *\[releases_url\]=\(https:[^ ]*\)$/\1/p' "$update" | head -n 1)"
[[ -n "$index_url" && -n "$releases_url" ]] || fail "no default index_url or releases_url in $update"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
gpg --batch --quiet --dearmor --output "$work/keyring.gpg" \
    "$repo/distro/packages/sherlockos-keyring/sherlockos.key"

# As sherlockos-update fetches: https only, redirections followed. An asset just uploaded may
# answer 404 for a while (GitHub's storage catching up): up to five minutes of attempts.
fetch() {
    curl -fsSL --proto '=https' --proto-redir '=https' --max-redirs 5 --max-time 120 \
        --retry 20 --retry-delay 15 --retry-all-errors -o "$2" "$1"
}

# The index just replaced may still be served as it was for a few minutes (GitHub's storage): read
# it again until it names the release just published, for up to ten minutes.
read_index() {
    fetch "$index_url" "$work/index.asc" || fail "the index cannot be downloaded from $index_url"
    [[ -s "$work/index.asc" ]] || fail "the index downloaded from $index_url is empty"
    gpgv --quiet --keyring "$work/keyring.gpg" --output "$work/index" "$work/index.asc" 2>/dev/null ||
        fail "the index at $index_url is not signed by the project's key"
    serial="$(sed -n 's/^serial=\([0-9]\{14\}\)$/\1/p' "$work/index" | head -n 1)"
    tag="$(sed -n 's/^tag=\(repo-[0-9.]*-[0-9]*\)$/\1/p' "$work/index" | head -n 1)"
    [[ -n "$serial" && -n "$tag" ]] || fail "the index has no serial or no tag"
}
read_index
attempt=1
while [[ -n "$expected" && "$tag" != "$expected" && "$attempt" -lt 40 ]]; do
    say "the index still names $tag, not $expected: read again in 15 s"
    sleep 15
    read_index
    attempt=$((attempt + 1))
done
say "the index, signed, serial $serial, names $tag"
if [[ -n "$expected" && "$tag" != "$expected" ]]; then
    fail "the index names $tag, not the release just published, $expected"
fi

fetch "${releases_url%/}/$tag/sherlockos.db" "$work/sherlockos.db" ||
    fail "the database of $tag cannot be downloaded"
fetch "${releases_url%/}/$tag/sherlockos.db.sig" "$work/sherlockos.db.sig" ||
    fail "the signature of the database of $tag cannot be downloaded"
gpgv --quiet --keyring "$work/keyring.gpg" "$work/sherlockos.db.sig" "$work/sherlockos.db" 2>/dev/null ||
    fail "the database of $tag is not signed by the project's key"
say "the database of $tag, signed: $(stat -c %s "$work/sherlockos.db") bytes"
