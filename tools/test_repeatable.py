"""Tests for repeatable.py and compare_builds.py: python -m unittest discover -s tools -p "test_repeatable.py" """
import contextlib
import io
import json
import os
from pathlib import Path
import shutil
import struct
import tempfile
import unittest
from unittest import mock
import zipfile

import compare_builds
import repeatable

EPOCH = 1_700_000_000
CODE = b'{FEB967AA-C950-4F1C-88B7-8D671E7E3E57}'


def fake_msi(code=CODE, root_time=1, created=2, saved=3, payload=b'cabinet'):
    """The parts of an OLE compound file that repeatable.msi_fields reads."""
    data = bytearray(512 * 4)
    data[:8] = bytes.fromhex('d0cf11e0a1b11ae1')
    struct.pack_into('<H', data, 0x1E, 9)  # 512-byte sectors
    struct.pack_into('<I', data, 0x30, 0)  # the directory is in sector 0
    data[512:532] = 'Root Entry'.encode('utf-16-le')
    struct.pack_into('<Q', data, 512 + 108, root_time)
    stream, section = 1024, 48
    data[stream:stream + 2] = b'\xfe\xff'
    data[stream + 28:stream + 44] = repeatable.SUMMARY_FMTID
    struct.pack_into('<I', data, stream + 44, section)
    at = stream + section
    struct.pack_into('<8I', data, at, 0, 3, 9, 32, 12, 80, 13, 92)
    struct.pack_into('<II', data, at + 32, 0x1E, 39)
    data[at + 40:at + 78] = code
    struct.pack_into('<IQ', data, at + 80, 0x40, created)
    struct.pack_into('<IQ', data, at + 92, 0x40, saved)
    data[1536:1536 + len(payload)] = payload
    return bytes(data)


class Folder(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.root)

    def write(self, name, data=b'x', mtime=None):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        if mtime:
            os.utime(path, (mtime, mtime))
        return path


class Pins(Folder):
    def test_the_repository_agrees_with_its_pin(self):
        self.assertEqual(repeatable.pin_errors(), [])

    def test_a_different_copy_is_named(self):
        self.write('rust-toolchain.toml', b'[toolchain]\nchannel = "1.2.3"\n')
        self.write('.github/workflows/ci.yml', b'x:\n  toolchain: "1.2.4"\n  toolchain: nightly\n')
        self.write('mobile/android/toolchain.json', b'{"rust": "1.2.3"}')
        self.write('README.md', b'You need Rust 1.2.3.\n')
        self.write('CONTRIBUTING.md', b'with Rust 1.1.0 (CI)\n')
        self.write('mobile/README.md', b'rustup toolchain install 1.2.3 --profile minimal\n')
        errors = repeatable.pin_errors(self.root)
        self.assertEqual([e.split(': ')[0] for e in errors],
                         ['.github/workflows/ci.yml:2', 'CONTRIBUTING.md:1'])

    def test_a_channel_name_is_not_a_pin(self):
        self.write('rust-toolchain.toml', b'[toolchain]\nchannel = "stable"\n')
        with self.assertRaises(repeatable.RepeatableError):
            repeatable.toolchain(self.root)


class Paths(Folder):
    """The command line takes files from the build folders only, wherever those are."""

    def run_main(self, *args, **settings):
        clean = {k: v for k, v in os.environ.items() if k not in ('CARGO_TARGET_DIR', 'DIST')}
        clean.update(SOURCE_DATE_EPOCH=str(EPOCH), **{k: str(v) for k, v in settings.items()})
        with mock.patch.dict(os.environ, clean, clear=True):
            return repeatable.main([str(arg) for arg in args])

    def test_build_folders_may_be_outside_the_repository(self):
        self.write('target/veil/a')
        dist = self.root / 'dist'
        dist.mkdir()
        msi = self.write('dist/veil.msi', fake_msi())
        folders = {'CARGO_TARGET_DIR': self.root / 'target', 'DIST': dist}
        for command, name in (('targz', 'veil.tar.gz'), ('zip', 'veil.zip')):
            self.assertEqual(
                self.run_main(command, dist / name, self.root / 'target/veil', **folders), 0)
            self.assertTrue((dist / name).is_file())
        self.assertEqual(self.run_main('msi', msi, **folders), 0)
        self.assertEqual(msi.read_bytes(), repeatable.normalise_msi(fake_msi(), EPOCH))

    def test_the_repository_needs_no_setting(self):
        self.assertEqual(self.run_main(
            'msi-product-code', '1.2.3', repeatable.ROOT / 'packaging/windows/veil.wxs'), 0)

    def test_any_other_path_is_refused_and_left_alone(self):
        msi = self.write('target-other/veil.msi', fake_msi())
        target = self.root / 'target'
        target.mkdir()
        for path in (msi, target / '../target-other/veil.msi'):
            for command in (('msi', path), ('msi-product-code', '1.2.3', path),
                            ('zip', path, target), ('targz', target / 'out', path.parent)):
                with self.assertRaises(repeatable.RepeatableError):
                    self.run_main(*command, CARGO_TARGET_DIR=target)
        self.assertEqual(msi.read_bytes(), fake_msi())


