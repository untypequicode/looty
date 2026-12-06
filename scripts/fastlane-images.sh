#!/usr/bin/env bash
# Régénère les images Fastlane (icône 512x512, image de présentation 1024x500, captures téléphone) à partir de
# desktop/src-tauri/icons/icon.png et des captures du site (site/web/public/shots/phone-*-light-<langue>.webp).
# Les PNG sont versionnés ; relancer ce script seulement si les captures ou l'icône changent. Nécessite ffmpeg et rsvg-convert (librsvg).
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
shots="$root/site/web/public/shots"
# Astérisque seul (sans tuile) pour l'image de présentation : il se pose directement sur l'aplat indigo.
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
{
  echo '<svg xmlns="http://www.w3.org/2000/svg" viewBox="76 82 360 360">'
  for a in 0 72 144 216 288; do
    c='#FFFFFF'; [ "$a" = 0 ] && c='#C9CCFF'
    echo "<path d=\"M256 262V126\" stroke=\"$c\" stroke-width=\"58\" stroke-linecap=\"round\" fill=\"none\" transform=\"rotate($a 256 262)\"/>"
  done
  echo '</svg>'
} > "$tmp/mark.svg"
rsvg-convert -w 200 -h 200 "$tmp/mark.svg" -o "$tmp/mark.png"
for pair in en:en-US fr:fr-FR; do
  l="${pair%%:*}"; loc="${pair##*:}"
  dir="$root/fastlane/metadata/android/$loc/images"
  rm -rf "$dir"; mkdir -p "$dir/phoneScreenshots"
  ffmpeg -v error -y -i "$root/desktop/src-tauri/icons/icon.png" -vf scale=512:512 "$dir/icon.png"
  n=1
  for s in home tasks board doc; do
    ffmpeg -v error -y -i "$shots/phone-$s-light-$l.webp" -vf scale=540:1200 "$dir/phoneScreenshots/$n.png"
    n=$((n + 1))
  done
  ffmpeg -v error -y -f lavfi -i "color=c=0x4B4FE3:s=1024x500" -i "$tmp/mark.png" \
    -i "$shots/phone-home-light-$l.webp" -i "$shots/phone-board-light-$l.webp" -filter_complex \
    "[2]scale=-1:420[a];[3]scale=-1:420[b];[0][1]overlay=100:150[x];[x][a]overlay=420:40[y];[y][b]overlay=720:80" \
    -frames:v 1 "$dir/featureGraphic.png"
done
