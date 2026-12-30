#!/bin/bash
# Runs the APK in an emulator. usage: test_android.sh <api level>
set -e
API=$1; export ANDROID_AVD_HOME=$HOME/.android/avd; mkdir -p "$ANDROID_AVD_HOME" check; T=google_apis; RAM=4096; [ "$API" -lt 28 ] && { T=default; RAM=2048; }
S=$ANDROID_HOME/cmdline-tools/latest/bin; I="system-images;android-$API;$T;x86_64"; export PATH=$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$PATH
(yes 2>/dev/null || true) | "$S/sdkmanager" emulator platform-tools "$I" >/dev/null
curl -sfL --retry 3 -o m.gguf https://huggingface.co/ggml-org/SmolVLM-256M-Instruct-GGUF/resolve/main/SmolVLM-256M-Instruct-Q8_0.gguf
up() { for _ in $(seq 90); do [ "$(timeout 10 adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ] && return 0; kill -0 $E 2>/dev/null || return 1; sleep 2; done; return 1; }
OK=; for try in 1 2 3; do
  echo no | "$S/avdmanager" create avd -f -n t -k "$I" -d pixel_4 >/dev/null; echo "hw.ramSize=$RAM" >> "$ANDROID_AVD_HOME/t.avd/config.ini"; echo "disk.dataPartition.size=6G" >> "$ANDROID_AVD_HOME/t.avd/config.ini"
  emulator -avd t -no-window -no-audio -no-boot-anim -no-snapshot -no-metrics -gpu swiftshader_indirect > check/emulator.log 2>&1 & E=$!
  if up; then OK=1; break; fi
  echo "the emulator did not start, attempt $try"; timeout 20 adb logcat -d 2>/dev/null | tail -300 > "check/boot$try.txt" || true; kill -9 $E 2>/dev/null || true; pkill -9 -f qemu-system || true; timeout 10 adb kill-server || true; sleep 3
done
[ -n "$OK" ] || exit 1; sleep 8
R=0; timeout 780 python3 tools/test_android.py "$API" || R=1; timeout 60 adb logcat -d > check/logcat.txt || true; timeout 10 adb emu kill || true; exit $R
