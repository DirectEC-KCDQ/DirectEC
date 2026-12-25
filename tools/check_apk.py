#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
"""Checks what an APK holds: usage: check_apk.py <apk>

Every library must be 64-bit ARM and load on phones with pages of 16 KiB, and
everything the application expects at runtime must be there. No tracker and no
unexpected permission may come in, even through a dependency.
"""

import json
import re
import struct
import sys
import zipfile

PAGE = 0x4000
LIBRARIES = {
    "directec",
    "directec_alsa",
    "directec_replay",
    "directec_sdl",
    "directec_trampoline",
    "directec_vulkan",
}
PROGRAMS = {"directec_ngx", "directec_steam"}
ASSETS = {
    *(f"assets/lang/{language}.json" for language in ("es", "pt", "ru")),
    *(f"assets/legal/{name}.{language}.txt" for name in ("privacy", "terms") for language in ("fr", "es", "pt", "ru")),
    "assets/runtime/catalog.json",
    "assets/runtime/runtime-libs.zip",
}
PERMISSIONS = {
    "INTERNET",
    "ACCESS_NETWORK_STATE",
    "FOREGROUND_SERVICE",
    "FOREGROUND_SERVICE_SPECIAL_USE",
    "MANAGE_EXTERNAL_STORAGE",
    "REQUEST_IGNORE_BATTERY_OPTIMIZATIONS",
    "REQUEST_INSTALL_PACKAGES",
    "VIBRATE",
    "WAKE_LOCK",
}
TRACKERS = [
    "com/umeng", "com/google/firebase", "com/google/android/gms", "com/crashlytics", "cn/jpush", "cn/jiguang",
    "com/tencent/bugly", "com/tencent/mta", "com/tencent/stat", "com/baidu/mobstat", "com/appsflyer", "com/adjust/sdk",
    "com/facebook", "com/flurry", "com/mixpanel", "com/amplitude", "io/sentry", "com/bugsnag", "com/microsoft/appcenter",
    "com/xiaomi/mipush", "com/xiaomi/push", "com/huawei/hms", "com/heytap/mcssdk", "com/vivo/push", "com/onesignal",
    "com/unity3d/ads", "com/applovin", "com/bytedance", "com/posthog", "com/segment/analytics",
]
MACHINE_AARCH64 = 183
MACHINE_AMD64 = 0x8664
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


def check_program(name: str, data: bytes) -> list[str]:
    header = struct.unpack_from("<I", data, 0x3C)[0] if data[:2] == b"MZ" else 0
    if not header or data[header : header + 4] != b"PE\0\0":
        return [f"{name}: not a program for Windows"]
    if struct.unpack_from("<H", data, header + 4)[0] != MACHINE_AMD64:
        return [f"{name}: not for x86-64"]
    return []


def strings_of(pool: bytes) -> list[str]:
    count, _, flags, start = struct.unpack_from("<4I", pool, 8)
    result = []
    for i in range(count):
        at = start + struct.unpack_from("<I", pool, 28 + 4 * i)[0]
        if flags & 0x100:
            at += 2 if pool[at] & 0x80 else 1
            length, at = (((pool[at] & 0x7F) << 8) | pool[at + 1], at + 2) if pool[at] & 0x80 else (pool[at], at + 1)
            result.append(pool[at : at + length].decode("utf-8", "replace"))
        else:
            length = struct.unpack_from("<H", pool, at)[0]
            result.append(pool[at + 2 : at + 2 + 2 * length].decode("utf-16-le", "replace"))
    return result


def permissions(manifest: bytes) -> set[str]:
    strings: list[str] = []
    asked = set()
    at = struct.unpack_from("<H", manifest, 2)[0]
    while at < len(manifest):
        kind, _, size = struct.unpack_from("<HHI", manifest, at)
        if kind == 0x0001:
            strings = strings_of(manifest[at : at + size])
        elif kind == 0x0102:
            name = strings[struct.unpack_from("<I", manifest, at + 20)[0]]
            start, length, count = struct.unpack_from("<3H", manifest, at + 24)
            for i in range(count if name.startswith("uses-permission") else 0):
                key, value = struct.unpack_from("<II", manifest, at + 16 + start + i * length + 4)
                if strings[key] == "name":
                    asked.add(strings[value].removeprefix("android.permission."))
        at += size
    return {p for p in asked if not p.endswith(".DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION")}


def check(path: str) -> list[str]:
    problems = []
    with zipfile.ZipFile(path) as apk:
        names = set(apk.namelist())
        libraries = {n for n in names if n.startswith("lib/")}
        expected = {f"lib/arm64-v8a/lib{name}.so" for name in LIBRARIES | PROGRAMS}
        problems += [f"missing: {n}" for n in sorted((expected | ASSETS) - names)]
        problems += [f"not for ARM64: {n}" for n in sorted(libraries) if not n.startswith("lib/arm64-v8a/")]
        for name in sorted(libraries):
            is_program = name.removeprefix("lib/arm64-v8a/lib").removesuffix(".so") in PROGRAMS
            problems += (check_program if is_program else check_library)(name, apk.read(name))
        if "assets/runtime/catalog.json" in names:
            json.loads(apk.read("assets/runtime/catalog.json"))
        for name in sorted(n for n in names if re.fullmatch(r"classes\d*\.dex", n)):
            code = apk.read(name)
            problems += [f"{name}: tracker {t}" for t in TRACKERS if f"L{t}/".encode() in code]
        asked = permissions(apk.read("AndroidManifest.xml"))
        problems += [f"unexpected permission: {p}" for p in sorted(asked - PERMISSIONS)]
        problems += [f"missing permission: {p}" for p in sorted(PERMISSIONS - asked)]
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
