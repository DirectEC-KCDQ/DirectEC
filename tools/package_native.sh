#!/usr/bin/env bash
# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
set -euo pipefail
cd "$(dirname "$0")/.."

app=android-app/app/src/main
target="${CARGO_TARGET_DIR:-$PWD/directec-core/target}"
cache="${DIRECTEC_DOWNLOADS:-third_party/downloads}"

(cd directec-core && cargo build --locked --release --target aarch64-linux-android)
(cd directec-core && CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER=rust-lld \
    cargo build --locked --release --target x86_64-pc-windows-msvc \
    -p directec-steam-agent -p directec-ngx)
rm -rf "$app/jniLibs" "$app/assets/runtime"
mkdir -p "$app/jniLibs/arm64-v8a" "$app/assets/runtime"
for name in directec directec_alsa directec_sdl directec_trampoline directec_vulkan; do
    cp "$target/aarch64-linux-android/release/lib$name.so" "$app/jniLibs/arm64-v8a/"
done
cp "$target/aarch64-linux-android/release/directec-replay" "$app/jniLibs/arm64-v8a/libdirectec_replay.so"
cp "$target/x86_64-pc-windows-msvc/release/steam.exe" "$app/jniLibs/arm64-v8a/libdirectec_steam.so"
cp "$target/x86_64-pc-windows-msvc/release/nvngx.dll" "$app/jniLibs/arm64-v8a/libdirectec_ngx.so"

python=$(command -v python3 || command -v python)
"$python" tools/runtime_libs.py build third_party/manifests/runtime-libs.json \
    "$cache" "$app/assets/runtime/runtime-libs.zip"
cp third_party/manifests/catalog.json "$app/assets/runtime/"
"$python" -B tools/licences.py "$cache" "$app/assets/runtime/licences.txt"
