#!/bin/bash
# Builds the native parts that the Android version bundles, for one processor type:
# SDL3 (window and touch) and the llama.cpp server (local AI). Sources are pinned by hash.
# usage: ANDROID_NDK_HOME=... tools/android_libs.sh <arm64-v8a|armeabi-v7a|x86_64> [sdl|engine|source]
set -e
cd "$(dirname "$0")/.."; ABI=$1; WHAT=${2:-all}; ROOT=$PWD/target/android; OUT=$ROOT/lib/$ABI; SRC=$ROOT/src; mkdir -p "$OUT" "$SRC"
: "${ANDROID_NDK_HOME:?set ANDROID_NDK_HOME to NDK 28.2.13676358}"
get() { # name url sha256
  [ -f "$SRC/$1/.ok" ] && return; rm -rf "${SRC:?}/$1" "$SRC/$1.tgz"; mkdir -p "$SRC/$1"; curl -sfL --retry 3 -o "$SRC/$1.tgz" "$2"
  echo "$3  $SRC/$1.tgz" | sha256sum -c - >/dev/null; tar xzf "$SRC/$1.tgz" --strip-components=1 -C "$SRC/$1"; rm "$SRC/$1.tgz"; touch "$SRC/$1/.ok"; }
STRIP=$(echo "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin/llvm-strip)
CM=(-G Ninja -DCMAKE_TOOLCHAIN_FILE="$ANDROID_NDK_HOME/build/cmake/android.toolchain.cmake" -DANDROID_ABI="$ABI" -DANDROID_STL=c++_static -DANDROID_SUPPORT_FLEXIBLE_PAGE_SIZES=ON -DCMAKE_BUILD_TYPE=Release)
if [ "$WHAT" != engine ]; then
  get sdl https://github.com/libsdl-org/SDL/releases/download/release-3.4.22/SDL3-3.4.22.tar.gz 60311d7eb782ba4db8dcf29c01c25e04071973a464a31dd96016dcdbe3ec9427
  [ "$WHAT" = source ] && exit
  cmake -S "$SRC/sdl" -B "$ROOT/sdl-$ABI" "${CM[@]}" -DANDROID_PLATFORM=android-24 -DSDL_SHARED=ON -DSDL_STATIC=OFF -DSDL_TEST_LIBRARY=OFF -DSDL_AUDIO=OFF -DSDL_CAMERA=OFF -DSDL_GPU=OFF -DSDL_TESTS=OFF -DSDL_EXAMPLES=OFF >/dev/null
  cmake --build "$ROOT/sdl-$ABI"; cp -L "$ROOT/sdl-$ABI/libSDL3.so" "$OUT/"; "$STRIP" "$OUT/libSDL3.so"
fi
if [ "$WHAT" != sdl ]; then
  get llama https://github.com/ggml-org/llama.cpp/archive/refs/tags/b13729.tar.gz 2d3a11b872437100111b2fbd6c7e95aa121bd903a0a91c85dd62c7b2dd62051d
  LL=(-DLLAMA_BUILD_TESTS=OFF -DLLAMA_BUILD_EXAMPLES=OFF -DLLAMA_BUILD_APP=OFF -DLLAMA_BUILD_UI=OFF -DLLAMA_USE_PREBUILT_UI=OFF -DLLAMA_OPENSSL=OFF -DLLAMA_SUBPROCESS=OFF -DLLAMA_BUILD_IS_DEV=OFF -DGGML_NATIVE=OFF -DGGML_OPENMP=OFF -DGGML_CCACHE=OFF -DGGML_LLAMAFILE=OFF)
  if [ "$ABI" = arm64-v8a ]; then
    # one CPU library per processor generation, chosen when the engine starts
    cmake -S "$SRC/llama" -B "$ROOT/llama-$ABI" "${CM[@]}" "${LL[@]}" -DANDROID_PLATFORM=android-24 -DANDROID_STL=c++_shared -DBUILD_SHARED_LIBS=ON -DGGML_BACKEND_DL=ON -DGGML_CPU_ALL_VARIANTS=ON >/dev/null
    cmake --build "$ROOT/llama-$ABI" --target llama-server
    # the graphics processor is used through Vulkan where the system has it (Android 9 and later); the name keeps it from loading by itself
    V=$ROOT/src/vk; get vkh https://github.com/KhronosGroup/Vulkan-Headers/archive/refs/tags/v1.4.309.tar.gz 437925ada160d86ed763d29dcb9318c1bb0d024d7deaf77bc7c170b8eb6b6f10; get spv https://github.com/KhronosGroup/SPIRV-Headers/archive/refs/tags/vulkan-sdk-1.4.309.0.tar.gz a96f8b4f2dfb18f7432e5c523e220ab0075372a9509e0c25fbff21c76af0de7c
    cmake -S "$SRC/spv" -B "$ROOT/spv" -G Ninja -DCMAKE_INSTALL_PREFIX="$V" -DSPIRV_HEADERS_ENABLE_TESTS=OFF >/dev/null; cmake --install "$ROOT/spv" >/dev/null
    cmake -S "$SRC/llama" -B "$ROOT/llama-vk-$ABI" "${CM[@]}" "${LL[@]}" -DANDROID_PLATFORM=android-28 -DANDROID_STL=c++_shared -DBUILD_SHARED_LIBS=ON -DGGML_BACKEND_DL=ON -DGGML_CPU=OFF -DGGML_VULKAN=ON \
      -DVulkan_INCLUDE_DIR="$SRC/vkh/include" -DVulkan_LIBRARY="$(dirname "$STRIP")/../sysroot/usr/lib/aarch64-linux-android/28/libvulkan.so" -DVulkan_GLSLC_EXECUTABLE="$(echo "$ANDROID_NDK_HOME"/shader-tools/*/glslc)" -DSPIRV-Headers_DIR="$V/share/cmake/SPIRV-Headers" >/dev/null
    cmake --build "$ROOT/llama-vk-$ABI" --target ggml-vulkan; cp -L "$ROOT/llama-vk-$ABI/bin/libggml-vulkan.so" "$OUT/libpixgpu.so"
    cp -L "$ROOT/llama-$ABI"/bin/*.so "$OUT/"; cp "$(dirname "$STRIP")/../sysroot/usr/lib/aarch64-linux-android/libc++_shared.so" "$OUT/"
  else
    F=(); [ "$ABI" = x86_64 ] && F=(-DGGML_AVX=OFF -DGGML_AVX2=OFF -DGGML_BMI2=OFF -DGGML_FMA=OFF -DGGML_F16C=OFF)
    cmake -S "$SRC/llama" -B "$ROOT/llama-$ABI" "${CM[@]}" "${LL[@]}" "${F[@]}" -DANDROID_PLATFORM=android-24 -DBUILD_SHARED_LIBS=OFF >/dev/null
    cmake --build "$ROOT/llama-$ABI" --target llama-server
  fi
  cp "$ROOT/llama-$ABI/bin/llama-server" "$OUT/libllama-server.so"; for f in "$OUT"/*.so; do "$STRIP" "$f"; done
fi
ls -l "$OUT"
