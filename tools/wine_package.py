# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
"""What build_wine.sh needs around the compilation of Wine.

    wine_package.py sysroot   <cache folder> <sysroot>
    wine_package.py toolchain <cache folder>
    wine_package.py gstreamer <cache folder> <GStreamer> <list of plugins>
    wine_package.py assemble  <cache folder> <installed Wine> <sysroot> <GStreamer> <package folder>

`sysroot` unpacks the pinned Android libraries Wine is compiled against, and
`toolchain` prints the archive of the pinned compiler for Windows. `gstreamer` unpacks
what winegstreamer.so is linked with; the plugins are those of the header that registers
them. `assemble` keeps what games need, adds the libraries, the fonts, the keyboard layouts
and the licences, and refuses anything that would not load on a phone.
"""

import json
import re
import shutil
import sys
import tarfile
import zipfile
from pathlib import Path, PurePosixPath

from runtime_libs import PREFIX, SYSTEM, debian_files, download, elf_dynamic, fetch

ROOT = Path(__file__).resolve().parent.parent
MANIFESTS = ROOT / "third_party/manifests"
# Provided by DirectEC under these names, see directec-core/runtime/src/layout.rs.
SHIMS = {"libasound.so", "libvulkan.so.1", "libSDL2-2.0.so"}
NEEDED = ("ntdll.so", "win32u.so", "winewayland.so", "winevulkan.so", "winealsa.so", "winebus.so", "winegstreamer.so", "wine")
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


def gstreamer(cache, root, plugins):
    """The official archive holds four processors and every plugin: a gigabyte."""
    cache.mkdir(parents=True, exist_ok=True)
    entry = read("wine.json")["gstreamer"]
    names = re.findall(r"^ *X\((\w+)\)", plugins.read_text(encoding="utf-8"), re.MULTILINE)
    wanted = {f"lib/gstreamer-1.0/libgst{name}.a" for name in names}
    wanted |= {f"lib/lib{name}.a" for name in entry["libraries"]}
    folders = ("include/gstreamer-1.0/", "include/glib-2.0/", "lib/gstreamer-1.0/include/", "lib/glib-2.0/include/")
    folders += tuple(f"share/licenses/{name}/" for name in entry["licenses"])
    content = "\n".join([entry["sha256"], *sorted(wanted), *folders])
    stamp = root / "content.txt"
    if stamp.exists() and stamp.read_text(encoding="utf-8") == content:
        return
    shutil.rmtree(root, ignore_errors=True)
    archive_path = fetch(entry, cache)
    found = set()
    with tarfile.open(archive_path, "r|xz") as archive:
        for member in archive:
            path = member.name.removeprefix("./").removeprefix("arm64/")
            if path != member.name.removeprefix("./") and member.isfile() and (path in wanted or path.startswith(folders)):
                write(root / path, archive.extractfile(member).read())
                found.add(path)
    licenses = {f"share/licenses/{name}/" for name in entry["licenses"]}
    missing = wanted - found | {folder for folder in licenses if not any(path.startswith(folder) for path in found)}
    if missing:
        sys.exit(f"GStreamer has no {', '.join(sorted(missing))}")
    write(stamp, content.encode())
    archive_path.unlink()


def unpacked(path):
    """Content of the files of an archive, by name."""
    if path.suffix == ".zip":
        with zipfile.ZipFile(path) as archive:
            return {PurePosixPath(name).name: archive.read(name) for name in archive.namelist() if name[-1] != "/"}
    with tarfile.open(path) as archive:
        members = [member for member in archive if member.isfile()]
        return {PurePosixPath(member.name).name: archive.extractfile(member).read() for member in members}


def assemble(cache, installed, root, media, package):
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
    for entry in manifest["fonts"]:
        files = unpacked(fetch(entry, cache))
        # Programs open the fonts of Windows by the names of their files.
        for name, original in entry["files"].items():
            write(package / "share/wine/fonts" / name, files[original])
        # The others have it in the fonts themselves.
        if "LICENSE" in files:
            write(package / "licenses" / entry["package"] / "LICENSE", files["LICENSE"])
    for name in manifest["gstreamer"]["licenses"]:
        shutil.copytree(media / "share/licenses" / name, package / "licenses" / name, dirs_exist_ok=True)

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
        # See patches/copyleft-export/wine/0009-android-shared-files.patch.
        "wine": {"binPath": "bin", "libPath": "lib", "sharesFiles": True},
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
        case ["gstreamer"], 3:
            gstreamer(*paths)
        case ["assemble"], 5:
            assemble(*paths)
        case _:
            sys.exit(__doc__)
