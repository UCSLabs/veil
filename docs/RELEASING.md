# Releasing Veil

The release workflow builds Windows x64, Linux x64 and a universal macOS package from a
version tag. It creates a draft after packages, checksums, release signatures and provenance
are complete. Publishing that draft makes it available to the updater. See
[CODE_SIGNING.md](CODE_SIGNING.md) for the separate operating-system signing arrangements.

## Prepare a version

1. Confirm the intended changes are merged on main and CI is green. Check existing tags and
   releases so the new version has not already been used.
2. Bump `[workspace.package].version` in `Cargo.toml`. Run `cargo update --workspace` to
   update the twelve local package versions in `Cargo.lock`; inspect the diff to ensure
   third-party dependencies did not change.
3. Date the Unreleased section of `CHANGELOG.md` as `X.Y.Z, dd/mm/yyyy`. Put compatibility
   changes where users will see them, especially wire-format changes requiring all devices
   to update. Refresh the current handoff if its version or next steps changed.
4. Run `python tools/licences.py --check` and `git diff --check`. Check locked Cargo metadata
   reports the intended version for every workspace member. Open the release PR and wait
   for Windows tests, Linux/macOS lint/build and supply-chain checks before merging it.

A version/documentation change does not need a new test mirroring the version string. CI
checks the actual release candidate; logic changes still need relevant regression coverage.

## Tag and build

Create `vX.Y.Z` at the merged release commit and push that tag. The workflow refuses a tag
that differs from the Cargo version. The `release` environment holds the signing credentials
and accepts version tags only. It has no required reviewers, so the tag needs no separate
approval; inspect the run rather than changing those protections.

The build uses a clean toolchain, with no release build cache. macOS builds both Apple
Silicon and Intel. A runner-capacity failure can be retried on the same tag. A source or
packaging fix needs a new commit and version: never move a published tag.

`workflow_dispatch` builds and signs workflow artifacts without creating a release. Use it
when a packaging change needs checking before a tag.

## Verify the draft

Expect these nine packages, plus `SHA256SUMS.txt` and its 64-byte Ed25519 signature:

| System | Files |
|---|---|
| Windows x64 | `veil-X.Y.Z-windows-x64.msi`, `veil-X.Y.Z-windows-x64-portable.zip` |
| macOS universal | `veil-X.Y.Z-macos-universal.dmg`, `veil-X.Y.Z-macos-universal.tar.gz` |
| Linux x64 | `veil-X.Y.Z-linux-x64.AppImage`, `.deb`, `.rpm`, `.pkg.tar.zst` (Arch), `.tar.gz` |

Check the tag's commit, workflow conclusion, exact file names and nonzero sizes. The
checksums job refuses missing or extra packages, checks that the signing key matches
`crates/veil-app/release-key.pub`, signs the manifest, and verifies its signature. The
publish job checks every package hash and attaches GitHub build provenance.

Independently download the draft files. Verify the checksum signature using the trusted
public key, then verify every package's SHA-256 against that signed manifest. A checksum
downloaded beside a package alone does not authenticate its publisher. No private key
should be downloaded, printed or copied out of the release environment.

For a reproducible check, put all eleven downloaded files in `release-check/` under an already
trusted checkout. From the repository root, use Python 3 and OpenSSL 3 to convert the raw
hex public key into a DER public key, then verify the exact manifest bytes:

```bash
python -c "from pathlib import Path; k=bytes.fromhex(Path('crates/veil-app/release-key.pub').read_text().strip()); Path('release-check/release-public.der').write_bytes(bytes.fromhex('302a300506032b6570032100')+k)"
openssl pkeyutl -verify -pubin -keyform DER -inkey release-check/release-public.der -rawin -in release-check/SHA256SUMS.txt -sigfile release-check/SHA256SUMS.txt.sig
```

Use the public key from the trusted checkout, not an unverified key downloaded beside the
packages. Continue only if OpenSSL exits successfully and reports signature verification
success. Then, in a Linux shell or Git Bash, check all package hashes:

```bash
cd release-check
sha256sum -c SHA256SUMS.txt
```

Every line must report `OK`. The DER file contains only the public key and can be removed
after checking. These commands do not install or run a release package.

Release-key signatures protect the updater. Authenticode and Apple Developer ID/notarisation
are separate: an updater signature does not remove SmartScreen or Gatekeeper warnings.
State the actual signing status; missing optional OS credentials produce unsigned/ad-hoc
packages. Never describe them as OS-signed just because the checksum signature is valid.

## Repeatable builds

Anyone who builds the same commit should get the same bytes, so a release cannot hold code that
is not in the repository. `.github/workflows/repeatable.yml` checks this. On every version tag,
and when started by hand, it builds each platform twice, in different folders on different
computers, and compares the files. It uses no secrets and publishes nothing. It does not hold up
the release workflow, so read its result before you publish the draft.

