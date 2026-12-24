#!/usr/bin/env bash
# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
set -euo pipefail
mkdir -p "$1"
work=$(cd "$1" && pwd)
root=$(cd "$(dirname "$0")/.." && pwd)
value() {
    python3 -c 'import functools, json, sys
print(functools.reduce(lambda part, key: part[key], sys.argv[2:], json.load(open(sys.argv[1]))))' "$root/third_party/manifests/xgameruntime.json" "$@"
}
version=$(value version)
product=$(value product)

source="$work/source"
if [ ! -d "$source" ]; then
    rm -rf "$source.new"
    git init -q "$source.new"
    git -C "$source.new" fetch -q --depth 1 "$(value source url)" "$(value source commit)"
    git -C "$source.new" checkout -q FETCH_HEAD
    mv "$source.new" "$source"
fi
if ! command -v x86_64-w64-mingw32-widl > /dev/null; then
    if [ ! -d "$work/mingw" ]; then
        rm -rf "$work/mingw.new"
        mkdir -p "$work/mingw.new"
        tar -xf "$(python3 "$root/tools/wine_package.py" toolchain "$work/downloads")" -C "$work/mingw.new" --strip-components=1
        mv "$work/mingw.new" "$work/mingw"
    fi
    export PATH="$work/mingw/bin:$PATH"
fi

out="$work/out"
rm -rf "$out" "$work/package"
mkdir -p "$out/include" "$out/objects" "$work/package"
for idl in "$source"/include/*.idl; do
    x86_64-w64-mingw32-widl -I "$source/include" -h -o "$out/include/$(basename "$idl" .idl).h" "$idl"
done
flags=(-O2 -DNDEBUG -w "-DXGAMERUNTIME_VERSION=\"$product\"" "-ffile-prefix-map=$source=."
    -I "$source/include" -I "$out/include" -I "$source/src")
while read -r file; do
    x86_64-w64-mingw32-clang -std=c23 "${flags[@]}" -c "$file" -o "$out/objects/$(basename "$file").o"
done < <(find "$source/libs/xgameruntime-common" -name '*.c' | LC_ALL=C sort)
while read -r file; do
    x86_64-w64-mingw32-clang++ -std=c++23 "${flags[@]}" -c "$file" -o "$out/objects/$(basename "$file").o"
done < <(find "$source/src" -name '*.cpp' | LC_ALL=C sort)
x86_64-w64-mingw32-clang++ -shared -static -s -Wl,--no-insert-timestamp -o "$work/package/xgameruntime.dll" \
    "$out"/objects/*.o "$source/src/xgameruntime.def" -lole32 -lruntimeobject -luuid -ladvapi32
cp "$source/LICENSE" "$work/package/LICENSE.txt"

python3 - "$work/package" "$work/$version.zip" <<'PYTHON'
import sys, zipfile
from pathlib import Path
with zipfile.ZipFile(sys.argv[2], "w", zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
    for path in sorted(Path(sys.argv[1]).iterdir()):
        archive.writestr(zipfile.ZipInfo(path.name, (1980, 1, 1, 0, 0, 0)), path.read_bytes(), zipfile.ZIP_DEFLATED, 9)
PYTHON
sha256sum "$work/$version.zip"
ls -l "$work/$version.zip"
