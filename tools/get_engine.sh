#!/bin/sh
# Fetches the local AI engine into app/llm: the official llama.cpp server for Windows
# (MIT) and the Microsoft runtime files it needs. Both downloads are pinned by hash.
set -e
cd "$(dirname "$0")/.."
B=b13729; BH=7d44fb73f38344cdcf69d92e1617586d34074e32ac7ec53c9c27d924f772edb2
R=vc14_runtime-14.52.37029-h0e191be_46.conda; RH=8291fefd950b3cab8770327ce3db243bb9c6cbe9a4fb9e635dd260bb2bb514d7
if [ "$(cat app/llm/VERSION 2>/dev/null)" = "$B $R" ]; then exit 0; fi
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
curl -sfL --retry 3 -o "$T/e.zip" "https://github.com/ggml-org/llama.cpp/releases/download/$B/llama-$B-bin-win-vulkan-x64.zip"
curl -sfL --retry 3 -o "$T/r.zip" "https://conda.anaconda.org/conda-forge/win-64/$R"
printf '%s  %s\n%s  %s\n' "$BH" "$T/e.zip" "$RH" "$T/r.zip" | sha256sum -c -
rm -rf app/llm; mkdir -p app/llm "$T/r"
unzip -qj "$T/e.zip" llama-server.exe llama-server-impl.dll llama-common.dll llama.dll mtmd.dll 'ggml*.dll' libomp.dll LICENSE-LLVM-OpenMP -x ggml-rpc.dll -d app/llm
unzip -qj "$T/r.zip" 'pkg-*' -d "$T/r"; zstd -dqc "$T"/r/pkg-*.tar.zst | tar -xf - -C "$T/r"
for f in msvcp140.dll vcruntime140.dll vcruntime140_1.dll; do cp "$(find "$T/r" -iname $f | head -1)" app/llm/$f; done
echo "$B $R" > app/llm/VERSION
