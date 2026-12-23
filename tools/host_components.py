#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
"""Hosts the components of the catalogue in the release `components` of its API.

usage: host_components.py [--dry-run] <work folder>

Each component comes from its `origin`, is checked against its digest, then uploaded
once: a hosted file never changes. The notices of its authors go with it, as does the
source code of those under the GPL or the LGPL. What DirectEC builds has no `origin`: it is
taken from the work folder. Needs `git` and an authenticated `gh`.
"""

import hashlib
import json
import os
import shutil
import subprocess
import sys
import tarfile
import urllib.request
from pathlib import Path

from build_api import HOST, HOSTED_TAG, ROOT, Invalid, check_catalog, is_copyleft, require
from pack_sources import archives, pack
from pack_sources import write_notices as write_packed_notices

REPOSITORY = HOST.removeprefix("https://github.com/").split("/releases/")[0]
NOTICES = ("license", "licence", "copying", "copyright", "notice", "authors")
NOTES = """Composants que DirectEC télécharge à la demande. Ils ne sont pas de DirectEC : chacun
appartient à ses auteurs et garde sa licence.

- Chaque fichier est identique à celui de son éditeur : le champ `origin` du catalogue
  donne son adresse d'origine, `sha256` son empreinte. Sans `origin`, il est construit par
  DirectEC : ses correctifs et ses outils sont dans son archive `*-source.tar.gz`.
- Les fichiers `*-notices.txt` reprennent les licences des auteurs.
- Les fichiers `*-source.tar.gz` sont le code source complet des composants sous LGPL ;
  `runtime-libs-1` est celui des bibliothèques contenues dans l'application.
"""


def run(*command: str, folder: Path | None = None) -> str:
    result = subprocess.run(command, cwd=folder, capture_output=True, text=True, encoding="utf-8", check=False)
    require(result.returncode == 0, f"{' '.join(command[:3])}: {result.stderr.strip()[-400:]}")
    return result.stdout


def digest(path: Path) -> str:
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def fetch(entry: dict, target: Path) -> None:
    is_there = target.exists() and digest(target) == entry["sha256"]
    require(is_there or "origin" in entry, f"{entry['id']}: put what was built in the work folder")
    if not is_there:
        request = urllib.request.Request(entry["origin"], headers={"User-Agent": "DirectEC"})
        with urllib.request.urlopen(request, timeout=60) as answer, target.open("wb") as file:
            shutil.copyfileobj(answer, file)
    require(target.stat().st_size == entry["bytes"], f"{entry['id']}: unexpected size")
    require(digest(target) == entry["sha256"], f"{entry['id']}: unexpected content")


def checkout(source: dict, folder: Path) -> None:
    """The exact commit, with the projects it includes but not its test programs."""
    if (folder / ".complete").exists():
        return
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    run("git", "init", "-q", folder=folder)
    run("git", "fetch", "-q", "--depth", "1", source["repository"], source["commit"], folder=folder)
    run("git", "checkout", "-q", "FETCH_HEAD", folder=folder)
    if (folder / ".gitmodules").exists():
        listed = run("git", "config", "-f", ".gitmodules", "--get-regexp", r"\.path$", folder=folder)
        paths = [line.split(" ", 1)[1] for line in listed.splitlines()]
        # Relative addresses start from the one of the project.
        run("git", "remote", "add", "origin", source["repository"], folder=folder)
        wanted = [path for path in paths if not path.endswith("-bins")]
        update = ("git", "submodule", "update", "-q", "--init", "--recursive", "--depth", "1", "--")
        run(*update, *wanted, folder=folder)
    (folder / ".complete").touch()


def write_notices(source: dict, folder: Path, target: Path) -> None:
    files = [
        path
        for path in sorted(folder.rglob("*"))
        if path.is_file()
        and ".git" not in path.relative_to(folder).parts
        and path.name.lower().startswith(NOTICES)
        and path.suffix.lower() in ("", ".txt", ".md", ".rst", ".mit", ".apache")
    ]
    # Mesa keeps its licences in a folder.
    files += [path for path in sorted((folder / "licenses").rglob("*")) if path.is_file() and path not in files]
    require(bool(files), f"{source['repository']}: no licence found")
    with target.open("w", encoding="utf-8", newline="\n") as output:
        output.write(f"{source['repository']}\n{source['commit']}\n")
        for path in files:
            text = path.read_text(encoding="utf-8", errors="replace").strip()
            output.write(f"\n{'=' * 80}\n{path.relative_to(folder).as_posix()}\n{'=' * 80}\n\n{text}\n")


