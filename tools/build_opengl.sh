#!/usr/bin/env bash
# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
set -euo pipefail
mkdir -p "$1"
work=$(cd "$1" && pwd)
root=$(cd "$(dirname "$0")/.." && pwd)
value() {
    python3 -c 'import functools, json, sys
print(functools.reduce(lambda part, key: part[key], sys.argv[2:], json.load(open(sys.argv[1]))))' "$root/third_party/manifests/opengl.json" "$@"
}
version=$(value version)
fetch() {
    [ -f "$2" ] || curl -fsSL -o "$2" "$(value "$1" url)"
    echo "$(value "$1" sha256)  $2" | sha256sum --check --quiet
}

echo "== Sources"
source="$work/source"
if [ ! -d "$source" ]; then
    rm -rf "$source.new"
    git init -q "$source.new"
    git -C "$source.new" fetch -q --depth 1 "$(value source url)" "$(value source commit)"
    git -C "$source.new" checkout -q FETCH_HEAD
    for patch in "$root"/patches/mesa/*.patch; do
        basename "$patch"
        git -C "$source.new" apply --whitespace=nowarn "$patch"
    done
    mv "$source.new" "$source"
fi
fetch registry "$work/egl.h"

echo "== Libraries and tools"
sysroot="$work/sysroot"
[ -d "$sysroot" ] || python3 "$root/tools/wine_package.py" sysroot "$work/downloads" "$sysroot"
[ -e "$sysroot/lib/libzstd.so" ] || ln -s libzstd.so.1 "$sysroot/lib/libzstd.so"
if [ ! -x "$work/host/bin/wayland-scanner" ]; then
    fetch scanner "$work/wayland.tar.xz"
    rm -rf "$work/wayland"
    mkdir "$work/wayland"
    tar -xf "$work/wayland.tar.xz" -C "$work/wayland" --strip-components=1
    meson setup "$work/wayland/build" "$work/wayland" --prefix "$work/host" --libdir lib -Dlibraries=false -Dtests=false \
        -Ddocumentation=false -Ddtd_validation=false > "$work/scanner.log" 2>&1 || { tail -30 "$work/scanner.log"; exit 1; }
    ninja -C "$work/wayland/build" install >> "$work/scanner.log" 2>&1
fi
export PATH="$work/host/bin:$PATH"
export PKG_CONFIG_PATH="$work/host/share/pkgconfig:$work/host/lib/pkgconfig"
llvm="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
cat > "$work/phone.ini" <<CROSS
[binaries]
c = '$llvm/aarch64-linux-android31-clang'
cpp = '$llvm/aarch64-linux-android31-clang++'
ar = '$llvm/llvm-ar'
strip = '$llvm/llvm-strip'
pkg-config = ['env', 'PKG_CONFIG_LIBDIR=$sysroot/lib/pkgconfig:$sysroot/share/pkgconfig', 'PKG_CONFIG_PATH=', 'pkg-config']
[built-in options]
c_args = ['-I$sysroot/include', '-I$source/include/android_stub']
cpp_args = ['-I$sysroot/include', '-I$source/include/android_stub']
c_link_args = ['-L$sysroot/lib', '-Wl,-z,max-page-size=16384', '-llog', '-lsync']
cpp_link_args = ['-L$sysroot/lib', '-Wl,-z,max-page-size=16384', '-llog', '-lsync']
[host_machine]
system = 'linux'
cpu_family = 'aarch64'
cpu = 'armv8'
endian = 'little'
CROSS

echo "== EGL and Zink"
build="$work/build"
rm -rf "$build" "$work/installed" "$work/package"
meson setup "$build" "$source" --cross-file "$work/phone.ini" --buildtype release -Db_ndebug=true --strip \
    --prefix "$work/installed" --libdir lib -Dplatforms=wayland -Dgallium-drivers=zink -Dvulkan-drivers= -Dopengl=true \
    -Dgles1=disabled -Dgles2=enabled -Degl=enabled -Dglx=disabled -Dgbm=disabled -Dllvm=disabled -Dglvnd=disabled \
    -Dzstd=enabled -Dxmlconfig=disabled -Dexpat=disabled -Dvideo-codecs= -Dbuild-tests=false -Dlibunwind=disabled \
    -Dlmsensors=disabled -Dvalgrind=disabled -Dallow-fallback-for=libdrm -Dlibdrm:default_library=static \
    -Dlibdrm:auto_features=disabled > "$build.log" 2>&1 || { tail -40 "$build.log"; exit 1; }
ninja -C "$build" >> "$build.log" 2>&1 || { grep -E 'error|FAILED' "$build.log" | head -40; exit 1; }
meson install -C "$build" >> "$build.log" 2>&1

echo "== Package"
mkdir -p "$work/package/lib"
for library in libEGL.so.1 libGLESv2.so.2 "libgallium-$(value library).so"; do
    cp -L "$work/installed/lib/$library" "$work/package/lib/"
done
cp "$source/docs/license.rst" "$work/package/LICENSE.txt"
python3 - "$root" "$work" "$(value name)" "$(value source commit)" <<'PYTHON'
import json
import re
import subprocess
import sys
from pathlib import Path

root, work, name, commit = Path(sys.argv[1]), Path(sys.argv[2]), *sys.argv[3:]
sys.path.insert(0, str(root / "tools"))
from runtime_libs import SYSTEM, elf_dynamic

libraries = {path.name: path.read_bytes() for path in sorted((work / "package/lib").iterdir())}
# Android has had this one since its version 8.
there = {*libraries, *SYSTEM, "libsync.so", *(path.name for path in (work / "sysroot/lib").iterdir())}
for library, data in libraries.items():
    missing = set(elf_dynamic(library, data)[1]) - there
    assert not missing, f"{library} needs {sorted(missing)}"
wanted = set(re.findall(r"EGLAPI [^;(]*EGLAPIENTRY (egl\w+)", (work / "egl.h").read_text()))
llvm = next(line.split("'")[1] for line in (work / "phone.ini").read_text().splitlines() if line.startswith("ar = "))
symbols = subprocess.run([llvm.replace("llvm-ar", "llvm-nm"), "-D", "--defined-only", work / "package/lib/libEGL.so.1"], capture_output=True, text=True, check=True)
given = {line.split()[-1] for line in symbols.stdout.splitlines()}
assert len(wanted) == 44 and wanted <= given, f"EGL 1.5 of Khronos: {sorted(wanted - given)} missing"
print(f"EGL 1.5 of Khronos: {len(wanted)} functions")
(work / "package/profile.json").write_text(json.dumps({
    "type": "OpenGL", "versionName": name, "versionCode": 0,
    "description": f"EGL and Zink of Mesa, changed and built by DirectEC from {commit}", "files": [],
}, indent=2) + "\n")
PYTHON
output="$work/$version.wcp"
tar -C "$work/package" --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner -cf - . | zstd -q -19 -T0 -f -o "$output"
(cd "$work/package" && find . -type f | sort)
sha256sum "$output"
ls -l "$output"
