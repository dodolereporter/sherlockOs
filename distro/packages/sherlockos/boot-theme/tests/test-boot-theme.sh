#!/usr/bin/env bash
# Tests sherlockos-boot-theme's language (lot S-31d, docs/boot-theme.md), on any machine with
# bash and the coreutils: settings.cfg says the system's language, English by default, French
# when /etc/locale.conf says so; the theme's English and French texts. `just test-update`, and the
# `scripts` job of the CI.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=distro/packages/tests/fake-repo.sh
. "$here/../../../tests/fake-repo.sh"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# A system with a rendered theme, and an EFI partition with GRUB's environment block.
root="$work/root"
install -d "$root/usr/share/sherlockos/boot-theme/1x" "$root/etc" "$work/grub"
printf '# theme\n' >"$root/usr/share/sherlockos/boot-theme/1x/theme.txt"
printf 'stand-in for grubenv\n' >"$work/grub/grubenv"
language() {
    if [[ -n "$1" ]]; then
        printf 'LANG=%s\n' "$1" >"$root/etc/locale.conf"
    else
        rm -f "$root/etc/locale.conf"
    fi
    "$here/../sherlockos-boot-theme" --root "$root" --grub-dir "$work/grub" --scale 1 >/dev/null
    sed -n 's/^set sherlockos_lang=//p' "$work/grub/sherlockos/settings.cfg"
}
check "no locale.conf: English" test "$(language '')" == en
check "en_US.UTF-8: English" test "$(language en_US.UTF-8)" == en
check "fr_FR.UTF-8: French" test "$(language fr_FR.UTF-8)" == fr
check "\"fr_BE.UTF-8\" quoted: French" test "$(language '"fr_BE.UTF-8"')" == fr
check "de_DE.UTF-8, not translated: English" test "$(language de_DE.UTF-8)" == en

# The theme's texts: theme.txt in English, theme.fr.txt the same with the French ones.
# shellcheck source=/dev/null
source <(sed -n '/^texts_en=(/,/^}/p' "$here/../render.sh")
install -d "$work/theme"
# shellcheck disable=SC2154 # texts_en and texts_fr come from render.sh.
printf '    text = "%s"\n' "${texts_en[@]}" >"$work/theme/theme.txt"
translate "$work/theme"
# shellcheck disable=SC2154
check "as many texts in both languages" test "${#texts_en[@]}" == "${#texts_fr[@]}"
for i in "${!texts_fr[@]}"; do
    check "French text $i" grep -qF "text = \"${texts_fr[i]}\"" "$work/theme/theme.fr.txt"
done
check "no English left in theme.fr.txt" test "$(grep -cF -f <(printf '%s\n' "${texts_en[@]}") "$work/theme/theme.fr.txt")" == 0

# The screen's mode (lot Q-162): the native mode of the internal panel first, whatever the other
# screens, then auto; auto where there is no screen to read; --gfxmode wins.
drm="$work/drm"
display() {
    install -d "$drm/$1"
    printf '%s\n' "$2" >"$drm/$1/status"
    printf '%s\n' "${@:3}" >"$drm/$1/modes"
}
display card1-HDMI-A-1 connected 3840x2160 1920x1080
display card0-eDP-1 connected 1920x1080 1280x720
display card0-DP-1 disconnected 2560x1440
mode() {
    SHERLOCKOS_DRM_DIR="$drm" "$here/../sherlockos-boot-theme" --root "$root" --grub-dir "$work/grub" "$@" >/dev/null
    sed -n 's/^set gfxmode=//p' "$work/grub/sherlockos/settings.cfg"
}
scale() { sed -n 's/^set sherlockos_scale=//p' "$work/grub/sherlockos/settings.cfg"; }
check "the internal panel's mode, then auto" test "$(mode)" == 1920x1080,auto
check "a panel of 1080 lines: scale 1" test "$(scale)" == 1
display card0-eDP-1 connected 2560x1600 1920x1200
check "a panel of 2560 by 1600" test "$(mode)" == 2560x1600,auto
check "a panel of 1600 lines: scale 2" test "$(scale)" == 2
check "--gfxmode wins" test "$(mode --gfxmode 1024x768)" == 1024x768
rm -r "$drm/card0-eDP-1"
check "no internal panel: the first screen connected" test "$(mode)" == 3840x2160,auto
rm -r "$drm"
install -d "$drm"
check "no screen: auto" test "$(mode)" == auto
checks_end
