#!/usr/bin/env bash
# Renders SherlockOS's GRUB theme (lot S-19) at scales 1 and 2: the fonts (Inter and JetBrains
# Mono, through grub-mkfont), the background, the logo, the boxes of the entries and of the
# countdown, the entries' icons, and theme-1x.txt and theme-2x.txt. Run by the recipe's build(),
# from the root of the sources. docs/boot-theme.md.
#
#   render.sh <output folder>
#
# The sizes are those of the board docs/design/planches/MenuBoot.dc.html at 1440 by 900, doubled
# at scale 2. The icons come from boot-theme/icons/<name>.png when the file is there; otherwise a
# stand-in is drawn from the logo, under the same name.
set -euo pipefail
shopt -s inherit_errexit

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
logo="desktop/sherlock-ui/logo/logo.svg"
out="${1:?usage: render.sh <output folder>}"
[[ -f "$logo" ]] || { printf 'render: run from the root of the sources\n' >&2; exit 1; }
for tool in rsvg-convert grub-mkfont fc-match od dd; do
    command -v "$tool" >/dev/null || { printf 'render: %s not found\n' "$tool" >&2; exit 1; }
done
rm -rf "$out"
install -d "$out/icons"

# Latin letters with their accents, punctuation, arrows, and the box drawing of GRUB's console.
ranges="0x20-0x7E,0xA0-0x17F,0x2010-0x2027,0x2190-0x2193,0x2500-0x257F"

# The font of fontconfig's pattern as file:index, the form grub-mkfont takes.
font_file() {
    fc-match -f '%{file}:%{index}' "$1"
}

# Writes a GRUB font and prints the name GRUB knows it by: the NAME section of the PF2 file,
# after FILE and PFF2: at byte 12 its tag, at 16 its length, at 20 the name and a zero.
make_font() {
    local pattern="$1" size="$2" file="$3" source index length
    source="$(font_file "$pattern")"
    index="${source##*:}"
    grub-mkfont --size "$size" --index "$index" --range "$ranges" --output "$file" "${source%:*}" >&2
    [[ "$(dd if="$file" bs=1 skip=12 count=4 status=none)" == NAME ]] || {
        printf 'render: no NAME section in %s\n' "$file" >&2
        return 1
    }
    length=$(od -An -tu1 -j16 -N4 "$file" | awk '{ print $1 * 16777216 + $2 * 65536 + $3 * 256 + $4 }')
    dd if="$file" bs=1 skip=20 count=$((length - 1)) status=none
}

# An SVG drawing as PNG, at its own size.
png() {
    rsvg-convert --format png --output "$1" /dev/stdin
}

# The nine pieces of a box GRUB stretches (<name>_nw.png … <name>_se.png): a rounded rectangle of
# radius r, with sides of w (left and right) and h (top and bottom) pixels, filled with $fill and
# drawn with a line of $line, $s pixels wide, inside its edge.
box() {
    local name="$1" w="$2" h="$3" r="$4" fill="$5" line="$6"
    local width=$((2 * w + 1)) height=$((2 * h + 1)) part x y pw ph
    local inset; inset="$((s / 2)).$((s % 2 * 5))"
    local shape="<rect x=\"$inset\" y=\"$inset\" width=\"$((width - s))\" height=\"$((height - s))\" rx=\"$r\" fill=\"$fill\" stroke=\"$line\" stroke-width=\"$s\"/>"
    [[ "$line" != none ]] || shape="<rect width=\"$width\" height=\"$height\" rx=\"$r\" fill=\"$fill\"/>"
    # The parts' names, GRUB's (check-language: allow-next-line)
    for part in nw:0:0 n:1:0 ne:2:0 w:0:1 c:1:1 e:2:1 sw:0:2 s:1:2 se:2:2; do
        IFS=: read -r part x y <<<"$part"
        pw=$([[ $x == 1 ]] && echo 1 || echo "$w")
        ph=$([[ $y == 1 ]] && echo 1 || echo "$h")
        x=$((x == 0 ? 0 : x == 1 ? w : w + 1))
        y=$((y == 0 ? 0 : y == 1 ? h : h + 1))
        printf '<svg xmlns="http://www.w3.org/2000/svg" width="%s" height="%s" viewBox="%s %s %s %s">%s</svg>' \
            "$pw" "$ph" "$x" "$y" "$pw" "$ph" "$shape" | png "$out/${name}_$part.png"
    done
}

# The background of the system screens, with the two discs of the board, at twice 1440 by 900:
# GRUB crops it to the screen's shape.
png "$out/background.png" <<'EOF'
<svg xmlns="http://www.w3.org/2000/svg" width="2880" height="1800" viewBox="0 0 1440 900">
  <rect width="1440" height="900" fill="#0A1424"/>
  <circle cx="230" cy="970" r="550" fill="#0F2038"/>
  <circle cx="1380" cy="0" r="480" fill="#11263E"/>
