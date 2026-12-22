#!/usr/bin/env bash
# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
# VERIFY: formatting, headers, secrets, lints, tests and Android compilation.
# Needs the Rust target aarch64-linux-android; linking for Android also needs
# CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER to point at the NDK clang.
set -euo pipefail
cd "$(dirname "$0")/.."

step() { printf '\n== %s\n' "$1"; }

step "licence headers"
missing=$(git ls-files -co --exclude-standard '*.rs' '*.zig' '*.kt' '*.c' '*.cpp' '*.h' '*.comp' |
    while read -r file; do
        [ ! -f "$file" ] || head -n 3 "$file" | grep -q 'SPDX-License-Identifier' || echo "$file"
    done)
[ -z "$missing" ] || { echo "missing header:"; echo "$missing"; exit 1; }

step "no secret is tracked"
if git ls-files | grep -E '(^|/)\.secrets/|\.env$|\.(key|pem|p12|pfx|jks|keystore)$'; then
    exit 1
fi

cd directec-core
step "format"
cargo fmt --all --check
step "lints, host"
cargo clippy --locked --quiet --all-features --all-targets -- -D warnings
step "lints, Android"
cargo clippy --locked --quiet --all-features --target aarch64-linux-android -- -D warnings
step "tests"
cargo test --locked --quiet --all-features
step "Android build"
cargo build --locked --quiet --release --target aarch64-linux-android

printf '\nVERIFY OK\n'
