# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright the Veil contributors

"""Checks where tools/spdx_headers.py puts the header, and what it must leave alone."""

import contextlib
import io
import pathlib
import subprocess
import tempfile
import unittest
from unittest import mock

import spdx_headers as spdx

SLASH = b"// SPDX-License-Identifier: MIT OR Apache-2.0\n// Copyright the Veil contributors\n"
HASH = b"# SPDX-License-Identifier: MIT OR Apache-2.0\n# Copyright the Veil contributors\n"


class Placement(unittest.TestCase):
    def check(self, path, before, after):
        self.assertEqual(spdx.with_header(path, before), after)
        self.assertEqual(spdx.with_header(path, after), after, "a second run changed it")

    def test_rust_inner_docs_and_attributes_stay_below(self):
        for body in (b"//! Docs.\n", b"#![allow(dead_code)]\n", b"#! [allow(dead_code)]\n", b"use a;\n"):
            self.check("a.rs", body, SLASH + b"\n" + body)

    def test_rust_shebang_stays_first(self):
        self.check("a.rs", b"#!/usr/bin/env x\nfn main() {}\n",
                   b"#!/usr/bin/env x\n" + SLASH + b"\nfn main() {}\n")

    def test_java_and_kotlin(self):
        for path in ("A.java", "A.kt"):
            self.check(path, b"package a;\n", SLASH + b"\npackage a;\n")

    def test_shell_shebang_stays_first(self):
        self.check("a.sh", b"#!/bin/sh\n# Why.\n", b"#!/bin/sh\n" + HASH + b"\n# Why.\n")

    def test_powershell_help_and_param_stay_below(self):
        for body in (b"<#\n.SYNOPSIS\n#>\n", b"param([switch]$A)\n"):
            self.check("a.ps1", body, HASH + b"\n" + body)

    def test_python_docstring_is_still_the_docstring(self):
        fixed = spdx.with_header("a.py", b'"""Doc."""\n')
        self.assertEqual(fixed, HASH + b'\n"""Doc."""\n')
        scope = {}
        exec(compile(fixed, "a.py", "exec"), scope)
        self.assertEqual(scope["__doc__"], "Doc.")

    def test_python_encoding_line_stays_in_the_first_two(self):
        for top in (b"# -*- coding: latin-1 -*-\n",
                    b"#!/usr/bin/env python3\n# vim: set fileencoding=utf-8 :\n",
                    b"# A note.\n# coding: utf-8\n"):
            self.check("a.py", top + b"x = 1\n", top + HASH + b"\nx = 1\n")

    def test_python_encoding_below_code_or_line_two_is_ordinary(self):
        for body in (b"x = 1\n# coding: utf-8\n", b"# a\n# b\n# coding: utf-8\n"):
            self.check("a.py", body, HASH + b"\n" + body)

    def test_byte_order_mark_stays_first(self):
        self.check("a.py", b"\xef\xbb\xbfx = 1\n", b"\xef\xbb\xbf" + HASH + b"\nx = 1\n")

    def test_crlf_files_get_crlf(self):
        crlf = SLASH.replace(b"\n", b"\r\n")
        self.check("a.rs", b"//! D.\r\nuse a;\r\n", crlf + b"\r\n//! D.\r\nuse a;\r\n")

    def test_empty_blank_led_and_unended_files(self):
        self.check("a.rs", b"", SLASH)
        self.check("a.rs", b"\nuse a;", SLASH + b"\nuse a;")
        self.check("a.sh", b"#!/bin/sh", b"#!/bin/sh\n" + HASH)

    def test_bytes_that_are_not_utf8_survive(self):
        self.check("a.rs", b"// \xe9\n", SLASH + b"\n// \xe9\n")


class Refusals(unittest.TestCase):
    def test_another_notice_is_never_overwritten(self):
        for body in (b"// SPDX-License-Identifier: GPL-3.0-only\n",
                     b"/* Copyright 2020 Someone */\n",
                     SLASH.splitlines(keepends=True)[0],   # half of our own header
                     b"//! Docs.\n" + SLASH):              # ours, in the wrong place
            with self.assertRaises(spdx.HeaderError):
                spdx.with_header("a.rs", body)

    def test_a_mention_of_copyright_is_not_a_notice(self):
        body = b'"""Checks the copyright line."""\nLICENCE = "SPDX-License-Identifier: MIT"\n'
        self.assertEqual(spdx.with_header("a.py", body), HASH + b"\n" + body)

    def test_utf16_is_refused(self):
        with self.assertRaises(spdx.HeaderError):
            spdx.with_header("a.ps1", "x".encode("utf-16"))


class WholeRun(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = pathlib.Path(temp.name)

    def write(self, path, data):
        file = self.root / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_bytes(data)
        return path

    def test_check_reports_and_changes_nothing_then_a_run_fixes_it(self):
        paths = [self.write("a.rs", b"use a;\n"), self.write("AppRun", b"#!/bin/sh\n:\n")]
        self.assertEqual(spdx.run(self.root, paths, check=True), (2, paths, []))
        self.assertEqual((self.root / "a.rs").read_bytes(), b"use a;\n")
        self.assertEqual(spdx.run(self.root, paths, check=False), (2, paths, []))
        self.assertEqual(spdx.run(self.root, paths, check=True), (2, [], []))

    def test_other_files_vendored_and_generated_are_skipped(self):
        paths = [self.write(p, b"x\n") for p in (
            "a.md", "Cargo.toml", "LICENSE", "crates/veil-media/vendor/opus/a.py",
            "crates/veil-media/src/segment/netdef.rs")]
        paths.append("deleted.rs")
        self.assertEqual(spdx.run(self.root, paths, check=False), (0, [], []))
        self.assertEqual((self.root / "a.md").read_bytes(), b"x\n")

    def test_a_refused_file_is_reported_and_kept(self):
        path = self.write("a.rs", b"// Copyright Someone\n")
        seen, lacking, refused = spdx.run(self.root, [path], check=False)
        self.assertEqual((seen, lacking, len(refused)), (1, [], 1))
        self.assertEqual((self.root / path).read_bytes(), b"// Copyright Someone\n")

    def test_the_command_fails_a_check_on_tracked_files_only(self):
        subprocess.check_call(["git", "init", "-q"], cwd=self.root)
        self.write("a.py", b"x = 1\n")
        self.write("untracked.py", b"x = 1\n")
        subprocess.check_call(["git", "add", "a.py"], cwd=self.root, stderr=subprocess.DEVNULL)
        real = subprocess.check_output

        def here(command, **options):
            return real(command, **{"cwd": self.root, **options})

        with mock.patch.object(subprocess, "check_output", here), \
                contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(spdx.main(["--check"]), 1)
            self.assertEqual(spdx.main([]), 0)
            self.assertEqual(spdx.main(["--check"]), 0)
            self.assertEqual(spdx.main(["--wrong"]), 2)
        self.assertEqual((self.root / "untracked.py").read_bytes(), b"x = 1\n")


if __name__ == "__main__":
    unittest.main()