</svg>
EOF

# The entries' icons, from the author's pictures or drawn from the logo in another color.
for icon in boot-sherlockos:#85C595 boot-secours:#F0C48A boot-snapshot:#5BA3D0 \
    boot-other-os:#A9B4C6 boot-firmware:#8FC1E8; do
    name="${icon%%:*}"
    if [[ -f "$here/icons/$name.png" ]]; then
        install -m 644 "$here/icons/$name.png" "$out/icons/$name.png"
    else
        sed "s/#85C595/${icon#*:}/g" "$logo" | rsvg-convert --width 64 --height 64 --format png \
            --output "$out/icons/$name.png" /dev/stdin
    fi
done

for s in 1 2; do
    rsvg-convert --width $((168 * s)) --height $((168 * s)) --format png \
        --output "$out/logo-${s}x.png" desktop/sherlock-ui/logo/logo-transparent.svg
    # An entry: a card of 60 by 700 with a radius of 14, the chosen one in cream, the others
    # outlined. 20 pixels on the sides, where the icon starts; 14 above and below.
    box "item_${s}x" $((20 * s)) $((14 * s)) $((14 * s)) none "rgba(255,255,255,0.10)"
    box "select_${s}x" $((20 * s)) $((14 * s)) $((14 * s)) "#F4EBE3" none
    # The countdown: a bar of 6 pixels, its track and its green part.
    box "bar_${s}x" $((3 * s)) $((3 * s)) $((3 * s)) "rgba(255,255,255,0.12)" none
    box "highlight_${s}x" $((3 * s)) $((3 * s)) $((3 * s)) "#85C595" none

    fonts="$out/fonts-${s}x"
    install -d "$fonts"
    mono="$(make_font 'JetBrains Mono:style=Regular' $((16 * s)) "$fonts/mono.pf2")"
    small="$(make_font 'Inter:style=Regular' $((13 * s)) "$fonts/small.pf2")"
    item="$(make_font 'Inter:style=Medium' $((17 * s)) "$fonts/item.pf2")"
    selected="$(make_font 'Inter:style=SemiBold' $((17 * s)) "$fonts/selected.pf2")"
    title="$(make_font 'Inter:style=SemiBold' $((34 * s)) "$fonts/title.pf2")"

    # The board's column: 700 wide, 240 left of the middle; the logo where Sherlock stands.
    left="50%-$((240 * s))"
    width=$((700 * s))
    cat >"$out/theme-${s}x.txt" <<EOF
# SherlockOS's boot menu at scale $s, written by render.sh (lot S-19). docs/boot-theme.md.
title-text: ""
desktop-color: "#0A1424"
desktop-image: "background.png"
desktop-image-scale-method: "crop"
terminal-font: "$mono"

+ image {
    left = 50%-$((514 * s))
    top = 50%-$((114 * s))
    width = $((168 * s))
    height = $((168 * s))
    file = "logo-${s}x.png"
}

+ label {
    left = $left
    top = 50%-$((280 * s))
    width = $width
    height = $((44 * s))
    # check-language: allow-next-line
    text = "Que veux-tu démarrer ?"
    font = "$title"
    color = "#EEF2F7"
}

+ boot_menu {
    left = $left
    top = 50%-$((220 * s))
    width = $width
    height = $((410 * s))
    item_font = "$item"
    item_color = "#EEF2F7"
    selected_item_font = "$selected"
    selected_item_color = "#14233B"
    item_height = $((32 * s))
    item_padding = 0
    item_spacing = $((38 * s))
    icon_width = $((28 * s))
    icon_height = $((28 * s))
    item_icon_space = $((14 * s))
    item_pixmap_style = "item_${s}x_*.png"
    selected_item_pixmap_style = "select_${s}x_*.png"
    scrollbar = false
}

+ progress_bar {
    id = "__timeout__"
    left = $left
    top = 50%+$((212 * s))
    width = $width
    height = $((6 * s))
    bar_style = "bar_${s}x_*.png"
    highlight_style = "highlight_${s}x_*.png"
    highlight_overlay = true
    text = ""
}

+ label {
    id = "__timeout__"
    left = $left
    top = 50%+$((226 * s))
    width = $width
    height = $((20 * s))
    # check-language: allow-next-line
    text = "Démarrage automatique dans %d s"
    font = "$small"
    color = "#C5CEDB"
    align = "left"
}

+ label {
    left = $left
    top = 50%+$((226 * s))
    width = $width
    height = $((20 * s))
    # check-language: allow-next-line
    text = "Flèches pour choisir, E pour modifier, C pour la ligne de commande"
    font = "$small"
    color = "#C5CEDB"
    align = "right"
}
EOF
done

install -m 644 "$here/theme.cfg" "$here/entries.cfg" "$out/"
printf 'render: GRUB theme written in %s\n' "$out"