**A green run says nothing about the draft itself.** The workflow compares its own two builds with
each other. It never opens the draft release, which comes from a third build. To show that the
draft's Linux packages match the source, rebuild them and compare the hashes with the draft's
`SHA256SUMS.txt`, as in [Check a Linux release](#check-a-linux-release). Do that before you publish.

**No comparison has run yet (27/12/2026).** "Yes" below means the build is set up to be repeatable
and the workflow fails if it is not. It is not a measured result until a run passes. Start the
workflow by hand once before the next tag. If a "Yes" file cannot be fixed, change it to "No" here
and in `packaging/repeatable.json`, with the reason.

| File | Repeatable | Why |
|---|---|---|
| `veil-X.Y.Z-linux-x64.AppImage` | Yes | |
| `veil-X.Y.Z-linux-x64.deb` | Yes | |
| `veil-X.Y.Z-linux-x64.rpm` | Yes | `packaging/linux/nfpm.yaml` records the build computer's name as `veil-release`, so yours does not matter |
| `veil-X.Y.Z-linux-x64.pkg.tar.zst` | Yes | |
| `veil-X.Y.Z-linux-x64.tar.gz` | Yes | |
| `veil-X.Y.Z-windows-x64.msi` | Yes | Unsigned only |
| `veil-X.Y.Z-windows-x64-portable.zip` | Yes | Unsigned only |
| `veil-X.Y.Z-macos-universal.dmg` | No | `hdiutil` writes a new disk id and the current time, and has no option to set them |
| `veil-X.Y.Z-macos-universal.tar.gz` | No | Packed the same way every time, but Apple's linker and ad-hoc signature are not proven to be repeatable |
| `veil-app-macos-universal` | No | The program inside the disk image, compared by itself. Same reason |
| `app-release-unsigned.apk` | No | The Android app before signing. The settings are in place, but the Gradle and NDK output is not proven to be repeatable |

The workflow also compares the "No" files and shows what differs, without failing. Change a file
to "Yes" once its runs match.

A signature always differs: Authenticode, Apple and notarisation signatures hold a time, and only
the key holder can make them. A signed release file therefore cannot match a rebuild. If Windows
signing is on, compare the unsigned files from two builds instead. The updater's
`SHA256SUMS.txt.sig` is separate and is not changed by any of this.

### How it works

- `rust-toolchain.toml` pins the Rust version. CI checks that every other copy of it agrees.
- `SOURCE_DATE_EPOCH` is the time of the tagged commit. Packages use it for every time they record.
- `packaging/repeatable-env.sh` and `.ps1` replace the source, Cargo and Rust folders in the
  programs with `/veil`, `/cargo` and `/rust`. On Windows, `/Brepro` replaces the link time
  with a hash of the contents.
- `tools/repeatable.py` packs the `.tar.gz` and `.zip` files. It also makes the MSI's product and
  package codes from the contents, where WiX uses random ones.

### Check a Linux release

Use Ubuntu 24.04 with Rust from [rustup](https://rustup.rs), and a folder without spaces in its
name. Check out the tag, then:

```bash
export RUSTFLAGS="-D warnings"   # as release.yml has it: a build script can act on this flag
packaging/linux/install-build-deps.sh ~/veil-tools   # prints two settings: export them
packaging/linux/package.sh
(cd dist && sha256sum *)
```

Compare the result with the `SHA256SUMS.txt` of the release, or of the draft before you publish
it. To see where two Linux builds differ, run
`python3 tools/compare_builds.py --platform linux folder-a folder-b`. Without `--platform`, it expects
the files of every platform.

Known limits, any of which can make an honest rebuild differ:

- The C compiler, linker and system libraries come from the runner image and are not pinned. Use
  the same versions as the release run; its log names the image.
- The `openh264-sys2` crate compiles its C++ files in the order the disk lists them. Another disk
  can list them in another order, which moves code inside the program.
- For Windows, set the computer's time zone to UTC and Git's `core.autocrlf` to `true`, as on
  GitHub's runners. The MSI and the text files depend on them.

## Publish and check

Any maintainer may publish ([GOVERNANCE.md](../GOVERNANCE.md#how-decisions-are-made)); a
maintainer's request to cut and publish a release is that authorization. Replace generated
notes with clear changes, upgrade requirements and known limits. Publish the verified draft
as a normal release and mark it latest.

Read back `draft=false`, `prerelease=false`, the tag and all eleven assets. Confirm the
`releases/latest` endpoint returns this tag, because that is what the app queries. An older
installed copy should then offer the update; installation remains a separate user action.

Keep release verification results and any untested platform/device behaviour in the release
notes or handoff. The latest release and main are the supported security-fix lines.
