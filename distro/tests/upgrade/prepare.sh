#!/usr/bin/env bash
# Prepares the drive of the upgrade test (docs/updates.md): the repository of this run,
# distro/output/repo, signed again by a throwaway key and published as a dated release behind an
# index signed by that key, laid out as GitHub serves them; and that key, which the system under
# test trusts for the test only. Runs in the Arch container (`just test-upgrade`), as root.
#
# Writes distro/tests/output/upgrade/drive.img: ext4, labelled sherlockos-test, made from a
# folder (nothing is mounted).
set -euo pipefail

repo=/repo
packages="$repo/distro/output/repo"
output="$repo/distro/tests/output/upgrade"
tag='repo-2099.01.01-1'

# shellcheck source=distro/arch/setup.sh
. "$repo/distro/arch/setup.sh"
# shellcheck source=distro/packages/tests/fake-repo.sh
. "$repo/distro/packages/tests/fake-repo.sh"

[[ -f "$packages/sherlockos.db" ]] || { printf 'upgrade: no repository in distro/output/repo\n' >&2; exit 1; }
give_back() {
    chown -R "${HOST_UID:-1000}:${HOST_GID:-1000}" "$repo/distro/tests/output" 2>/dev/null || true
}
work="$(mktemp -d)"
trap 'give_back; rm -rf "$work"' EXIT
arch_setup git gnupg e2fsprogs >/dev/null

make_key "$work"
drive="$work/drive"
install -d "$drive/$tag" "$drive/repo-current" "$output"
cp "$packages"/*.pkg.tar.zst "$drive/$tag/"
sign_repo "$drive/$tag" >/dev/null
printf 'format=1\nserial=%s\ntag=%s\ncommit=%s\narch_snapshot=%s\n' "$(date -u +%Y%m%d%H%M%S)" "$tag" \
    "$(git -c safe.directory="$repo" -C "$repo" rev-parse HEAD)" "$(grep -v '^#' "$repo/distro/arch/snapshot" | head -n 1)" |
    gpg --batch --yes --clearsign --local-user "$KEY_ID!" --output "$drive/repo-current/sherlockos-index.asc"
# For pacman-key (armored, and the primary key to sign locally) and for gpgv (a keyring).
cp "$KEY_PUBLIC" "$drive/test.asc"
printf '%s\n' "$KEY_PRIMARY" >"$drive/test.fpr"
gpg --batch --export "$KEY_PRIMARY" >"$drive/test.gpg"
# The boot marker of this run: it belongs to no package, and the system of the last preview keeps
# its own, whose checks may be those of before (guest-upgrade.sh).
install -m 755 "$repo/distro/image/profile/airootfs/usr/local/bin/sherlockos-boot-marker" "$drive/"

rm -f "$output/drive.img"
truncate -s "$(($(du -sm "$drive" | cut -f 1) * 5 / 4 + 64))M" "$output/drive.img"
mkfs.ext4 -q -L sherlockos-test -d "$drive" "$output/drive.img"
printf 'upgrade: the drive holds %s, behind an index of a throwaway key\n' "$tag"
