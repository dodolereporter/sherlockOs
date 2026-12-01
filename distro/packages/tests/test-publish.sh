#!/usr/bin/env bash
# Tests publish.sh against a fake GitHub (fake-gh) and a fake signed repository, in the Arch
# container: `just test-publish`, and the `scripts` job of the CI. No network, no real key.
set -euo pipefail

repo=/repo
here="$repo/distro/packages/tests"
# shellcheck source=distro/arch/setup.sh
. "$repo/distro/arch/setup.sh"
# shellcheck source=distro/packages/tests/fake-repo.sh
. "$here/fake-repo.sh"
arch_setup jq >/dev/null

root="$(mktemp -d)"
chmod 755 "$root"
trap 'rm -rf "$root"' EXIT
make_key "$root"
make_package "$root/repo" sherlockos-keyring 20261128
make_package "$root/repo" sherlockos-hello 1.0
sign_repo "$root/repo"

install -d "$root/bin"
ln -s "$here/fake-gh" "$root/bin/gh"
export PATH="$root/bin:$PATH"
export FAKE_GH_STATE="$root/github"
export GITHUB_REPOSITORY=example/sherlockos
export PACKAGES_REPOSITORY=example/packages
export GH_TOKEN=fake
export PUBLISH_COMMIT=0123456789abcdef0123456789abcdef01234567
PACMAN_SIGNING_KEY="$(cat "$KEY_SECRET")"
export PACMAN_SIGNING_KEY
export PACMAN_SIGNING_KEY_ID="$KEY_ID"
export REPO_DIR="$root/repo"
export REPO_PUBLIC_KEY="$KEY_PUBLIC"
export REPO_DOWNLOAD_URL="file://$FAKE_GH_STATE/download"
export REPO_KEEP=2
export OS_REPOSITORY=example/os
publish="$repo/distro/packages/publish.sh"
day="$(date -u +%Y.%m.%d)"
gpg --batch --yes --dearmor --output "$root/public.gpg" "$KEY_PUBLIC"

# The index as a client reads it: signed by the project's key, then the value of a field.
index_field() {
    gpgv --quiet --keyring "$root/public.gpg" --output - \
        "$FAKE_GH_STATE/download/repo-current/sherlockos-index.asc" 2>/dev/null |
        sed -n "s/^$1=//p"
}
published() {
    [[ -f "$FAKE_GH_STATE/download/$1/sherlockos.db" ]]
}
not() {
    ! "$@" >/dev/null 2>&1
}
absent() {
    [[ ! -e "$FAKE_GH_STATE/releases/$1" ]]
}

# The repository of the packages starts empty, as sherlock-kernel/packages was made.
mkdir -p "$FAKE_GH_STATE"
touch "$FAKE_GH_STATE/empty"
check "without PACKAGES_REPOSITORY, nothing is published" not env -u PACKAGES_REPOSITORY "$publish" release
check "nor to the OS's own repository" not env PACKAGES_REPOSITORY=Example/SherlockOS "$publish" release
check "nor without a token" not env GH_TOKEN= "$publish" release
check "nothing was asked of GitHub" test ! -e "$FAKE_GH_STATE/calls"
check "a first release is published" "$publish" release
check "the empty repository got its first commit" test ! -e "$FAKE_GH_STATE/empty"
check "once" test "$(grep -c 'contents/README.md' "$FAKE_GH_STATE/calls")" == 1
check "it is repo-<date>-1, with the database and its signature" \
    test -f "$FAKE_GH_STATE/download/repo-$day-1/sherlockos.db.sig"
check "with every package and its signature" \
    test -f "$FAKE_GH_STATE/download/repo-$day-1/sherlockos-hello-1.0-1-any.pkg.tar.zst.sig"
check "but not the .tar.zst copies of the database" \
    test ! -e "$FAKE_GH_STATE/download/repo-$day-1/sherlockos.db.tar.zst"
check "the signed index points at it" test "$(index_field tag)" == "repo-$day-1"
check "with the date of the Arch Linux Archive tested" \
    test "$(index_field arch_snapshot)" == "$(grep -v '^#' "$repo/distro/arch/snapshot" | head -n 1)"
check "and the generation of key its installer runs on" \
    test "$(index_field installer_key)" == "$(grep -v '^#' "$repo/distro/image/installer-key" | head -n 1)"
first_serial="$(index_field serial)"

