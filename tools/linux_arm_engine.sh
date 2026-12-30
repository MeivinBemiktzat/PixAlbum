#!/bin/bash
# Builds the local AI engine (llama.cpp server) for ARM64 Linux, on an x86_64 Linux computer. The official build
# needs a very new system; this one runs from Ubuntu 22.04 / Debian 12 (glibc 2.35). Everything is pinned by hash.
# usage: ANDROID_NDK_HOME=... tools/linux_arm_engine.sh   (only the compiler and glslc of the NDK are used)
set -e
cd "$(dirname "$0")/.."; ROOT=$PWD/target/linux-arm; SRC=$ROOT/src; S=$ROOT/sysroot; mkdir -p "$SRC"
: "${ANDROID_NDK_HOME:?set ANDROID_NDK_HOME to NDK 28.2.13676358}"; N=$(echo "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin)
get() { # name url sha256
  [ -f "$SRC/$1/.ok" ] && return; rm -rf "${SRC:?}/$1" "$SRC/$1.tgz"; mkdir -p "$SRC/$1"; curl -sfL --retry 3 -o "$SRC/$1.tgz" "$2"
  echo "$3  $SRC/$1.tgz" | sha256sum -c - >/dev/null; tar xzf "$SRC/$1.tgz" --strip-components=1 -C "$SRC/$1"; rm "$SRC/$1.tgz"; touch "$SRC/$1/.ok"; }
get llama https://github.com/ggml-org/llama.cpp/archive/refs/tags/b13729.tar.gz 2d3a11b872437100111b2fbd6c7e95aa121bd903a0a91c85dd62c7b2dd62051d
get vkh https://github.com/KhronosGroup/Vulkan-Headers/archive/refs/tags/v1.4.309.tar.gz 437925ada160d86ed763d29dcb9318c1bb0d024d7deaf77bc7c170b8eb6b6f10
get spv https://github.com/KhronosGroup/SPIRV-Headers/archive/refs/tags/vulkan-sdk-1.4.309.0.tar.gz a96f8b4f2dfb18f7432e5c523e220ab0075372a9509e0c25fbff21c76af0de7c
# the system libraries of Ubuntu 22.04 for ARM64
if [ ! -f "$S/.ok" ]; then rm -rf "$S"; mkdir -p "$S"; while read -r f h; do
  curl -sfL --retry 3 -o "$SRC/p.deb" "http://archive.ubuntu.com/ubuntu/pool/main/$f"; echo "$h  $SRC/p.deb" | sha256sum -c - >/dev/null; dpkg-deb -x "$SRC/p.deb" "$S"; done <<'EOF'
c/cross-toolchain-base/libc6-arm64-cross_2.35-0ubuntu1cross3_all.deb 32b6264502998dd170d21eff60b6686be8c682012df18e6cc9fdffcf42c5faae
c/cross-toolchain-base/libc6-dev-arm64-cross_2.35-0ubuntu1cross3_all.deb 1c552b83243bc5ac6b1ac01078f2396d0f483e849ec0b577bce28e067f6bd65d
c/cross-toolchain-base/linux-libc-dev-arm64-cross_5.15.0-22.22cross3_all.deb 5f62ce5bee284a4c02ecb68bddcd96334ed71eda7e87c1638fac47e4f58f098d
g/gcc-11-cross/libstdc++-11-dev-arm64-cross_11.2.0-17ubuntu1cross1_all.deb 41ec6b6b118c892f9155d14ecc4be5e75918acf26daa79e57b83ca7a8e0e382a
g/gcc-11-cross/libgcc-11-dev-arm64-cross_11.2.0-17ubuntu1cross1_all.deb d41f7d94f097338a82b0c0b2fb10a30d6eb4d39d1de8b0e51d8aa49d64016f29
g/gcc-12-cross/libstdc++6-arm64-cross_12-20220222-1ubuntu1cross1_all.deb 0a8c1b999bdd719cb6b795a4cc73d946f1b75bd364814ff3e76db7ccdf66bf99
g/gcc-12-cross/libgcc-s1-arm64-cross_12-20220222-1ubuntu1cross1_all.deb 595e10b9fed48e171721cbd8288aefb88942427d4c52e91375f3903564633472
EOF
touch "$S/.ok"; fi
X=$S/usr/aarch64-linux-gnu
cat > "$ROOT/tc.cmake" <<EOF
set(CMAKE_SYSTEM_NAME Linux)
set(CMAKE_SYSTEM_PROCESSOR aarch64)
set(CMAKE_C_COMPILER $N/clang)
set(CMAKE_CXX_COMPILER $N/clang++)
set(CMAKE_AR $N/llvm-ar)
set(CMAKE_RANLIB $N/llvm-ranlib)
set(CMAKE_C_COMPILER_TARGET aarch64-linux-gnu)
set(CMAKE_CXX_COMPILER_TARGET aarch64-linux-gnu)
set(CMAKE_SYSROOT $S)
set(CMAKE_C_FLAGS_INIT "--gcc-toolchain=$S/usr -isystem $X/include")
set(CMAKE_CXX_FLAGS_INIT "--gcc-toolchain=$S/usr -stdlib=libstdc++ -isystem $X/include/c++/11 -isystem $X/include/c++/11/aarch64-linux-gnu -isystem $X/include")
foreach(k EXE SHARED MODULE)
  set(CMAKE_\${k}_LINKER_FLAGS_INIT "-fuse-ld=lld --rtlib=libgcc --unwindlib=libgcc -B$X/lib -L$X/lib")
endforeach()
set(CMAKE_FIND_ROOT_PATH_MODE_PROGRAM NEVER)
set(CMAKE_FIND_ROOT_PATH_MODE_PACKAGE NEVER)
EOF
# only the name of the Vulkan loader is needed for linking; the real one comes from the user's system
echo 'void *vkGetInstanceProcAddr(void *i, const char *n) { return 0; }' > "$ROOT/vk.c"; "$N/clang" --target=aarch64-linux-gnu -shared -nostdlib -fuse-ld=lld -Wl,-soname,libvulkan.so.1 -o "$ROOT/libvulkan.so" "$ROOT/vk.c"
cmake -S "$SRC/spv" -B "$ROOT/spv" -G Ninja -DCMAKE_INSTALL_PREFIX="$ROOT/vk" -DSPIRV_HEADERS_ENABLE_TESTS=OFF >/dev/null; cmake --install "$ROOT/spv" >/dev/null
cmake -S "$SRC/llama" -B "$ROOT/b" -G Ninja -DCMAKE_TOOLCHAIN_FILE="$ROOT/tc.cmake" -DCMAKE_BUILD_TYPE=Release -DCMAKE_BUILD_WITH_INSTALL_RPATH=ON -DCMAKE_INSTALL_RPATH='$ORIGIN' \
  -DLLAMA_BUILD_TESTS=OFF -DLLAMA_BUILD_EXAMPLES=OFF -DLLAMA_BUILD_APP=OFF -DLLAMA_BUILD_UI=OFF -DLLAMA_USE_PREBUILT_UI=OFF -DLLAMA_OPENSSL=OFF -DLLAMA_SUBPROCESS=OFF -DLLAMA_BUILD_IS_DEV=OFF \
  -DGGML_NATIVE=OFF -DGGML_OPENMP=OFF -DGGML_CCACHE=OFF -DGGML_LLAMAFILE=OFF -DBUILD_SHARED_LIBS=ON -DGGML_BACKEND_DL=ON -DGGML_CPU_ALL_VARIANTS=ON -DGGML_VULKAN=ON \
  -DVulkan_INCLUDE_DIR="$SRC/vkh/include" -DVulkan_LIBRARY="$ROOT/libvulkan.so" -DVulkan_GLSLC_EXECUTABLE="$(echo "$ANDROID_NDK_HOME"/shader-tools/*/glslc)" -DSPIRV-Headers_DIR="$ROOT/vk/share/cmake/SPIRV-Headers" >/dev/null
cmake --build "$ROOT/b"
rm -rf "$ROOT/out"; mkdir -p "$ROOT/out/engine"; cp -a "$ROOT"/b/bin/lib*.so* "$ROOT/b/bin/llama-server" "$ROOT/out/engine/"; cp "$SRC/llama/LICENSE" "$ROOT/out/engine/"; find "$ROOT/out/engine" -type f ! -name LICENSE -exec "$N/llvm-strip" --strip-unneeded {} +
tar -C "$ROOT/out" --owner=0 --group=0 -czf "$ROOT/engine.tgz" engine; ls -l "$ROOT/out/engine" "$ROOT/engine.tgz"
