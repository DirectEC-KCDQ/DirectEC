#!/usr/bin/env bash
# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
# Puts in the Android project what Gradle does not build: the Rust libraries and
# the shared libraries of Wine. Needs CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER.
set -euo pipefail
cd "$(dirname "$0")/.."

app=android-app/app/src/main
target="${CARGO_TARGET_DIR:-$PWD/directec-core/target}"
cache="${DIRECTEC_DOWNLOADS:-third_party/downloads}"

(cd directec-core && cargo build --locked --release --target aarch64-linux-android)
rm -rf "$app/jniLibs" "$app/assets/runtime"
mkdir -p "$app/jniLibs/arm64-v8a" "$app/assets/runtime"
for name in directec directec_alsa directec_sdl directec_trampoline directec_vulkan; do
    cp "$target/aarch64-linux-android/release/lib$name.so" "$app/jniLibs/arm64-v8a/"
done
# Android only installs what is named as a library.
cp "$target/aarch64-linux-android/release/directec-replay" "$app/jniLibs/arm64-v8a/libdirectec_replay.so"

python=$(command -v python3 || command -v python)
"$python" tools/runtime_libs.py build third_party/manifests/runtime-libs.json \
    "$cache" "$app/assets/runtime/runtime-libs.zip"
cp third_party/manifests/catalog.json "$app/assets/runtime/"
"$python" -B tools/licences.py "$cache" "$app/assets/runtime/licences.txt"
