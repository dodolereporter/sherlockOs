#!/usr/bin/env bash
# Tests `sherlockos-update check` in the Arch container, against releases of a fake signed
# repository served by file://, with a throwaway key: the index followed or refused, the plan made
# without touching pacman's own databases, and the guard of the kernels and their NVIDIA modules.
# `just test-update`, and the `scripts` job of the CI.
set -euo pipefail

repo=/repo
# shellcheck source=distro/arch/setup.sh
. "$repo/distro/arch/setup.sh"
# shellcheck source=distro/packages/tests/fake-repo.sh
. "$repo/distro/packages/tests/fake-repo.sh"
arch_setup gnupg >/dev/null

root="$(mktemp -d)"
chmod 755 "$root"
trap 'rm -rf "$root"' EXIT
make_key "$root"
pool="$root/pool"
make_keyring_package "$pool"
make_package "$pool" sherlockos-hello 1.0
make_package "$pool" sherlockos-hello 1.1
make_package "$pool" linux 1.0
make_package "$pool" linux 1.1
make_package "$pool" nvidia-open 1.0 "depends=('linux=1.0-1')"
make_package "$pool" nvidia-open 1.1 "depends=('linux=1.1-1')"
pacman -U --noconfirm "$pool"/sherlockos-keyring-*.pkg.tar.zst >/dev/null

download="$root/download"
serial=20260101000000
# release TAG PACKAGE...: a signed repository of those packages, published under TAG.
release() {
    local tag="$1" package
    shift
    install -d "$download/$tag"
    for package in "$@"; do
        cp "$pool/$package"-*-any.pkg.tar.zst "$download/$tag/"
    done
    cp "$pool"/sherlockos-keyring-*.pkg.tar.zst "$download/$tag/"
    sign_repo "$download/$tag" >/dev/null
}
# index TAG [KEY]: the signed index naming TAG, with the next serial.
index() {
    serial=$((serial + 1))
    install -d "$download/repo-current"
    printf 'format=1\nserial=%s\ntag=%s\ncommit=%s\n' "$serial" "$1" "$(printf '0%.0s' {1..40})" |
        gpg --batch --yes --clearsign --local-user "${2:-$KEY_ID}!" \
            --output "$download/repo-current/sherlockos-index.asc"
}

# [sherlockos] before [core], from the mirrorlist the service writes, signatures required.
sed -i '/^\[core\]/i [sherlockos]\nSigLevel = Required DatabaseRequired\nInclude = /etc/pacman.d/sherlockos-mirrorlist\n' \
    /etc/pacman.conf
export SHERLOCKOS_UPDATE_CONF="$root/update.conf"
printf 'mode = notify\ntime=25:00\nindex_url=file://%s/repo-current/sherlockos-index.asc\nreleases_url=file://%s\n' \
    "$download" "$download" >"$SHERLOCKOS_UPDATE_CONF"
update="$repo/distro/update/sherlockos-update"
status() {
    local code=0
    "$update" check >"$root/out" 2>&1 || code=$?
    cat "$root/out" >&2
    printf '%s' "$code"
}
state() {
    sed -n "s/^$1=//p" /var/lib/sherlockos-update/state
}
server() {
    sed -n 's|^Server = file://.*/||p' /etc/pacman.d/sherlockos-mirrorlist
}

release repo-2026.01.01-1 sherlockos-hello-1.0 linux-1.0 nvidia-open-1.0
index repo-2026.01.01-1
check "a first check is up to date" test "$(status)" == 0
check "it follows the index into the mirrorlist" test "$(server)" == repo-2026.01.01-1
check "a time out of bounds in the settings is said and ignored" grep -q 'time=25:00 ignored' "$root/out"
pacman -Sy --noconfirm sherlockos-hello linux nvidia-open >/dev/null
sync_db="$(sha256sum /var/lib/pacman/sync/sherlockos.db)"

release repo-2026.01.02-1 sherlockos-hello-1.1 linux-1.0 nvidia-open-1.0
index repo-2026.01.02-1
check "a new release: an update is ready" test "$(status)" == 10
check "the plan names it" grep -q '^  sherlockos-hello 1.0-1 1.1-1$' "$root/out"
check "the state says it" test "$(state available)" == 1
check "pacman's own databases are not touched" test "$(sha256sum /var/lib/pacman/sync/sherlockos.db)" == "$sync_db"

release repo-2026.01.03-1 sherlockos-hello-1.1 linux-1.1 nvidia-open-1.0
index repo-2026.01.03-1
check "a kernel without its NVIDIA module is held back" test "$(status)" == 20
check "the reason is said" grep -q 'held: linux 1.1-1 without nvidia-open built for it' "$root/out"
check "the state says it" test "$(state result)" == held

release repo-2026.01.04-1 sherlockos-hello-1.1 linux-1.1 nvidia-open-1.1
index repo-2026.01.04-1
check "the kernel with its module is ready" test "$(status)" == 10

saved="$download/repo-current/sherlockos-index.asc"
cp "$saved" "$root/good-index.asc"
serial=20250101000000
index repo-2026.01.01-1
check "an index with an older serial is ignored" test "$(status)" == 10
check "and the mirrorlist stays" test "$(server)" == repo-2026.01.04-1

other="$(mktemp -d)"
serial=20270101000000
(make_key "$other" && index repo-2026.01.01-1 "$KEY_ID")
check "an index signed by another key is ignored" test "$(status)" == 10
check "and the mirrorlist stays" test "$(server)" == repo-2026.01.04-1

rm "$saved"
check "no index: the machine stays on its release" test "$(status)" == 10
cp "$root/good-index.asc" "$saved"

touch /var/lib/pacman/db.lck
check "while pacman runs: busy" test "$(status)" == 75
rm /var/lib/pacman/db.lck
rm -rf "$other"
checks_end
