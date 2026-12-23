#!/usr/bin/env bash
# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
# Builds the two libraries of FEX that translate the programs of Windows, with the patches of
# patches/fex. Runs on Linux (x86-64). usage: build_fex.sh <work folder>
# Needs: cmake, ninja, git, python3, zstd. The compiler is the pinned one of Wine.
set -euo pipefail
mkdir -p "$1"
work=$(cd "$1" && pwd)
root=$(cd "$(dirname "$0")/.." && pwd)
manifest="$root/third_party/manifests/fex.json"
value() {
    python3 -c 'import functools, json, sys
found = functools.reduce(lambda part, key: part[key], sys.argv[2:], json.load(open(sys.argv[1])))
print(*found, sep="\n") if isinstance(found, list) else print(found)' "$manifest" "$@"
}

echo "== Sources"
source="$work/source"
if [ ! -d "$source" ]; then
    git init -q "$source.new"
    git -C "$source.new" fetch -q --depth 1 "$(value source url)" "$(value source commit)"
    git -C "$source.new" checkout -q FETCH_HEAD
    # The commit names those of its submodules: they are pinned with it.
    mapfile -t submodules < <(value submodules)
    git -C "$source.new" submodule update -q --init --depth 1 --jobs 8 -- "${submodules[@]}"
    git -C "$source.new/External/zydis" submodule update -q --init --depth 1
    for patch in "$root"/patches/fex/*.patch; do
        echo "$(basename "$patch")"
        git -C "$source.new" apply --whitespace=nowarn "$patch"
    done
    mv "$source.new" "$source"
fi

echo "== Compiler"
if [ ! -d "$work/mingw" ]; then
    mkdir -p "$work/mingw.new"
    tar -xf "$(python3 "$root/tools/wine_package.py" toolchain "$work/downloads")" -C "$work/mingw.new" --strip-components=1
    mv "$work/mingw.new" "$work/mingw"
fi
export PATH="$work/mingw/bin:$PATH"

rm -rf "$work/package"
mkdir -p "$work/package/wine/aarch64-windows"
# usage: library <processor> <target>
library() {
    echo "== $2"
    local build="$work/build-$2"
    # HAS_CLANG_PRESERVE_ALL: with it, the 80-bit functions of the x87 lose registers of the program.
    cmake -S "$source" -B "$build" -G Ninja -DCMAKE_BUILD_TYPE=Release \
        -DCMAKE_TOOLCHAIN_FILE="$source/Data/CMake/toolchain_mingw.cmake" -DMINGW_TRIPLE="$1-w64-mingw32" \
        -DENABLE_LTO=False -DENABLE_ASSERTIONS=False -DENABLE_JEMALLOC_GLIBC_ALLOC=False -DBUILD_TESTING=False \
        -DTUNE_ARCH=generic -DTUNE_CPU=none -DRANGES_NATIVE=OFF -DHAS_CLANG_PRESERVE_ALL=OFF -DENABLE_CCACHE=OFF \
        -DOVERRIDE_VERSION=FEX-2612 -DOVERRIDE_HASH=0 > "$build.log" 2>&1 || { tail -40 "$build.log"; exit 1; }
    cmake --build "$build" --target "$2" >> "$build.log" 2>&1 || { grep -E 'error|FAILED' "$build.log" | head -40; exit 1; }
    llvm-strip -o "$work/package/wine/aarch64-windows/lib$2.dll" "$build/Bin/lib$2.dll"
}
library arm64ec arm64ecfex
library aarch64 wow64fex

echo "== Package"
for folder in . $(value submodules) External/zydis/dependencies/zycore; do
    for file in "$source/$folder"/{LICENSE,LICENCE,COPYING}*; do
        [ -f "$file" ] || continue
        name=$(basename "$(cd "$source/$folder" && pwd)")
        [ "$folder" != . ] || name=FEX
        mkdir -p "$work/package/licenses/$name"
        cp "$file" "$work/package/licenses/$name/"
    done
done
python3 - "$(value version)" "$(value source commit)" > "$work/package/profile.json" <<'PYTHON'
import json, sys
names = ("libarm64ecfex.dll", "libwow64fex.dll")
print(json.dumps({
    "type": "FEXCore",
    "versionName": sys.argv[1],
    "versionCode": 0,
    "description": f"FEX, built by DirectEC from {sys.argv[2]}",
    "files": [{"source": f"wine/aarch64-windows/{name}", "target": f"${{system32}}/{name}"} for name in names],
}, indent=2))
PYTHON
output="$work/$(value version).wcp"
tar -C "$work/package" --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner -cf - . | zstd -q -19 -T0 -f -o "$output"
(cd "$work/package" && find . -type f | sort)
sha256sum "$output"
ls -l "$output"
