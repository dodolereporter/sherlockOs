#!/usr/bin/env bash
# Tests release.sh against a fake GitHub (fake-gh), a throwaway key and a small git history:
# `just test-release`, and the `scripts` job of the CI. Needs git, gpg and jq; no network,
# no real key, no container (docs/releases.md).
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(cd "$here/../../.." && pwd)"
# shellcheck source=distro/packages/tests/fake-repo.sh
. "$here/fake-repo.sh"

root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT
make_key "$root" 2>/dev/null

install -d "$root/bin"
ln -s "$here/fake-gh" "$root/bin/gh"
export PATH="$root/bin:$PATH"
export FAKE_GH_STATE="$root/github"
export GITHUB_REPOSITORY=example/sherlockos
PACMAN_SIGNING_KEY="$(cat "$KEY_SECRET")"
export PACMAN_SIGNING_KEY
export PACMAN_SIGNING_KEY_ID="$KEY_ID"
export RELEASE_PUBLIC_KEY="$KEY_PUBLIC"
export RELEASE_REPO="$root/git"
export RELEASE_MAIN=main
release="$repo/distro/packages/release.sh"
download="$FAKE_GH_STATE/download"
gpg --batch --yes --dearmor --output "$root/public.gpg" "$KEY_PUBLIC"

# A history of main: VERSION, the codenames, and one squashed commit per pull request.
git init --quiet --initial-branch=main "$root/git"
commit() {
    git -C "$root/git" -c user.name=test -c user.email=test@example.invalid \
        commit --quiet --allow-empty -m "$1"
    RELEASE_COMMIT="$(git -C "$root/git" rev-parse HEAD)"
    export RELEASE_COMMIT
}
printf '2027.0.0\n' >"$root/git/VERSION"
install -D "$repo/distro/packages/sherlockos/release/codenames" \
    "$root/git/distro/packages/sherlockos/release/codenames"
git -C "$root/git" add .
commit "Q-01: the repository (#1)"
commit "D-10: window moving (#2)"
commit "A-11c: sherlockd asks the consent window, for the agent loop and Claude Code alike (#3)"
commit "Q-50: notes Generated with a tool (#9)"
commit "E-04, E-05: Evidence opens folders (#4)"
commit "S-21b: the key installs SherlockOS on an erased disk (#5)"
# The presentation of the first beta, with a picture at its tag.
install -D /dev/stdin "$root/git/docs/releases/2027.0.0-beta.1.md" <<'MD'
## What is new in @TAG@

