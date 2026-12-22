# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
"""What build_wine.sh needs around the compilation of Wine.

    wine_package.py sysroot   <cache folder> <sysroot>
    wine_package.py toolchain <cache folder>
    wine_package.py assemble  <installed Wine> <sysroot> <package folder>

`sysroot` unpacks the pinned Android libraries Wine is compiled against, and
`toolchain` prints the archive of the pinned compiler for Windows. `assemble` keeps
what games need, adds the libraries and the keyboard layouts, and refuses anything
that would not load on a phone.
"""

import json
import shutil
import sys
from pathlib import Path, PurePosixPath

from runtime_libs import PREFIX, SYSTEM, debian_files, download, elf_dynamic

ROOT = Path(__file__).resolve().parent.parent
MANIFESTS = ROOT / "third_party/manifests"
# Provided by DirectEC under these names, see directec-core/runtime/src/layout.rs.
SHIMS = {"libasound.so", "libvulkan.so.1", "libSDL2-2.0.so"}
NEEDED = ("ntdll.so", "win32u.so", "winewayland.so", "winevulkan.so", "winealsa.so", "winebus.so", "wine")
# Libraries for compilers are of no use to games, and Android cannot start the preloader.
USELESS = (".a", ".def")
PRELOADER = "wine-preloader"


def read(name):
    return json.loads((MANIFESTS / name).read_text(encoding="utf-8"))


def write(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)


def sysroot(cache, root):
    cache.mkdir(parents=True, exist_ok=True)
    for entry in read("runtime-libs.json")["packages"] + read("wine.json")["packages"]:
        files, links = debian_files(download(entry, cache))
        for path, target in links.items():
            if target in files:
                files[path] = files[target]
        for path, data in files.items():
            if path.endswith(".pc"):
                data = data.replace(b"/" + PREFIX.rstrip("/").encode(), str(root).encode())
            write(root / path, data)


def assemble(installed, root, package):
    manifest = read("wine.json")
    wine = installed / "lib/wine"
    for folder in ("aarch64-unix", "aarch64-windows", "i386-windows"):
        for source in sorted((wine / folder).iterdir()):
            if source.is_file() and source.suffix not in USELESS and source.name != PRELOADER:
                write(package / "lib/wine" / folder / source.name, source.read_bytes())
    write(package / "bin/wineserver", (installed / "bin/wineserver").read_bytes())
    shutil.copytree(installed / "share/wine", package / "share/wine", dirs_exist_ok=True)
    layouts = next(p for p in (root / "share/xkeyboard-config-2", root / "share/X11/xkb") if p.is_dir())
    shutil.copytree(layouts, package / "share/X11/xkb", dirs_exist_ok=True)
    for name in manifest["libraries"]:
        write(package / "lib" / name, (root / "lib" / name).read_bytes())

    unix = package / "lib/wine/aarch64-unix"
    missing = [name for name in NEEDED if not (unix / name).exists()]
    if missing:
        sys.exit(f"Wine was built without {', '.join(missing)}")
    ours = {path.name for path in unix.iterdir()} | set(manifest["libraries"])
    phone = {path.name for path in (root / "lib").iterdir()}
    binaries = [*unix.iterdir(), *(package / "lib").glob("*.so"), package / "bin/wineserver"]
    used = set()
    for path in binaries:
        used |= set(elf_dynamic(path.name, path.read_bytes())[1])
    # The other libraries are those of runtime-libs.json, checked when it is built.
    unknown = used - ours - SYSTEM - SHIMS - phone
    if unknown:
        sys.exit(f"nobody provides {', '.join(sorted(unknown))}")
    print("libraries of the phone and of DirectEC:", ", ".join(sorted(used - ours)))

    profile = {
        "type": "Proton",
        "versionName": manifest["version"],
        "description": f"Wine of Proton, built by DirectEC from {manifest['source']['commit']}",
        "files": [],
        "wine": {"binPath": "bin", "libPath": "lib"},
    }
    write(package / "profile.json", json.dumps(profile, indent=2).encode())


if __name__ == "__main__":
    paths = [Path(argument).absolute() for argument in sys.argv[2:]]
    match sys.argv[1:2], len(paths):
        case ["sysroot"], 2:
            sysroot(*paths)
        case ["toolchain"], 1:
            paths[0].mkdir(parents=True, exist_ok=True)
            entry = read("wine.json")["toolchain"]
            download(entry, paths[0])
            print(paths[0] / PurePosixPath(entry["url"]).name)
        case ["assemble"], 3:
            assemble(*paths)
        case _:
            sys.exit(__doc__)
