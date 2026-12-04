#!/usr/bin/env bash
# Renders SherlockOS's GRUB theme (lot S-19) at scales 1 and 2: the fonts (Inter and JetBrains
# Mono, through grub-mkfont), the background, the wordmark, the boxes of the entries,
# the entries' icons, and the theme: <output>/1x/theme.txt and <output>/2x/theme.txt,
# each folder with its pictures and fonts, since GRUB reads a theme's icons from its own folder.
# Run by the recipe's build(), from the root of the sources. docs/boot-theme.md.
#
#   render.sh <output folder>
#
# The sizes are those of the board docs/design/planches/MenuBoot.dc.html at 1440 by 900, doubled
# at scale 2. The icons are the author's, already at their size: boot-theme/icons/<scale>/.
set -euo pipefail
shopt -s inherit_errexit

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
logo="assets/logo/sherlockos-wordmark.png"
out="${1:?usage: render.sh <output folder>}"
[[ -f "$logo" ]] || { printf 'render: run from the root of the sources\n' >&2; exit 1; }
for tool in rsvg-convert grub-mkfont fc-match od dd; do
    command -v "$tool" >/dev/null || { printf 'render: %s not found\n' "$tool" >&2; exit 1; }
done
rm -rf "$out"

# Latin letters with their accents, punctuation, arrows, and the box drawing of GRUB's console.
ranges="0x20-0x7E,0xA0-0x17F,0x2010-0x2027,0x2190-0x2193,0x2500-0x257F"

# The font of fontconfig's pattern as file:index, the form grub-mkfont takes.
font_file() {
    fc-match -f '%{file}:%{index}' "$1"
}