![The boot menu](https://raw.githubusercontent.com/@REPO@/@TAG@/docs/boot-theme/menu-1920x1080.png)
MD
# check-language: allow-next-line
printf '## Nouveau dans @TAG@\n' >"$root/git/docs/releases/2027.0.0-beta.1.fr.md"
git -C "$root/git" add docs/releases
commit "S-27: the presentation of the first beta (#10)"

# CI distro green on the commit, its ISO kept.
mkdir -p "$FAKE_GH_STATE/artifact"
runs() {
    printf '{"workflow_runs":[{"id":7,"head_branch":"main","event":"push","status":"completed","conclusion":"%s","created_at":"2026-11-29T10:00:00Z","html_url":"https://example.invalid/runs/7"}]}\n' "$1" >"$FAKE_GH_STATE/runs.json"
}
jobs() {
    { printf '{"jobs":['
      printf '{"name":"changes","conclusion":"success"},{"name":"scripts","conclusion":"success"},'
      printf '{"name":"packages","conclusion":"success"},{"name":"image","conclusion":"success"},'
      printf '{"name":"install","conclusion":"success"},{"name":"publish","conclusion":"%s"}]}\n' "$1"
    } >"$FAKE_GH_STATE/jobs.json"
}
artifact() {
    printf '{"artifacts":[{"name":"sherlockos-image","expired":%s},{"name":"sherlockos-published","expired":%s}]}\n' \
        "$1" "${2:-false}" >"$FAKE_GH_STATE/artifacts.json"
}
# published TAG DATE: the release of the packages the run published, as its job `publish` says it.
published() {
    install -d "$FAKE_GH_STATE/artifact-sherlockos-published"
    printf 'tag=%s\narch_snapshot=%s\n' "$1" "$2" >"$FAKE_GH_STATE/artifact-sherlockos-published/published.txt"
}
image() {
    rm -f "$FAKE_GH_STATE"/artifact/*
    head -c "$2" "$1" >"$FAKE_GH_STATE/artifact/sherlockos-2027.0.0.r5.g0123456789-x86_64.iso"
    cp "$FAKE_GH_STATE/artifact/sherlockos-2027.0.0.r5.g0123456789-x86_64.iso" "$root/expected.iso"
}
runs success
jobs success
artifact false
published repo-2026.11.29-3 2026/11/27
image /dev/urandom 3000

not() {
    ! "$@" >/dev/null 2>&1
}
# released TAG: the release is published, and its tag exists in the clone as after a fetch.
released() {
    [[ -d "$download/$1" ]] && git -C "$root/git" tag "$1" "$RELEASE_COMMIT"
}
flag() {
    grep -qx -- "$2" "$FAKE_GH_STATE/flags-$1"
}
notes() {
    grep -qF -- "$2" "$FAKE_GH_STATE/notes-$1"
}
# checked TAG: SHA256SUMS signed by the project's key, and every file it names that is there
# matches, the ISO first rebuilt as a user would.
checked() {
    local copy="$root/check-$1"
    cp -r "$download/$1/." "$copy"
    gpgv --quiet --keyring "$root/public.gpg" "$copy/SHA256SUMS.sig" "$copy/SHA256SUMS" 2>/dev/null &&
        (cd "$copy" && shopt -s nullglob && parts=(*.part*) &&
            if [[ ${#parts[@]} -gt 0 ]]; then cat "${parts[@]}" >"${parts[0]%.part*}"; fi &&
            for zst in *.zst; do zstd -q -d "$zst"; done &&
            sha256sum --quiet -c SHA256SUMS && cmp -s ./*-net.iso "$root/expected.iso")
}

check "a dry run passes" env RELEASE_DRY_RUN=1 "$release" beta
check "and publishes nothing" test ! -e "$FAKE_GH_STATE/releases/v2027.0.0-beta.1"

check "the first beta is published" "$release" beta
check "as v2027.0.0-beta.1" released v2027.0.0-beta.1
check "titled with the codename of os-release" grep -qx "SherlockOS 2027.0.0 Lisbon — beta 1" \
    "$FAKE_GH_STATE/title-v2027.0.0-beta.1"
check "a prerelease of GitHub" flag v2027.0.0-beta.1 --prerelease
check "never the latest release" flag v2027.0.0-beta.1 --latest=false
check "with the ISO named after the tag" test -f "$download/v2027.0.0-beta.1/sherlockos-2027.0.0-beta.1-x86_64-net.iso"
check "and nothing else but its sums" test "$(find "$download/v2027.0.0-beta.1/" -mindepth 1 -printf '%f ' | tr ' ' '\n' | sort | tr '\n' ' ')" == \
    "SHA256SUMS SHA256SUMS.sig sherlockos-2027.0.0-beta.1-x86_64-net.iso "
check "the notes say the installation needs a network" notes v2027.0.0-beta.1 "it needs a network"
# check-language: allow-next-line
check "in French too" notes v2027.0.0-beta.1 "il faut un réseau"
check "they name the release of the packages it installs" notes v2027.0.0-beta.1 \
    "<!-- sherlockos-packages: tag=repo-2026.11.29-3 arch_snapshot=2026/11/27 -->"
check "SHA256SUMS and its signature" checked v2027.0.0-beta.1
check "the notes say how to check the ISO" notes v2027.0.0-beta.1 "gpg --verify SHA256SUMS.sig SHA256SUMS"
check "with the key's fingerprint" notes v2027.0.0-beta.1 "$KEY_PRIMARY"
check "the pull requests by domain" notes v2027.0.0-beta.1 "#### Evidence"
check "their titles without the lot" notes v2027.0.0-beta.1 "- Evidence opens folders (#4)"
check "the installer apart" notes v2027.0.0-beta.1 "#### Installer"
check "the functions of Sherlock stay, Claude Code included" notes v2027.0.0-beta.1 "for the agent loop and Claude Code alike"
check "nothing about how the code is written" not notes v2027.0.0-beta.1 "Generated with"
check "its presentation first" notes v2027.0.0-beta.1 "## What is new in v2027.0.0-beta.1"
check "with pictures at its tag" notes v2027.0.0-beta.1 \
    "https://raw.githubusercontent.com/example/sherlockos/v2027.0.0-beta.1/docs/boot-theme/menu-1920x1080.png"
check "before how to check the ISO" test "$(grep -m 1 -e '^## What is new' -e '^### How to check' "$FAKE_GH_STATE/notes-v2027.0.0-beta.1")" == "## What is new in v2027.0.0-beta.1"
# check-language: allow-next-line
check "then the French one, folded" notes v2027.0.0-beta.1 "<summary>Français</summary>"
# check-language: allow-next-line
check "with its tag" notes v2027.0.0-beta.1 "## Nouveau dans v2027.0.0-beta.1"
# check-language: allow-next-line
check "after the English" test "$(grep -m 1 -e '^## What is new' -e '^## Nouveau' "$FAKE_GH_STATE/notes-v2027.0.0-beta.1")" == "## What is new in v2027.0.0-beta.1"
check "the pull requests folded" notes v2027.0.0-beta.1 "<summary>The "

commit "D-11: rounded corners (#6)"
check "the next beta" "$release" beta
check "is v2027.0.0-beta.2" released v2027.0.0-beta.2
check "its notes start from the beta before" notes v2027.0.0-beta.2 "### Changes since v2027.0.0-beta.1"
check "and hold only what came after it" not notes v2027.0.0-beta.2 "Evidence opens folders"
check "and no presentation of its own" not notes v2027.0.0-beta.2 "## What is new"
# check-language: allow-next-line
check "in either language" not notes v2027.0.0-beta.2 "## Nouveau"

# Over GitHub's limit (here 1000 bytes): refused, never compressed nor cut (ADR 0055).
commit "Q-02: the CI (#7)"
image /dev/zero 5000
check "an ISO over the limit is refused" not env RELEASE_ASSET_LIMIT=1000 "$release" rc
check "and nothing is published" test ! -e "$FAKE_GH_STATE/releases/v2027.0.0-rc.1"
image /dev/urandom 1000
check "an ISO at the limit is published" env RELEASE_ASSET_LIMIT=1000 "$release" rc
check "is v2027.0.0-rc.1" released v2027.0.0-rc.1
check "whole" checked v2027.0.0-rc.1
image /dev/urandom 2500
check "a second release candidate" "$release" rc
check "is v2027.0.0-rc.2" released v2027.0.0-rc.2
check "no beta after a release candidate" not "$release" beta

image /dev/urandom 3000
check "the version itself" "$release" final
check "is v2027.0.0" released v2027.0.0
check "the latest release" flag v2027.0.0 --latest
check "not a prerelease" not flag v2027.0.0 --prerelease
check "a tag released already is refused" not "$release" final

printf '2027.0.1\n' >"$root/git/VERSION"
git -C "$root/git" add VERSION
commit "S-30: the next version (#8)"
artifact true
check "an ISO no longer kept is refused" not "$release" beta
artifact false true
check "a run whose published release is no longer said is refused" not "$release" beta
artifact false
published "" 2026/11/27
check "a run that names no release of the packages is refused" not "$release" beta
published repo-2026.11.30-1 2026/11/27
jobs skipped
check "a run whose publication was skipped is refused" not "$release" beta
jobs success
runs failure
check "a run that failed is refused" not "$release" beta
runs success
gh release create v2027.0.1-beta.1 --draft --repo x
check "a draft left by a stopped run is refused" not "$release" beta
check "and kept" test -d "$FAKE_GH_STATE/releases/v2027.0.1-beta.1"
check "a commit outside main is refused" not env RELEASE_COMMIT=0123456789abcdef0123456789abcdef01234567 "$release" beta
check "a kind that does not exist is refused" not "$release" alpha

check "no release was ever removed" not grep -q "release delete" "$FAKE_GH_STATE/calls"
check "every release is still there" test "$(find "$FAKE_GH_STATE/releases" -mindepth 1 -maxdepth 1 | wc -l)" -eq 6
checks_end
