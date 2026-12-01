#!/usr/bin/env bash
# Prepares the drive of the upgrade test (docs/updates.md) and of the installations from the
# network (ADR 0055, docs/installer.md): the repository of this run, distro/output/repo, signed
# again by a throwaway key and published as a dated release behind an index signed by that key,
# laid out as GitHub serves them; Arch's packages of the disk's list at the date of
# distro/arch/snapshot, laid out as the archive serves them; and that key, which the system under
# test trusts for the test only. Runs in the Arch container (`just test-mirror`), as root.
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
    chown -R "${HOST_UID:-1000}:${HOST_GID:-1000}" "$repo/distro/tests/output" /var/cache/pacman/pkg \
        2>/dev/null || true
}
work="$(mktemp -d)"
trap 'give_back; rm -rf "$work"' EXIT
arch_setup git gnupg e2fsprogs >/dev/null

make_key "$work"
drive="$work/drive"
install -d "$drive/$tag" "$drive/repo-current" "$output"
cp "$packages"/*.pkg.tar.zst "$drive/$tag/"
# The key's installer, one release newer: the bench checks that the key brings itself up to date
# from the repository before it installs (ADR 0055). The same files, a mark beside them.
installer=("$drive/$tag"/sherlockos-installer-[0-9]*.pkg.tar.zst)
if [[ -f "${installer[0]}" ]]; then
    newer="$work/newer"
    install -d "$newer"
    bsdtar -xpf "${installer[0]}" -C "$newer"
    version="$(sed -n 's/^pkgver = //p' "$newer/.PKGINFO")"
    version="${version%-*}-$((${version##*-} + 1))"
    sed -i "s/^pkgver = .*/pkgver = $version/" "$newer/.PKGINFO"
    install -D -m 644 /dev/null "$newer/usr/share/sherlockos/installer-bench-update"
    rm "${installer[0]}"
    # pacman takes a package's list of files from its .MTREE and skips what is not in it: made
    # again as makepkg makes it, with the mark.
    mapfile -t members < <(cd "$newer" && find . -mindepth 1 -maxdepth 1 ! -name .PKGINFO ! -name .MTREE -printf '%f\n' | sort)
    (cd "$newer" && LANG=C bsdtar -czf .MTREE --format=mtree \
        --options='!all,use-set,type,uid,gid,mode,time,size,sha256,link' .PKGINFO "${members[@]}")
    (cd "$newer" && bsdtar --zstd -cf "$drive/$tag/sherlockos-installer-$version-x86_64.pkg.tar.zst" .PKGINFO .MTREE "${members[@]}")
    printf 'upgrade: the drive holds the installer %s, one release newer than the key'"'"'s\n' "$version"
fi
sign_repo "$drive/$tag" >/dev/null
printf 'format=1\nserial=%s\ntag=%s\ncommit=%s\narch_snapshot=%s\ninstaller_key=%s\n' "$(date -u +%Y%m%d%H%M%S)" "$tag" \
    "$(git -c safe.directory="$repo" -C "$repo" rev-parse HEAD)" "$(grep -v '^#' "$repo/distro/arch/snapshot" | head -n 1)" \
    "$(grep -v '^#' "$repo/distro/image/installer-key" | head -n 1)" |
    gpg --batch --yes --clearsign --local-user "$KEY_ID!" --output "$drive/repo-current/sherlockos-index.asc"
# For pacman-key (armored, and the primary key to sign locally) and for gpgv (a keyring).
cp "$KEY_PUBLIC" "$drive/test.asc"
printf '%s\n' "$KEY_PRIMARY" >"$drive/test.fpr"
gpg --batch --export "$KEY_PRIMARY" >"$drive/test.gpg"
# The boot marker of this run: it belongs to no package, and the system of the last preview keeps
# its own, whose checks may be those of before (guest-upgrade.sh).
install -m 755 "$repo/distro/image/profile/airootfs/usr/local/bin/sherlockos-boot-marker" "$drive/"

# Arch's packages that pacstrap of the disk's list takes, at the snapshot's date, beside the
# databases of that date: the bench's installations read nothing from the Internet. Downloaded
# into the shared package cache, which the disk's build fills already.
date="$(grep -v '^#' "$repo/distro/arch/snapshot" | head -n 1)"
db="$work/db"
conf="$work/pacman.conf"
install -d "$db"
printf '[options]\nArchitecture = auto\n%s\nSigLevel = Never\n\n[sherlockos]\nServer = file://%s\n\n' \
    "$SHERLOCKOS_XFER" "$drive/$tag" >"$conf"
printf '[core]\nInclude = /etc/pacman.d/mirrorlist\n\n[extra]\nInclude = /etc/pacman.d/mirrorlist\n' >>"$conf"
mapfile -t list < <(grep -v '^#' "$repo/distro/disk/packages.x86_64" | grep -v '^$')
pacman --config "$conf" --dbpath "$db" -Sy >/dev/null
pacman --config "$conf" --dbpath "$db" -Sw --noconfirm "${list[@]}" >/dev/null
count=0
while read -r repository file; do
    [[ "$repository" != sherlockos ]] || continue
    folder="$drive/arch/$date/$repository/os/x86_64"
    install -d "$folder"
    cp "/var/cache/pacman/pkg/$file" "$folder/"
    # Each package's signature beside it: the key's pacstrap checks them (SigLevel Required), and
    # Arch's databases no longer carry them, so pacman reads the .sig files. -Sw with SigLevel
    # Never leaves some out of the cache: those are taken from the archive at the same date.
    if [[ -f "/var/cache/pacman/pkg/$file.sig" ]]; then
        cp "/var/cache/pacman/pkg/$file.sig" "$folder/"
    else
        curl -fsSL --retry 5 --retry-all-errors -o "$folder/$file.sig" \
            "https://archive.archlinux.org/repos/$date/$repository/os/x86_64/$file.sig"
    fi
    count=$((count + 1))
done < <(pacman --config "$conf" --dbpath "$db" -Sp --noconfirm --print-format '%r %f' "${list[@]}")
for repository in core extra; do
    install -D -m 644 "$db/sync/$repository.db" "$drive/arch/$date/$repository/os/x86_64/$repository.db"
done
printf "upgrade: %s of Arch's packages of %s on the drive\n" "$count" "$date"

rm -f "$output/drive.img"
truncate -s "$(($(du -sm "$drive" | cut -f 1) * 5 / 4 + 64))M" "$output/drive.img"
mkfs.ext4 -q -L sherlockos-test -d "$drive" "$output/drive.img"
printf 'upgrade: the drive holds %s, behind an index of a throwaway key\n' "$tag"
