#!/usr/bin/env bash
# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
# Keeps from the official image of the Android emulator what native programs run on: the
# linker, the C library and the libraries of the system. Its licence is that of the SDK.
# usage: android_root.sh <work folder> <archive to write>. Runs on Linux, needs sudo.
set -euo pipefail
work=$1
output=$2
image=arm64-v8a-36_r02.zip
digest=c6194eb8ace128b174ea86b5fbc0c78204147123b3b5ce6d0e3d615a06ad31d1
mkdir -p "$work"
cd "$work"
[ -f "$image" ] || curl -sSfL --retry 5 -o "$image" "https://dl.google.com/android/repository/sys-img/android/$image"
echo "$digest  $image" | sha256sum -c -
unzip -p "$image" arm64-v8a/system.img > system.img

# The disk holds a partition named "super", which holds the others.
read -r offset size < <(python3 - system.img <<'PYTHON'
import struct
import sys

disk = open(sys.argv[1], "rb")


def read(offset, size):
    disk.seek(offset)
    return disk.read(size)


entries, count, length = struct.unpack_from("<QII", read(512, 92), 72)
for index in range(count):
    entry = read(entries * 512 + index * length, length)
    if entry[56:128].decode("utf-16le").rstrip("\0") == "super":
        base = struct.unpack_from("<Q", entry, 32)[0] * 512
geometry = read(base + 4096, 52)
assert geometry[:4] == b"gDla"
tables = read(base + 3 * 4096, struct.unpack_from("<I", geometry, 40)[0])
assert tables[:4] == b"0PLA"
start = struct.unpack_from("<I", tables, 8)[0]
partitions, extents = (struct.unpack_from("<III", tables, 80 + 12 * i) for i in range(2))
for index in range(partitions[1]):
    row = start + partitions[0] + index * partitions[2]
    if tables[row : row + 36].rstrip(b"\0") == b"system":
        first, count = struct.unpack_from("<II", tables, row + 40)
        assert count == 1
        sectors, _, sector = struct.unpack_from("<QIQ", tables, start + extents[0] + first * extents[2])
        print(base + sector * 512, sectors * 512)
PYTHON
)
sudo rm -rf root mounts
mkdir -p mounts/system root/apex root/data root/dev root/linkerconfig root/proc root/sys root/system
sudo mount -o "ro,loop,offset=$offset,sizelimit=$size" system.img mounts/system
for path in bin etc/hosts etc/security fonts lib64 usr/share; do
    mkdir -p "root/system/$(dirname "$path")"
    sudo cp -a "mounts/system/system/$path" "root/system/$path"
done
for name in com.android.runtime com.android.i18n com.android.tzdata; do
    unzip -p "mounts/system/system/apex/$name.apex" apex_payload.img > "$name.img"
    mkdir -p "mounts/$name"
    sudo mount -o ro,loop "$name.img" "mounts/$name"
    sudo cp -a "mounts/$name" "root/apex/$name"
    sudo umount "mounts/$name"
done
sudo umount mounts/system
# On a phone, `init` computes it from every module of the system.
cat > ld.config.txt <<'CONFIG'
dir.system = /data
dir.system = /system
[system]
namespace.default.isolated = false
namespace.default.search.paths = /system/${LIB}
namespace.default.search.paths += /apex/com.android.i18n/${LIB}
CONFIG
sudo cp ld.config.txt root/linkerconfig/
sudo ln -s system/etc root/etc
sudo tar -C root --zstd -cf "$output.part" .
sudo chown "$(id -u)" "$output.part"
mv "$output.part" "$output"
sudo rm -rf root mounts
rm -f system.img com.android.*.img "$image"
ls -l "$output"
