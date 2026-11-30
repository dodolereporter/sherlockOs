#!/usr/bin/env bash
# The drivers the installer adds on a machine that needs them, without a network (lot S-23b,
# docs/installer.md): for each package `sherlockos-hardware-packages --all` may name, the files
# pacman needs to install it on the system just built (it and what that system lacks of its
# dependencies), listed in FOLDER/<package>.list, the files and their signatures in FOLDER. The
# install key carries FOLDER beside the system's image. Called by distro/disk/build.sh, in the
# Arch container:
#
#   drivers.sh CONF ROOT FOLDER     CONF: pacman's configuration of the build; ROOT: the system
set -euo pipefail

conf="$1"
root="$2"
folder="$3"
pacman=(pacman --config "$conf" --root "$root" --dbpath "$root/var/lib/pacman" --logfile /dev/null
    --noconfirm)

rm -rf "$folder"
install -d "$folder"
mapfile -t packages < <(sh "$root/usr/bin/sherlockos-hardware-packages" --all)
[[ ${#packages[@]} -gt 0 ]] || { printf 'drivers: no package named\n' >&2; exit 1; }
for package in "${packages[@]}"; do
    "${pacman[@]}" -Sp --print-format '%f' "$package" >"$folder/$package.list"
    grep -q "^$package-[^/]*\.pkg\.tar\.[a-z]*$" "$folder/$package.list" ||
        { printf 'drivers: %s is not in its own list\n' "$package" >&2; exit 1; }
done

# The pacman cache of the build has most of them already (the key installs the same packages).
sort -u "$folder"/*.list | while IFS= read -r file; do
    for found in "/var/cache/pacman/pkg/$file" "/var/cache/pacman/pkg/$file.sig"; do
        [[ ! -f "$found" ]] || cp "$found" "$folder/"
    done
done
"${pacman[@]}" -Sw --cachedir "$folder" "${packages[@]}"
sort -u "$folder"/*.list | while IFS= read -r file; do
    [[ -f "$folder/$file" ]] || { printf 'drivers: %s was not downloaded\n' "$file" >&2; exit 1; }
done
printf 'drivers: %s, %s\n' "${packages[*]}" "$(du -sh "$folder" | cut -f1)"
