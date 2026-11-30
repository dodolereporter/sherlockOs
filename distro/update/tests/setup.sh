# shellcheck shell=bash
# Sourced by the tests of distro/update, as root in the Arch container: a throwaway key,
# sherlockos-keyring built from its recipe and installed, a pool of small packages, dated releases
# of a fake signed repository served by file://, [sherlockos] in pacman.conf, and the settings.
# Nothing here is a real key or a real package.

repo=/repo
# shellcheck source=distro/arch/setup.sh
. "$repo/distro/arch/setup.sh"
# shellcheck source=distro/packages/tests/fake-repo.sh
. "$repo/distro/packages/tests/fake-repo.sh"
arch_setup gnupg jq >/dev/null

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
make_package "$pool" sherlockos-hello 1.2
make_package "$pool" linux 1.2
make_package "$pool" sherlockos-hello 1.3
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
# index TAG [KEY] [DATE]: the signed index naming TAG and the date of the Arch Linux Archive
# (that of distro/arch/snapshot by default, which the container is at), with the next serial.
snapshot_date="$(grep -v '^#' "$repo/distro/arch/snapshot" | head -n 1)"
index() {
    serial=$((serial + 1))
    install -d "$download/repo-current"
    printf 'format=1\nserial=%s\ntag=%s\ncommit=%s\narch_snapshot=%s\n' "$serial" "$1" \
        "$(printf '0%.0s' {1..40})" "${3:-$snapshot_date}" |
        gpg --batch --yes --clearsign --local-user "${2:-$KEY_ID}!" \
            --output "$download/repo-current/sherlockos-index.asc"
}

# [sherlockos] before [core], and Arch's repositories, from the mirrorlists the service writes,
# as on an installed system (docs/updates.md); signatures required for ours.
sed -i -e '/^\[core\]/i [sherlockos]\nSigLevel = Required DatabaseRequired\nInclude = /etc/pacman.d/sherlockos-mirrors/sherlockos\n' \
    -e 's|^Include = /etc/pacman.d/mirrorlist$|Include = /etc/pacman.d/sherlockos-mirrors/arch|' /etc/pacman.conf
# A package cache of its own: the shared one (ARCH_CACHE) may hold packages of the same names,
# built and signed by the test run before, which pacman would take instead of these.
install -d "$root/cache"
sed -i "s|^#\?CacheDir *=.*|CacheDir = $root/cache/|" /etc/pacman.conf
export SHERLOCKOS_UPDATE_CONF="$root/update.conf"
# settings LINE...: the settings file, with these lines and the addresses of the fake releases.
settings() {
    {
        printf '%s\n' "$@"
        printf 'index_url=file://%s/repo-current/sherlockos-index.asc\nreleases_url=file://%s\n' \
            "$download" "$download"
    } >"$SHERLOCKOS_UPDATE_CONF"
}
settings 'mode = notify' 'time=25:00'
update="$repo/distro/update/sherlockos-update"
# status [COMMAND...]: runs sherlockos-update (check by default), prints its exit status; its
# output goes to $root/out and to the log.
status() {
    local code=0
    [[ $# -gt 0 ]] || set -- check
    "$update" "$@" >"$root/out" 2>&1 || code=$?
    cat "$root/out" >&2
    printf '%s' "$code"
}
state() {
    sed -n "s/^$1=//p" /var/lib/sherlockos-update/state
}
server() {
    sed -n 's|^Server = file://.*/||p' /etc/pacman.d/sherlockos-mirrors/sherlockos
}

