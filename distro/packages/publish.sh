#!/usr/bin/env bash
# Publishes the signed [sherlockos] repository as the assets of a GitHub release, then points
# the signed index at it (lot S-12b, ADR 0045). The releases go to a repository of their own,
# sherlock-kernel/packages, never to the OS's, whose releases are its versions (lot Q-99). Run by
# the CI on main, after the install key booted; never on a development build. How it works and
# how to go back: docs/publishing.md.
#
#   publish.sh release        publishes distro/output/repo as repo-<date>-<n>, then the index
#   publish.sh point <tag>    points the index at a release already published (going back)
#
# Environment variables:
#   PACKAGES_REPOSITORY    owner/name of the repository whose releases hold the packages,
#                          sherlock-kernel/packages in the CI; no default
#   GITHUB_REPOSITORY      owner/name of the OS's repository (set by the CI): never published to
#   GH_TOKEN               the token gh uses: the secret PACKAGES_TOKEN in the CI, which may
#                          write the contents of PACKAGES_REPOSITORY alone
#   PUBLISH_COMMIT         the commit of the OS the repository was built from (GITHUB_SHA)
#   PACMAN_SIGNING_KEY     the signing subkey, armored, to sign the index (as for sign.sh)
#   PACMAN_SIGNING_KEY_ID  its fingerprint, 40 hexadecimal digits
#   REPO_KEEP              dated releases kept to go back to, 5 by default, 2 at least
#   OS_REPOSITORY          the repository of SherlockOS's versions, whose notes name the dated
#                          releases kept for ever, sherlock-kernel/SherlockOS by default
#   REPO_DIR               the repository to publish, distro/output/repo by default
#   REPO_DOWNLOAD_URL      where releases are downloaded from, to check them after publishing:
#                          https://github.com/$PACKAGES_REPOSITORY/releases/download by default
#   REPO_PUBLIC_KEY        the project's public key, sherlockos-keyring/sherlockos.key by default
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
current_tag=repo-current
index_name=sherlockos-index.asc
tag_pattern='^repo-[0-9]{4}\.[0-9]{2}\.[0-9]{2}-[0-9]+$'

fail() {
    printf 'publish: %s\n' "$*" >&2
    exit 1
}
say() {
    printf 'publish: %s\n' "$*"
}

