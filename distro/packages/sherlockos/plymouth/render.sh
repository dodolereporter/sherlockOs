#!/usr/bin/env bash
# Renders the pictures of SherlockOS's splash (lot S-20) at 1x and 2x: the disc and its ring, the
# logo, the dot, the bar, the password's field, and the texts through Pango with Inter (the splash
# draws no text itself, so that no font has to be in the initramfs). Run by the recipe's build(),
# from the root of the sources. Sizes of the boards of the boot screen and of the login screen.
# docs/splash.md.
#
#   render.sh <output folder>
set -euo pipefail
shopt -s inherit_errexit

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
out="${1:?usage: render.sh <output folder>}"
logo=desktop/sherlock-ui/logo/logo-transparent.svg
[[ -f "$logo" ]] || { printf 'render: run from the root of the sources\n' >&2; exit 1; }
for tool in rsvg-convert pango-view; do
    command -v "$tool" >/dev/null || { printf 'render: %s not found\n' "$tool" >&2; exit 1; }
done
rm -rf "$out"
install -d "$out"
install -m 644 "$here/sherlockos.plymouth" "$here/sherlockos.script" "$out/"

# An SVG drawing as PNG, at its own size or at the given width and height.
png() {
    rsvg-convert --format png --output "$1" "${@:2}" /dev/stdin
}

# A rounded rectangle of w by h, radius r, filled, with an optional line inside its edge.
rounded() {
    local w="$1" h="$2" r="$3" fill="$4" line="${5:-none}" s="$6"
    printf '<svg xmlns="http://www.w3.org/2000/svg" width="%s" height="%s">' "$w" "$h"
    printf '<rect x="%s" y="%s" width="%s" height="%s" rx="%s" fill="%s" stroke="%s" stroke-width="%s"/></svg>' \
        "$((s / 2)).$((s % 2 * 5))" "$((s / 2)).$((s % 2 * 5))" "$((w - s))" "$((h - s))" "$r" "$fill" "$line" "$s"
}

# A line of text on a transparent background.
text() {
    local file="$1" size="$2" color="$3" words="$4"
    pango-view --no-display --background=transparent --foreground="$color" --margin=0 \
        --dpi=96 --font="Inter ${size}px" --text="$words" --output="$file"
}

# The discs of the system screens' background, at one size: the splash scales them.
printf '<svg xmlns="http://www.w3.org/2000/svg" width="1100" height="1100"><circle cx="550" cy="550" r="550" fill="#0F2038"/></svg>' |
    png "$out/disc-low.png"
printf '<svg xmlns="http://www.w3.org/2000/svg" width="960" height="960"><circle cx="480" cy="480" r="480" fill="#11263E"/></svg>' |
    png "$out/disc-high.png"

for s in 1 2; do
    # The disc of 340 and its ring of 388, 2 px, in the accent's green at 40 %.
    {
        printf '<svg xmlns="http://www.w3.org/2000/svg" width="%s" height="%s" viewBox="0 0 390 390">' $((390 * s)) $((390 * s))
        printf '<circle cx="195" cy="195" r="170" fill="#16314F"/>'
        printf '<circle cx="195" cy="195" r="193" fill="none" stroke="rgba(133,197,149,0.40)" stroke-width="2"/></svg>'
    } | png "$out/halo-${s}x.png"
    rsvg-convert --width $((170 * s)) --height $((170 * s)) --format png --output "$out/logo-${s}x.png" "$logo"
    printf '<svg xmlns="http://www.w3.org/2000/svg" width="%s" height="%s" viewBox="0 0 14 14"><circle cx="7" cy="7" r="6" fill="#F4EBE3"/></svg>' \
        $((14 * s)) $((14 * s)) | png "$out/dot-${s}x.png"
    # The bar of 220 by 5 and its green part, 38 % of it.
    rounded $((220 * s)) $((5 * s)) "$((5 * s / 2)).$((5 * s % 2 * 5))" "rgba(255,255,255,0.12)" none 0 |
        png "$out/track-${s}x.png"
    rounded $((84 * s)) $((5 * s)) "$((5 * s / 2)).$((5 * s % 2 * 5))" "#85C595" none 0 |
        png "$out/segment-${s}x.png"
    # The login screen's field: 340 by 50, radius 14, its line at 22 %, a cream dot per character.
    rounded $((340 * s)) $((50 * s)) $((14 * s)) "rgba(16,26,44,0.80)" "rgba(255,255,255,0.22)" "$s" |
        png "$out/field-${s}x.png"
    printf '<svg xmlns="http://www.w3.org/2000/svg" width="%s" height="%s" viewBox="0 0 8 8"><circle cx="4" cy="4" r="4" fill="#F4EBE3"/></svg>' \
        $((8 * s)) $((8 * s)) | png "$out/bullet-${s}x.png"
    # check-language: allow-next-line
    text "$out/hint-${s}x.png" $((13 * s)) "#C5CEDB" "Échap pour voir le détail du démarrage"
    # check-language: allow-next-line
    text "$out/password-${s}x.png" $((25 * s / 2)) "#C5CEDB" "Mot de passe du disque"
done
printf 'render: splash written in %s\n' "$out"
