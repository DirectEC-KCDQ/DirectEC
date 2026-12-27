#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
"""Builds the public API of DirectEC: static files, described in docs/API.md.

usage: build_api.py [--releases <file>] <output folder>
       build_api.py --check

`--releases` takes the answer of GitHub to `GET /repos/{owner}/{repo}/releases`.
The result only depends on the sources: publishing twice changes nothing.
`--check` compares the result for made up releases with `api/example.json`,
which the tests of the application read too.
"""

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCHEMA = 1
LONGEST_NEWS = 30
PACKAGES = (".zip", ".wcp", ".tar.zst", ".tzst", ".tar.xz", ".txz", ".tar.gz", ".tgz", ".7z", ".so")
KINDS = {"wine", "fex", "wowbox64", "box64ec", "dxvk", "vkd3d", "d7vk", "gpu-driver", "windows-modules", "mono", "upscaler", "opengl"}
TRAITS = {"async", "gplasync", "gpl", "binary-semaphore", "binary-semaphore-option", "timeline-semaphore", "low-latency"}
HOSTED_TAG = "components"
UPDATE_TAG = "update"
LANGUAGES = ("es", "pt", "ru")
HOST = f"https://github.com/DirectEC-KCDQ/DirectEC-API/releases/download/{HOSTED_TAG}/"
PUBLISHERS = (
    "https://github.com/DirectEC-KCDQ/DirectEC-API/releases/download/",
    "https://github.com/doitsujin/dxvk/releases/download/",
    "https://github.com/HansKristian-Work/vkd3d-proton/releases/download/",
    "https://github.com/WinterSnowfall/d7vk/releases/download/",
    "https://github.com/Arihany/WinlatorWCPHub/releases/download/",
    "https://github.com/K11MCH1/AdrenoToolsDrivers/releases/download/",
    "https://github.com/StevenMXZ/Adreno-Tools-Drivers/releases/download/",
    "https://github.com/WinNative-Emu/Drivers/releases/download/",
    "https://github.com/FristOneRR/FristOneRR-Panvk-Driver/releases/download/",
    "https://github.com/JimVulkan/radv-xclipse/releases/download/",
    "https://download.microsoft.com/download/",
    "https://download.visualstudio.microsoft.com/download/",
    "https://dl.winehq.org/wine/wine-mono/",
    "https://github.com/microsoft/DirectXShaderCompiler/releases/download/",
    "https://api.nuget.org/v3-flatcontainer/microsoft.direct3d.directstorage/",
    "https://api.nuget.org/v3-flatcontainer/microsoft.xaudio2.redist/",
    "https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/raw/",
    "https://github.com/libsdl-org/",
    "https://www.libsdl.org/release/",
    "https://github.com/kcat/openal-soft/releases/download/",
    "https://catalog.s.download.windowsupdate.com/msdownload/update/",
    "https://www.sqlite.org/2026/",
    "https://github.com/Nevcairiel/LAVFilters/releases/download/",
    "https://secure-appldnld.apple.com/QuickTime/",
)
SHA256 = re.compile(r"[0-9a-f]{64}")


class Invalid(Exception):
    pass


def require(condition: bool, message: str) -> None:
    if not condition:
        raise Invalid(message)


def read_article(path: Path) -> dict:
    match = re.fullmatch(r"(\d{4}-\d{2}-\d{2})-[a-z0-9-]+", path.stem)
    require(match is not None, f"{path.name}: expected <year>-<month>-<day>-<name>.md")
    translations = {
        language: read_words(other)
        for language in LANGUAGES
        if (other := path.with_suffix(f".{language}.md")).exists()
    }
    article = {"id": path.stem, "date": match[1], **read_words(path), "files": []}
    return {**article, "translations": translations} if translations else article


def read_words(path: Path) -> dict:
    title, _, text = path.read_text(encoding="utf-8").partition("\n")
    require(title.startswith("# ") and bool(text.strip()), f"{path.name}: expected a title, then a text")
    return {"title": title[2:].strip(), "text": text.strip()}


def read_file(asset: dict) -> dict | None:
    sha256 = (asset.get("digest") or "").removeprefix("sha256:")
    if not asset["name"].lower().endswith(PACKAGES) or not SHA256.fullmatch(sha256):
        return None
    url = asset["browser_download_url"]
    return {"name": asset["name"], "url": url, "sha256": sha256, "bytes": asset["size"]}


def read_release(release: dict) -> dict:
    article = {
        "id": release["tag_name"],
        "date": release["published_at"][:10],
        "title": release.get("name") or release["tag_name"],
        "text": (release.get("body") or "").replace("\r\n", "\n").strip(),
        "page": release["html_url"],
        "files": [f for f in map(read_file, release["assets"]) if f],
    }
    if any(asset["name"].lower().endswith(".apk") for asset in release["assets"]):
        article["version"] = release["tag_name"].removeprefix("v")
    return article


def read_update(releases: list[dict]) -> dict | None:
    found = []
    for asset in (a for r in releases if r["tag_name"] == UPDATE_TAG for a in r["assets"]):
        match = re.fullmatch(r"DirectEC-(\d+(?:\.\d+)*)\.apk", asset["name"])
        sha256 = (asset.get("digest") or "").removeprefix("sha256:")
        if match and SHA256.fullmatch(sha256):
            file = {"version": match[1], "url": asset["browser_download_url"], "sha256": sha256, "bytes": asset["size"]}
            found.append(([int(part) for part in match[1].split(".")], file))
    return max(found, key=lambda f: f[0])[1] if found else None