def write_source(folder: Path, name: str, target: Path) -> None:
    def keep(item: tarfile.TarInfo) -> tarfile.TarInfo | None:
        if ".git" in item.name.split("/") or item.name.endswith("/.complete"):
            return None
        # Windows forgets which files are programs.
        if item.isfile():
            with (folder.parent / item.name).open("rb") as file:
                item.mode = 0o755 if file.read(2) == b"#!" else 0o644
        item.uid = item.gid = 0
        item.uname = item.gname = ""
        return item

    with tarfile.open(target, "w:gz") as archive:
        archive.add(folder, arcname=name, filter=keep)


def hosted_files() -> dict[str, str] | None:
    """Digests by name, `None` without release."""
    releases = json.loads(run("gh", "api", f"repos/{REPOSITORY}/releases?per_page=100"))
    release = next((r for r in releases if r["tag_name"] == HOSTED_TAG), None)
    if release is None:
        return None
    pages = run("gh", "api", "--paginate", "--slurp", f"repos/{REPOSITORY}/releases/{release['id']}/assets?per_page=100")
    assets = [asset for page in json.loads(pages) for asset in page]
    return {a["name"]: (a.get("digest") or "").removeprefix("sha256:") for a in assets if a["state"] == "uploaded"}


def prepare(catalog: dict, hosted: dict[str, str], work: Path) -> list[Path]:
    """Files to upload. A component goes last: nobody finds it without its notices."""
    notices, components = [], []
    # What DirectEC builds from many projects, for this release or inside of its package.
    for name in archives():
        for extra in (work / f"{name}-notices.txt", work / f"{name}-source.tar.gz"):
            if extra.name in hosted:
                continue
            if extra.suffix == ".txt":
                write_packed_notices(name, work / "downloads", extra, NOTICES)
            else:
                pack(name, work / "downloads", extra)
            notices.append(extra)
    for entry in catalog["components"]:
        if not entry["url"].startswith(HOST):
            continue
        name = entry["url"].removeprefix(HOST)
        if name in hosted:
            require(hosted[name] == entry["sha256"], f"{name}: hosted with another content")
        else:
            fetch(entry, work / name)
            components.append(work / name)
        source = entry["source"]
        if source["name"] in archives():
            continue
        wanted = [f"{source['name']}-notices.txt"]
        if is_copyleft(entry):
            wanted.append(f"{source['name']}-source.tar.gz")
        for extra in wanted:
            target = work / extra
            if extra in hosted or target in notices:
                continue
            folder = work / "source" / source["name"]
            checkout(source, folder)
            if extra.endswith(".txt"):
                write_notices(source, folder, target)
            else:
                write_source(folder, source["name"], target)
            notices.append(target)
    return notices + components


def main() -> int:
    arguments = sys.argv[1:]
    is_dry = arguments[:1] == ["--dry-run"]
    arguments = arguments[is_dry:]
    if len(arguments) != 1:
        print(__doc__, file=sys.stderr)
        return 2
    work = Path(arguments[0]).absolute()
    work.mkdir(parents=True, exist_ok=True)
    # Included projects only read this file. Windows needs the first setting, and must
    # not change the ends of lines.
    settings = work / "gitconfig"
    settings.write_text("[core]\n\tlongpaths = true\n\tautocrlf = false\n", encoding="utf-8")
    os.environ["GIT_CONFIG_GLOBAL"] = str(settings)
    try:
        catalog = json.loads((ROOT / "third_party/manifests/catalog.json").read_text(encoding="utf-8"))
        check_catalog(catalog)
        hosted = hosted_files()
        files = prepare(catalog, hosted or {}, work)
        for file in files:
            print(f"{'would host' if is_dry else 'hosting'} {file.name} ({file.stat().st_size} bytes)")
        if is_dry:
            return 0
        if hosted is None:
            notes = work / "notes.md"
            notes.write_text(NOTES, encoding="utf-8", newline="\n")
            run("gh", "release", "create", HOSTED_TAG, "-R", REPOSITORY, "--latest=false",
                "--title", "Composants", "--notes-file", str(notes))
        for file in files:
            run("gh", "release", "upload", HOSTED_TAG, str(file), "-R", REPOSITORY)
        # What GitHub received is what was checked here.
        received = hosted_files() or {}
        for file in files:
            require(received.get(file.name) == digest(file), f"{file.name}: damaged by the upload")
        print(f"{len(files)} files added, {len(received)} hosted")
        return 0
    except (Invalid, OSError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
    sys.exit(main())
