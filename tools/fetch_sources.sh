#!/usr/bin/env bash
# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
# Fetches the sources compiled into DirectEC, at the commits this repository pins.
# Does nothing when they are already there.
set -euo pipefail
cd "$(dirname "$0")/.."

# Of the submodules of Fossilize, only those the build uses.
fetch() { git -C "$1" submodule update --init --depth 1 -- "${@:2}"; }

if [ ! -e third_party/fossilize/fossilize.cpp ]; then
    fetch . third_party/fossilize
fi
for needed in rapidjson cli/volk cli/SPIRV-Headers; do
    if [ -z "$(ls -A "third_party/fossilize/$needed" 2> /dev/null)" ]; then
        fetch third_party/fossilize "$needed"
    fi
done
