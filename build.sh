#!/bin/sh
# Cross-builds the smallest possible Windows executable and places it in app/.
# Needs: rustup target add x86_64-pc-windows-gnu; rustup component add rust-src; mingw-w64
set -e
cd "$(dirname "$0")"
T=x86_64-pc-windows-gnu
if [ "$1" = plain ]; then cargo build --release --target $T
else RUSTC_BOOTSTRAP=1 RUSTFLAGS="-Zunstable-options -Cpanic=immediate-abort -Zlocation-detail=none -Zfmt-debug=none" cargo build --release --target $T --target-dir target/small -Zbuild-std=std,panic_abort -Zbuild-std-features=optimize_for_size; D=target/small; fi
cp "${D:-target}/$T/release/PixAlbum.exe" app/PixAlbum.part && mv app/PixAlbum.part app/PixAlbum.exe
ls -l app/PixAlbum.exe
if [ "$1" = setup ]; then
  V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1); mkdir -p dist; ./tools/get_engine.sh
  makensis -V2 -INPUTCHARSET UTF8 -DVERSION="$V" installer/pixalbum.nsi; ls -l dist
fi
