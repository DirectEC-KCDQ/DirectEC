#!/usr/bin/env bash
# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
# Builds the Wine of Proton for Android from the sources of Valve, with the patches of
# patches/copyleft-export/wine. Runs on Linux (x86-64). usage: build_wine.sh <work folder>
# Needs: ANDROID_NDK_HOME, a C compiler, autoconf, bison, flex, perl, pkg-config,
# wayland-scanner, FreeType, zstd. Uses ccache if there is one.
set -euo pipefail
mkdir -p "$1"
work=$(cd "$1" && pwd)
root=$(cd "$(dirname "$0")/.." && pwd)
manifest="$root/third_party/manifests/wine.json"
value() {
    python3 -c 'import functools, json, sys
print(functools.reduce(lambda part, key: part[key], sys.argv[2:], json.load(open(sys.argv[1]))))' "$manifest" "$@"
}
package() { python3 "$root/tools/wine_package.py" "$@"; }
jobs=$(nproc)

echo "== Sources"
source="$work/source"
if [ ! -d "$source" ]; then
    git init -q "$source.new"
    git -C "$source.new" fetch -q --depth 1 "$(value source url)" "$(value source commit)"
    git -C "$source.new" checkout -q FETCH_HEAD
    for patch in "$root"/patches/copyleft-export/wine/*.patch; do
        echo "$(basename "$patch")"
        git -C "$source.new" apply --whitespace=nowarn "$patch"
    done
    (cd "$source.new" && XDG_CACHE_HOME="$work/cache" ./autogen.sh > "$work/autogen.log" 2>&1) ||
        { tail -40 "$work/autogen.log"; exit 1; }
    mv "$source.new" "$source"
fi

echo "== Test of the patches"
for name in fsync_android routes_android; do
    cc -O2 -Wall -Werror -pthread -I"$source/include" -I"$source/dlls/nsiproxy.sys" -o "$work/$name" \
        "$root/patches/copyleft-export/wine/tests/$name.c"
    "$work/$name"
done

echo "== Libraries and compilers"
sysroot="$work/sysroot"
package sysroot "$work/downloads" "$sysroot"
if [ ! -d "$work/mingw" ]; then
    mkdir -p "$work/mingw.new"
    tar -xf "$(package toolchain "$work/downloads")" -C "$work/mingw.new" --strip-components=1
    mv "$work/mingw.new" "$work/mingw"
fi
media="$work/downloads/gstreamer"
package gstreamer "$work/downloads" "$media" "$source/dlls/winegstreamer/plugins_android.h"

echo "== Tools"
tools="$work/tools"
mkdir -p "$tools"
if [ ! -f "$tools/Makefile" ]; then
    (cd "$tools" && "$source/configure" --enable-win64 --disable-tests --without-x --without-wayland \
        > configure.log 2>&1) || { tail -40 "$tools/configure.log"; exit 1; }
fi
make -C "$tools" -j"$jobs" __tooldeps__ nls/all > "$tools/make.log" 2>&1 || { tail -40 "$tools/make.log"; exit 1; }

echo "== Wine"
llvm="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
compiler="$llvm/aarch64-linux-android31-clang"
path="$work/mingw/bin:$PATH"
if command -v ccache > /dev/null; then
    # Found first, ccache runs the next compiler of the same name.
    mkdir -p "$work/ccache-bin"
    ln -sf "$(command -v ccache)" "$work/ccache-bin/clang"
    path="$work/ccache-bin:$path"
    compiler="ccache $compiler"
fi
build="$work/build"
mkdir -p "$build"
if [ ! -f "$build/Makefile" ]; then
    # Names of the libraries that DirectEC provides: see directec-core/runtime/src/layout.rs.
    # libEGL.so.1 is the name of Mesa: libEGL.so would be that of Android, without OpenGL.
    # Without --rosegment, the NDK makes a wine-preloader of 2 GB.
    # GStreamer is only for winegstreamer.so, which keeps what it uses of it.
    media_flags=""
    for folder in include/gstreamer-1.0 lib/gstreamer-1.0/include include/glib-2.0 lib/glib-2.0/include; do
        media_flags+=" -I$media/$folder"
    done
    media_libs="-L$media/lib -Wl,--gc-sections -Wl,--exclude-libs,ALL -Wl,--start-group"
    media_libs+=" $(find "$media/lib" -name '*.a' | sort | tr '\n' ' ')-Wl,--end-group"
    media_libs+=" -lEGL -lGLESv2 -landroid -llog -latomic -ldl -lm"
    # No phone has larger pages. The usual alignment, 64 KB, triples the size of small libraries.
    alignment="-Wl,--section-alignment,0x4000,--file-alignment,0x4000"
    (cd "$build" && PATH="$path" \
        CC="$compiler" AR="$llvm/llvm-ar" RANLIB="$llvm/llvm-ranlib" STRIP="$llvm/llvm-strip" \
        CFLAGS="-O2" CROSSCFLAGS="-O2" CPPFLAGS="-I$sysroot/include" \
        aarch64_LDFLAGS="$alignment" arm64ec_LDFLAGS="$alignment" \
        LDFLAGS="-L$sysroot/lib -Wl,-rpath-link,$sysroot/lib -Wl,-z,max-page-size=16384 -Wl,--rosegment" \
        PKG_CONFIG="$(command -v pkg-config)" PKG_CONFIG_LIBDIR="$sysroot/lib/pkgconfig:$sysroot/share/pkgconfig" \
        ac_cv_lib_soname_vulkan="libvulkan.so.1" ac_cv_lib_soname_SDL2="libSDL2-2.0.so" \
        ac_cv_lib_soname_EGL="libEGL.so.1" \
        GSTREAMER_CFLAGS="$media_flags" GSTREAMER_LIBS="$media_libs" \
        "$source/configure" --host=aarch64-linux-android --with-wine-tools="$tools" \
        --prefix=/wine --exec-prefix=/wine --libdir=/wine/lib \
        --enable-archs=arm64ec,aarch64,i386 --with-mingw=clang --disable-tests \
        enable_wineandroid_drv=no ac_cv_path_GRADLE=no enable_amd_ags_x64=no \
        --with-wayland --with-vulkan --with-opengl --with-alsa --with-sdl --with-freetype --with-fontconfig \
        --with-gnutls --with-gcrypt --without-x --without-capi --without-cups --without-dbus --without-ffmpeg \
        --without-gphoto --with-gstreamer --without-krb5 --without-netapi --without-opencl --without-oss \
        --without-pcap --without-pcsclite --without-pulse --without-sane --without-udev --without-unwind \
        --without-usb --without-v4l2 > configure.log 2>&1) || { tail -60 "$build/configure.log"; exit 1; }
    grep -A3 -i "^configure: .*\(warning\|not found\|won't\)" "$build/configure.log" || true
fi
PATH="$path" make -C "$build" -k -j"$jobs" > "$build/make.log" 2>&1 ||
    { grep -nE 'error:|Error [0-9]|undefined' "$build/make.log" | head -60; tail -20 "$build/make.log"; exit 1; }
rm -rf "$work/installed" "$work/package"
PATH="$path" make -C "$build" install-lib DESTDIR="$work/installed" > "$build/install.log" 2>&1 ||
    { tail -40 "$build/install.log"; exit 1; }

echo "== Package"
installed="$work/installed/wine"
find "$installed/lib/wine/aarch64-unix" "$installed/bin/wineserver" -type f ! -name '*.a' \
    -exec "$llvm/llvm-strip" --strip-unneeded {} +
find "$installed/lib/wine" -path '*-windows/*' -type f ! -name '*.a' \
    -exec "$work/mingw/bin/llvm-strip" --strip-debug {} + 2> /dev/null || true
package assemble "$work/downloads" "$installed" "$sysroot" "$media" "$work/package"
cp "$source/LICENSE" "$source/COPYING.LIB" "$work/package/"
output="$work/$(value version).wcp"
tar -C "$work/package" --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner -cf - . |
    zstd -q -19 -T0 -f -o "$output"
sha256sum "$output"
ls -l "$output"
