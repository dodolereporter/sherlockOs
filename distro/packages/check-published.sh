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
#
# Since lot S-37 a release mixes packages built by its run and packages reused from the release
# before (reuse.sh), each with its own version and signature: every package the database names is
# checked to be served, at its size, beside the signature the database holds for it.
#
# For the tests only, CHECK_INDEX_URL, CHECK_RELEASES_URL (file://, then) and CHECK_PUBLIC_KEY
# replace the addresses of installed systems and the project's key.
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
public_key="${CHECK_PUBLIC_KEY:-$repo/distro/packages/sherlockos-keyring/sherlockos.key}"
proto='=https'
retry=(--retry 20 --retry-delay 15 --retry-all-errors)
if [[ -n "${CHECK_INDEX_URL:-}" ]]; then
    index_url="$CHECK_INDEX_URL"
    releases_url="${CHECK_RELEASES_URL:?}"
    proto='=file'
    retry=()
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
gpg --batch --quiet --dearmor --output "$work/keyring.gpg" "$public_key"

# As sherlockos-update fetches: https only, redirections followed. An asset just uploaded may
# answer 404 for a while (GitHub's storage catching up): up to five minutes of attempts.
fetch() {
    curl -fsSL --proto "$proto" --proto-redir '=https' --max-redirs 5 --max-time 120 \
        "${retry[@]}" -o "$2" "$1"
}
# The size a file is served at, after GitHub's redirections, without downloading it.
served_size() {
    curl -fsSIL --proto "$proto" --proto-redir '=https' --max-redirs 5 --max-time 60 \
        "${retry[@]}" "$1" |
        tr -d '\r' | awk 'tolower($1) == "content-length:" { size = $2 } END { print size }'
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

# Every package of the database, whether built by this run or reused: served at the size the
# database gives, beside a signature of the project's key that pacman downloads with it (repo-add
# no longer puts it in the database; when it does, it must be the same). The signature is checked
# against the package itself under 16 MiB, those of Arch's kernels and our largest left aside.
install -d "$work/db"
tar -xf "$work/sherlockos.db" -C "$work/db"
count=0 verified=0
for desc in "$work"/db/*/desc; do
    file="$(sed -n '/^%FILENAME%$/{n;p;q}' "$desc")"
    size="$(sed -n '/^%CSIZE%$/{n;p;q}' "$desc")"
    embedded="$(sed -n '/^%PGPSIG%$/{n;p;q}' "$desc")"
    [[ -n "$file" && -n "$size" ]] || fail "an entry of the database of $tag has no file name or size"
    url="${releases_url%/}/$tag/$file"
    served="$(served_size "$url" || true)"
    [[ "$served" == "$size" ]] || fail "$file is served at ${served:-no} size, the database says $size"
    fetch "$url.sig" "$work/package.sig" || fail "$file.sig cannot be downloaded"
    [[ -z "$embedded" || "$(base64 -w 0 "$work/package.sig")" == "$embedded" ]] ||
        fail "$file.sig is not the signature the database of $tag holds"
    if [[ "$size" -lt 16777216 ]]; then
        fetch "$url" "$work/package" || fail "$file cannot be downloaded"
        gpgv --quiet --keyring "$work/keyring.gpg" "$work/package.sig" "$work/package" 2>/dev/null ||
            fail "$file.sig is not a signature of $file by the project's key"
        verified=$((verified + 1))
    fi
    count=$((count + 1))
done
[[ "$count" -gt 0 ]] || fail "the database of $tag names no package"
say "the $count packages of $tag are served at their size with a signature, checked on $verified of them"
