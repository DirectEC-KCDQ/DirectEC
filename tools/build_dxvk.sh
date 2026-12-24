#!/usr/bin/env bash
# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
set -euo pipefail
mkdir -p "$1"
work=$(cd "$1" && pwd)
root=$(cd "$(dirname "$0")/.." && pwd)
manifest="$root/third_party/manifests/dxvk.json"
value() {
    python3 -c 'import functools, json, sys
found = functools.reduce(lambda part, key: part[key], sys.argv[2:], json.load(open(sys.argv[1])))
print(*found, sep="\n") if isinstance(found, list) else print(found)' "$manifest" "$@"
}
version=$(value version)

echo "== Sources"
source="$work/source"
if [ ! -d "$source" ]; then
    rm -rf "$source.new"
    git init -q "$source.new"
    git -C "$source.new" fetch -q --depth 1 "$(value source url)" "$(value source commit)"
    git -C "$source.new" checkout -q FETCH_HEAD
    mapfile -t submodules < <(value submodules)
    git -C "$source.new" submodule update -q --init --depth 1 --jobs 8 -- "${submodules[@]}"
    git -C "$source.new/subprojects/dxbc-spirv" submodule update -q --init --depth 1
    for patch in "$root"/patches/dxvk/*.patch; do
        basename "$patch"
        git -C "$source.new" apply --whitespace=nowarn "$patch"
    done
    grep -q "\"$(value library_version)\"" "$source.new/version.h.in" || { echo "the patches do not name $version"; exit 1; }
    mv "$source.new" "$source"
fi

echo "== Compiler"
if [ ! -d "$work/mingw" ]; then
    rm -rf "$work/mingw.new"
    mkdir -p "$work/mingw.new"
    tar -xf "$(python3 "$root/tools/wine_package.py" toolchain "$work/downloads")" -C "$work/mingw.new" --strip-components=1
    mv "$work/mingw.new" "$work/mingw"
fi
export PATH="$work/mingw/bin:$PATH"

rm -rf "$work/package"
libraries() {
    echo "== $2"
    local build="$work/build-$2"
    rm -rf "$build" "$work/installed"
    meson setup --cross-file "$source/$1" --buildtype release -Db_ndebug=if-release -Dbuild_id=false --strip \
        --prefix "$work/installed" --bindir bin --libdir lib "$build" "$source" > "$build.log" 2>&1 || { tail -40 "$build.log"; exit 1; }
    ninja -C "$build" >> "$build.log" 2>&1 || { grep -E 'error|FAILED' "$build.log" | head -40; exit 1; }
    meson install -C "$build" --skip-subprojects >> "$build.log" 2>&1
    mkdir -p "$work/package/$2"
    cp "$work"/installed/bin/{d3d8,d3d9,d3d10core,d3d11,dxgi}.dll "$work/package/$2/"
}
libraries build-win32.txt syswow64
libraries build-arm64x.txt system32

echo "== Package"
for folder in . $(value submodules); do
    for file in "$source/$folder"/{LICENSE,COPYING}*; do
        [ -f "$file" ] || continue
        name=$(basename "$(cd "$source/$folder" && pwd)")
        [ "$folder" != . ] || name=dxvk
        mkdir -p "$work/package/licenses/$name"
        cp "$file" "$work/package/licenses/$name/"
    done
done
python3 - "$(value name)" "$(value source commit)" "$(value traits)" > "$work/package/profile.json" <<'PYTHON'
import json, sys
names = ("d3d10core.dll", "d3d11.dll", "d3d8.dll", "d3d9.dll", "dxgi.dll")
print(json.dumps({
    "type": "DXVK",
    "versionName": sys.argv[1],
    "versionCode": 0,
    "description": f"DXVK, changed and built by DirectEC from {sys.argv[2]} ({sys.argv[3]})",
    "files": [{"source": f"{folder}/{name}", "target": f"${{{folder}}}/{name}"} for folder in ("system32", "syswow64") for name in names],
}, indent=2))
PYTHON
output="$work/$version.wcp"
tar -C "$work/package" --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner -cf - . | zstd -q -19 -T0 -f -o "$output"
(cd "$work/package" && find . -type f | sort)
sha256sum "$output"
ls -l "$output"
