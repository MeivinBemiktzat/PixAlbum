#!/bin/bash
# Checks an installed Linux or macOS version: album from pictures, local AI and the window itself. usage: test_desktop.sh <program>
set -e
P=$1; mkdir -p check "check/מודל"; [ "$(uname)" = Darwin ] && L="$HOME/Library/Application Support/PixAlbum/local-ai.log" || L=$HOME/.local/share/PixAlbum/local-ai.log
"$P" --auto pics check/album.pdf | tee check/auto.txt; grep -q '^OK 14 ' check/auto.txt; [ "$(wc -c < check/album.pdf)" -gt 100000 ]
[ -f "check/מודל/m.gguf" ] || curl -sfL --retry 3 -o "check/מודל/m.gguf" https://huggingface.co/ggml-org/SmolVLM-256M-Instruct-GGUF/resolve/main/SmolVLM-256M-Instruct-Q8_0.gguf
R=0; "$P" --ask "check/מודל/m.gguf" "What is the capital of France?" | tee check/ask.txt || R=1; cp "$L" check/ || true; rm -r "check/מודל"; [ $R = 0 ]; grep -q '^OK' check/ask.txt; sleep 1; if pgrep llama-server; then echo "engine left running"; exit 1; fi
if [ "$(uname)" = Darwin ]; then "$P" "$PWD/pics" & A=$!; sleep 20; screencapture -x check/window.png || true
else Xvfb :9 -screen 0 1440x900x24 >/dev/null 2>&1 & sleep 2; export DISPLAY=:9; "$P" "$PWD/pics" & A=$!; sleep 20; import -window root check/window.png; fi
kill -0 $A; kill $A; echo "all checks passed"
