#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
"""Checks what an APK holds: usage: check_apk.py <apk>

Every library must be 64-bit ARM and load on phones with pages of 16 KiB, and
everything the application expects at runtime must be there.
"""

import json
import struct
import sys
import zipfile

PAGE = 0x4000
LIBRARIES = {"directec", "directec_alsa", "directec_sdl", "directec_trampoline", "directec_vulkan"}
ASSETS = {"assets/runtime/catalog.json", "assets/runtime/runtime-libs.zip"}
MACHINE_AARCH64 = 183
PT_LOAD = 1


def check_library(name: str, data: bytes) -> list[str]:
    if data[:5] != b"\x7fELF\x02":
        return [f"{name}: not a 64-bit ELF"]
    if struct.unpack_from("<H", data, 18)[0] != MACHINE_AARCH64:
        return [f"{name}: not for ARM64"]
    table = struct.unpack_from("<Q", data, 32)[0]
    size, count = struct.unpack_from("<HH", data, 54)
    problems = []
    for i in range(count):
        kind = struct.unpack_from("<I", data, table + i * size)[0]
        alignment = struct.unpack_from("<Q", data, table + i * size + 48)[0]
        if kind == PT_LOAD and (alignment < PAGE or alignment % PAGE):
            problems.append(f"{name}: segment aligned on {alignment:#x}")
    return problems


def check(path: str) -> list[str]:
    problems = []
    with zipfile.ZipFile(path) as apk:
        names = set(apk.namelist())
        libraries = {n for n in names if n.startswith("lib/")}
        expected = {f"lib/arm64-v8a/lib{name}.so" for name in LIBRARIES}
        problems += [f"missing: {n}" for n in sorted((expected | ASSETS) - names)]
        problems += [f"not for ARM64: {n}" for n in sorted(libraries) if not n.startswith("lib/arm64-v8a/")]
        for name in sorted(libraries):
            problems += check_library(name, apk.read(name))
        if "assets/runtime/catalog.json" in names:
            json.loads(apk.read("assets/runtime/catalog.json"))
        # Components made by others are downloaded by the player, never shipped.
        problems += [f"must not be shipped: {n}" for n in sorted(names) if n.lower().endswith((".exe", ".dll", ".msi"))]
    return problems


def main() -> int:
    if len(sys.argv) != 2 or not sys.argv[1]:
        print(__doc__, file=sys.stderr)
        return 2
    problems = check(sys.argv[1])
    for problem in problems:
        print(problem, file=sys.stderr)
    if not problems:
        print(f"{sys.argv[1]}: OK")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
