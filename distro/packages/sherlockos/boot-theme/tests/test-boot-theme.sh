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
checks_end
