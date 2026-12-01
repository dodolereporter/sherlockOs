#!/usr/bin/env bash
# Tests reuse.sh (lot S-37), then sign.sh and check-published.sh on the repository it leaves, in
# the Arch container: `just test-reuse`, and the `scripts` job of the CI. A published release and
# a new build of small packages, a throwaway key, file:// addresses: no network, no real key.
set -euo pipefail

repo=/repo
here="$repo/distro/packages/tests"
# shellcheck source=distro/arch/setup.sh
. "$repo/distro/arch/setup.sh"
# shellcheck source=distro/packages/tests/fake-repo.sh
. "$here/fake-repo.sh"
arch_setup gnupg >/dev/null

root="$(mktemp -d)"
chmod 755 "$root"
trap 'rm -rf "$root"' EXIT
# Another key first, then the project's (make_key points GNUPGHOME at the last one).
make_key "$root/other"
other_key="$KEY_ID"
other_home="$GNUPGHOME"
make_key "$root"
reuse="$repo/distro/packages/reuse.sh"
download="$root/download"
published="$download/repo-2026.01.01-1"

# fixed_package DIR NAME VERSION CONTENT [PKGBUILD LINE...]: NAME-VERSION-1-any, whose one file
# holds CONTENT and not the version, so that two versions can install the same thing.
fixed_package() {
    local dir="$1" name="$2" version="$3" content="$4" build
    shift 4
    build="$(mktemp -d)"
    # shellcheck disable=SC2016 # $pkgdir and $pkgname are the recipe's.
    {
        printf 'pkgname=%s\npkgver=%s\npkgrel=1\narch=(any)\npkgdesc="Test package"\n' "$name" "$version"
        printf '%s\n' "$@"
        printf 'package() {\n  install -d "$pkgdir/usr/share/fake"\n'
        printf '  printf "%%s\\n" %q >"$pkgdir/usr/share/fake/$pkgname"\n}\n' "$content"
    } >"$build/PKGBUILD"
    chown -R builder:builder "$build"
    (cd "$build" && runuser -u builder -- makepkg --nodeps --noconfirm >/dev/null 2>&1) ||
        { printf 'test-reuse: makepkg %s failed\n' "$name" >&2; return 1; }
    install -d "$dir"
    cp "$build"/*.pkg.tar.zst "$dir/"
    rm -rf "$build"
}
# index TAG [GNUPGHOME]: the signed index of repo-current, naming TAG.
index() {
    install -d "$download/repo-current"
    printf 'format=1\nserial=%s\ntag=%s\ncommit=%040d\narch_snapshot=2026/01/01\n' \
        "$(date -u +%Y%m%d%H%M%S)" "$1" 0 |
        GNUPGHOME="${2:-$GNUPGHOME}" gpg --batch --yes --clearsign --local-user "${3:-$KEY_ID}!" \
            --output "$download/repo-current/sherlockos-index.asc"
}
# unsigned_db DIR: the database of DIR as build.sh leaves it, with its DEVELOPMENT mark.
unsigned_db() {
    (cd "$1" && rm -f sherlockos.db* sherlockos.files* && repo-add --quiet sherlockos.db.tar.zst ./*.pkg.tar.zst)
    cp --remove-destination "$1/sherlockos.db.tar.zst" "$1/sherlockos.db"
    cp --remove-destination "$1/sherlockos.files.tar.zst" "$1/sherlockos.files"
    echo "Development build" >"$1/DEVELOPMENT"
}
# fresh NAME: a copy of the new build, to run reuse.sh on.
fresh() {
    rm -rf "${root:?}/$1"
    cp -a "$root/build" "$root/$1"
}
run_reuse() {
    REPO_DIR="$root/$1" REUSE_PUBLIC_KEY="$KEY_PUBLIC" REUSE_RELEASES_URL="file://$download" \
        REUSE_INDEX_URL="file://$download/repo-current/sherlockos-index.asc" "$reuse" "${@:2}"
}
in_db() {
    bsdtar -tf "$root/$1/sherlockos.db" | grep -qx -- "$2/desc"
}
not() {
    ! "$@" >/dev/null 2>&1
}

# The release published: version 1.0 of everything.
fixed_package "$published" same 1.0 'unchanged'
fixed_package "$published" changed 1.0 'before'
fixed_package "$published" depends 1.0 'd' 'depends=(bash)'
fixed_package "$published" identical 1.0 'i'
fixed_package "$published" frozen 1.0 'x'
fixed_package "$published" gone 1.0 'g'
sign_repo "$published" >/dev/null
index repo-2026.01.01-1

# The new build: 2.0, but for `identical`, the very file published, and `frozen`, changed at 1.0.
fixed_package "$root/build" same 2.0 'unchanged'
fixed_package "$root/build" changed 2.0 'after'
fixed_package "$root/build" depends 2.0 'd' 'depends=(bash glibc)'
cp "$published"/identical-1.0-1-any.pkg.tar.zst "$root/build/"
fixed_package "$root/build" frozen 1.0 'y'
fixed_package "$root/build" fresh 2.0 'n'
cp "$root/build/frozen-1.0-1-any.pkg.tar.zst" "$root/frozen-built.pkg.tar.zst"
unsigned_db "$root/build"

fresh dry
run_reuse dry --dry-run >"$root/dry.log"
check "--dry-run says what it would reuse" grep -q '^same .*reused: 1.0-1$' "$root/dry.log"
check "--dry-run changes nothing" diff -r "$root/build" "$root/dry"

fresh repo
run_reuse repo >"$root/reuse.log"
cat "$root/reuse.log"
check "an unchanged package is the published file" cmp "$root/repo/same-1.0-1-any.pkg.tar.zst" "$published/same-1.0-1-any.pkg.tar.zst"
check "with its published signature" cmp "$root/repo/same-1.0-1-any.pkg.tar.zst.sig" "$published/same-1.0-1-any.pkg.tar.zst.sig"
check "and not the one built" test ! -e "$root/repo/same-2.0-1-any.pkg.tar.zst"
check "the database names its old version" in_db repo same-1.0-1
check "a changed file: the package built" test -f "$root/repo/changed-2.0-1-any.pkg.tar.zst"
check "the published one is gone" test ! -e "$root/repo/changed-1.0-1-any.pkg.tar.zst"
check "unsigned, for sign.sh" test ! -e "$root/repo/changed-2.0-1-any.pkg.tar.zst.sig"
check "changed dependencies: the package built" test -f "$root/repo/depends-2.0-1-any.pkg.tar.zst"
check "the same file: its published signature" cmp "$root/repo/identical-1.0-1-any.pkg.tar.zst.sig" "$published/identical-1.0-1-any.pkg.tar.zst.sig"
check "changed at the same version: the package built" cmp "$root/repo/frozen-1.0-1-any.pkg.tar.zst" "$root/frozen-built.pkg.tar.zst"
check "and a warning" grep -q '::warning::reuse: frozen changed without a new version' "$root/reuse.log"
check "a package not published: the package built" test -f "$root/repo/fresh-2.0-1-any.pkg.tar.zst"
check "the database has the six packages, not the one gone" \
    bash -c "[[ \$(bsdtar -tf '$root/repo/sherlockos.db' | grep -c '/desc$') == 6 ]] && ! bsdtar -tf '$root/repo/sherlockos.db' | grep -q '^gone-'"
check "it says how many" grep -q '1 package(s) reused from repo-2026.01.01-1, 5 published as built' "$root/reuse.log"
check "it is still a development build" test -f "$root/repo/DEVELOPMENT"

# sign.sh keeps the published signature, signs the rest and the database.
before="$(sha256sum <"$root/repo/same-1.0-1-any.pkg.tar.zst.sig")"
cp "$root/repo/changed-2.0-1-any.pkg.tar.zst" "$root/repo/changed-2.0-1-any.pkg.tar.zst.sig"
REPO_DIR="$root/repo" PACMAN_SIGNING_KEY="$(cat "$KEY_SECRET")" PACMAN_SIGNING_KEY_ID="$KEY_ID" \
    "$repo/distro/packages/sign.sh" >/dev/null
check "sign.sh keeps a good signature of its key" test "$before" == "$(sha256sum <"$root/repo/same-1.0-1-any.pkg.tar.zst.sig")"
for package in "$root"/repo/*.pkg.tar.zst; do
    check "$(basename "$package") is signed" gpg --batch --quiet --verify "$package.sig" "$package"
done
check "the database is signed" gpg --batch --quiet --verify "$root/repo/sherlockos.db.sig" "$root/repo/sherlockos.db"

# check-published.sh accepts that mixed release, and no release that misses a file.
cp -a "$root/repo" "$download/repo-2026.01.01-2"
rm -f "$download/repo-2026.01.01-2/DEVELOPMENT"
index repo-2026.01.01-2
check_published() {
    CHECK_INDEX_URL="file://$download/repo-current/sherlockos-index.asc" CHECK_RELEASES_URL="file://$download" \
        CHECK_PUBLIC_KEY="$KEY_PUBLIC" "$repo/distro/packages/check-published.sh" repo-2026.01.01-2
}
check "check-published.sh accepts the mixed release" check_published
mv "$download/repo-2026.01.01-2/same-1.0-1-any.pkg.tar.zst" "$root/kept.pkg.tar.zst"
check "a package missing from the release is refused" not check_published
mv "$root/kept.pkg.tar.zst" "$download/repo-2026.01.01-2/same-1.0-1-any.pkg.tar.zst"
cp "$download/repo-2026.01.01-2/fresh-2.0-1-any.pkg.tar.zst.sig" "$download/repo-2026.01.01-2/same-1.0-1-any.pkg.tar.zst.sig"
check "a signature of another package is refused" not check_published
index repo-2026.01.01-1

# Nothing is reused without a release of the project's key to compare with.
fresh none
REUSE_INDEX_URL="file://$root/nowhere" REPO_DIR="$root/none" REUSE_PUBLIC_KEY="$KEY_PUBLIC" \
    REUSE_RELEASES_URL="file://$download" "$reuse" >"$root/none.log"
check "no index: nothing reused" diff -r "$root/build" "$root/none"
check "said as a warning" grep -q '::warning::reuse: no index' "$root/none.log"
index repo-2026.01.01-1 "$other_home" "$other_key"
fresh other
run_reuse other >"$root/other.log"
check "an index of another key: nothing reused" diff -r "$root/build" "$root/other"
index repo-2026.01.01-1

# A published file that is not the one of the signed database is never taken.
cp "$published/same-1.0-1-any.pkg.tar.zst" "$root/same.saved"
fixed_package "$root/tampered" same 1.0 'unchanged'
cp "$root"/tampered/same-1.0-1-any.pkg.tar.zst "$published/"
fresh tampered
run_reuse tampered >"$root/tampered.log"
check "a file the database does not name is not reused" grep -q '^same .*is not the file of the signed database' "$root/tampered.log"
check "the package built stays" test -f "$root/tampered/same-2.0-1-any.pkg.tar.zst"
cp "$root/same.saved" "$published/same-1.0-1-any.pkg.tar.zst"

# Refused: a repository signed already, a package that asks a reused one at its new version.
fresh signed
touch "$root/signed/sherlockos.db.sig"
check "a signed repository is refused" not run_reuse signed
fresh pinned
fixed_package "$root/pinned" needs 2.0 'p' 'depends=(same=2.0)'
unsigned_db "$root/pinned"
check "a dependency on the version not kept is refused" not run_reuse pinned

checks_end
