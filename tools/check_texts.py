#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
"""Checks that everything the player reads exists in every language.

French is written in the sources and is the key of the tables of `assets/lang`.
`--list` prints the texts, one JSON string per line.
"""

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MAIN = ROOT / "android-app/app/src/main"
KOTLIN = MAIN / "kotlin"
LANGUAGES = {"es": 2, "pt": 2, "ru": 3}
"""Languages, and how many forms a counted noun takes in each."""

FRENCH = re.compile(r"[à-ÿÀ-ÖØ-Ý«»…œŒ]|\b(le|la|les|un|une|des|du|de|sur|et|pour|ce|jeu|jeux|sans|avec)\b")
# Kept in French on purpose: comments sent to the author, and languages called by their own name.
KEPT_FILES = {"Feedback.kt", "Texts.kt"}


def strings(source: str) -> list[tuple[int, int, str, bool]]:
    """Start, end, template and whether it is given to `tr`, for each string, nested ones included."""
    found = []

    def string(start: int) -> int:
        i, text, count = start + 1, "", 0
        while source[i] != '"':
            if source[i] == "\\":
                size = 6 if source[i + 1] == "u" else 2
                text += source[i : i + size]
                i += size
            elif source.startswith("${", i):
                i, depth = i + 2, 1
                while depth:
                    if source[i] == '"':
                        i = string(i)
                        continue
                    depth += (source[i] == "{") - (source[i] == "}")
                    i += 1
                text += f"{{{count}}}"
                count += 1
            elif source[i] == "$" and (name := re.match(r"[A-Za-z_]\w*", source[i + 1 :])):
                i += 1 + len(name[0])
                text += f"{{{count}}}"
                count += 1
            else:
                text += source[i]
                i += 1
        is_told = re.search(r"\btr\(([\w.]+, )?$", source[max(0, start - 80) : start]) is not None
        found.append((start, i + 1, text, is_told))
        return i + 1

    i = 0
    while i < len(source):
        if source.startswith("//", i):
            i = source.find("\n", i) % (len(source) + 1)
        elif source.startswith("/*", i):
            i = source.index("*/", i) + 2
        elif source.startswith('"""', i):
            i = source.index('"""', i + 3) + 3
        elif source[i] == "'":
            i = source.index("'", i + (2 if source[i + 1] != "\\" else 3)) + 1
        elif source[i] == '"':
            i = string(i)
        else:
            i += 1
    return found


def unescaped(text: str) -> str:
    return json.loads('"' + text.replace("\\'", "'").replace("\\$", "$") + '"')


def french_enums(source: str) -> list[tuple[int, int]]:
    """Where names are declared once, and translated when they are read."""
    places = []
    for match in re.finditer(r"enum class \w+\([^{]*private val french: String[^{]*\{", source):
        end, depth = match.end(), 1
        while depth:
            depth += (source[end] == "{") - (source[end] == "}")
            end += 1
        places.append((match.end(), end))
    return places


def texts_of_application(problems: list[str]) -> dict[str, str]:
    texts = {}
    for path in sorted(KOTLIN.rglob("*.kt")):
        source = path.read_text(encoding="utf-8")
        enums = french_enums(source)
        for start, _, text, is_told in strings(source):
            where = f"{path.name}:{source.count(chr(10), 0, start) + 1}"
            is_name = any(a <= start < b for a, b in enums)
            is_code = re.match(r"\(\?|[a-z]{2}-[A-Z]{2}$", text)
            # Names of values and of files stand beside those that are shown.
            if (is_told and path.name != "Texts.kt") or (is_name and not text[:1].islower()):
                texts.setdefault(unescaped(text), where)
            elif FRENCH.search(text) and not is_code and path.name not in KEPT_FILES:
                problems.append(f"{where}: not given to tr: {text}")
    return texts


def texts_of_core() -> dict[str, str]:
    texts = {}
    core = ROOT / "directec-core"
    diagnosis = (core / "direct-debug/src/diagnosis.rs").read_text(encoding="utf-8").split("#[cfg(test)]")[0]
    for call in re.findall(r"(?:return| =>|\{\n   ) finding\((.*?)\n\s*\)[;,\n]", diagnosis, re.S):
        for literal in re.findall(r'"([A-ZÀ-Ý][^"]* [^"]*)"', call):
            texts[re.sub(r"\{\w+\}", "{0}", literal)] = "diagnosis.rs"
    profile = (core / "auto-profiler/src/profile.rs").read_text(encoding="utf-8")
    texts[re.search(r'NEEDED_REASON: &str = "(.*)"', profile)[1]] = "profile.rs"

    def walk(value: object, keys: set[str], where: str) -> None:
        if isinstance(value, dict):
            for key, inner in value.items():
                if key in keys and isinstance(inner, str):
                    # Names are often the same everywhere.
                    if key != "name" or FRENCH.search(inner) or re.search(r"officiel|bits\)|essai|juin", inner):
                        texts.setdefault(inner, where)
                walk(inner, keys, where)
        elif isinstance(value, list):
            for inner in value:
                walk(inner, keys, where)

    walk(json.loads((core / "auto-profiler/profiles.json").read_text(encoding="utf-8")), {"reason"}, "profiles.json")
    knowledge = json.loads((core / "direct-doctor/src/knowledge.json").read_text(encoding="utf-8"))
    for case in knowledge["cases"]:
        labels = [recipe["label"] for recipe in case.get("treatments", []) if "label" in recipe]
        texts.update(dict.fromkeys([case["title"], case["advice"], *labels], "knowledge.json"))
    for name in ("catalog.json", "windows-modules.json"):
        manifest = json.loads((ROOT / "third_party/manifests" / name).read_text(encoding="utf-8"))
        walk(manifest, {"name", "note"}, name)
    return texts


def places(text: str) -> list[str]:
    return sorted(re.findall(r"\{\d\}", text))


def main() -> int:
    problems: list[str] = []
    texts = texts_of_application(problems) | texts_of_core()
    if "--list" in sys.argv:
        print("\n".join(json.dumps(text, ensure_ascii=False) for text in texts))
        return 0
    for language, forms in LANGUAGES.items():
        table = json.loads((MAIN / f"assets/lang/{language}.json").read_text(encoding="utf-8"))
        for text, where in texts.items():
            translation = table.get(text)
            if not translation:
                problems.append(f"{language}: missing, from {where}: {text}")
            elif "|" in text:
                parts = translation.split("|")
                if len(parts) != forms or any(places(part) != ["{0}"] for part in parts):
                    problems.append(f"{language}: {forms} forms expected: {text}")
            elif places(translation) != places(text):
                problems.append(f"{language}: other places: {text}")
        problems += [f"{language}: no longer used: {text}" for text in table.keys() - texts.keys()]
        for name in ("terms", "privacy"):
            lines = [
                [line[:1] in "#•" and line[:1] for line in (MAIN / f"assets/legal/{name}.{code}.txt").read_text(encoding="utf-8").splitlines()]
                for code in ("fr", language)
            ]
            if lines[0] != lines[1]:
                problems.append(f"{language}: {name} is not made of the same paragraphs")
    print("\n".join(problems) or f"{len(texts)} texts, in French and {len(LANGUAGES)} other languages")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
