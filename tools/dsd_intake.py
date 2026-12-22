#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
"""Downloads the shaders attached to an issue: usage: dsd_intake.py <event.json> <zip>

Everything in the event was written by a stranger: only one address of a precise form is
taken from it. A refusal is explained in French in the output `reason` of the step.
"""

import datetime
import json
import os
import re
import sys
import urllib.request

LARGEST = 25 << 20
ATTACHMENT = re.compile(r"https://github\.com/user-attachments/files/[0-9]{1,15}/[A-Za-z0-9._-]{1,200}\.zip(?![\w.-])")
# Three new accounts would otherwise be enough for one person to publish anything.
YOUNGEST = datetime.timedelta(days=30)


class Refused(Exception):
    pass


def attachment(body: str) -> str:
    found = set(ATTACHMENT.findall(body))
    if len(found) != 1:
        raise Refused("il faut joindre exactement un fichier .zip exporté par DirectEC.")
    return found.pop()


def check_account(created: str, now: datetime.datetime) -> None:
    if now - datetime.datetime.fromisoformat(created) < YOUNGEST:
        raise Refused(f"le compte GitHub doit avoir au moins {YOUNGEST.days} jours.")


def read(url: str, largest: int, token: str | None = None) -> bytes:
    request = urllib.request.Request(url, headers={"User-Agent": "DirectEC"})
    if token:
        # Not sent to the place a redirection leads to.
        request.add_unredirected_header("Authorization", f"Bearer {token}")
    with urllib.request.urlopen(request, timeout=60) as answer:
        content = answer.read(largest + 1)
    if len(content) > largest:
        raise Refused("le fichier est trop gros.")
    return content


def main() -> int:
    if len(sys.argv) != 3:
        print(__doc__, file=sys.stderr)
        return 2
    with open(sys.argv[1], encoding="utf-8") as file:
        issue = json.load(file)["issue"]
    try:
        url = attachment(issue["body"] or "")
        user = json.loads(read(f"https://api.github.com/user/{int(issue['user']['id'])}", 1 << 20, os.environ["GH_TOKEN"]))
        check_account(user["created_at"], datetime.datetime.now(datetime.timezone.utc))
        content = read(url, LARGEST)
    except Refused as reason:
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
            output.write(f"reason={reason}\n")
        print(reason, file=sys.stderr)
        return 1
    with open(sys.argv[2], "wb") as file:
        file.write(content)
    return 0


if __name__ == "__main__":
    sys.exit(main())
