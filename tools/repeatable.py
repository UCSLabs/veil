#!/usr/bin/env python3
"""Helpers that make release packages repeatable: the same source gives the same bytes.

Used by packaging/*/package.* and CI (docs/RELEASING.md, "Repeatable builds"). Standard
library only.

  repeatable.py toolchain                      print the pinned Rust version (rust-toolchain.toml)
  repeatable.py check-pins                     fail if any copy of that version differs
  repeatable.py targz OUT DIR                  pack DIR as OUT (.tar.gz)
  repeatable.py zip OUT DIR                    pack the contents of DIR as OUT (.zip)
  repeatable.py msi-product-code VERSION FILE...   an MSI ProductCode made from the contents
  repeatable.py msi FILE                       replace the times and random id WiX writes

targz, zip and msi take every time from SOURCE_DATE_EPOCH (seconds since 1970, UTC).
Files must be in the repository, CARGO_TARGET_DIR or DIST (the package scripts' settings), which
may be outside the repository. Any other path is refused.
"""
import gzip
import hashlib
import os
from pathlib import Path
import re
import struct
import sys
import tarfile
import time
import uuid
import zipfile

ROOT = Path(__file__).resolve().parents[1]
# Any fixed value will do; this is the UpgradeCode in packaging/windows/veil.wxs.
NAMESPACE = uuid.UUID('80c19aff-2472-43d7-a556-801959c866a8')
# FMTID_SummaryInformation as it is stored in the property set.
SUMMARY_FMTID = bytes.fromhex('e0859ff2f94f6810ab9108002b27b3d9')
FILETIME_1970 = 116444736000000000  # 1970 in 100 ns units since 1601


class RepeatableError(Exception):
    """A file or setting is not what this tool expects; nothing was guessed."""


def source_date_epoch():
    value = os.environ.get('SOURCE_DATE_EPOCH', '')
    if not re.fullmatch(r'\d+', value):
        raise RepeatableError('SOURCE_DATE_EPOCH must be set to seconds since 1970')
    return int(value)


def build_path(name):
    """`name` in full, links followed, if it is in a folder that the package scripts use.

    `msi` rewrites its file in place, so a wrong path must not reach a file outside the build.
    """
    path = Path(name).resolve()
    for folder in (ROOT, os.environ.get('CARGO_TARGET_DIR'), os.environ.get('DIST')):
        if folder and path.is_relative_to(Path(folder).resolve()):
            return path
    raise RepeatableError(f'{path} is not in the repository, CARGO_TARGET_DIR or DIST')


# ---- toolchain pin -------------------------------------------------------------------------

def toolchain(root=ROOT):
    text = (root / 'rust-toolchain.toml').read_text(encoding='utf-8')
    found = re.search(r'^channel = "(\d+\.\d+\.\d+)"$', text, re.M)
    if not found:
        raise RepeatableError('rust-toolchain.toml has no exact channel such as "1.2.3"')
    return found.group(1)


def pin_errors(root=ROOT):
    """Every place that repeats the Rust version and disagrees with rust-toolchain.toml."""
    pinned = toolchain(root)
    places = [(path, r'toolchain: "?(\d[\d.]*)"?')
              for path in sorted((root / '.github/workflows').glob('*.yml'))]
    places.append((root / 'mobile/android/toolchain.json', r'"rust": "([^"]+)"'))
    for name in ('README.md', 'CONTRIBUTING.md', 'mobile/README.md'):
        places.append((root / name, r'(?:\bRust |toolchain install |--toolchain )(\d+\.\d+\.\d+)'))
    errors = []
    for path, pattern in places:
        for number, line in enumerate(path.read_text(encoding='utf-8').splitlines(), 1):
            errors += [f'{path.relative_to(root).as_posix()}:{number}: Rust {version}, '
                       f'but rust-toolchain.toml pins {pinned}'
                       for version in re.findall(pattern, line) if version != pinned]
    return errors


# ---- archives ------------------------------------------------------------------------------

def is_program(path):
    """Windows and macOS disagree with Linux about file modes, so decide by content."""
    with path.open('rb') as file:
        head = file.read(4)
    return head[:2] in (b'#!', b'MZ') or head in (
        b'\x7fELF', b'\xca\xfe\xba\xbe', b'\xcf\xfa\xed\xfe')


def files_in(folder):
    return sorted((p for p in folder.rglob('*') if p.is_file()),
                  key=lambda p: p.relative_to(folder).as_posix())


def write_targz(out, folder, epoch):
    """`folder` and its files: sorted, owned by root, one time, no name or time in the gzip."""
    def entry(name, size, mode, kind):
        info = tarfile.TarInfo(name)
        info.size, info.mode, info.type, info.mtime = size, mode, kind, epoch
        info.uname = info.gname = 'root'
        return info

    folders = {folder} | {p for p in folder.rglob('*') if p.is_dir()}
    with open(out, 'wb') as raw, \
            gzip.GzipFile(filename='', mode='wb', compresslevel=9, fileobj=raw, mtime=0) as packed, \
            tarfile.open(fileobj=packed, mode='w', format=tarfile.GNU_FORMAT) as tar:
        for path in sorted(folders | set(files_in(folder)),
                           key=lambda p: p.relative_to(folder.parent).as_posix()):
            name = path.relative_to(folder.parent).as_posix()
            if path in folders:
                tar.addfile(entry(name, 0, 0o755, tarfile.DIRTYPE))
                continue
            mode = 0o755 if is_program(path) else 0o644
            with path.open('rb') as file:
                tar.addfile(entry(name, path.stat().st_size, mode, tarfile.REGTYPE), file)


