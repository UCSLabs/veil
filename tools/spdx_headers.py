# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright the Veil contributors

"""Puts Veil's copyright and licence header at the top of every source file, and checks it.

Purpose: each source file must say who holds its copyright and what its licence is, so a file
copied out of the repository still carries both (OpenSSF gold: `copyright_per_file` and
`license_per_file`). This script writes the two header lines and CI checks them.

Run from anywhere in the repo:
    python tools/spdx_headers.py          # add the header to files that lack it
    python tools/spdx_headers.py --check  # change nothing; fail if a file lacks it

Invariants:
- Only files Git tracks, and only the languages in STYLES. A file with no extension counts if
  its first line is a shell shebang.
- The header goes first, except after what must stay first: a byte order mark, a shebang, and
  Python's encoding line. The rest of the file, including its line endings, is left as it was.
- Running it again changes nothing.
- A file that already names another copyright holder or licence near its top is reported, never
  changed: somebody must decide what is right for it.
"""

import pathlib
import re
import subprocess
import sys

LICENCE = "SPDX-License-Identifier: MIT OR Apache-2.0"
COPYRIGHT = "Copyright the Veil contributors"

STYLES = {
    ".rs": b"//", ".java": b"//", ".kt": b"//", ".kts": b"//",
    ".py": b"#", ".sh": b"#", ".ps1": b"#", ".psm1": b"#",
}

# Not ours to label, or written by a program that would drop the header. A folder ends in "/".
EXCLUDED = (
    "crates/veil-media/vendor/",               # libopus, under its own licence
    "crates/veil-media/src/segment/netdef.rs",  # written by tools/selfie_weights.py
)

UTF8_BOM = b"\xef\xbb\xbf"
OTHER_BOMS = (b"\xff\xfe", b"\xfe\xff")
SHELL_SHEBANG = re.compile(rb"#!.*\b(?:ba|da|k|z)?sh\b")
# `#![` opens a Rust inner attribute, which is code and not a shebang.
SHEBANG = re.compile(rb"#!(?!\s*\[)")
# PEP 263: an encoding line counts only on line one or two.
PYTHON_ENCODING = re.compile(rb"[ \t\f]*#.*?coding[:=][ \t]*[-\w.]+")
# A line that is itself a notice, not one that only mentions the word.
OTHER_NOTICE = re.compile(rb"\W*(?:SPDX-License-Identifier:|copyright\b)", re.IGNORECASE)
NOTICE_LINES = 15


class HeaderError(Exception):
    """A file this script must not change by itself."""


def excluded(path):
    return any(path.startswith(e) if e.endswith("/") else path == e for e in EXCLUDED)


def marker(path, data):
    """The line comment marker for this file, or None if it is not a source file."""
    suffix = pathlib.PurePosixPath(path).suffix.lower()
    if not suffix and SHELL_SHEBANG.match(data):
        return b"#"
    return STYLES.get(suffix)


def split_prologue(path, data):
    """Splits off what must stay above the header. Returns (prologue, rest)."""
    start = len(UTF8_BOM) if data.startswith(UTF8_BOM) else 0
    lines = data[start:].splitlines(keepends=True)
    kept = 0
    if lines and SHEBANG.match(lines[0]):
        kept = 1
    if path.endswith(".py"):
        for i, line in enumerate(lines[:2]):
            if i and not lines[0].lstrip().startswith(b"#"):
                break  # line two counts only when line one is a comment
            if PYTHON_ENCODING.match(line):
                kept = i + 1
                break
    end = start + sum(len(line) for line in lines[:kept])
    return data[:end], data[end:]


def with_header(path, data):
    """The file's bytes with the header in place. Returns `data` itself if it already is."""
    mark = marker(path, data)
    if mark is None:
        raise HeaderError("not a known source language")
    if data.startswith(OTHER_BOMS):
        raise HeaderError("UTF-16 text; save it as UTF-8")
    newline = b"\r\n" if b"\r\n" in data.split(b"\n", 1)[0] + b"\n" else b"\n"
    header = b"".join(mark + b" " + line.encode() + newline for line in (LICENCE, COPYRIGHT))
    before, rest = split_prologue(path, data)
    if rest.startswith(header):
        return data
    if any(OTHER_NOTICE.match(line) for line in rest.splitlines()[:NOTICE_LINES]):
        raise HeaderError("has another copyright or licence line near its top; fix it by hand")
    if before and not before.endswith((b"\n", UTF8_BOM)):
        before += newline  # a file that is only a shebang, with no line ending
    gap = newline if rest and not rest.startswith((b"\n", b"\r\n")) else b""
    return before + header + gap + rest


def tracked(root):
    out = subprocess.check_output(["git", "ls-files", "-z"], cwd=root)
    return [name for name in out.decode("utf-8").split("\0") if name]


def run(root, paths, check):
    """Adds or checks headers. Returns (source files seen, files lacking one, refused files)."""
    seen, lacking, refused = 0, [], []
    for path in paths:
        file = root / path
        if excluded(path) or file.is_symlink() or not file.is_file():
            continue
        suffix = pathlib.PurePosixPath(path).suffix.lower()
        if suffix and suffix not in STYLES:
            continue
        data = file.read_bytes()
        if marker(path, data) is None:
            continue
        seen += 1
        try:
            fixed = with_header(path, data)
        except HeaderError as error:
            refused.append(f"{path}: {error}")
            continue
        if fixed != data:
            lacking.append(path)
            if not check:
                file.write_bytes(fixed)
    return seen, lacking, refused


def main(argv):
    if argv not in ([], ["--check"]):
        print("usage: python tools/spdx_headers.py [--check]")
        return 2
    check = bool(argv)
    root = pathlib.Path(subprocess.check_output(
        ["git", "rev-parse", "--show-toplevel"], text=True, encoding="utf-8").strip())
    seen, lacking, refused = run(root, tracked(root), check)
    for path in lacking:
        print("no header:" if check else "added:", path)
    for line in refused:
        print("refused:", line)
    if check and lacking:
        print("run python tools/spdx_headers.py")
    print(f"{seen} source files, {len(lacking)} {'without a header' if check else 'changed'}")
    return 1 if refused or (check and lacking) else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