class Archives(Folder):
    def packed(self, write, suffix):
        """The same files written in another order, at other times, in another folder."""
        results = []
        for copy, names, mtime in (('one', 'ab', 1_600_000_000), ('two/deeper', 'ba', 1_650_000_000)):
            for name in names:
                self.write(f'{copy}/veil/{name}', name.encode(), mtime)
            self.write(f'{copy}/veil/tool', b'\x7fELF', mtime)
            out = self.root / (copy.replace('/', '-') + suffix)
            write(out, self.root / copy / 'veil', EPOCH)
            results.append(out.read_bytes())
        return results

    def test_targz_does_not_depend_on_the_computer(self):
        a, b = self.packed(repeatable.write_targz, '.tar.gz')
        self.assertEqual(a, b)
        self.assertEqual([(name, details) for name, details, _ in compare_builds.members(a)], [
            (name, f'time {EPOCH} mode {mode} owner root/root 0/0') for name, mode in
            (('veil', 755), ('veil/a', 644), ('veil/b', 644), ('veil/tool', 755))])

    def test_zip_does_not_depend_on_the_computer(self):
        a, b = self.packed(repeatable.write_zip, '.zip')
        self.assertEqual(a, b)
        with zipfile.ZipFile(self.root / 'one.zip') as archive:
            self.assertEqual(archive.namelist(), ['a', 'b', 'tool'])
            self.assertEqual(archive.read('b'), b'b')
            self.assertEqual(archive.getinfo('a').date_time, (2023, 11, 14, 22, 13, 20))


