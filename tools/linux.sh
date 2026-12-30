#!/bin/bash
# Builds PixAlbum for Linux on this processor type and packs it as AppImage, .deb and .tar.gz in dist/.
# Build on the oldest system to support (Ubuntu 22.04). The engine and the AppImage starter are pinned by hash.
set -e
cd "$(dirname "$0")/.."; V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1); B=b13729; M=$(uname -m)
case $M in
  x86_64) E=ubuntu-vulkan-x64; EH=5d42555c3cb8ca9094cde56b158dd30bad2e4f192a163d0b479c6bb621465817; RH=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d; DA=amd64;;
  aarch64) E=; RH=00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444; DA=arm64;;
  *) echo "unsupported processor $M"; exit 1;;
esac
W=$PWD/target/linux; mkdir -p "$W" dist
get() { [ -f "$1" ] || { curl -sfL --retry 3 -o "$1.part" "$2"; mv "$1.part" "$1"; }; echo "$3  $1" | sha256sum -c - >/dev/null; }
if [ -z "$E" ]; then # the official ARM64 engine needs glibc 2.38
  [ -f target/linux-arm/engine.tgz ] || { echo "first build target/linux-arm/engine.tgz with tools/linux_arm_engine.sh"; exit 1; }; cp target/linux-arm/engine.tgz "$W/engine.tgz"
else get "$W/engine.tgz" "https://github.com/ggml-org/llama.cpp/releases/download/$B/llama-$B-bin-$E.tar.gz" $EH; fi
get "$W/runtime" "https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-$M" $RH
cargo build --profile port
rm -rf "$W/e" "$W/PixAlbum-$V"; mkdir -p "$W/e"; tar xzf "$W/engine.tgz" --strip-components=1 -C "$W/e"; D=$W/PixAlbum-$V; mkdir -p "$D/llm"
cp target/port/PixAlbum "$D/"; strip "$D/PixAlbum"; cp -r app/assets linux/pixalbum.desktop linux/install.sh "$D/"
cp "$W/e/llama-server" "$W/e/LICENSE" "$D/llm/"; for f in "$W"/e/lib{llama-server-impl,llama-common,llama,mtmd,ggml,ggml-base}.so*; do [ -L "$f" ] || cp "$f" "$D/llm/$(basename "$f" | sed 's/\(\.so\.[0-9]*\).*/\1/')"; done; cp "$W"/e/libggml-cpu*.so "$W/e/libggml-vulkan.so" "$D/llm/"
# libraries that some systems lack
ldd "$W/e/llama-server" "$W/e/libggml-base.so" | awk '/lib(ssl|crypto|gomp)\.so/ {print $3}' | sort -u | while read -r f; do cp -L "$f" "$D/llm/"; done
LD_LIBRARY_PATH=$D/llm "$D/llm/llama-server" --version 2>&1 | grep -q version
chmod -R u=rwX,go=rX "$D"
tar -C "$W" --owner=0 --group=0 -czf "dist/PixAlbum-$V-linux-$M.tar.gz" "PixAlbum-$V"
# Debian and Ubuntu
P=$W/deb; rm -rf "$P"; mkdir -p "$P/DEBIAN" "$P/usr/lib/pixalbum" "$P/usr/bin" "$P/usr/share/applications" "$P/usr/share/icons/hicolor/256x256/apps" "$P/usr/share/doc/pixalbum"
cp -r "$D/PixAlbum" "$D/assets" "$D/llm" "$P/usr/lib/pixalbum/"; ln -s ../lib/pixalbum/PixAlbum "$P/usr/bin/pixalbum"; cp linux/pixalbum.desktop "$P/usr/share/applications/"; cp app/assets/icon.png "$P/usr/share/icons/hicolor/256x256/apps/pixalbum.png"; cp app/assets/licenses/README.txt "$P/usr/share/doc/pixalbum/copyright"
cat > "$P/DEBIAN/control" <<EOF
Package: pixalbum
Version: $V
Architecture: $DA
Maintainer: PixAlbum <noreply@github.com>
Installed-Size: $(du -sk "$P/usr" | cut -f1)
Depends: libc6 (>= 2.35), libstdc++6 (>= 12)
Recommends: libgl1, libvulkan1, xdg-utils, xdg-desktop-portal
Section: graphics
Priority: optional
Homepage: https://github.com/MeivinBemiktzat/PixAlbum
Description: Smart photo albums, ready for print
 Sorts pictures, recognises people and designs complete Hebrew photo albums.
EOF
dpkg-deb --root-owner-group -Zxz --build "$P" "dist/pixalbum_${V}_$DA.deb" >/dev/null
# AppImage
A=$W/AppDir; rm -rf "$A"; mkdir -p "$A"; cp -r "$D/PixAlbum" "$D/assets" "$D/llm" "$A/"; cp linux/pixalbum.desktop app/assets/icon.png "$A/"; mv "$A/icon.png" "$A/pixalbum.png"; ln -s pixalbum.png "$A/.DirIcon"; sed -i 's/^Exec=pixalbum/Exec=PixAlbum/' "$A/pixalbum.desktop"; ln -s PixAlbum "$A/AppRun"
rm -f "$W/fs"; mksquashfs "$A" "$W/fs" -root-owned -noappend -comp zstd -quiet >/dev/null; cat "$W/runtime" "$W/fs" > "dist/PixAlbum-$V-$M.AppImage"; chmod +x "dist/PixAlbum-$V-$M.AppImage"
ls -l dist
