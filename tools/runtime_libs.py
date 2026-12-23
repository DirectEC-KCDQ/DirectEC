# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
"""Builds the package of shared libraries Wine loads at run time.

    runtime_libs.py build  <manifest.json> <cache folder> <output.zip>
    runtime_libs.py update <manifest.json> <Packages index of Termux>

`build` downloads the pinned packages, checks their digests, keeps the libraries
reachable from the roots, and refuses any library that is missing or that would
not load on phones with 16 KB pages. `update` pins the current versions.
"""

import hashlib
import io
import json
import re
import shutil
import struct
import sys
import tarfile
import urllib.request
import zipfile
from pathlib import Path, PurePosixPath

PREFIX = "data/data/com.termux/files/usr/"
# Part of Android, for every application.
SYSTEM = {"libc.so", "libdl.so", "libm.so", "liblog.so", "libandroid.so", "libEGL.so", "libGLESv2.so"}
PAGE = 0x4000
ZIP_DATE = (2026, 1, 1, 0, 0, 0)


def fetch(entry, cache):
    """Path of a pinned file, downloaded if it is not in the cache folder."""
    path = cache / entry.get("file", PurePosixPath(entry["url"]).name)
    if not path.exists():
        cache.mkdir(parents=True, exist_ok=True)
        part = path.with_name(path.name + ".part")
        with urllib.request.urlopen(entry["url"], timeout=120) as answer, part.open("wb") as file:
            shutil.copyfileobj(answer, file, 1 << 20)
        check(entry, part)
        part.replace(path)
    check(entry, path)
    return path


def download(entry, cache):
    return fetch(entry, cache).read_bytes()


def check(entry, path):
    with path.open("rb") as file:
        digest = hashlib.file_digest(file, "sha256").hexdigest()
    if digest != entry["sha256"]:
        sys.exit(f"{entry['package']}: expected {entry['sha256']}, got {digest}")


def debian_files(data):
    """Regular files and links of a .deb, by path below the prefix."""
    if data[:8] != b"!<arch>\n":
        sys.exit("not a Debian package")
    position = 8
    while position < len(data):
        name = data[position : position + 16].decode().strip().rstrip("/")
        size = int(data[position + 48 : position + 58])
        content = data[position + 60 : position + 60 + size]
        position += 60 + size + size % 2
        if name.startswith("data.tar"):
            break
    else:
        sys.exit("package without data")
    files, links = {}, {}
    with tarfile.open(fileobj=io.BytesIO(content)) as archive:
        for member in archive:
            path = member.name.removeprefix("./")
            if not path.startswith(PREFIX):
                continue
            path = path.removeprefix(PREFIX)
            if member.isfile():
                files[path] = archive.extractfile(member).read()
            elif member.issym():
                target = member.linkname.removeprefix("/" + PREFIX)
                if target == member.linkname:
                    target = str(PurePosixPath(path).parent / target)
                links[path] = target
    return files, links


def elf_dynamic(name, data):
    """Name and dependencies of a library, after checking how it is built."""
    if data[:6] != b"\x7fELF\x02\x01" or struct.unpack_from("<H", data, 18)[0] != 183:
        sys.exit(f"{name}: not a 64-bit ARM library")
    offset = struct.unpack_from("<Q", data, 32)[0]
    size, count = struct.unpack_from("<HH", data, 54)
    segments = [
        struct.unpack_from("<IIQQQQQQ", data, offset + index * size)
        for index in range(count)
    ]
    loads = [segment for segment in segments if segment[0] == 1]
    if any(segment[7] < PAGE for segment in loads):
        sys.exit(f"{name}: not aligned for 16 KB pages")

    def file_offset(address):
        for _, _, start, virtual, _, length, _, _ in loads:
            if virtual <= address < virtual + length:
                return start + address - virtual
        sys.exit(f"{name}: address outside of the file")

    entries = []
    for kind, _, start, _, _, length, _, _ in segments:
        if kind == 2:
            entries = list(struct.iter_unpack("<QQ", data[start : start + length]))
    strings = next(file_offset(value) for tag, value in entries if tag == 5)

    def text(index):
        start = strings + index
        return data[start : data.index(b"\0", start)].decode()

    needed = [text(value) for tag, value in entries if tag == 1]
    soname = next((text(value) for tag, value in entries if tag == 14), name)
    return soname, needed


def build(manifest_path, cache, output):
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    cache.mkdir(parents=True, exist_ok=True)
    libraries, licences = {}, {}
    for entry in manifest["packages"]:
        files, links = debian_files(download(entry, cache))
        for path, target in links.items():
            if target in files:
                files[path] = files[target]
        for path, data in files.items():
            pure = PurePosixPath(path)
            if pure.parent == PurePosixPath("lib") and ".so" in pure.name:
                libraries[pure.name] = (entry["package"], data)
            elif path.startswith("share/doc/") and pure.name.startswith("copyright"):
                licences.setdefault(entry["package"], {})[pure.name] = data

    contents, pending, used = {}, list(manifest["roots"]), set()
    while pending:
        name = pending.pop()
        if name in SYSTEM or f"lib/{name}" in contents:
            continue
        if name not in libraries:
            sys.exit(f"{name} is in none of the packages")
        package, data = libraries[name]
        used.add(package)
        soname, needed = elf_dynamic(name, data)
        contents[f"lib/{name}"] = data
        pending += needed
        # The linker recognises a library already loaded by this name only.
        if soname != name and soname not in SYSTEM:
            pending.append(soname)

    here = manifest_path.parent
    for path, source in manifest["files"].items():
        contents[path] = (here / source).read_bytes()
    unused = {entry["package"] for entry in manifest["packages"]} - used
    if unused:
        sys.exit(f"useless packages: {', '.join(sorted(unused))}")
    for package, texts in licences.items():
        for name, text in texts.items():
            contents[f"licenses/{package}/{name}"] = text
    version = manifest["version"]
    contents["profile.json"] = json.dumps(
        {"type": "runtime-libs", "versionName": version, "files": []}
    ).encode()

    output.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(output, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
        for path in sorted(contents):
            # Fixed dates: the same input gives the same package.
            archive.writestr(zipfile.ZipInfo(path, ZIP_DATE), contents[path],
                             zipfile.ZIP_DEFLATED, 9)
    size = output.stat().st_size
    print(f"{output.name}: {len(contents)} files, {size / 1e6:.1f} MB")


def update(manifest_path, index):
    fields = {}
    for block in index.read_text(encoding="utf-8").split("\n\n"):
        found = dict(re.findall(r"^([A-Za-z0-9-]+): (.*)$", block, re.MULTILINE))
        if "Package" in found:
            fields[found["Package"]] = found
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    for entry in manifest["packages"]:
        found = fields[entry["package"]]
        entry["version"] = found["Version"]
        entry["url"] = "https://packages.termux.dev/apt/termux-main/" + found["Filename"]
        entry["sha256"] = found["SHA256"]
    text = json.dumps(manifest, indent=2, ensure_ascii=False)
    manifest_path.write_text(text + "\n", encoding="utf-8", newline="\n")


if __name__ == "__main__":
    paths = [Path(argument) for argument in sys.argv[2:]]
    if sys.argv[1:2] == ["build"] and len(paths) == 3:
        build(*paths)
    elif sys.argv[1:2] == ["update"] and len(paths) == 2:
        update(*paths)
    else:
        sys.exit(__doc__)