def write_zip(out, folder, epoch):
    """The files in `folder`: sorted, one time, no record of the computer that packed them."""
    stamp = max(time.gmtime(epoch)[:6], (1980, 1, 1, 0, 0, 0))  # zip has no earlier date
    with zipfile.ZipFile(out, 'w') as archive:
        for path in files_in(folder):
            info = zipfile.ZipInfo(path.relative_to(folder).as_posix(), stamp)
            info.create_system = 0  # otherwise Python records the system it ran on
            info.compress_type = zipfile.ZIP_DEFLATED
            archive.writestr(info, path.read_bytes(), compresslevel=9)


# ---- Windows Installer ---------------------------------------------------------------------

def msi_code(*parts):
    """A GUID made from contents, so another package always has another code."""
    digest = hashlib.sha256()
    for part in parts:
        digest.update(struct.pack('<Q', len(part)) + part)
    return '{' + str(uuid.uuid5(NAMESPACE, digest.hexdigest())).upper() + '}'


def msi_product_code(version, files):
    named = sorted((path.name.encode(), path.read_bytes()) for path in files)
    return msi_code(b'product', version.encode(), *(part for pair in named for part in pair))


def msi_fields(data):
    """Offsets of (root entry's time, package code, creation time, last-saved time).

    An MSI is an OLE compound file. WiX fills in these four fields from the clock and a random
    number, and has no option for them. Anything unexpected stops the build.
    """
    if data[:8] != bytes.fromhex('d0cf11e0a1b11ae1'):
        raise RepeatableError('not a Windows Installer package')
    sector = 1 << struct.unpack_from('<H', data, 0x1E)[0]
    root = (struct.unpack_from('<I', data, 0x30)[0] + 1) * sector
    if data[root:root + 20] != 'Root Entry'.encode('utf-16-le'):
        raise RepeatableError('MSI has no root entry where expected')
    if data.count(SUMMARY_FMTID) != 1:
        raise RepeatableError('MSI does not have exactly one summary information stream')
    at = data.index(SUMMARY_FMTID)
    stream = at - 28
    if data[stream:stream + 2] != b'\xfe\xff':
        raise RepeatableError('MSI summary information has no property set header')
    section = stream + struct.unpack_from('<I', data, at + 16)[0]
    count = struct.unpack_from('<I', data, section + 4)[0]
    properties = dict(struct.unpack_from('<II', data, section + 8 + 8 * i) for i in range(count))

    def value(number, kind):
        if number not in properties:
            raise RepeatableError(f'MSI summary information has no property {number}')
        offset = section + properties[number]
        if struct.unpack_from('<I', data, offset)[0] != kind:
            raise RepeatableError(f'MSI summary property {number} has an unexpected type')
        return offset + 4

    code = value(9, 0x1E) + 4  # PID_REVNUMBER, a string: the package code
    if not re.fullmatch(rb'\{[0-9A-F-]{36}\}', data[code:code + 38]):
        raise RepeatableError('MSI package code is not one GUID')
    return root + 108, code, value(12, 0x40), value(13, 0x40)


def normalise_msi(data, epoch):
    """`data` with its times set to `epoch` and its package code made from the contents."""
    out = bytearray(data)
    root_time, code, created, saved = msi_fields(data)
    for offset in (root_time, created, saved):
        struct.pack_into('<Q', out, offset, epoch * 10_000_000 + FILETIME_1970)
    out[code:code + 38] = b'\0' * 38
    out[code:code + 38] = msi_code(b'package', bytes(out)).encode()
    return bytes(out)


# ---- command line --------------------------------------------------------------------------

def main(args):
    command, count = (args[0] if args else ''), len(args) - 1
    if command == 'toolchain' and count == 0:
        print(toolchain())
    elif command == 'check-pins' and count == 0:
        errors = pin_errors()
        if errors:
            raise RepeatableError('\n'.join(errors))
        print(f'Every Rust version matches rust-toolchain.toml ({toolchain()})')
    elif command == 'targz' and count == 2:
        write_targz(build_path(args[1]), build_path(args[2]), source_date_epoch())
    elif command == 'zip' and count == 2:
        write_zip(build_path(args[1]), build_path(args[2]), source_date_epoch())
    elif command == 'msi-product-code' and count >= 2:
        print(msi_product_code(args[1], [build_path(name) for name in args[2:]]))
    elif command == 'msi' and count == 1:
        path = build_path(args[1])
        path.write_bytes(normalise_msi(path.read_bytes(), source_date_epoch()))
    else:
        print(__doc__, file=sys.stderr)
        return 2
    return 0


if __name__ == '__main__':
    try:
        sys.exit(main(sys.argv[1:]))
    except RepeatableError as error:
        print(f'error: {error}', file=sys.stderr)
        sys.exit(1)
