#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.

import datetime
import json
import pathlib
import sys
import tempfile
import unittest
import urllib.error

from dsd_intake import ANSWERS, LARGEST, answer, attachments, patiently, take, verify

GOOD = "https://github.com/user-attachments/files/123456/devil-may-cry-4.directec-shaders.zip"
OTHER = GOOD.replace("123456", "7")
NOW = datetime.datetime(2030, 1, 31, tzinfo=datetime.timezone.utc)


class Take(unittest.TestCase):
    def take(self, body, action="opened", comment=None, state="open", created="2020-01-01T00:00:00Z", content=b"zip"):
        event = {"action": action, "issue": {"number": 7}, "repository": {"full_name": "a/b"}}
        if comment is not None:
            event["comment"] = {"body": comment}
        pages = {
            "repos/a/b/issues/7": {"state": state, "body": body, "user": {"id": 42}},
            "user/42": {"created_at": created},
        }
        self.asked = []
        return take(event, pages.__getitem__, lambda url: self.asked.append(url) or content, NOW)

    def test_the_words_around_the_file_do_not_matter(self):
        for body in [
            f"shader Naruto Storm 4 , Samsung s26\n\n[a.zip]({GOOD})",
            f"[a.zip]({GOOD})",
            GOOD,
            f"### Ton fichier\n\n[a.zip]({GOOD})\n\n### Un mot à ajouter ?\n\n_No response_",
            f"#EXEMPLE : \"shader\" $(id) `x` <b>\r\n{GOOD}\r\n@tous",
        ]:
            with self.subTest(body):
                self.assertEqual(self.take(body), ("ready", b"zip"))
                self.assertEqual(self.asked, [GOOD])

    def test_the_last_file_replaces_the_others(self):
        self.assertEqual(self.take(f"{GOOD}\n{OTHER}")[0], "ready")
        self.assertEqual(self.asked, [OTHER])

    def test_a_forgotten_file_is_asked_for_once(self):
        for body in [None, "", "Test00"]:
            with self.subTest(body):
                self.assertEqual(self.take(body)[0], "missing")
                self.assertEqual(self.take(body, action="edited")[0], "none")
        self.assertEqual(self.take("Test00", action="created", comment="Merci !")[0], "none")

    def test_it_can_come_later(self):
        self.assertEqual(self.take(f"Test00 {GOOD}", action="edited")[0], "ready")
        self.assertEqual(self.take("Test00", action="created", comment=f"Le voici {OTHER}")[0], "ready")
        self.assertEqual(self.asked, [OTHER])

    def test_what_is_over_stays_over(self):
        self.assertEqual(self.take(GOOD, action="edited", state="closed")[0], "none")

    def test_only_files_of_github_are_taken(self):
        for body in [
            "https://example.com/user-attachments/files/1/a.zip",
            "https://github.com/user-attachments/files/1/../../a.zip",
            "https://github.com/user-attachments/files/1/a.zip.exe",
            "https://github.com/user-attachments/files/1/$(id).zip",
        ]:
            with self.subTest(body):
                self.assertEqual(attachments(body), [])

    def test_new_accounts_wait(self):
        self.assertEqual(self.take(GOOD, created="2029-12-31T00:00:00Z")[0], "ready")
        self.assertEqual(self.take(GOOD, created="2030-01-02T00:00:00Z")[0], "young")
        self.assertEqual(self.asked, [])

    def test_a_file_github_does_not_give_is_not_called_wrong(self):
        self.assertEqual(self.take(GOOD, content=None)[0], "unavailable")
        self.assertEqual(self.take(GOOD, content=bytes(LARGEST + 1))[0], "too-large")
        tries = []

        def late():
            tries.append(1)
            if len(tries) < 3:
                raise urllib.error.URLError("not there yet")
            return b"zip"

        self.assertEqual(patiently(late, 0), b"zip")

        def never():
            raise urllib.error.HTTPError(GOOD, 404, "Not Found", None, None)

        self.assertIsNone(patiently(never, 0))


class Verify(unittest.TestCase):
    def verify(self, dsd: str, validator: str) -> str:
        with tempfile.TemporaryDirectory() as folder:
            tool = pathlib.Path(folder, "dsd.py")
            tool.write_text(f"import pathlib, sys\n{dsd}", encoding="utf-8")
            launcher = pathlib.Path(folder, "dsd.cmd" if sys.platform == "win32" else "dsd")
            line = f'@"{sys.executable}" "{tool}" %*\n' if sys.platform == "win32" else f'#!/bin/sh\nexec "{sys.executable}" "{tool}" "$@"\n'
            launcher.write_text(line, encoding="utf-8")
            launcher.chmod(0o755)
            return verify(str(launcher), [sys.executable, "-c", validator], "a.zip")

    def test_each_fault_has_its_word(self):
        shaders = "for name in 'ab': pathlib.Path(sys.argv[3], name + '.spv').write_text(name)"
        self.assertEqual(self.verify(shaders, "pass"), "ready")
        self.assertEqual(self.verify(shaders, "import sys; sys.exit(sys.argv[-1].endswith('b.spv'))"), "shader")
        self.assertEqual(self.verify("print('damaged'); sys.exit(1)", "pass"), "damaged")
        self.assertEqual(self.verify("sys.exit(101)", "pass"), "failed")


class Answer(unittest.TestCase):
    def test_players_know_what_happened(self):
        report = json.dumps({"counted": 2900, "known": 4, "published": 2})
        text, reason = answer("ready", report)
        self.assertEqual(reason, "completed")
        for number in ("2906", "2900", "**4**", "**2**"):
            self.assertIn(number, text)
        self.assertNotIn("**0**", answer("ready", json.dumps({"counted": 1, "known": 0, "published": 0}))[0])

    def test_what_can_be_corrected_stays_open(self):
        for outcome in ANSWERS:
            with self.subTest(outcome):
                text, reason = answer(outcome, "")
                self.assertTrue(text)
                self.assertEqual(reason, "not planned" if outcome == "young" else None)
        self.assertEqual(answer("unheard of", ""), answer("failed", ""))


if __name__ == "__main__":
    unittest.main()
