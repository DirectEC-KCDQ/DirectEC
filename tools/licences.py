#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
# Copyright (c) 2026 Spetnaz971.
"""Writes the licences of everything inside the application, which shows them.

usage: licences.py <cache folder of runtime_libs.py> <output.txt>

What is inside comes from Cargo, from the dependencies of Gradle and from
runtime-libs.json, so that a new library cannot be forgotten: without a licence, this fails.
"""

import json
import re
import subprocess
import sys
import tomllib
from pathlib import Path, PurePosixPath

from runtime_libs import debian_files, download

ROOT = Path(__file__).resolve().parent.parent
SOURCES = """Direct’EC © 2026 SpetNaz971
Les sources libres sont proposées sous GPL-3.0-only. DirectEC Cores et Direct Shader Delivery
restent sous licence propriétaire. Les composants tiers conservent leurs licences.
Sources des bibliothèques LGPL à fournir au même emplacement que l’APK :
RuntimeLibs-1.0-DirectEC-source.tar.gz. Les droits de remplacement et de débogage
prévus par les licences applicables sont préservés."""
NAMES = ("license", "licence", "copying", "copyright", "notice", "unlicense")
INCLUDED = (
    "MIT-Fossilize", "MIT-miniz", "MIT-RapidJSON", "MIT-volk", "MIT-SPIRV-Headers",
    "MIT-Fluent-Emoji", "MIT-FidelityFX", "BSD-3-Clause-SGSR2",
    *sorted(text.stem for text in (ROOT / "licenses").glob("OFL-*.txt")),
)
COMMON = {
    "LGPL-2.1-or-later": ("LGPL-VKD3D-Proton",),
    "LGPL-3.0-or-later OR GPL-2.0-or-later": ("LGPL-3.0", "GPL-3.0"),
    "FTL": ("FTL-FreeType",),
    "Apache-2.0 WITH LLVM-exception": ("Apache-LLVM",),
}
APACHE = ("androidx.", "org.jetbrains.kotlin")


def own_text(name: str) -> str:
    return (ROOT / "licenses" / f"{name}.txt").read_text(encoding="utf-8").strip()


def crates() -> list[dict]:
    command = ("cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", "aarch64-linux-android")
    answer = subprocess.run(command, cwd=ROOT / "directec-core", capture_output=True, encoding="utf-8", check=True)
    metadata = json.loads(answer.stdout)
    packages = {package["id"]: package for package in metadata["packages"]}
    nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}
    found, waiting = set(), list(metadata["workspace_members"])
    while waiting:
        name = waiting.pop()
        if name in found or any("proc-macro" in target["kind"] for target in packages[name]["targets"]):
            continue
        found.add(name)
        waiting += [d["pkg"] for d in nodes[name]["deps"] if any(kind["kind"] is None for kind in d["dep_kinds"])]
    return sorted((packages[name] for name in found if packages[name]["source"]), key=lambda p: (p["name"], p["version"]))


def crate_text(crate: dict) -> str:
    folder = Path(crate["manifest_path"]).parent
    files = [path for path in sorted(folder.iterdir()) if path.is_file() and path.name.lower().startswith(NAMES)]
    if not files:
        copy = f"{crate['license']}-{crate['name']}"
        return own_text(copy) if (ROOT / "licenses" / f"{copy}.txt").exists() else ""
    mit = [path for path in files if "MIT" in path.name]
    if mit and " AND " not in crate["license"]:
        files = mit
    return "\n\n".join(path.read_text(encoding="utf-8").strip() for path in files)


def android_libraries() -> list[str]:
    text = (ROOT / "android-app/app/build.gradle.kts").read_text(encoding="utf-8")
    used = re.findall(r"^\s+implementation\((?:platform\()?libs\.([\w.]+)", text, re.MULTILINE)
    versions = tomllib.loads((ROOT / "android-app/gradle/libs.versions.toml").read_text(encoding="utf-8"))
    libraries = {name.replace("-", "."): entry["module"] for name, entry in versions["libraries"].items()}
    names = sorted(libraries[name] for name in used)
    unknown = [name for name in names if not name.startswith(APACHE)]
    if unknown or not names:
        sys.exit(f"licence to be checked: {unknown}")
    return names


def termux_text(entry: dict, cache: Path) -> str:
    files, links = debian_files(download(entry, cache))
    files |= {path: files[target] for path, target in links.items() if target in files}
    own = [p for p in sorted(files) if p.startswith("share/doc/") and PurePosixPath(p).name.lower().startswith(NAMES)]
    if own:
        return "\n\n".join(files[path].decode("utf-8", "replace").strip() for path in own)
    texts = ("BSD-zstd",) if entry["package"] == "zstd" else COMMON.get(entry["license"], ())
    return "\n\n".join(own_text(name) for name in texts)


def main(cache: Path, output: Path) -> None:
    parts = [(f"{c['name']} {c['version']}", c["license"], crate_text(c)) for c in crates()]
    apache = next(text for name, licence, text in parts if licence == "Apache-2.0" and "Apache License" in text)
    parts.append((", ".join(android_libraries()), "Apache-2.0", apache))
    for filename in ("LICENSE.scope", "LICENSE.proprietary", "LICENSE"):
        parts.append(("DirectEC", filename, (ROOT / filename).read_text(encoding="utf-8").strip()))
    parts.append(("Android robot (Google)", "CC BY 3.0", "The Android robot is reproduced or modified from work created and shared by Google and used according to terms described in the Creative Commons 3.0 Attribution License. https://creativecommons.org/licenses/by/3.0/"))
    for name in INCLUDED:
        licence, project = name.split("-", 1)
        parts.append((project, licence, own_text(name)))
    parts.append(("Noto Animated Emoji (Google)", "CC-BY-4.0", own_text("CC-BY-4.0")))
    manifest = json.loads((ROOT / "third_party/manifests/runtime-libs.json").read_text(encoding="utf-8"))
    for entry in manifest["packages"]:
        parts.append((f"{entry['package']} {entry['version']}", entry["license"], termux_text(entry, cache)))
    missing = [name for name, _, text in parts if not text]
    if missing:
        sys.exit(f"no licence found: {', '.join(missing)}")

    by_text: dict[str, list[str]] = {}
    for name, licence, text in parts:
        by_text.setdefault(text.replace("\r\n", "\n"), []).append(f"{name} ({licence})")
    with output.open("w", encoding="utf-8", newline="\n") as file:
        file.write(f"{SOURCES}\n\n\n")
        for text, names in by_text.items():
            file.write("■ " + "\n■ ".join(names) + f"\n\n{text}\n\n\n")
    print(f"{output.name}: {len(parts)} projects, {len(by_text)} texts, {output.stat().st_size / 1e3:.0f} kB")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    sys.stdout.reconfigure(encoding="utf-8")
    main(Path(sys.argv[1]), Path(sys.argv[2]))