[[ $# -ge 1 ]] || fail "usage: publish.sh release | publish.sh point <tag>"
command="$1"
github="${PACKAGES_REPOSITORY:-}"
[[ "$github" =~ ^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$ ]] ||
    fail "PACKAGES_REPOSITORY must be owner/name: the repository whose releases hold the packages"
# The OS's releases are its versions alone (docs/releases.md): the packages never go there.
os="${GITHUB_REPOSITORY:-}"
[[ "${github,,}" != "${os,,}" ]] ||
    fail "PACKAGES_REPOSITORY is the OS's own repository: the packages are published apart"
[[ -n "${GH_TOKEN:-}" ]] || fail "GH_TOKEN is empty: no token may write the releases of $github"
commit="${PUBLISH_COMMIT:-}"
[[ "$commit" =~ ^[0-9a-f]{40}$ ]] || fail "PUBLISH_COMMIT must be a full commit hash"
keep="${REPO_KEEP:-5}"
[[ "$keep" =~ ^[0-9]+$ && "$keep" -ge 2 ]] || fail "REPO_KEEP must be a number, 2 at least"
dir="${REPO_DIR:-$here/../output/repo}"
download="${REPO_DOWNLOAD_URL:-https://github.com/$github/releases/download}"
public_key="${REPO_PUBLIC_KEY:-$here/sherlockos-keyring/sherlockos.key}"
key="${PACMAN_SIGNING_KEY_ID:-}"
[[ "$key" =~ ^[0-9A-Fa-f]{40}$ ]] || fail "PACMAN_SIGNING_KEY_ID must be the 40 digits of the fingerprint"
[[ -n "${PACMAN_SIGNING_KEY:-}" ]] || fail "PACMAN_SIGNING_KEY is empty"
[[ -f "$public_key" ]] || fail "no public key in distro/packages/sherlockos-keyring/sherlockos.key"
# The date of the Arch Linux Archive this commit builds and boots with: machines take Arch's
# packages at that date, with this release (ADR 0045).
arch_snapshot="$(grep -v '^#' "$here/../arch/snapshot" | head -n 1)"
# The oldest generation of install key the release's installer runs on (ADR 0055).
installer_key="$(grep -v '^#' "$here/../image/installer-key" | grep -m 1 -E '^[0-9]+$' || true)"
[[ "$arch_snapshot" =~ ^20[0-9]{2}/[01][0-9]/[0-3][0-9]$ ]] || fail "distro/arch/snapshot holds no date"
[[ -n "$installer_key" ]] || fail "distro/image/installer-key holds no generation"

# A keyring of its own, thrown away at the end: the project's public key, then the subkey.
GNUPGHOME="$(mktemp -d)"
export GNUPGHOME
work="$(mktemp -d)"
trap 'rm -rf "$GNUPGHOME" "$work"' EXIT
gpg --batch --quiet --import "$public_key"

# Every release, published or draft, as "<tag> <draft>", from the API.
releases() {
    gh api --paginate "repos/$github/releases?per_page=100" |
        jq -r '.[] | "\(.tag_name) \(.draft)"'
}

# The serial of the index published now, 0 if there is none or its signature is not good.
indexed_serial() {
    local index="$work/current-index" serial
    curl -fsSL --retry 3 -o "$index.asc" "$download/$current_tag/$index_name" 2>/dev/null ||
        { echo 0; return 0; }
    gpg --batch --quiet --output "$index" --decrypt "$index.asc" 2>/dev/null || { echo 0; return 0; }
    serial="$(sed -n 's/^serial=//p' "$index" | head -n 1)"
    [[ "$serial" =~ ^[0-9]{14}$ ]] && echo "$serial" || echo 0
}

# GitHub makes a release on a commit: an empty repository, as sherlock-kernel/packages was made,
# gets a first one, a README that says what its releases are. Any other error stops here.
first_commit() {
    local answer
    answer="$(gh api "repos/$github/commits?per_page=1" 2>&1)" && return 0
    grep -qi 'repository is empty' <<<"$answer" || fail "$github cannot be read: $answer"
    say "$github is empty: its first commit, a README"
    cat >"$work/README.md" <<'README'
# packages

The signed `[sherlockos]` pacman repository of SherlockOS, published by its CI as the releases of
this repository: `repo-<date>-<n>`, and the signed index in `repo-current`. Nothing else is kept
here. How it works: https://github.com/sherlock-kernel/SherlockOS/blob/main/docs/publishing.md
README
    gh api --method PUT "repos/$github/contents/README.md" -f message="The package repository of SherlockOS" \
        -f content="$(base64 -w 0 "$work/README.md")" >/dev/null
}

# Writes the index that points at the release $1, signs it, and puts it in the release
# repo-current, which is created the first time. The index replaces the old one in a single
# asset: a client that reads it in between finds no index and keeps the release it has.
point_index() {
    local tag="$1" index="$work/sherlockos-index" serial previous
    # The serial is the time, and always greater than the one published: clients refuse an
    # index whose serial does not grow.
    serial="$(date -u +%Y%m%d%H%M%S)"
    previous="$(indexed_serial)"
    if [[ "$serial" -le "$previous" ]]; then
        serial="$(date -u -d "${previous:0:8} ${previous:8:2}:${previous:10:2}:${previous:12:2} UTC + 1 second" +%Y%m%d%H%M%S)"
    fi
    {
        printf 'format=1\n'
        printf 'serial=%s\n' "$serial"
        printf 'tag=%s\n' "$tag"
        printf 'commit=%s\n' "$commit"
        printf 'arch_snapshot=%s\n' "$arch_snapshot"
        printf 'installer_key=%s\n' "$installer_key"
    } >"$index"
    printf '%s\n' "$PACMAN_SIGNING_KEY" | gpg --batch --quiet --import
    gpg --batch --yes --local-user "$key!" --output "$work/$index_name" --clearsign "$index"
    if ! gh release view "$current_tag" --repo "$github" >/dev/null 2>&1; then
        gh release create "$current_tag" --repo "$github" --prerelease \
            --title "Package repository: current release" \
            --notes "Holds the signed index that points pacman at the dated release in use (docs/publishing.md)."
    fi
    gh release upload "$current_tag" "$work/$index_name" --repo "$github" --clobber
    say "index points at $tag"
}

case "$command" in
    point)
        tag="${2:-}"
        [[ "$tag" =~ $tag_pattern ]] || fail "not a dated release: $tag"
        grep -qx "$tag false" <<<"$(releases)" || fail "no published release $tag"
        point_index "$tag"
        exit 0
        ;;
    release) ;;
    *) fail "unknown command: $command" ;;
esac

# What is published: the database, the packages and their signatures. Nothing unsigned, and
# never a development build.
[[ -d "$dir" ]] || fail "no repository in $dir"
[[ ! -e "$dir/DEVELOPMENT" ]] || fail "development build: it is never published"
assets=()
for name in sherlockos.db sherlockos.db.sig sherlockos.files sherlockos.files.sig; do
    [[ -f "$dir/$name" ]] || fail "missing $name: the repository is not signed"
    assets+=("$dir/$name")
