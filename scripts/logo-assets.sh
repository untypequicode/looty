#!/usr/bin/env bash
# Régénère tous les PNG et favicons de la marque Looty (astérisque de cinq traits sur tuile indigo) à partir d'un
# seul dessin. La marque ne change jamais avec le thème. Nécessite librsvg et imagemagick :
#   nix shell nixpkgs#librsvg nixpkgs#imagemagick --command bash scripts/logo-assets.sh
# Les images Fastlane se régénèrent ensuite avec scripts/fastlane-images.sh (ffmpeg).
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT

# Cinq traits arrondis depuis le centre (256, 262) ; le trait du haut est lavande, les autres blancs.
strokes() { # $1 couleur du trait du haut, $2 couleur des autres
  local a c
  for a in 0 72 144 216 288; do
    c="$2"; [ "$a" = 0 ] && c="$1"
    echo "  <path d=\"M256 262V126\" stroke=\"$c\" stroke-width=\"58\" stroke-linecap=\"round\" fill=\"none\" transform=\"rotate($a 256 262)\"/>"
  done
}
svg() { # $1 viewBox, $2 fond (ligne SVG ou vide), $3 couleur haut, $4 couleur autres
  echo "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"$1\">"; [ -n "$2" ] && echo "  $2"; strokes "$3" "$4"; echo '</svg>'
}

icons="$root/desktop/src-tauri/icons"
# Sources : tuile arrondie bord à bord (favicons), la même avec une marge (icônes d'application de bureau et PWA)
# et tuile pleine (iOS, icône adaptative PWA).
svg "0 0 512 512" '<rect width="512" height="512" rx="116" fill="#4B4FE3"/>' '#C9CCFF' '#FFFFFF' > "$tmp/tile.svg"
cp "$tmp/tile.svg" "$root/frontend/public/favicon.svg"
cp "$tmp/tile.svg" "$root/site/web/public/favicon.svg"
# Icône d'application : tuile de 416 px sur 512 (environ 81 %), comme les grilles d'icônes de GNOME (carré de 96
# sur 128) et de macOS (824 sur 1024) ; bord à bord, elle paraît plus grande que les autres applications.
{ echo '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512">'
  echo '<g transform="translate(48 48) scale(0.8125)">'; sed '1d;$d' "$tmp/tile.svg"; echo '</g>'; echo '</svg>'; } > "$icons/icon.svg"
svg "0 0 512 512" '<rect width="512" height="512" fill="#4B4FE3"/>' '#C9CCFF' '#FFFFFF' > "$tmp/square.svg"
# Badge de notification : traits blancs seuls sur fond transparent, cadrés serré.
svg "76 82 360 360" '' '#FFFFFF' '#FFFFFF' > "$tmp/badge.svg"

png() { rsvg-convert -w "$2" -h "$2" "$1" -o "$3"; }
png "$icons/icon.svg" 32 "$icons/32x32.png"
png "$icons/icon.svg" 128 "$icons/128x128.png"
png "$icons/icon.svg" 256 "$icons/128x128@2x.png"
png "$icons/icon.svg" 512 "$icons/icon.png"
for n in 16 24 32 48 64 256; do png "$icons/icon.svg" "$n" "$tmp/i$n.png"; done
magick "$tmp/i16.png" "$tmp/i24.png" "$tmp/i32.png" "$tmp/i48.png" "$tmp/i64.png" "$tmp/i256.png" "$icons/icon.ico"

png "$tmp/square.svg" 180 "$root/frontend/public/apple-touch-icon.png"
cp "$root/frontend/public/apple-touch-icon.png" "$root/site/web/public/apple-touch-icon.png"
pub="$root/frontend/public/icons"
png "$icons/icon.svg" 192 "$pub/icon-192.png"
png "$icons/icon.svg" 512 "$pub/icon-512.png"
png "$tmp/square.svg" 512 "$pub/icon-maskable-512.png"   # la marque tient déjà dans les 80 % centraux
png "$tmp/badge.svg" 96 "$pub/badge-96.png"