def is_copyleft(entry: dict) -> bool:
    return "GPL" in entry["license"]


def check_hosting(entry: dict) -> None:
    name = entry["id"]
    if not entry["url"].startswith(HOST):
        require("origin" not in entry, f"{name}: has an origin, but is not hosted")
        return
    file = entry["url"].removeprefix(HOST)
    require(re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._+-]*", file) is not None, f"{name}: unexpected file name {file}")
    origin = entry.get("origin", PUBLISHERS[0])
    require(origin.startswith(PUBLISHERS), f"{name}: not from its publisher: {origin}")
    source = entry.get("source", {})
    is_exact = re.fullmatch(r"[0-9a-f]{40}", source.get("commit", "")) is not None
    require(is_exact and source["repository"].startswith("https://"), f"{name}: its source code is not pinned")
    require(re.fullmatch(r"[A-Za-z0-9._-]+", source["name"]) is not None, f"{name}: unexpected name of source")


def check_catalog(catalog: dict) -> None:
    require(catalog["schema"] == 1 and catalog["revision"] > 0, "catalog: unknown schema or revision")
    for entry in catalog["components"]:
        name = entry["id"]
        require(entry["kind"] in KINDS, f"{name}: unknown kind {entry['kind']}")
        require(entry["url"].startswith(PUBLISHERS), f"{name}: not from its publisher: {entry['url']}")
        require(SHA256.fullmatch(entry["sha256"]) is not None and entry["bytes"] > 0, f"{name}: not pinned")
        check_hosting(entry)
        traits = entry.get("traits", [])
        require(set(traits) <= TRAITS, f"{name}: unknown trait")
        require(bool(traits) == (entry["kind"] in ("dxvk", "vkd3d")), f"{name}: which build it is has to be told")
        renames = entry.get("renames", {})
        require(set(renames) <= set(entry.get("replaces", [])), f"{name}: renames what it does not replace")
        require(all(SHA256.fullmatch(old) for old in renames.values()), f"{name}: renames an unknown file")
        require(name == name.lower(), f"{name}: an identifier has no capital")
    ids = [entry["id"] for entry in catalog["components"]]
    replaced = [old for entry in catalog["components"] for old in entry.get("replaces", [])]
    require(not set(ids) & set(replaced), "catalog: a component is replaced and still offered")
    require(len(ids) == len(set(ids)), "catalog: identifier used twice")


def build(releases: list[dict], news: Path) -> dict:
    catalog = json.loads((ROOT / "third_party/manifests/catalog.json").read_text(encoding="utf-8"))
    check_catalog(catalog)
    articles = [read_article(path) for path in sorted(news.glob("*.md")) if path.stem.count(".") == 0]
    published = [r for r in releases if not r.get("draft") and r.get("published_at")]
    articles += [read_release(r) for r in published if r["tag_name"] not in (HOSTED_TAG, UPDATE_TAG)]
    ids = [article["id"] for article in articles]
    require(len(ids) == len(set(ids)), "news: identifier used twice")
    articles.sort(key=lambda a: (a["date"], a["id"]), reverse=True)
    feed = {"schema": SCHEMA, "news": articles[:LONGEST_NEWS], "catalog": catalog}
    update = read_update(published)
    return {**feed, "update": update} if update else feed


def text_of(value: dict) -> str:
    return json.dumps(value, ensure_ascii=False, indent=2) + "\n"


def check() -> None:
    build([], ROOT / "api/news")
    example = (ROOT / "api/example.json").read_text(encoding="utf-8")
    catalog = json.loads(example)["catalog"]
    check_catalog(catalog)
    require(bool(catalog["components"]), "api/example.json: a component is expected")
    elsewhere = "https://github.com/someone/repackaged/releases/download/1/a.zip"
    for refused in ({"url": elsewhere}, {"origin": elsewhere}, {"source": {}}):
        try:
            check_catalog({**catalog, "components": [{**catalog["components"][0], **refused}]})
        except Invalid:
            continue
        raise Invalid(f"a component was accepted with {refused}")
    releases = json.loads((ROOT / "api/example-releases.json").read_text(encoding="utf-8"))
    feed = build(releases, ROOT / "api/news")
    feed["news"] = [a for a in feed["news"] if a["id"].startswith("v")]
    feed["catalog"] = catalog
    require(text_of(feed) == example, "api/example.json is out of date, expected:\n" + text_of(feed))


def main() -> int:
    arguments = sys.argv[1:]
    try:
        if arguments == ["--check"]:
            check()
            print("API: OK")
            return 0
        releases = []
        if arguments[:1] == ["--releases"] and len(arguments) == 3:
            releases = json.loads(Path(arguments[1]).read_text(encoding="utf-8"))
            arguments = arguments[2:]
        if len(arguments) != 1:
            print(__doc__, file=sys.stderr)
            return 2
        feed = build(releases, ROOT / "api/news")
        output = Path(arguments[0]) / f"v{SCHEMA}"
        output.mkdir(parents=True, exist_ok=True)
        (output / "feed.json").write_text(text_of(feed), encoding="utf-8", newline="\n")
        (output / "components.json").write_text(text_of(feed["catalog"]), encoding="utf-8", newline="\n")
        print(f"{output}: {len(feed['news'])} news, {len(feed['catalog']['components'])} components")
        return 0
    except Invalid as error:
        print(f"error: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
    sys.exit(main())
