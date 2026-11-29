# shellcheck shell=bash
# Sourced by the tests of distro/packages and distro/update, as root in the Arch container after
# arch_setup: a throwaway signing key, small packages built by makepkg, a signed repository.
# Nothing here is a real key or a real package of SherlockOS.

# make_key DIR: a primary key that certifies and a subkey that signs, without passphrase.
# Sets KEY_PUBLIC (armored public key), KEY_SECRET (armored secret subkey), KEY_ID (subkey),
# KEY_PRIMARY (primary key).
make_key() {
    local primary
    export GNUPGHOME="$1/gnupg"
    install -d -m 700 "$GNUPGHOME"
    gpg --batch --quiet --pinentry-mode loopback --passphrase '' \
        --quick-generate-key "SherlockOS test key" ed25519 cert never
    primary="$(gpg --with-colons --list-keys "SherlockOS test key" | awk -F: '$1 == "fpr" { print $10; exit }')"
    gpg --batch --quiet --pinentry-mode loopback --passphrase '' \
        --quick-add-key "$primary" ed25519 sign never
    KEY_ID="$(gpg --with-colons --list-keys "$primary" |
        awk -F: '$1 == "sub" { sub_key = 1; next } sub_key && $1 == "fpr" { print $10; exit }')"
    # shellcheck disable=SC2034 # read by the tests that source this file.
    KEY_PRIMARY="$primary"
    KEY_PUBLIC="$1/public.asc"
    KEY_SECRET="$1/secret.asc"
    gpg --batch --armor --export "$primary" >"$KEY_PUBLIC"
    gpg --batch --armor --export-secret-subkeys "$KEY_ID!" >"$KEY_SECRET"
}

# make_package DIR NAME VERSION [PKGBUILD LINE...]: builds NAME-VERSION-1-any in DIR, with the
# extra lines of PKGBUILD given (depends=..., provides=...).
make_package() {
    local dir="$1" name="$2" version="$3" build
    shift 3
    build="$(mktemp -d)"
    # shellcheck disable=SC2016 # $pkgdir and $pkgver are the recipe's.
    {
        printf 'pkgname=%s\npkgver=%s\npkgrel=1\narch=(any)\npkgdesc="Test package"\n' "$name" "$version"
        printf '%s\n' "$@"
        printf 'package() {\n  install -d "$pkgdir/usr/share/fake"\n'
        printf '  printf "%%s\\n" "$pkgver" >"$pkgdir/usr/share/fake/$pkgname"\n}\n'
    } >"$build/PKGBUILD"
    chown -R builder:builder "$build"
    (cd "$build" && runuser -u builder -- makepkg --nodeps --noconfirm >/dev/null 2>&1) ||
        { printf 'fake-repo: makepkg %s failed\n' "$name" >&2; return 1; }
    install -d "$dir"
    cp "$build"/*.pkg.tar.zst "$dir/"
    rm -rf "$build"
}

# sign_repo DIR: signs every package of DIR with KEY_ID, and builds the signed database as
# sign.sh does, with plain files rather than links.
sign_repo() {
    local dir="$1" package link
    rm -f "$dir"/sherlockos.db* "$dir"/sherlockos.files* "$dir"/*.sig
    for package in "$dir"/*.pkg.tar.zst; do
        gpg --batch --yes --detach-sign --no-armor --local-user "$KEY_ID!" "$package"
    done
    (cd "$dir" && repo-add --quiet --sign --key "$KEY_ID" sherlockos.db.tar.zst ./*.pkg.tar.zst)
    for link in sherlockos.db sherlockos.files; do
        cp --remove-destination "$dir/$link.tar.zst" "$dir/$link"
        cp --remove-destination "$dir/$link.tar.zst.sig" "$dir/$link.sig"
    done
}

# The checks of the tests: check DESCRIPTION COMMAND..., counted, stopping at the end.
checks_failed=0
check() {
    local description="$1"
    shift
    if "$@"; then
        printf 'ok    %s\n' "$description"
    else
        printf 'FAIL  %s\n' "$description"
        checks_failed=$((checks_failed + 1))
    fi
}
checks_end() {
    if [[ $checks_failed -gt 0 ]]; then
        printf '%s check(s) failed\n' "$checks_failed"
        exit 1
    fi
    printf 'all checks passed\n'
}
