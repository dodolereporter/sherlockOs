#!/usr/bin/env bash
# Prepares the drive of the upgrade test (docs/updates.md) and of the installations from the
# network (ADR 0055, docs/installer.md): the repository of this run, distro/output/repo, signed
# again by a throwaway key and published as a dated release behind an index signed by that key,
# laid out as GitHub serves them; Arch's packages of the disk's list at the date of
# distro/arch/snapshot, laid out as the archive serves them; and that key, which the system under
# test trusts for the test only. Runs in the Arch container (`just test-mirror`), as root.
#
#   prepare.sh [PREVIOUS_ISO]
#
# Writes distro/tests/output/upgrade/drive.img: ext4, labelled sherlockos-test, made from a
# folder (nothing is mounted). With the network install key of the last preview, whose folder
# holds `packages` (previous.sh: the release of sherlock-kernel/packages it was published with and
# Arch's date), also previous-drive.img beside it: that release, downloaded and laid out the same
# way, with Arch's packages of its date, from which the upgrade test installs the preview (lot
# S-24c). PREVIOUS_ISO is a path inside the repository.
#
# Environment variable, for the tests: PREPARE_RELEASES_URL, where the releases of
# sherlock-kernel/packages are downloaded from (https://github.com/sherlock-kernel/packages/releases/download).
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
install -d "$output"
# For pacman-key (armored, and the primary key to sign locally) and for gpgv (a keyring): the same
# key behind both drives.
public="$work/public"
install -d "$public"
cp "$KEY_PUBLIC" "$public/test.asc"
printf '%s\n' "$KEY_PRIMARY" >"$public/test.fpr"
gpg --batch --export "$KEY_PRIMARY" >"$public/test.gpg"

# make_drive PACKAGES DATE GENERATION IMAGE [CACHE]: the drive IMAGE, with the repository of the
# folder PACKAGES, Arch's packages of the disk's list at DATE, and an index that asks for keys of
# GENERATION at least. Arch's packages are downloaded into CACHE, the shared package cache by
# default, which the disk's build fills already for this run's date.
make_drive() {
    local packages="$1" date="$2" generation="$3" image="$4" cache="${5:-/var/cache/pacman/pkg}"
    local drive="$work/drive" installer newer version members list_file list repository file folder count db conf
    rm -rf "$drive"
    install -d "$drive/$tag" "$drive/repo-current" "$cache"
    cp "$packages"/*.pkg.tar.zst "$drive/$tag/"
    # The key's installer, one release newer: the bench checks that the key brings itself up to
    # date from the repository before it installs (ADR 0055). The same files, a mark beside them.
    installer=("$drive/$tag"/sherlockos-installer-[0-9]*.pkg.tar.zst)
    # The disk's list the engine reads from that installer, the repository's own when it has none.
    list_file="$repo/distro/disk/packages.x86_64"
    if [[ -f "${installer[0]}" ]]; then
        newer="$work/newer"
        rm -rf "$newer"
        install -d "$newer"
        bsdtar -xpf "${installer[0]}" -C "$newer"
        [[ ! -f "$newer/usr/share/sherlockos/install-recipe/packages.x86_64" ]] ||
            list_file="$newer/usr/share/sherlockos/install-recipe/packages.x86_64"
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
        "$(git -c safe.directory="$repo" -C "$repo" rev-parse HEAD)" "$date" "$generation" |
        gpg --batch --yes --clearsign --local-user "$KEY_ID!" --output "$drive/repo-current/sherlockos-index.asc"
    cp "$public"/test.* "$drive/"
    # The boot marker of this run: it belongs to no package, and the system of the last preview
    # keeps its own, whose checks may be those of before (guest-upgrade.sh).
    install -m 755 "$repo/distro/image/profile/airootfs/usr/local/bin/sherlockos-boot-marker" "$drive/"

    # Arch's packages that pacstrap of the disk's list takes, at that date, beside the databases
    # of that date: the bench's installations read nothing from the Internet. This run's date
    # through the container's mirrors, another one from the archive.
    db="$work/db"
    conf="$work/pacman.conf"
    rm -rf "$db"
    install -d "$db"
    printf '[options]\nArchitecture = auto\n%s\nSigLevel = Never\n\n[sherlockos]\nServer = file://%s\n\n' \
        "$SHERLOCKOS_XFER" "$drive/$tag" >"$conf"
    for repository in core extra; do
        if [[ "$date" == "$snapshot" ]]; then
            printf '[%s]\nInclude = /etc/pacman.d/mirrorlist\n\n' "$repository"
        else
            # shellcheck disable=SC2016 # pacman's own $repo and $arch.
            printf '[%s]\nServer = https://archive.archlinux.org/repos/%s/$repo/os/$arch\n\n' "$repository" "$date"
        fi
    done >>"$conf"
    mapfile -t list < <(grep -v '^#' "$list_file" | grep -v '^$')
    pacman --config "$conf" --dbpath "$db" -Sy >/dev/null
    pacman --config "$conf" --dbpath "$db" --cachedir "$cache" -Sw --noconfirm "${list[@]}" >/dev/null
    count=0
    while read -r repository file; do
        [[ "$repository" != sherlockos ]] || continue
        folder="$drive/arch/$date/$repository/os/x86_64"
        install -d "$folder"
        cp "$cache/$file" "$folder/"
        # Each package's signature beside it: the key's pacstrap checks them (SigLevel Required),
        # and Arch's databases no longer carry them, so pacman reads the .sig files. -Sw with
        # SigLevel Never leaves some out of the cache: those are taken from the archive at the
        # same date.
        if [[ -f "$cache/$file.sig" ]]; then
            cp "$cache/$file.sig" "$folder/"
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

    rm -f "$image"
    truncate -s "$(($(du -sm "$drive" | cut -f 1) * 5 / 4 + 64))M" "$image"
    mkfs.ext4 -q -L sherlockos-test -d "$drive" "$image"
    rm -rf "$drive"
    printf 'upgrade: %s holds %s, behind an index of a throwaway key\n' "${image##*/}" "$tag"
}