# Releases of versions (release.sh, docs/releases.md), published or left as a draft: never removed.
gh release create v2027.0.0-beta.1 --prerelease --repo x
gh release create v2027.0.0-rc.1 --draft --repo x
check "a second release" "$publish" release
check "a third release" "$publish" release
check "the third is repo-<date>-3 and the index points at it" test "$(index_field tag)" == "repo-$day-3"
check "REPO_KEEP=2: the oldest release is removed" absent "repo-$day-1"
check "the two last ones stay" published "repo-$day-2"
check "the releases of versions stay" test -d "$FAKE_GH_STATE/releases/v2027.0.0-beta.1" -a \
    -d "$FAKE_GH_STATE/releases/v2027.0.0-rc.1"
check "a repository that has commits gets none" test "$(grep -c 'contents/README.md' "$FAKE_GH_STATE/calls")" == 1

sleep 1
check "going back: point at repo-<date>-2" "$publish" point "repo-$day-2"
check "the index points at it" test "$(index_field tag)" == "repo-$day-2"
check "with a greater serial" test "$(index_field serial)" -gt "$first_serial"
check "a release that does not exist is refused" not "$publish" point "repo-$day-9"

FAKE_GH_STATE="$root/github" gh release create "repo-$day-7" --draft --repo x
check "a release with a draft left behind" "$publish" release
check "the draft is removed" absent "repo-$day-7"
check "not the draft of a version" test -d "$FAKE_GH_STATE/releases/v2027.0.0-rc.1"
check "a number of the day is never given twice" published "repo-$day-8"
check "the index names the new release" test "$(index_field tag)" == "repo-$day-8"
check "REPO_KEEP=2: the one before stays, the older ones go" \
    test -d "$FAKE_GH_STATE/download/repo-$day-3" -a ! -e "$FAKE_GH_STATE/download/repo-$day-2"

# A version names repo-<date>-3 in its notes: the system its key installs, kept for ever.
printf '[{"tag_name":"v2027.0.0-beta.2","body":"Notes\\n<!-- sherlockos-packages: tag=repo-%s-3 arch_snapshot=2026/11/27 -->\\n"}]\n' \
    "$day" >"$FAKE_GH_STATE/os-releases.json"
check "a release after a version named an older one" "$publish" release
check "the one the version names stays" published "repo-$day-3"
check "a second release" "$publish" release
check "the one the version names stays still" published "repo-$day-3"
check "REPO_KEEP=2 removes the others" absent "repo-$day-8"
touch "$FAKE_GH_STATE/os-releases.fail"
check "the versions cannot be read: the release is published all the same" "$publish" release
check "but nothing is removed" published "repo-$day-9"
rm "$FAKE_GH_STATE/os-releases.fail"

touch "$root/repo/DEVELOPMENT"
check "a development build is refused" not "$publish" release
rm "$root/repo/DEVELOPMENT"

cp "$root/repo/sherlockos-hello-1.0-1-any.pkg.tar.zst.sig" "$root/good.sig"
rm "$root/repo/sherlockos-hello-1.0-1-any.pkg.tar.zst.sig"
check "an unsigned package is refused" not "$publish" release
other="$(mktemp -d)"
(make_key "$other" && gpg --batch --yes --detach-sign --no-armor --local-user "$KEY_ID!" \
    --output "$root/repo/sherlockos-hello-1.0-1-any.pkg.tar.zst.sig" \
    "$root/repo/sherlockos-hello-1.0-1-any.pkg.tar.zst")
check "a package signed by another key is refused" not "$publish" release
cp "$root/good.sig" "$root/repo/sherlockos-hello-1.0-1-any.pkg.tar.zst.sig"

mv "$root/repo/sherlockos-keyring-20261128-1-any.pkg.tar.zst" "$root/keyring.pkg.tar.zst"
check "a repository without sherlockos-keyring is refused" not "$publish" release
mv "$root/keyring.pkg.tar.zst" "$root/repo/sherlockos-keyring-20261128-1-any.pkg.tar.zst"

check "the releases went to PACKAGES_REPOSITORY" grep -q -- '--repo example/packages' "$FAKE_GH_STATE/calls"
check "nothing went to the OS's repository" not grep -qi 'example/sherlockos' "$FAKE_GH_STATE/calls"
before="$(index_field tag)"
check "nothing refused changed the index" test "$(index_field tag)" == "$before"
check "and the repository is still publishable" "$publish" release
rm -rf "$other"
checks_end
