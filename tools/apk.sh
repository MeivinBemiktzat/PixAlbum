#!/bin/bash
# Builds the Android package. usage: tools/apk.sh [abi...]   (default: arm64-v8a armeabi-v7a x86_64)
# Needs ANDROID_HOME, ANDROID_NDK_HOME, a JDK, and Rust with the Android targets. The signing key is
# read from PIXALBUM_KEYSTORE (password in PIXALBUM_KEYSTORE_PASS); without it a throw-away key is made.
set -e
cd "$(dirname "$0")/.."; [ $# = 0 ] && set -- arm64-v8a armeabi-v7a x86_64; V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1); IFS=. read -r A B C <<< "$V"; CODE=$((A * 10000 + B * 100 + C))
W=$PWD/target/android; T=$W/apk; rm -rf "$T"; mkdir -p "$T/stage/lib" "$T/classes" "$T/assets" dist; BT=$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1); PL=$(ls -d "$ANDROID_HOME"/platforms/android-3[4-9] | sort -V | tail -1)/android.jar
TC=$(echo "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin)
for ABI in "$@"; do
  [ -f "$W/lib/$ABI/libSDL3.so" ] || tools/android_libs.sh "$ABI" sdl; [ -f "$W/lib/$ABI/libllama-server.so" ] || tools/android_libs.sh "$ABI" engine
  case $ABI in arm64-v8a) RT=aarch64-linux-android; CC=$RT;; armeabi-v7a) RT=armv7-linux-androideabi; CC=armv7a-linux-androideabi;; x86_64) RT=x86_64-linux-android; CC=$RT;; esac
  U=${RT//-/_}; export "CC_$U=$TC/${CC}24-clang" "AR_$U=$TC/llvm-ar" "CARGO_TARGET_${U^^}_LINKER=$TC/${CC}24-clang"
  export "CARGO_TARGET_${U^^}_RUSTFLAGS=-L native=$W/lib/$ABI -C link-arg=-Wl,-z,max-page-size=16384 -C link-arg=-Wl,-soname,libmain.so"
  cargo build --profile port --target $RT --example main --features apk
  mkdir -p "$T/stage/lib/$ABI"; cp "$W/lib/$ABI"/*.so "$T/stage/lib/$ABI/"; cp "target/$RT/port/examples/libmain.so" "$T/stage/lib/$ABI/"; "$TC/llvm-strip" "$T/stage/lib/$ABI/libmain.so"
done
SDLJ=$W/src/sdl/android-project/app/src/main/java; [ -d "$SDLJ" ] || { echo "SDL sources missing"; exit 1; }
javac -nowarn -Xlint:-options -encoding UTF-8 -source 11 -target 11 -classpath "$PL" -d "$T/classes" $(find "$SDLJ" android/java -name '*.java') 2>&1 | grep -v "^Note" || true
"$BT/d8" --release --min-api 24 --lib "$PL" --output "$T/stage" $(find "$T/classes" -name '*.class')
(cd app/assets && zip -q -0 -r -X "$T/assets/assets.zip" .)
"$BT/aapt2" compile --dir android/res -o "$T/res.zip"
"$BT/aapt2" link -o "$T/base.apk" -I "$PL" --manifest android/AndroidManifest.xml --min-sdk-version 24 --target-sdk-version 34 --version-code $CODE --version-name "$V" -0 zip -A "$T/assets" "$T/res.zip"
(cd "$T/stage" && zip -q -9 -r -X ../base.apk classes.dex lib); "$BT/zipalign" -f -p 4 "$T/base.apk" "$T/aligned.apk"
if [ -z "$PIXALBUM_KEYSTORE" ]; then PIXALBUM_KEYSTORE=$W/test.p12; PIXALBUM_KEYSTORE_PASS=pixalbum; [ -f "$PIXALBUM_KEYSTORE" ] || keytool -genkeypair -keystore "$PIXALBUM_KEYSTORE" -storetype PKCS12 -storepass pixalbum -alias pixalbum -keyalg RSA -keysize 2048 -validity 20000 -dname "CN=PixAlbum test"; fi
export PIXALBUM_KEYSTORE_PASS; OUT=dist/PixAlbum-$V.apk; "$BT/apksigner" sign --ks "$PIXALBUM_KEYSTORE" --ks-pass env:PIXALBUM_KEYSTORE_PASS --ks-key-alias pixalbum --v1-signing-enabled true --out "$OUT" "$T/aligned.apk"; rm -f "$OUT.idsig"; ls -l "$OUT"
