#!/bin/bash
# Runs the APK in an emulator. usage: test_android.sh <api level>
set -e
API=$1; export ANDROID_AVD_HOME=$HOME/.android/avd; mkdir -p "$ANDROID_AVD_HOME"; T=google_apis; S=$ANDROID_HOME/cmdline-tools/latest/bin; I="system-images;android-$API;$T;x86_64"; mkdir -p check; export PATH=$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$PATH
(yes || true) | "$S/sdkmanager" emulator platform-tools "$I" >/dev/null; echo no | "$S/avdmanager" create avd -f -n t -k "$I" -d pixel_4 >/dev/null
echo "hw.ramSize=4096" >> ~/.android/avd/t.avd/config.ini; echo "disk.dataPartition.size=6G" >> ~/.android/avd/t.avd/config.ini
emulator -avd t -no-window -no-audio -no-boot-anim -no-snapshot -gpu swiftshader_indirect > check/emulator.log 2>&1 &
timeout 300 adb wait-for-device; for _ in $(seq 150); do [ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ] && break; sleep 2; done; sleep 8
curl -sfL --retry 3 -o m.gguf https://huggingface.co/ggml-org/SmolVLM-256M-Instruct-GGUF/resolve/main/SmolVLM-256M-Instruct-Q8_0.gguf
R=0; python3 tools/test_android.py "$API" || R=1; adb logcat -d > check/logcat.txt; adb emu kill || true; exit $R
