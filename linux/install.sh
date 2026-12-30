#!/bin/sh
# Installs PixAlbum for the current user, without administrator rights. "./install.sh remove" uninstalls; projects are kept.
set -e
cd "$(dirname "$0")"; P=$HOME/.local; D=$P/lib/pixalbum
if [ "$1" = remove ]; then rm -rf "$D"; rm -f "$P/bin/pixalbum" "$P/share/applications/pixalbum.desktop" "$P/share/icons/hicolor/256x256/apps/pixalbum.png"; echo "PixAlbum removed"; exit; fi
rm -rf "$D"; mkdir -p "$D" "$P/bin" "$P/share/applications" "$P/share/icons/hicolor/256x256/apps"
cp -a PixAlbum assets llm "$D/"; ln -sf "$D/PixAlbum" "$P/bin/pixalbum"; cp assets/icon.png "$P/share/icons/hicolor/256x256/apps/pixalbum.png"
sed "s|^Exec=pixalbum|Exec=\"$D/PixAlbum\"|" pixalbum.desktop > "$P/share/applications/pixalbum.desktop"; update-desktop-database "$P/share/applications" 2>/dev/null || true
echo "PixAlbum is installed. Open it from the applications menu, or run: $D/PixAlbum"