class Msi(Folder):
    def test_only_the_clock_and_random_id_are_removed(self):
        a = repeatable.normalise_msi(fake_msi(), EPOCH)
        b = repeatable.normalise_msi(fake_msi(CODE.replace(b'F', b'0'), 7, 8, 9), EPOCH)
        self.assertEqual(a, b)
        self.assertEqual(repeatable.normalise_msi(a, EPOCH), a)
        root_time, code, created, saved = repeatable.msi_fields(a)
        for offset in (root_time, created, saved):
            ticks = struct.unpack_from('<Q', a, offset)[0]
            self.assertEqual(ticks // 10_000_000 - 11_644_473_600, EPOCH)
        self.assertNotEqual(a[code:code + 38], CODE)

    def test_other_contents_have_another_package_code(self):
        a = repeatable.normalise_msi(fake_msi(), EPOCH)
        b = repeatable.normalise_msi(fake_msi(payload=b'Cabinet'), EPOCH)
        code = repeatable.msi_fields(a)[1]
        self.assertNotEqual(a[code:code + 38], b[code:code + 38])

    def test_an_unexpected_file_is_refused(self):
        for data in (b'MZ' + bytes(600), fake_msi(code=b'x' * 38), fake_msi() + repeatable.SUMMARY_FMTID):
            with self.assertRaises(repeatable.RepeatableError):
                repeatable.normalise_msi(data, EPOCH)

    def test_product_code_follows_the_contents_and_version(self):
        files = [self.write('b', b'1'), self.write('a', b'2')]
        code = repeatable.msi_product_code('1.2.3', files)
        self.assertRegex(code, r'^\{[0-9A-F]{8}(-[0-9A-F]{4}){3}-[0-9A-F]{12}\}$')
        self.assertEqual(code, repeatable.msi_product_code('1.2.3', files[::-1]))
        self.assertNotEqual(code, repeatable.msi_product_code('1.2.4', files))
        self.write('a', b'3')
        self.assertNotEqual(code, repeatable.msi_product_code('1.2.3', files))


class Compare(Folder):
    LISTED = [{'file': 'veil-*.deb', 'repeatable': True}, {'file': 'veil-*.dmg', 'repeatable': False}]

    def compare(self):
        return compare_builds.compare(self.root / 'a', self.root / 'b', self.LISTED)

    def test_only_a_repeatable_file_must_match(self):
        for copy in 'ab':
            self.write(f'{copy}/veil-1.deb')
            self.write(f'{copy}/veil-1.dmg', copy.encode())
            self.write(f'{copy}/builder-linux.txt', b'image ' + copy.encode())
        rows, details, problems = self.compare()
        self.assertEqual(problems, [])
        self.assertEqual([row[1] for row in rows],
                         ['the two computers differ', 'same', 'different (not required)'])
        self.assertIn('  b  image b', details)
        self.write('b/veil-1.deb', b'y')
        self.assertEqual(len(self.compare()[2]), 1)

    def test_a_missing_or_unlisted_file_is_a_problem(self):
        self.write('a/other')
        self.write('b/other')
        self.assertEqual([p.split(':')[0] for p in self.compare()[2]], ['veil-*.deb', 'other'])
        self.write('a/veil-1.deb')
        self.assertIn('  built once only', self.compare()[1])

    def test_one_platform_can_be_compared_with_a_whole_release(self):
        listed = json.loads(compare_builds.LIST.read_text(encoding='utf-8'))
        linux = [e['file'].replace('*', '1') for e in listed if '-linux-' in e['file']]
        self.assertTrue(linux)
        for name in linux:
            self.write(f'a/{name}')
            self.write(f'b/{name}')
        for name in ('SHA256SUMS.txt', 'veil-1-windows-x64.msi'):
            self.write(f'b/{name}')
        a, b = self.root / 'a', self.root / 'b'
        rows, _, problems = compare_builds.compare(a, b, listed, 'linux')
        self.assertEqual((len(rows), problems), (len(linux), []))
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(compare_builds.main(['--platform', 'linux', str(a), str(b)]), 0)
            self.assertEqual(compare_builds.main([str(a), str(b)]), 1)
        self.assertTrue(compare_builds.compare(a, b, listed)[2])
        self.write(f'b/{linux[0]}', b'y')
        (b / linux[1]).unlink()
        self.assertEqual(len(compare_builds.compare(a, b, listed, 'linux')[2]), 2)
        for wrong in (['--platform'], ['--platform', 'lunix', str(a), str(b)]):
            with contextlib.redirect_stderr(io.StringIO()):
                self.assertEqual(compare_builds.main(wrong), 2)

    def test_a_platform_without_a_listed_file_is_a_problem(self):
        for copy in 'ab':
            self.write(f'{copy}/app.apk')
        _, _, problems = compare_builds.compare(self.root / 'a', self.root / 'b', self.LISTED, 'android')
        self.assertEqual(len(problems), 1)

    def test_the_differing_file_inside_an_archive_is_named(self):
        for copy, byte in (('a', b'1'), ('b', b'2')):
            self.write(f'{copy}/veil/same')
            self.write(f'{copy}/veil/app', b'0' * 20 + byte)
            repeatable.write_targz(self.root / f'{copy}.tar.gz', self.root / copy / 'veil', EPOCH)
        lines = compare_builds.explain(*((self.root / f'{c}.tar.gz').read_bytes() for c in 'ab'))
        self.assertEqual(lines[0], 'veil/app: contents differ')
        self.assertIn('0x00000010', lines[2])
        self.assertFalse(any('same' in line for line in lines))

    def test_the_guide_agrees_with_the_list(self):
        guide = (repeatable.ROOT / 'docs/RELEASING.md').read_text(encoding='utf-8')
        for entry in json.loads(compare_builds.LIST.read_text(encoding='utf-8')):
            row = f'| `{entry["file"].replace("*", "X.Y.Z")}` | {"Yes" if entry["repeatable"] else "No"} |'
            self.assertIn(row, guide)


if __name__ == '__main__':
    unittest.main()
