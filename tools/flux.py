# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
"""Follows what a session does on a phone connected to this computer, and sums it up.

    python flux.py follow <folder> [--adb <path>]
    python flux.py show <stream> [--from <seconds>] [--to <seconds>]

The options for developers of Android have to be open. `follow` copies every session until it is
interrupted, and goes on where it was when the connection breaks. `show` prints one line a second,
with what the player did.
"""

import argparse
import json
import re
import statistics
import subprocess
import sys
import time
from pathlib import Path

AUTHORITY = "content://com.direct.EC.flux"
ROW = re.compile(r"name=(\d{15}\.jsonl), size=(\d+)")
PAUSE = 2


def streams(adb: str) -> dict[str, int]:
    asked = subprocess.run(
        [adb, "shell", "content", "query", "--uri", AUTHORITY],
        capture_output=True, text=True, timeout=20, stdin=subprocess.DEVNULL, check=False,
    )
    return {name: int(size) for name, size in ROW.findall(asked.stdout)}


def copy(adb: str, name: str, path: Path, is_live: bool) -> None:
    at = path.stat().st_size if path.exists() else 0
    address = f"{AUTHORITY}/{name}/{at}" + ("/live" if is_live else "")
    command = [adb, "exec-out", "content", "read", "--uri", address]
    with path.open("ab") as file, subprocess.Popen(
        command, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, stdin=subprocess.DEVNULL
    ) as source:
        try:
            while data := source.stdout.read1(1 << 16):
                file.write(data)
                file.flush()
        finally:
            source.kill()


def follow(adb: str, folder: Path) -> None:
    folder.mkdir(parents=True, exist_ok=True)
    was_there = None
    while True:
        try:
            known = streams(adb)
        except subprocess.TimeoutExpired:
            known = {}
        if bool(known) != was_there:
            was_there = bool(known)
            print("following" if known else "nothing to follow yet", flush=True)
        for name, size in sorted(known.items()):
            path = folder / name
            is_last = name == max(known)
            if is_last or not path.exists() or path.stat().st_size < size:
                copy(adb, name, path, is_last)
        time.sleep(PAUSE)


def lines(path: Path) -> list[dict]:
    text = path.read_bytes().decode("utf-8", "replace")
    result = []
    for line in text.split("\n")[:-1]:
        try:
            result.append(json.loads(line))
        except json.JSONDecodeError:
            print(f"unreadable: {line[:80]}", file=sys.stderr)
    return sorted(result, key=lambda line: line["t"])


def told(line: dict) -> str | None:
    kind = line["k"]
    if kind == "touch" and line["now"] != "move":
        return f"touch {line['now']} {line['x']},{line['y']} (finger {line['finger']})"
    if kind == "key":
        return f"key {line['code']} {'down' if line['down'] else 'up'}"
    if kind in ("phase", "stage"):
        return f"{kind} {line['now']}"
    if kind in ("session", "end", "gpu", "followed", "lost"):
        rest = {name: value for name, value in line.items() if name not in ("t", "p", "k")}
        return f"{kind} {json.dumps(rest, ensure_ascii=False)[:300]}"
    return None


def figures(second: list[dict]) -> str:
    def column(kind: str, name: str) -> list[int]:
        return [value for line in second if line["k"] == kind for value in line[name]]

    parts = []
    steps = [step for step in column("images", "step") if 0 < step < 1_000_000]
    if steps:
        slowest = sorted(steps)[-max(1, len(steps) // 100):]
        parts.append(f"{1e6 / statistics.mean(steps):4.0f} ips, slowest {1e6 / statistics.mean(slowest):3.0f}")
        cpu, gpu = column("images", "cpu"), [g for g in column("images", "gpu") if g >= 0]
        parts.append(f"cpu {statistics.mean(cpu) / 1000:.1f} ms")
        if gpu:
            parts.append(f"gpu {statistics.mean(gpu) / 1000:.1f} ms")
    machine = next((line for line in reversed(second) if line["k"] == "machine"), None)
    if machine:
        clocks = "/".join(str(mhz) for mhz in machine["mhz"].values())
        hottest = max(machine["heat"].values(), default=0)
        parts.append(f"{clocks} MHz, {hottest:.0f} C, gpu {machine['gpu']} %")
    threads = next((line["all"] for line in reversed(second) if line["k"] == "threads"), [])
    busiest = sorted(threads, key=lambda thread: -thread[3])[:4]
    parts.append(" ".join(f"{thread[2]}:{thread[3]}@{thread[4]}" for thread in busiest))
    waits = {}
    for line in second:
        if line["k"] == "calls":
            count, spent = waits.get(line["of"], (0, 0))
            waits[line["of"]] = (count + line["count"], spent + line["us"])
    parts.append(" ".join(f"{name}={count}x{spent / 1000:.0f}ms" for name, (count, spent) in waits.items()))
    compiled = [line["us"] for line in second if line["k"] == "compiled"]
    if compiled:
        parts.append(f"{len(compiled)} shaders, {sum(compiled) / 1000:.0f} ms")
    return " | ".join(part for part in parts if part)


def show(path: Path, start: float, end: float) -> None:
    all_lines = lines(path)
    if not all_lines:
        return
    zero = all_lines[0]["t"]
    seconds: dict[int, list[dict]] = {}
    for line in all_lines:
        at = (line["t"] - zero) / 1e9
        if start <= at < end:
            seconds.setdefault(int(at), []).append(line)
    for second, inside in sorted(seconds.items()):
        for line in inside:
            if text := told(line):
                print(f"{(line['t'] - zero) / 1e9:8.2f}  {text}")
        if text := figures(inside):
            print(f"{second:5d}     {text}")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    following = commands.add_parser("follow")
    following.add_argument("folder", type=Path)
    following.add_argument("--adb", default="adb")
    showing = commands.add_parser("show")
    showing.add_argument("stream", type=Path)
    showing.add_argument("--from", dest="start", type=float, default=0)
    showing.add_argument("--to", dest="end", type=float, default=float("inf"))
    chosen = parser.parse_args()
    if chosen.command == "show":
        show(chosen.stream, chosen.start, chosen.end)
        return 0
    try:
        follow(chosen.adb, chosen.folder)
    except KeyboardInterrupt:
        pass
    return 0


if __name__ == "__main__":
    sys.exit(main())
