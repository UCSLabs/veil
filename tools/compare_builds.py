#!/usr/bin/env python3
"""Compare two builds of the same commit, file by file, and say where they differ.

  compare_builds.py [--platform linux|windows|macos] FOLDER_A FOLDER_B

packaging/repeatable.json lists every file a build makes and whether it is documented as
repeatable (docs/RELEASING.md, "Repeatable builds"). The exit code is 1 when a repeatable file
is missing or differs, or when a file is not in the list. Other differences are only shown.
`builder-*.txt` files describe the two computers; they are shown when they differ.
`--platform` looks only at that platform's files, so one rebuild can be compared with a whole
release.
Standard library only.
"""
from fnmatch import fnmatch
import hashlib
import io
import json
import os
from pathlib import Path
import sys
import tarfile
import zipfile

LIST = Path(__file__).resolve().parents[1] / 'packaging/repeatable.json'
RUNS_SHOWN = 8
PLATFORMS = ('linux', 'windows', 'macos')


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def hex_dump(data, start, length=16):
    part = data[start:start + length]
    text = ''.join(chr(b) if 32 <= b < 127 else '.' for b in part)
    return f'{part.hex(" "):<{length * 3 - 1}} {text}'


def byte_diff(a, b):
    """Where two byte strings differ: the count, then the first differing 16-byte rows."""
    lines = []
    if len(a) != len(b):
        lines.append(f'sizes: {len(a)} and {len(b)} bytes')
    shared = min(len(a), len(b))
    rows = [at for at in range(0, shared, 16) if a[at:at + 16] != b[at:at + 16]]
    if rows:
        lines.append(f'{len(rows)} of {(shared + 15) // 16} rows of 16 bytes differ, first at:')
    for at in rows[:RUNS_SHOWN]:
        lines += [f'  {at:#010x}  a  {hex_dump(a, at)}', f'              b  {hex_dump(b, at)}']
    return lines


def ar_members(data):
    """A .deb's outer archive: [(name, header, contents)]."""
    members, at = [], 8
    while at + 60 <= len(data):
        header = data[at:at + 60]
        size = int(header[48:58])
        members.append((header[:16].decode().rstrip(' /'), f'time {header[16:28].decode().strip()}',
                        data[at + 60:at + 60 + size]))
        at += 60 + size + size % 2
    return members


def members(data):
    """The files in an archive as [(name, details, contents)], or None for anything else."""
    try:
        if data[:8] == b'!<arch>\n':
            return ar_members(data)
        if data[:4] == b'PK\x03\x04':
            with zipfile.ZipFile(io.BytesIO(data)) as archive:
                return [(i.filename, f'time {i.date_time} mode {i.external_attr:#x}',
                         archive.read(i)) for i in archive.infolist()]
        if data[:2] == b'\x1f\x8b':
            with tarfile.open(fileobj=io.BytesIO(data)) as archive:
                return [(i.name, f'time {i.mtime} mode {i.mode:o} owner {i.uname}/{i.gname} '
                                 f'{i.uid}/{i.gid}',
                         archive.extractfile(i).read() if i.isfile() else b'') for i in archive]
    except (tarfile.TarError, zipfile.BadZipFile, ValueError, OSError):
        return None  # shown as plain bytes instead
    return None  # rpm, AppImage, zstd, MSI, dmg and programs have no reader here


def explain(a, b):
    """Lines that say where `a` and `b` differ, looking inside the archives it can read."""
    in_a, in_b = members(a), members(b)
    if in_a is None or in_b is None:
        return byte_diff(a, b)
    lines = []
    names_a, names_b = [m[0] for m in in_a], [m[0] for m in in_b]
    lines += [f'only in a: {name}' for name in names_a if name not in names_b]
    lines += [f'only in b: {name}' for name in names_b if name not in names_a]
    if not lines and names_a != names_b:
        lines.append('the same files in another order')
    other = {name: (details, data) for name, details, data in in_b}
    for name, details, data in in_a:
        if name not in other:
            continue
        if details != other[name][0]:
            lines.append(f'{name}: {details} and {other[name][0]}')
        if data != other[name][1]:
            lines.append(f'{name}: contents differ')
            lines += [f'  {line}' for line in explain(data, other[name][1])]
    return lines or ['the files inside are the same; only the packing differs'] + byte_diff(a, b)


