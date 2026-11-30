#!/usr/bin/env bash
# Renders the pictures of SherlockOS's splash (lot S-20), a theme of plymouth's two-step plugin
# (sherlockos.plymouth): the bar's frames (a throbber, played over 2 s), the password's field, its
# dots and its lock. SherlockOS's logo (watermark.png) is the author's, already at its size. Run by
# the recipe's build(), from the root of the sources. docs/splash.md.
#
#   render.sh <output folder>
#
# The firmware's logo, the logo below it and the bar are placed by sherlockos.plymouth; the bar
# goes back and forth as on the boot screen's board (a part of 84 px crossing a track of 220 by 5,
# easing in and out); the field is the login screen's.
set -euo pipefail
shopt -s inherit_errexit

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
out="${1:?usage: render.sh <output folder>}"
command -v rsvg-convert >/dev/null || { printf 'render: rsvg-convert not found\n' >&2; exit 1; }
rm -rf "$out"
install -d "$out"
install -m 644 "$here/sherlockos.plymouth" "$here/watermark.png" "$out/"

png() {
    rsvg-convert --format png --output "$1" /dev/stdin
}

# The bar: 60 frames, the green part clipped to the track.
frames=60
for ((i = 0; i < frames; i++)); do
    left=$(awk -v t="$i" -v n="$frames" 'BEGIN { e = (1 - cos(3.14159265 * t / n)) / 2; printf "%.2f", e * 304 - 84 }')
    printf '<svg xmlns="http://www.w3.org/2000/svg" width="220" height="5">
  <clipPath id="track"><rect width="220" height="5" rx="2.5"/></clipPath>
  <rect width="220" height="5" rx="2.5" fill="#FFFFFF" fill-opacity="0.12"/>
  <rect x="%s" width="84" height="5" rx="2.5" fill="#85C595" clip-path="url(#track)"/>
</svg>' "$left" | png "$out/$(printf 'throbber-%04d.png' $((i + 1)))"
done

# The login screen's field, 340 by 50, radius 14, its line at 22 %; a cream dot per character;
# the lock beside it, a line icon of the identity.
png "$out/entry.png" <<'SVG'
<svg xmlns="http://www.w3.org/2000/svg" width="340" height="50">
  <rect x="0.5" y="0.5" width="339" height="49" rx="14" fill="#101A2C" fill-opacity="0.8" stroke="#FFFFFF" stroke-opacity="0.22"/>
</svg>
SVG
png "$out/bullet.png" <<'SVG'
<svg xmlns="http://www.w3.org/2000/svg" width="14" height="8"><circle cx="7" cy="4" r="4" fill="#F4EBE3"/></svg>
SVG
png "$out/lock.png" <<'SVG'
<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40" viewBox="0 0 24 24">
  <g fill="none" stroke="#F4EBE3" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
    <rect x="5" y="11" width="14" height="9" rx="2"/>
    <path d="M8 11V8a4 4 0 0 1 8 0v3"/>
  </g>
</svg>
SVG
printf 'render: splash written in %s\n' "$out"
