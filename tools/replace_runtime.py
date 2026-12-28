# SPDX-License-Identifier: GPL-3.0-only

from pathlib import Path
import argparse
import io
import zipfile

def replace_runtime(apk: Path, library: Path, output: Path) -> None:
    name = "lib/" + library.name
    runtime = "assets/runtime/runtime-libs.zip"
    data = library.read_bytes()
    if data[:6] != b"\x7fELF\x02\x01" or data[18:20] != b"\xb7\x00":
        raise ValueError("An ARM64 little-endian ELF library is required")
    with zipfile.ZipFile(apk) as original:
        packed = io.BytesIO()
        with zipfile.ZipFile(io.BytesIO(original.read(runtime))) as old:
            if name not in old.namelist() or not library.name.startswith("lib"):
                raise ValueError("Use the original library filename")
            with zipfile.ZipFile(packed, "w") as new:
                for entry in old.infolist():
                    new.writestr(entry, data if entry.filename == name else old.read(entry))
        with zipfile.ZipFile(output, "x") as unsigned:
            for entry in original.infolist():
                path = entry.filename
                if path.upper().startswith("META-INF/") and path.upper().endswith((".SF", ".RSA", ".DSA", ".EC", ".MF")):
                    continue
                unsigned.writestr(entry, packed.getvalue() if path == runtime else original.read(entry))

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Replace one shared runtime library for local LGPL testing. Output requires alignment and your own test signature.")
    for arg in ("apk", "library", "output"):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    replace_runtime(args.apk, args.library, args.output)
