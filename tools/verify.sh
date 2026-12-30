#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
# Copyright (c) 2026 Spetnaz971.
set -euo pipefail
cd "$(dirname "$0")/.."

step() { printf '\n== %s\n' "$1"; }

step "licence headers"
missing=$(git ls-files -co --exclude-standard '*.rs' '*.zig' '*.kt' '*.c' '*.cpp' '*.h' '*.comp' '*.wgsl' |
    while IFS= read -r file; do
        [ -f "$file" ] || continue
        if head -n 3 "$file" | grep -q 'SPDX-License-Identifier'; then
            continue
        fi
        license=GPL-3.0-only
        if grep -Fqx -- "- $file" LICENSE.scope; then
            license=LicenseRef-DirectEC-Proprietary
        fi
        if [ ! -f "$file.license" ] || [ "$(grep '^SPDX-License-Identifier:' "$file.license")" != "SPDX-License-Identifier: $license" ]; then
            echo "$file"
        fi
    done)
[ -z "$missing" ] || { echo "missing or invalid licence metadata:"; echo "$missing"; exit 1; }

step "no secret is tracked"
if git ls-files | grep -E '(^|/)\.secrets/|\.env$|\.(key|pem|p12|pfx|jks|keystore)$'; then
    exit 1
fi

python=$(command -v python3 || command -v python)
step "public API"
"$python" tools/build_api.py --check
step "languages"
"$python" tools/check_texts.py
step "shared library of shaders"
(cd tools && "$python" -B -m unittest -q test_dsd_intake)

step "sources"
bash tools/fetch_sources.sh

cd directec-core
step "format"
cargo fmt --all --check
stricter="${DIRECTEC_LINTS:+$(printf -- " -D %s" $DIRECTEC_LINTS)}"
step "lints, host"
cargo clippy --locked --quiet --all-features --all-targets -- -D warnings $stricter
step "lints, Android"
cargo clippy --locked --quiet --all-features --target aarch64-linux-android -- \
    -D warnings $stricter
step "lints, Windows"
cargo clippy --locked --quiet --release --target x86_64-pc-windows-msvc \
    -p directec-steam-agent -p directec-ngx --lib --bins -- -D warnings $stricter
step "tests"
cargo test --locked --quiet --all-features
cd ..

step "packages of the application"
bash tools/package_native.sh

step "application: tests, lint and release"
project="$PWD"
if [ -n "${DIRECTEC_MIRROR:-}" ]; then
    project="$DIRECTEC_MIRROR"
    mkdir -p "$project"
    rm -rf "$project/android-app/app/src"
    tar -cf - --exclude=.git --exclude=target --exclude=build --exclude=.gradle . | tar -xf - -C "$project"
fi
(cd "$project/android-app" && ./gradlew --console=plain --quiet \
    ${DIRECTEC_GRADLE_CACHE:+--project-cache-dir "$DIRECTEC_GRADLE_CACHE"} \
    :app:testDebugUnitTest :app:lintRelease :app:assembleRelease)

step "application: package"
apk=$(find "${DIRECTEC_BUILD_DIR:-$PWD/android-app/build}" "$project/android-app/app/build" \
    -name 'app-release*.apk' 2>/dev/null | head -n 1)
"$python" tools/check_apk.py "$apk"

printf '\nVERIFY OK\n'