done
shopt -s nullglob
packages=("$dir"/*.pkg.tar.zst)
[[ ${#packages[@]} -gt 0 ]] || fail "no package in $dir"
grep -q '/sherlockos-keyring-[^/]*$' <<<"$(printf '%s\n' "${packages[@]}")" ||
    fail "no sherlockos-keyring package: installed systems could not trust the repository"
for package in "${packages[@]}"; do
    [[ -f "$package.sig" ]] || fail "$(basename "$package") is not signed"
    assets+=("$package" "$package.sig")
done
# GitHub renames an asset whose name has other characters (an epoch's ':' for instance), and
# refuses one of 2 GiB or more, or more than 1000 in a release.
for asset in "${assets[@]}"; do
    [[ "$(basename "$asset")" =~ ^[A-Za-z0-9._-]+$ ]] ||
        fail "$(basename "$asset"): only letters, digits, '.', '_' and '-' survive as an asset name"
    [[ "$(stat -c %s "$asset")" -lt 2147483648 ]] || fail "$(basename "$asset") is 2 GiB or more"
done
[[ ${#assets[@]} -le 1000 ]] || fail "${#assets[@]} files: a release holds 1000 at most"
# Signed by the project's key and no other: the database and every package.
for asset in "${assets[@]}"; do
    if [[ "$asset" == *.sig ]]; then
        gpg --batch --quiet --verify "$asset" "${asset%.sig}" 2>/dev/null ||
            fail "$(basename "$asset") is not a good signature of the project's key"
    fi
done

# A draft left by a run that was stopped is removed: it was never public.
listing="$(releases)"
while read -r tag draft; do
    if [[ "$tag" =~ $tag_pattern && "$draft" == true ]]; then
        say "removing the draft $tag left by a stopped run"
        gh release delete "$tag" --repo "$github" --cleanup-tag --yes
    fi
done <<<"$listing"

# repo-<date>-<n>: one more than the greatest number of the day, so that tags sort by date,
# then by number, and a tag is never used twice, even after its release was removed (the newest
# release is always kept, so its number is the greatest ever given).
day="$(date -u +%Y.%m.%d)"
number="$(sed -n "s/^repo-${day//./\\.}-\([0-9]*\) .*/\1/p" <<<"$listing" | sort -n | tail -n 1)"
tag="repo-$day-$((${number:-0} + 1))"

# A draft first: nobody sees the release before every asset is in it. Its tag is made on the
# branch of PACKAGES_REPOSITORY, which does not hold the OS's commits: the notes and the index
# name the commit of the OS.
first_commit
say "creating $tag in $github with ${#assets[@]} files"
gh release create "$tag" --repo "$github" --draft --prerelease \
    --title "Package repository $tag" \
    --notes "The [sherlockos] pacman repository built from the commit $commit of SherlockOS, signed (docs/publishing.md)."
gh release upload "$tag" "${assets[@]}" --repo "$github"
gh release edit "$tag" --repo "$github" --draft=false

# As a client sees it: the database downloaded from the public address is the one uploaded.
for attempt in 1 2 3 4 5; do
    if curl -fsSL -o "$work/sherlockos.db" "$download/$tag/sherlockos.db" &&
        cmp -s "$work/sherlockos.db" "$dir/sherlockos.db"; then
        break
    fi
    [[ $attempt -lt 5 ]] || fail "$tag/sherlockos.db cannot be downloaded back: the index stays as it was"
    sleep $((attempt * 5))
done

point_index "$tag"

# The oldest dated releases go, beyond the REPO_KEEP last ones, never the one the index names,
# nor one a version of SherlockOS names in its notes: the system its install key was tested with,
# which the upgrade test installs it from (ADR 0055, docs/releases.md). When those notes cannot be
# read, nothing goes.
pointed="$tag"
mapfile -t dated < <(releases | awk '$2 == "false" { print $1 }' | grep -E "$tag_pattern" |
    sort -t- -k2,2 -k3,3n)
if named="$(gh api --paginate "repos/${OS_REPOSITORY:-sherlock-kernel/SherlockOS}/releases?per_page=100" |
    jq -r '.[].body // ""' | sed -n 's/.*<!-- sherlockos-packages: tag=\(repo-[0-9.]*-[0-9]*\) .*/\1/p')"; then
    [[ -z "$named" ]] || say "kept for the versions that name them: $(tr '\n' ' ' <<<"$named")"
else
    say "warning: the versions of SherlockOS cannot be read: no old release removed"
    dated=()
fi
for ((i = 0; i < ${#dated[@]} - keep; i++)); do
    [[ "${dated[i]}" != "$pointed" ]] || continue
    ! grep -qxF "${dated[i]}" <<<"$named" || continue
    say "removing the old release ${dated[i]}"
    gh release delete "${dated[i]}" --repo "$github" --cleanup-tag --yes
done
say "published $tag"
# The job publish of CI distro reads it back as an installed system would (check-published.sh).
[[ -z "${GITHUB_OUTPUT:-}" ]] || printf 'tag=%s\n' "$tag" >>"$GITHUB_OUTPUT"