def compare(folder_a, folder_b, listed, platform=None):
    """(table rows, detail lines, problems) for two folders of built files, or for one platform's."""
    found = [{p.name: p for p in folder.iterdir() if p.is_file()} for folder in (folder_a, folder_b)]
    rows, details, problems = [], [], []
    names = sorted(found[0].keys() | found[1].keys())
    if platform:
        # The packages of PLATFORMS have their platform in their names; the Android one does not.
        # builder-*.txt files always count.
        listed = [entry for entry in listed if f'-{platform}-' in entry['file']]
        names = [n for n in names if f'-{platform}-' in n or fnmatch(n, 'builder-*.txt')]
        if not listed:
            problems.append(f'no file is listed for {platform}, so nothing was compared')
    for entry in listed:
        if entry['repeatable'] and not any(fnmatch(name, entry['file']) for name in names):
            problems.append(f'{entry["file"]}: not built')
    for name in names:
        data = [folder[name].read_bytes() if name in folder else None for folder in found]
        same = data[0] == data[1]
        if fnmatch(name, 'builder-*.txt'):
            if not same:
                rows.append((name, 'the two computers differ', '', ''))
                texts = [(d or b'').decode('utf-8', 'replace').splitlines() for d in data]
                details += [f'== {name}'] + [f'  a  {t}' for t in texts[0] if t not in texts[1]] \
                    + [f'  b  {t}' for t in texts[1] if t not in texts[0]]
            continue
        entry = next((e for e in listed if fnmatch(name, e['file'])), None)
        if entry is None:
            problems.append(f'{name}: not listed in packaging/repeatable.json')
        required = entry is not None and entry['repeatable']
        result = 'same' if same else 'DIFFERENT' if required else 'different (not required)'
        rows.append((name, result, *(sha256(d) if d is not None else 'missing' for d in data)))
        if same:
            continue
        if required:
            problems.append(f'{name}: documented as repeatable, but the two builds differ')
        details.append(f'== {name}')
        details += [f'  {line}' for line in explain(*data)] if None not in data else ['  built once only']
    return rows, details, problems


def main(args):
    platform = None
    if args[:1] == ['--platform']:
        platform, args = (args[1] if len(args) > 1 else ''), args[2:]
    if len(args) != 2 or platform not in (None, *PLATFORMS):
        print(__doc__, file=sys.stderr)
        return 2
    listed = json.loads(LIST.read_text(encoding='utf-8'))
    rows, details, problems = compare(Path(args[0]), Path(args[1]), listed, platform)
    for name, result, *hashes in rows:
        print(f'{result:<26} {name}')
        for label, value in zip('ab', filter(None, hashes)):
            print(f'  {label}  {value}')
    print('\n'.join(['', *details]))
    summary = os.environ.get('GITHUB_STEP_SUMMARY')
    if summary:
        with open(summary, 'a', encoding='utf-8') as file:
            file.write('| File | Result | SHA-256 of a | SHA-256 of b |\n|---|---|---|---|\n')
            file.writelines(f'| {n} | {r} | `{a or "-"}` | `{b or "-"}` |\n' for n, r, a, b in rows)
            file.writelines(f'\n- {problem}' for problem in problems)
    prefix = '::error::' if os.environ.get('GITHUB_ACTIONS') else 'error: '
    for problem in problems:
        print(prefix + problem)
    if not problems:
        which = f'{platform} file' if platform else 'file'
        print(f'Every {which} documented as repeatable is the same in both builds.')
    return 1 if problems else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
