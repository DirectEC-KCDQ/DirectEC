#!/usr/bin/env bash
# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
set -euo pipefail
cd "$(dirname "$0")/../directec-core/ngx/shaders"
export MSYS_NO_PATHCONV=1

compiler=$(ls "/c/Program Files (x86)/Windows Kits/10/bin/"*/x64/fxc.exe | tail -n 1)
for pass in CONVERT UPSCALE; do
    "$compiler" /nologo /T cs_5_0 /E main /O3 /Qstrip_reflect /Qstrip_debug /D "$pass=1" \
        /Fo "$(echo "$pass" | tr A-Z a-z).dxbc" sgsr2.hlsl
done
python -I -c '
digest = 0xCBF29CE484222325
for line in open("sgsr2.hlsl", "rb"):
    for byte in b"".join(line.split(b"//")[0].split()):
        digest = (digest ^ byte) * 0x100000001B3 % 2**64
print(f"{digest:016x}")' | tr -d "\r" > sgsr2.digest
