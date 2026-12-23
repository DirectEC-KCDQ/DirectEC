#!/usr/bin/env bash
# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
set -euo pipefail
cd "$(dirname "$0")/.."

fetch() { git -C "$1" submodule update --init --depth 1 -- "${@:2}"; }

if [ ! -e third_party/fossilize/fossilize.cpp ]; then
    fetch . third_party/fossilize
fi
for needed in rapidjson cli/volk cli/SPIRV-Headers; do
    if [ -z "$(ls -A "third_party/fossilize/$needed" 2> /dev/null)" ]; then
        fetch third_party/fossilize "$needed"
    fi
done