# Writes a GRUB font and prints the name GRUB knows it by: the NAME section of the PF2 file,
# after FILE and PFF2: at byte 12 its tag, at 16 its length, at 20 the name and a zero.
make_font() {
    local pattern="$1" size="$2" file="$3" range="${4:-$ranges}" source index length
    source="$(font_file "$pattern")"
    index="${source##*:}"
    grub-mkfont --size "$size" --index "$index" --range "$range" --output "$file" "${source%:*}" >&2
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

# The theme's texts: in English in theme.txt, the default; in French in theme.fr.txt, which
# theme.cfg takes when the system's language is French (lot S-31d).
texts_en=(
    "What do you want to start?"
    "Starting automatically in %d s"
    "Arrows to choose, Enter to start"
    "Edit (E) and command line (C) ask for the administrator's password"
)
texts_fr=(
    # check-language: allow-next-line
    "Que veux-tu démarrer ?"
    # check-language: allow-next-line
    "Démarrage automatique dans %d s"
    # check-language: allow-next-line
    "Flèches pour choisir, Entrée pour démarrer"
    # check-language: allow-next-line
    "Modifier (E) et ligne de commande (C) demandent le mot de passe administrateur"
)

# theme.fr.txt beside the theme.txt of a folder: the same theme, its texts in French.
translate() {
    local text i
    text="$(<"$1/theme.txt")"
    for i in "${!texts_en[@]}"; do
        text="${text//"${texts_en[i]}"/"${texts_fr[i]}"}"
    done
    printf '%s\n' "$text" >"$1/theme.fr.txt"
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
            "$pw" "$ph" "$x" "$y" "$pw" "$ph" "$shape" | png "$dir/${name}_$part.png"
    done
}

# The countdown's bar, a pill of 10 px (at scale 1) whose track (bar_*.png) and fill (hl_*.png)
# have the same shape: the fill overlays the track (highlight_overlay), so that it ends rounded
# at any length. GRUB draws the fill from 8 px wide on, and nothing under.
progress_bar() {
    box bar $((4 * s)) $((4 * s)) $((4 * s)) "rgba(255,255,255,0.14)" none
    box hl $((4 * s)) $((4 * s)) $((4 * s)) "#F4EBE3" none
}

for s in 1 2; do
    dir="$out/${s}x"
    install -d "$dir/icons" "$dir/fonts"
    # The background of the system screens, with the two discs of the board: GRUB crops it to
    # the screen's shape.
    png "$dir/background.png" <<EOF
<svg xmlns="http://www.w3.org/2000/svg" width="$((1440 * s))" height="$((900 * s))" viewBox="0 0 1440 900">
  <rect width="1440" height="900" fill="#0A1424"/>
  <circle cx="230" cy="970" r="550" fill="#0F2038"/>
  <circle cx="1380" cy="0" r="480" fill="#11263E"/>
</svg>
EOF
    install -m 644 "$here/icons/${s}x"/boot-{sherlockos,secours,snapshot,other-os,firmware}.png "$dir/icons/"
    # SherlockOS's wordmark (assets/logo/), reduced at 260 and 520 px from the author's picture.
    install -m 644 "$here/wordmark-${s}x.png" "$dir/wordmark.png"
    # An entry: a card of 60 by 700 with a radius of 14, the chosen one in cream, the others
    # outlined. 20 pixels on the sides, where the icon starts; 14 above and below.
    box item $((20 * s)) $((14 * s)) $((14 * s)) "rgba(255,255,255,0.04)" "rgba(255,255,255,0.12)"
    box select $((20 * s)) $((14 * s)) $((16 * s)) "#F4EBE3" none
    progress_bar

    fonts="$dir/fonts"
    mono="$(make_font 'JetBrains Mono:style=Regular' $((16 * s)) "$fonts/mono.pf2")"
    # The probe: GRUB refuses a graphical terminal of fewer than 40 columns or 12 rows, so this
    # font's 28 px wide and 62 px high characters (doubled at 2x) start it only on a screen of
    # 1120 by 744 or more, where this layout fits (theme.cfg).
    probe="$(make_font 'JetBrains Mono:style=Regular' $((47 * s)) "$fonts/probe.pf2" 0x20-0x7E)"
    printf 'set sherlockos_probe="%s"\nset sherlockos_mono="%s"\n' "$probe" "$mono" >"$fonts/terminal.cfg"
    small="$(make_font 'Inter:style=Regular' $((13 * s)) "$fonts/small.pf2")"
    note="$(make_font 'Inter:style=Regular' $((11 * s)) "$fonts/note.pf2")"
    item="$(make_font 'Inter:style=Medium' $((17 * s)) "$fonts/item.pf2")"
    selected="$(make_font 'Inter:style=SemiBold' $((17 * s)) "$fonts/selected.pf2")"
    title="$(make_font 'Inter:style=SemiBold' $((34 * s)) "$fonts/title.pf2")"

    # The board's column: 700 wide, 240 left of the middle; the wordmark where Sherlock stands.
    left="50%-$((240 * s))"
    width=$((700 * s))
    cat >"$dir/theme.txt" <<EOF
# SherlockOS's boot menu at scale $s, written by render.sh (lot S-19). docs/boot-theme.md.
title-text: ""
desktop-color: "#0A1424"
desktop-image: "background.png"
desktop-image-scale-method: "crop"
terminal-font: "$mono"

+ image {
    left = 50%-$((530 * s))
    top = 50%-$((30 * s))
    width = $((260 * s))
    height = $((60 * s + s / 2))
    file = "wordmark.png"
}

+ label {
    left = $left
    top = 50%-$((280 * s))
    width = $width
    height = $((44 * s))
    text = "${texts_en[0]}"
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
    item_pixmap_style = "item_*.png"
    selected_item_pixmap_style = "select_*.png"
    scrollbar = false
}

+ progress_bar {
    id = "__timeout__"
    left = $left
    top = 50%+$((198 * s))
    width = $width
    height = $((10 * s))
    bar_style = "bar_*.png"
    highlight_style = "hl_*.png"
    highlight_overlay = true
}

+ label {
    id = "__timeout__"
    left = $left
    top = 50%+$((212 * s))
    width = $width
    height = $((20 * s))
    text = "${texts_en[1]}"
    font = "$small"
    color = "#C5CEDB"
    align = "left"
}

+ label {
    left = $left
    top = 50%+$((212 * s))
    width = $width
    height = $((20 * s))
    text = "${texts_en[2]}"
    font = "$small"
    color = "#C5CEDB"
    align = "right"
}

+ label {
    left = $left
    top = 50%+$((234 * s))
    width = $width
    height = $((18 * s))
    # Editing and the console are locked (docs/boot-theme.md, "Security").
    text = "${texts_en[3]}"
    font = "$note"
    color = "#A9B4C6"
    align = "right"
}
EOF
    translate "$dir"
done

# The compact theme, for a screen too small for the others (800 by 600, 1024 by 768): one column
# in proportions of the screen, smaller fonts, no wordmark.
dir="$out/compact"
fonts="$dir/fonts"
install -d "$dir/icons" "$fonts"
cp "$out/1x/background.png" "$out/1x"/{item,select,bar,hl}_*.png "$dir/"
cp "$out/1x/icons/"*.png "$dir/icons/"
mono="$(make_font 'JetBrains Mono:style=Regular' 14 "$fonts/mono.pf2")"
printf 'set sherlockos_probe="%s"\nset sherlockos_mono="%s"\n' "$mono" "$mono" >"$fonts/terminal.cfg"
small="$(make_font 'Inter:style=Regular' 12 "$fonts/small.pf2")"
note="$(make_font 'Inter:style=Regular' 11 "$fonts/note.pf2")"
item="$(make_font 'Inter:style=Medium' 15 "$fonts/item.pf2")"
selected="$(make_font 'Inter:style=SemiBold' 15 "$fonts/selected.pf2")"
title="$(make_font 'Inter:style=SemiBold' 24 "$fonts/title.pf2")"
cat >"$dir/theme.txt" <<EOF
# SherlockOS's boot menu on a small screen, written by render.sh (lot S-19). docs/boot-theme.md.
title-text: ""
desktop-color: "#0A1424"
desktop-image: "background.png"
desktop-image-scale-method: "crop"
terminal-font: "$mono"

+ label {
    left = 8%
    top = 6%
    width = 84%
    height = 32
    text = "${texts_en[0]}"
    font = "$title"
    color = "#EEF2F7"
}

+ boot_menu {
    left = 8%
    top = 15%
    width = 84%
    height = 68%
    item_font = "$item"
    item_color = "#EEF2F7"
    selected_item_font = "$selected"
    selected_item_color = "#14233B"
    item_height = 20
    item_padding = 0
    item_spacing = 34
    icon_width = 20
    icon_height = 20
    item_icon_space = 12
    item_pixmap_style = "item_*.png"
    selected_item_pixmap_style = "select_*.png"
    scrollbar = false
}

+ progress_bar {
    id = "__timeout__"
    left = 8%
    top = 83.5%
    width = 84%
    height = 10
    bar_style = "bar_*.png"
    highlight_style = "hl_*.png"
    highlight_overlay = true
}

+ label {
    id = "__timeout__"
    left = 8%
    top = 86%
    width = 84%
    height = 18
    text = "${texts_en[1]}"
    font = "$small"
    color = "#C5CEDB"
    align = "left"
}

+ label {
    left = 8%
    top = 90%
    width = 84%
    height = 18
    text = "${texts_en[2]}"
    font = "$small"
    color = "#C5CEDB"
    align = "left"
}

+ label {
    left = 8%
    top = 94%
    width = 84%
    height = 16
    text = "${texts_en[3]}"
    font = "$note"
    color = "#A9B4C6"
    align = "left"
}
EOF
translate "$dir"

install -m 644 "$here/theme.cfg" "$here/entries.cfg" "$out/"
printf 'render: GRUB theme written in %s\n' "$out"
