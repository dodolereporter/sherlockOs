#!/usr/bin/env bash
# Publishes only what changed (lot S-37): each package of distro/output/repo whose content is the
# one of the package published now is replaced by that package, with its signature and its
# version, so that installed systems do not download it again. Run by the CI's job `repository`
# after the kernel set is added and before the repository is signed, in the Arch container
# (`just reuse-packages`); the comparison alone runs on any machine with --dry-run. How it
# compares and why it is safe: docs/publishing.md.
#
#   reuse.sh [--dry-run]
#
# Environment variables:
#   REPO_DIR             the repository built, distro/output/repo by default
#   REUSE_INDEX_URL      the signed index, sherlockos-update's by default
#   REUSE_RELEASES_URL   where the releases are downloaded from, sherlockos-update's by default
#   REUSE_TAG            a release to compare with instead of the one the index names
#   REUSE_PUBLIC_KEY     the project's public key, sherlockos-keyring/sherlockos.key by default
#
# Without a published release to read (none yet, the network, a signature that is not the
# project's), nothing is reused: the repository is published whole, as before this lot.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
dir="${REPO_DIR:-$here/../output/repo}"
public_key="${REUSE_PUBLIC_KEY:-$here/sherlockos-keyring/sherlockos.key}"
update="$here/../update/sherlockos-update"
dry_run=0
[[ "${1:-}" != --dry-run ]] || dry_run=1

fail() {
    printf 'reuse: %s\n' "$*" >&2
    exit 1
}
say() {
    printf 'reuse: %s\n' "$*"
}
# A reason to reuse nothing: said, and the repository stays as it was built.
give_up() {
    printf '::warning::reuse: %s: every package is published as built\n' "$*"
    exit 0
}

for tool in bsdtar zstd curl gpg gpgv sha256sum; do
    command -v "$tool" >/dev/null || fail "$tool is missing"
done
[[ -f "$dir/sherlockos.db" ]] || fail "no repository in $dir: just packages first"
[[ ! -e "$dir/sherlockos.db.sig" ]] ||
    fail "the repository is signed already: packages are reused before sign.sh, which keeps their signatures"
[[ -f "$public_key" ]] || fail "no public key at $public_key"
index_url="${REUSE_INDEX_URL:-$(sed -n 's/^ *\[index_url\]=\(https:[^ ]*\)$/\1/p' "$update" | head -n 1)}"
releases_url="${REUSE_RELEASES_URL:-$(sed -n 's/^ *\[releases_url\]=\(https:[^ ]*\)$/\1/p' "$update" | head -n 1)}"
[[ -n "$index_url" && -n "$releases_url" ]] || fail "no index_url or releases_url in $update"

work="$(mktemp -d)"
give_back() {
    rm -rf "$work"
    chown -R "${HOST_UID:-1000}:${HOST_GID:-1000}" "$dir" 2>/dev/null || true
}
trap give_back EXIT
gpg --batch --quiet --yes --dearmor --output "$work/keyring.gpg" "$public_key"

# https as installed systems read it; file:// for the tests.
fetch() {
    curl -fsSL --proto '=https,file' --proto-redir '=https' --max-redirs 5 --max-time 600 \
        --retry 5 --retry-delay 5 -o "$2" "$1"
}

# The release published now, from the index signed by the project's key.
tag="${REUSE_TAG:-}"
if [[ -z "$tag" ]]; then
    fetch "$index_url" "$work/index.asc" 2>/dev/null || give_up "no index at $index_url"
    gpgv --quiet --keyring "$work/keyring.gpg" --output "$work/index" "$work/index.asc" 2>/dev/null ||
        give_up "the index at $index_url is not signed by the project's key"
    tag="$(sed -n 's/^tag=\(repo-[0-9.]*-[0-9]*\)$/\1/p' "$work/index" | head -n 1)"
    [[ -n "$tag" ]] || give_up "the index names no release"
fi
[[ "$tag" =~ ^repo-[0-9.]+-[0-9]+$ ]] || fail "not a dated release: $tag"
release="${releases_url%/}/$tag"
if ! fetch "$release/sherlockos.db" "$work/published.db" 2>/dev/null ||
    ! fetch "$release/sherlockos.db.sig" "$work/published.db.sig" 2>/dev/null; then
    give_up "the database of $tag cannot be downloaded"
fi
gpgv --quiet --keyring "$work/keyring.gpg" "$work/published.db.sig" "$work/published.db" 2>/dev/null ||
    give_up "the database of $tag is not signed by the project's key"
say "compared with $tag"

