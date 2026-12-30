#!/bin/bash
# Builds PixAlbum.app for Apple silicon and Intel and packs each as a .dmg in dist/. Runs on macOS.
# usage: tools/mac.sh <arm64|x86_64>
set -e
cd "$(dirname "$0")/.."; ARCH=$1; V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1); B=b13729; W=$PWD/target/mac/$ARCH; mkdir -p "$W" dist
export MACOSX_DEPLOYMENT_TARGET=11.0; [ "$ARCH" = arm64 ] && T=aarch64-apple-darwin || T=x86_64-apple-darwin
# SDL asks for the system version through a function of the compiler's own library
export RUSTFLAGS="-C link-arg=$(clang -print-resource-dir)/lib/darwin/libclang_rt.osx.a"
CMAKE_OSX_ARCHITECTURES=$ARCH cargo build --profile port --target $T
get() { [ -f "$1" ] || { curl -sfL --retry 3 -o "$1.part" "$2"; mv "$1.part" "$1"; }; echo "$3  $1" | shasum -a 256 -c - >/dev/null; }
if [ ! -f "$W/engine/llama-server" ]; then
get "$W/../llama.tgz" https://github.com/ggml-org/llama.cpp/archive/refs/tags/$B.tar.gz 2d3a11b872437100111b2fbd6c7e95aa121bd903a0a91c85dd62c7b2dd62051d
rm -rf "$W/src"; mkdir -p "$W/src"; tar xzf "$W/../llama.tgz" --strip-components=1 -C "$W/src"
# built here so that older systems than the official build supports work too; Metal is for Apple silicon only
F=(-DGGML_METAL=ON -DGGML_METAL_EMBED_LIBRARY=ON); [ "$ARCH" = x86_64 ] && F=(-DGGML_METAL=OFF -DGGML_AVX=ON -DGGML_AVX2=ON -DGGML_FMA=ON -DGGML_F16C=ON -DGGML_BMI2=ON -DCMAKE_SYSTEM_PROCESSOR=x86_64)
cmake -S "$W/src" -B "$W/llama" -DCMAKE_BUILD_TYPE=Release -DCMAKE_OSX_ARCHITECTURES="$ARCH" -DCMAKE_OSX_DEPLOYMENT_TARGET=11.0 -DBUILD_SHARED_LIBS=OFF -DGGML_NATIVE=OFF -DGGML_OPENMP=OFF -DGGML_CCACHE=OFF "${F[@]}" \
  -DLLAMA_BUILD_TESTS=OFF -DLLAMA_BUILD_EXAMPLES=OFF -DLLAMA_BUILD_APP=OFF -DLLAMA_BUILD_UI=OFF -DLLAMA_USE_PREBUILT_UI=OFF -DLLAMA_OPENSSL=OFF -DLLAMA_BUILD_IS_DEV=OFF >/dev/null
cmake --build "$W/llama" --target llama-server -j "$(sysctl -n hw.ncpu)" >"$W/llama.log" 2>&1 || { tail -40 "$W/llama.log"; exit 1; }
rm -rf "$W/engine"; mkdir "$W/engine"; cp "$W/src/LICENSE" "$W/llama/bin/llama-server" "$W/engine/"
fi
A=$W/dmg/PixAlbum.app; rm -rf "$W/dmg"; mkdir -p "$A/Contents/MacOS" "$A/Contents/Resources"
cp "target/$T/port/PixAlbum" "$A/Contents/MacOS/"; cp -R app/assets "$A/Contents/Resources/"; mkdir "$A/Contents/Resources/llm"; cp "$W/engine/llama-server" "$W/engine/LICENSE" "$A/Contents/Resources/llm/"; strip "$A/Contents/MacOS/PixAlbum" "$A/Contents/Resources/llm/llama-server"
I=$W/icon.iconset; rm -rf "$I"; mkdir "$I"; for s in 16 32 128 256 512; do sips -z $s $s res/app.png --out "$I/icon_${s}x$s.png" >/dev/null; sips -z $((s * 2)) $((s * 2)) res/app.png --out "$I/icon_${s}x$s@2x.png" >/dev/null; done; iconutil -c icns "$I" -o "$A/Contents/Resources/app.icns"
sed "s/@V@/$V/g" mac/Info.plist > "$A/Contents/Info.plist"; mkdir -p "$A/Contents/Resources/he.lproj"; printf 'CFBundleDisplayName = "פיקסאלבום";\nCFBundleName = "פיקסאלבום";\n' > "$A/Contents/Resources/he.lproj/InfoPlist.strings"
codesign --force -s - "$A/Contents/Resources/llm/llama-server"; codesign --force --deep -s - "$A"; codesign --verify --deep "$A"
ln -s /Applications "$W/dmg/Applications"; [ "$ARCH" = arm64 ] && N=apple-silicon || N=intel; rm -f "dist/PixAlbum-$V-mac-$N.dmg"
for i in 1 2 3; do hdiutil create -volname PixAlbum -srcfolder "$W/dmg" -fs HFS+ -format UDZO -ov "dist/PixAlbum-$V-mac-$N.dmg" >/dev/null && break; sleep 5; done; ls -l dist