snapshot="$(grep -v '^#' "$repo/distro/arch/snapshot" | head -n 1)"
make_drive "$packages" "$snapshot" "$(grep -v '^#' "$repo/distro/image/installer-key" | head -n 1)" "$output/drive.img"

# The last preview's network key: the release of the packages it was published with, as an
# installed system downloads it, signed again by the throwaway key; Arch's packages of its date in
# a cache of their own, thrown away. Generation 1: the key's own release runs on it.
rm -f "$output/previous-drive.img"
previous="${1:-}"
[[ -n "$previous" && -f "$repo/${previous%/*}/packages" ]] || exit 0
read_previous() {
    sed -n "s/^$1=//p" "$repo/${previous%/*}/packages" | head -n 1
}
previous_tag="$(read_previous tag)"
previous_date="$(read_previous arch_snapshot)"
[[ "$previous_tag" =~ ^repo-[0-9]{4}\.[0-9]{2}\.[0-9]{2}-[0-9]+$ && "$previous_date" =~ ^20[0-9]{2}/[01][0-9]/[0-3][0-9]$ ]] ||
    { printf 'upgrade: %s/packages names no release and date\n' "${previous%/*}" >&2; exit 1; }
releases="${PREPARE_RELEASES_URL:-https://github.com/sherlock-kernel/packages/releases/download}"
download="$work/previous"
install -d "$download"
curl -fsSL --retry 5 --retry-all-errors -o "$download/sherlockos.db" "$releases/$previous_tag/sherlockos.db"
install -d "$work/previous-db"
bsdtar -xf "$download/sherlockos.db" -C "$work/previous-db"
mapfile -t files < <(cat "$work/previous-db"/*/desc | awk 'name { print; name = 0 } /^%FILENAME%$/ { name = 1 }')
[[ ${#files[@]} -gt 0 ]] || { printf 'upgrade: the database of %s lists no package\n' "$previous_tag" >&2; exit 1; }
for file in "${files[@]}"; do
    curl -fsSL --retry 5 --retry-all-errors -o "$download/$file" "$releases/$previous_tag/$file"
done
rm "$download/sherlockos.db"
printf 'upgrade: %s packages of %s, the last preview'"'"'s, Arch of %s\n' "${#files[@]}" "$previous_tag" "$previous_date"
make_drive "$download" "$previous_date" 1 "$output/previous-drive.img" "$work/cache"
