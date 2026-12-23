#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
"""Gathers the source code that has to go with programs under the LGPL.

usage: pack_sources.py <archive of sources.json> <cache folder> <output.tar.gz>

The archive holds the exact sources of every library linked in, the recipes and patches
of who built them, and what DirectEC builds them with.
"""

import io
import json
import sys
import tarfile
from pathlib import Path, PurePosixPath

from runtime_libs import fetch

ROOT = Path(__file__).resolve().parent.parent
MANIFEST = ROOT / "third_party/manifests/sources.json"
DATE = 1767225600  # 2026-01-01
CODE = (".c", ".h", ".py", ".sh", ".patch", ".html", ".m4", ".in")


def archives() -> dict:
    return json.loads(MANIFEST.read_text(encoding="utf-8"))["archives"]


def own_files(paths: list[str]) -> list[Path]:
    files = []
    for path in paths:
        source = ROOT / path
        files += sorted(p for p in source.rglob("*") if p.is_file()) if source.is_dir() else [source]
    return files


def listing(name: str, packages: list[dict]) -> str:
    lines = [f"Source code of the libraries of {name}, as DirectEC distributes them.", ""]
    lines += [f"{entry['package']} {entry['version']} ({entry['license']})\n    {entry['url']}" for entry in packages]
    return "\n".join(lines) + "\n"


def write_notices(name: str, cache: Path, output: Path, starts: tuple[str, ...]) -> None:
    """The licences and the authors in the sources of an archive."""
    with output.open("w", encoding="utf-8", newline="\n") as notices:
        for entry in archives()[name]["packages"]:
            with tarfile.open(fetch(entry, cache)) as archive:
                files = [
                    member
                    for member in archive
                    # Deeper, they are those of tests and of other projects.
                    if member.isfile()
                    and member.name.count("/") <= 3
                    and PurePosixPath(member.name).name.lower().startswith(starts)
                    and PurePosixPath(member.name).suffix.lower() not in CODE
                ]
                if not files:
                    sys.exit(f"{entry['package']}: no licence found")
                for member in files:
                    text = archive.extractfile(member).read().decode("utf-8", "replace").strip()
                    notices.write(f"\n{'=' * 80}\n{entry['package']}: {member.name}\n{'=' * 80}\n\n{text}\n")


def pack(name: str, cache: Path, output: Path) -> None:
    wanted = archives()[name]
    cache.mkdir(parents=True, exist_ok=True)

    with tarfile.open(output, "w:gz", compresslevel=1) as archive:

        def add(path: str, data: bytes) -> None:
            item = tarfile.TarInfo(f"{name}-source/{path}")
            item.size, item.mtime = len(data), DATE
            item.mode = 0o755 if data[:2] == b"#!" else 0o644
            archive.addfile(item, io.BytesIO(data))

        add("README.txt", listing(name, wanted["packages"]).encode())
        for path in own_files(wanted["files"]):
            # Git may have changed the ends of lines on Windows.
            add(path.relative_to(ROOT).as_posix(), path.read_bytes().replace(b"\r\n", b"\n"))
        for entry in wanted["packages"]:
            path = fetch(entry, cache)
            add(f"sources/{PurePosixPath(path).name}", path.read_bytes())


if __name__ == "__main__":
    if len(sys.argv) != 4 or sys.argv[1] not in archives():
        sys.exit(__doc__)
    pack(sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3]))