# The published packages, from their signed database: name, file name, version and checksum.
shopt -s nullglob
declare -A old_file old_version old_sha
install -d "$work/db"
bsdtar -xf "$work/published.db" -C "$work/db"
for desc in "$work"/db/*/desc; do
    name="$(sed -n '/^%NAME%$/{n;p;q}' "$desc")"
    old_file[$name]="$(sed -n '/^%FILENAME%$/{n;p;q}' "$desc")"
    old_version[$name]="$(sed -n '/^%VERSION%$/{n;p;q}' "$desc")"
    old_sha[$name]="$(sed -n '/^%SHA256SUM%$/{n;p;q}' "$desc")"
done

# What a package installs: each file's type, mode, owner, link and checksum, without dates; and its
# metadata without what changes at each build (the version, the date, the size, the packager) or
# matters only to build it. The rest of .PKGINFO counts: dependencies, conflicts, backups...
# .BUILDINFO and .MTREE describe the build; .INSTALL is compared as a file.
fingerprint() {
    {
        bsdtar -cf - --format=mtree --options='!all,type,mode,uid,gid,link,sha256' \
            --exclude .PKGINFO --exclude .BUILDINFO --exclude .MTREE "@$1"
        bsdtar -xOf "$1" .PKGINFO |
            grep -vE '^(#|(pkgver|builddate|packager|size|makedepend|checkdepend) = )'
    } | sha256sum | cut -d ' ' -f 1
}
# The mtree above does not hold extended attributes (file capabilities): a package with any is
# never reused. None of ours has one; a recipe that adds one is published at each build.
has_xattrs() {
    # Counted rather than grep -q, whose early exit would fail the pipe.
    [[ "$(zstd -dcq "$1" | grep -acE '(SCHILY|LIBARCHIVE)\.xattr\.' || true)" -gt 0 ]]
}
field() {
    bsdtar -xOf "$1" .PKGINFO | sed -n "s/^$2 = //p"
}
mebibytes() {
    awk -v b="$1" 'BEGIN { printf "%.1f MiB", b / 1048576 }'
}

reused=0 kept=0 bytes=0
declare -A take
report=()
install -d "$work/old"
for package in "$dir"/*.pkg.tar.zst; do
    name="$(field "$package" pkgname)"
    version="$(field "$package" pkgver)"
    old="$work/old/${old_file[$name]:-none}"
    if [[ -z "${old_file[$name]:-}" ]]; then
        decision="new: not in $tag"
    elif [[ "$(sha256sum "$package" | cut -d ' ' -f 1)" == "${old_sha[$name]}" ]]; then
        # The same file (Arch's kernels): only its published signature is taken, below.
        decision="same file as published"
        take[$name]=signature
        cp "$package" "$old"
    elif has_xattrs "$package"; then
        decision="new: extended attributes are not compared"
    elif ! fetch "$release/${old_file[$name]}" "$old" 2>/dev/null; then
        decision="new: ${old_file[$name]} cannot be downloaded"
    elif [[ "$(sha256sum "$old" | cut -d ' ' -f 1)" != "${old_sha[$name]}" ]]; then
        decision="new: ${old_file[$name]} is not the file of the signed database"
    elif [[ "$(fingerprint "$old")" == "$(fingerprint "$package")" ]]; then
        decision="reused: ${old_version[$name]}"
        take[$name]=package
    elif [[ "${old_version[$name]}" == "$version" ]]; then
        # Installed systems keep what they have: pacman upgrades on a new version only.
        decision="new: changed, same version"
        printf '::warning::reuse: %s changed without a new version (%s): installed systems will not take it\n' \
            "$name" "$version"
    else
        decision=new
    fi
    # The published signature, kept when it is the project's; sign.sh signs the rest.
    if [[ -n "${take[$name]:-}" ]] && ! { fetch "$release/${old_file[$name]}.sig" "$old.sig" 2>/dev/null &&
        gpgv --quiet --keyring "$work/keyring.gpg" "$old.sig" "$old" 2>/dev/null; }; then
        if [[ "${take[$name]}" == package ]]; then
            decision="new: the signature of ${old_file[$name]} is not the project's"
        fi
        unset 'take[$name]'
    fi
    if [[ "$decision" == reused:* ]]; then
        reused=$((reused + 1))
        # What installed systems would have downloaded: a package whose version changed.
        [[ "${old_version[$name]}" == "$version" ]] || bytes=$((bytes + $(stat -c %s "$old")))
    else
        kept=$((kept + 1))
    fi
    report+=("$(printf '%-28s %-36s %s' "$name" "$version" "$decision")")
done
printf '%s\n' "${report[@]}"
summary="$reused package(s) reused from $tag, $kept published as built: $(mebibytes "$bytes") installed systems do not download again"
say "$summary"
[[ "$dry_run" == 0 ]] || exit 0

# The published files in place of the new ones.
for package in "$dir"/*.pkg.tar.zst; do
    name="$(field "$package" pkgname)"
    case "${take[$name]:-}" in
        package)
            rm -f "$package" "$package.sig"
            cp "$work/old/${old_file[$name]}" "$work/old/${old_file[$name]}.sig" "$dir/"
            ;;
        signature) cp "$work/old/${old_file[$name]}.sig" "$package.sig" ;;
        *) ;;
    esac
done

# A reused package keeps its version: a package that asks another of ours at a given version must
# still find it. None does today; one that would is refused here rather than by pacman later.
command -v vercmp >/dev/null || fail "vercmp is missing: run in the Arch container"
declare -A have
for package in "$dir"/*.pkg.tar.zst; do
    have[$(field "$package" pkgname)]="$(field "$package" pkgver)"
done
for package in "$dir"/*.pkg.tar.zst; do
    while read -r depend; do
        [[ "$depend" =~ ^([^<>=]+)(<=|>=|=|<|>)(.+)$ ]] || continue
        wanted="${BASH_REMATCH[1]}" operator="${BASH_REMATCH[2]}" at="${BASH_REMATCH[3]}"
        [[ -n "${have[$wanted]:-}" ]] || continue
        # Without a release in the dependency, vercmp compares the versions alone, as pacman does.
        order="$(vercmp "${have[$wanted]}" "$at")"
        case "$operator" in
            "=") [[ "$order" -eq 0 ]] ;;
            ">=") [[ "$order" -ge 0 ]] ;;
            "<=") [[ "$order" -le 0 ]] ;;
            ">") [[ "$order" -gt 0 ]] ;;
            "<") [[ "$order" -lt 0 ]] ;;
        esac || fail "$(basename "$package") depends on $depend, the repository has ${have[$wanted]}"
    done < <(field "$package" depend)
done

# The database again, from every package and its signature.
(cd "$dir" && rm -f sherlockos.db* sherlockos.files* && repo-add --quiet sherlockos.db.tar.zst ./*.pkg.tar.zst)
for link in sherlockos.db sherlockos.files; do
    cp --remove-destination "$dir/$link.tar.zst" "$dir/$link"
done
