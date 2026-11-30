#!/usr/bin/env bash
# Checks, in the Arch container, that pacman accepts the repository signed by sign.sh, with the
# project's key trusted as a new machine trusts it (docs/publishing.md): the database, the
# sherlockos-keyring package installed from it, and the signature of every package. Run by the CI
# on main, after the signature, before the repository goes any further: `just test-signed-repo`.
set -euo pipefail

repo=/repo
output="$repo/distro/output/repo"
recipe="$repo/distro/packages/sherlockos-keyring"
# shellcheck source=distro/arch/setup.sh
. "$repo/distro/arch/setup.sh"
# shellcheck source=distro/packages/tests/fake-repo.sh
. "$repo/distro/packages/tests/fake-repo.sh"

[[ -f "$output/sherlockos.db.sig" && ! -e "$output/DEVELOPMENT" ]] || {
    printf 'test-signed-repo: distro/output/repo is not signed: sign-packages first\n' >&2
    exit 1
}
arch_setup gnupg >/dev/null
primary="$(sed -n 's/:4:$//p' "$recipe/sherlockos-trusted" | head -n 1)"

pacman-key --add "$recipe/sherlockos.key" >/dev/null
pacman-key --lsign-key "$primary" >/dev/null
sed -i "/^\\[core\\]/i [sherlockos]\\nSigLevel = Required DatabaseRequired\\nServer = file://$output\\n" \
    /etc/pacman.conf

check "pacman accepts the signed database" pacman -Sy --noconfirm
# A cache of its own: the runner's shared pacman cache may hold a sherlockos-keyring of the same
# name built by another run, which pacman would take and refuse (its checksum differs).
fresh_cache="$(mktemp -d)"
# As pacman's own cache: its downloads run as an unprivileged user, who must reach the folder.
chmod 755 "$fresh_cache"
check "and installs sherlockos-keyring from it, its signature checked" \
    pacman -S --noconfirm --cachedir "$fresh_cache" sherlockos-keyring
rm -rf "$fresh_cache"
for package in "$output"/*.pkg.tar.zst; do
    check "$(basename "$package") is signed by the project's key" \
        pacman-key --verify "$package.sig" "$package"
done
checks_end
