#!/usr/bin/env bash
# Sourced as root in the Arch container by the build scripts: points pacman at the Arch Linux
# Archive at the date of distro/arch/snapshot, brings the container to that date, installs the
# packages given to arch_setup, and creates the unprivileged `builder` user with the host's uid.

# How pacman downloads, here and in the pacman.conf of the images' builds: curl, trying again
# after a timeout or a server error, never after a 404 (the signatures pacman looks for and Arch
# does not publish).
export SHERLOCKOS_XFER='XferCommand = /usr/bin/curl --fail --silent --show-error --location --retry 8 --retry-delay 15 --connect-timeout 30 --speed-limit 1024 --speed-time 60 --continue-at - --output %o %u'

# arch_setup PACKAGE...
arch_setup() {
    local snapshot
    snapshot="$(grep -v '^#' /repo/distro/arch/snapshot | head -n 1)"
    if [[ ! "$snapshot" =~ ^20[0-9]{2}/[01][0-9]/[0-3][0-9]$ ]]; then
        printf 'setup: distro/arch/snapshot must hold a date as YYYY/MM/DD, not "%s"\n' "$snapshot" >&2
        return 2
    fi
    printf 'setup: Arch Linux Archive of %s\n' "$snapshot"
    # shellcheck disable=SC2016 # $repo and $arch are pacman's variables.
    printf 'Server = https://archive.archlinux.org/repos/%s/$repo/os/$arch\n' "$snapshot" \
        >/etc/pacman.d/mirrorlist

    # The archive slows down under load (several CI runs at once): pacman downloads through curl,
    # which tries each file again, rather than giving up after 10 s without a byte.
    sed -i "/^XferCommand/d; /^\\[options\\]/a $SHERLOCKOS_XFER" /etc/pacman.conf

    pacman-key --init >/dev/null
    pacman-key --populate archlinux >/dev/null
    # The keyring first, so that packages signed by a newer key are accepted; then the whole
    # system at the date, older versions included (-uu) if the image is newer than the date.
    pacman -Sy --noconfirm --needed archlinux-keyring
    pacman -Suu --noconfirm --needed "$@"

    if ! id builder >/dev/null 2>&1; then
        groupadd -o -g "${HOST_GID:-1000}" builder
        useradd -o -m -u "${HOST_UID:-1000}" -g builder -s /bin/bash builder
    fi
}
