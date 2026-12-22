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
PACKAGES = (".zip", ".wcp", ".tar.zst", ".tzst", ".tar.xz", ".txz", ".so")
KINDS = {"wine", "fex", "wowbox64", "box64ec", "dxvk", "vkd3d", "d7vk", "gpu-driver"}
SHA256 = re.compile(r"[0-9a-f]{64}")


class Invalid(Exception):
    """A source that must not be published."""


def require(condition: bool, message: str) -> None:
    if not condition:
        raise Invalid(message)


def read_article(path: Path) -> dict:
    match = re.fullmatch(r"(\d{4}-\d{2}-\d{2})-[a-z0-9-]+", path.stem)
    require(match is not None, f"{path.name}: expected <year>-<month>-<day>-<name>.md")
    title, _, text = path.read_text(encoding="utf-8").partition("\n")
    require(title.startswith("# ") and bool(text.strip()), f"{path.name}: expected a title, then a text")
    return {"id": path.stem, "date": match[1], "title": title[2:].strip(), "text": text.strip(), "files": []}


def read_file(asset: dict) -> dict | None:
    """Files that are not packages, or that cannot be checked, are left on their page."""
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


def check_catalog(catalog: dict) -> None:
    require(catalog["schema"] == 1 and catalog["revision"] > 0, "catalog: unknown schema or revision")
    for entry in catalog["components"]:
        name = entry["id"]
        require(entry["kind"] in KINDS, f"{name}: unknown kind {entry['kind']}")
        require(entry["url"].startswith("https://"), f"{name}: not served over HTTPS")
        require(SHA256.fullmatch(entry["sha256"]) is not None and entry["bytes"] > 0, f"{name}: not pinned")
    ids = [entry["id"] for entry in catalog["components"]]
    require(len(ids) == len(set(ids)), "catalog: identifier used twice")


def build(releases: list[dict], news: Path) -> dict:
    catalog = json.loads((ROOT / "third_party/manifests/catalog.json").read_text(encoding="utf-8"))
    check_catalog(catalog)
    articles = [read_article(path) for path in sorted(news.glob("*.md"))]
    articles += [read_release(r) for r in releases if not r.get("draft") and r.get("published_at")]
    ids = [article["id"] for article in articles]
    require(len(ids) == len(set(ids)), "news: identifier used twice")
    articles.sort(key=lambda a: (a["date"], a["id"]), reverse=True)
    return {"schema": SCHEMA, "news": articles[:LONGEST_NEWS], "catalog": catalog}


def text_of(value: dict) -> str:
    return json.dumps(value, ensure_ascii=False, indent=2) + "\n"


def check() -> None:
    """The example keeps a small catalogue: the real one is checked, not copied."""
    build([], ROOT / "api/news")
    releases = json.loads((ROOT / "api/example-releases.json").read_text(encoding="utf-8"))
    feed = build(releases, ROOT / "api/news")
    feed["news"] = [a for a in feed["news"] if a["id"].startswith("v")]
    feed["catalog"]["components"] = feed["catalog"]["components"][:1]
    example = (ROOT / "api/example.json").read_text(encoding="utf-8")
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
