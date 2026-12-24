#!/usr/bin/env bash
# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
set -euo pipefail
output=$(mkdir -p "$1" && cd "$1" && pwd)
cd "$(dirname "$0")/.."
target=x86_64-unknown-linux-gnu
python=$(command -v python3 || command -v python)
native() { if command -v cygpath > /dev/null; then cygpath -w "$1"; else echo "$1"; fi; }

cargo_home=${CARGO_HOME:-$HOME/.cargo}
flags=
for place in "$cargo_home=cargo" "$(rustc --print sysroot | tr -d '\r')=rust" "$PWD=directec"; do
    flags+="${flags:+$'\x1f'}--remap-path-prefix=$(native "${place%=*}")=${place##*=}"
done
export CARGO_ENCODED_RUSTFLAGS="$flags"
built=$(cd directec-core && cargo build --locked --release --target "$target" -p directec-shader-delivery --bin dsd \
    --message-format json | "$python" -c '
import json, sys
found = [json.loads(line).get("executable") for line in sys.stdin]
print([path for path in found if path][-1].replace(chr(92), "/"))' | tr -d '\r')

"$python" - "$built" "$output" api/repository/dsd.json directec-core/Cargo.toml <<'EOF'
import hashlib, json, pathlib, re, sys

built, output, pin, workspace = map(pathlib.Path, sys.argv[1:])
content = built.read_bytes()
version = re.search(r'^version = "(.+)"', workspace.read_text(encoding="utf-8"), re.M)[1]
digest = hashlib.sha256(content).hexdigest()
name = f"dsd-{version}-{digest[:12]}-x86_64-linux"
(output / name).write_bytes(content)
pin.write_text(json.dumps({"file": name, "sha256": digest}, indent=2) + "\n", encoding="utf-8", newline="\n")
print(output / name)
EOF
