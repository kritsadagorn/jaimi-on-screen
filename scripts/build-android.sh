#!/usr/bin/env bash
# Build Jaimi for Android: the Rust core (crates/jaimi-phone) for phones (arm64) and the emulator (x86_64), then
# the app (apps/android).
#
#   scripts/build-android.sh             debug APK: apps/android/app/build/outputs/apk/debug/app-debug.apk
#   scripts/build-android.sh --install   the same, then installed on the phone or emulator adb sees
#
# Needs: the Android SDK with an NDK (ANDROID_HOME, default ~/Android/Sdk), JDK 17 or later,
# rustup target add aarch64-linux-android x86_64-linux-android, and cargo install cargo-ndk.
set -euo pipefail
cd "$(dirname "$0")/.."

export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
if [ -z "${ANDROID_NDK_HOME:-}" ]; then
    ANDROID_NDK_HOME="$(ls -d "$ANDROID_HOME"/ndk/* 2>/dev/null | sort -V | tail -1)"
    export ANDROID_NDK_HOME
fi
[ -d "$ANDROID_NDK_HOME" ] || { echo "No NDK in $ANDROID_HOME/ndk: sdkmanager \"ndk;29.0.14206865\"" >&2; exit 1; }

cargo ndk -t arm64-v8a -t x86_64 -P 26 -o apps/android/app/build/rust/jniLibs \
    build -p jaimi-phone --profile android

cd apps/android
# a Gradle already on this machine, else the wrapper (which downloads one the first time)
GRADLE="${GRADLE:-}"
if [ -z "$GRADLE" ]; then
    if command -v gradle >/dev/null; then GRADLE=gradle; else GRADLE=./gradlew; fi
fi
"$GRADLE" --quiet assembleDebug
APK=app/build/outputs/apk/debug/app-debug.apk
echo "$(du -h "$APK" | cut -f1) $PWD/$APK"

if [ "${1:-}" = "--install" ]; then
    "$ANDROID_HOME/platform-tools/adb" install -r "$APK"
fi
