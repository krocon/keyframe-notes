#!/bin/sh
# The app icon of Keyframe Notes, drawn with ImageMagick (`magick`): a stack of slides above a
# timeline with keyframes. Writes a 1024 × 1024 PNG; `pnpm tauri icon` makes every size from it.
#   sh src-tauri/icons/source/make-icon.sh src-tauri/icons/source/app-icon.png
set -eu
out=${1:?usage: make-icon.sh <out.png>}
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
# the shape of a macOS icon: a rounded square of 824 px with a margin around it
magick -size 1024x1024 xc:none -fill white \
  -draw 'roundrectangle 100,100 924,924 186,186' "$tmp/mask.png"
magick -size 1024x1024 -define gradient:angle=135 gradient:'#2f6fde-#7a3bd1' "$tmp/bg.png"
magick "$tmp/bg.png" "$tmp/mask.png" -alpha off -compose CopyOpacity -composite "$tmp/base.png"
magick "$tmp/base.png" \
  -fill 'rgba(255,255,255,0.28)' -draw 'roundrectangle 336,236 796,506 30,30' \
  -fill 'rgba(255,255,255,0.55)' -draw 'roundrectangle 284,276 744,546 30,30' \
  -fill white -draw 'roundrectangle 228,318 692,592 30,30' \
  -fill '#2f6fde' -draw 'roundrectangle 268,362 520,398 18,18' \
  -fill 'rgba(47,111,222,0.30)' -draw 'roundrectangle 268,430 652,456 13,13' \
  -fill 'rgba(47,111,222,0.30)' -draw 'roundrectangle 268,480 612,506 13,13' \
  -fill 'rgba(47,111,222,0.30)' -draw 'roundrectangle 268,530 560,556 13,13' \
  -stroke 'rgba(255,255,255,0.65)' -strokewidth 16 -fill none \
  -draw 'stroke-linecap round line 228,744 796,744' \
  -stroke none -fill '#ffd34d' \
  -draw 'polygon 300,706 338,744 300,782 262,744' \
  -draw 'polygon 512,690 566,744 512,798 458,744' \
  -draw 'polygon 724,706 762,744 724,782 686,744' \
  -depth 8 "$out"
