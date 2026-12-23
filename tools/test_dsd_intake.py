#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
"""What the workflow DSD accepts from strangers."""

import datetime
import unittest

from dsd_intake import Refused, attachment, check_account

GOOD = "https://github.com/user-attachments/files/123456/Devil.May.Cry.4.directec-shaders.zip"


class Intake(unittest.TestCase):
    def test_one_attachment_of_github_is_taken(self):
        self.assertEqual(attachment(f"### Fichier\n\n[a.zip]({GOOD})\n\n[a.zip]({GOOD})"), GOOD)

    def test_everything_else_is_refused(self):
        for body in [
            "",
            "https://example.com/user-attachments/files/1/a.zip",
            "https://github.com/user-attachments/files/1/../../a.zip",
            "https://github.com/user-attachments/files/1/a.zip.exe",
            "https://github.com/user-attachments/files/1/$(id).zip",
            f"{GOOD} {GOOD.replace('123456', '7')}",
        ]:
            with self.subTest(body), self.assertRaises(Refused):
                attachment(body)

    def test_new_accounts_wait(self):
        now = datetime.datetime(2030, 1, 31, tzinfo=datetime.timezone.utc)
        check_account("2029-12-31T00:00:00Z", now)
        with self.assertRaises(Refused):
            check_account("2030-01-02T00:00:00Z", now)


if __name__ == "__main__":
    unittest.main()
