# OpenSSF silver: drafted answers

Draft answers for the silver form of the
[OpenSSF Best Practices badge](https://www.bestpractices.dev/projects/17506), written on
27/12/2026 for [#142](https://github.com/UCSLabs/veil/issues/142). The form itself has not been
filled in from this page. Read the full wording of each criterion on the form before answering.

**Met**, **Unmet** and **N/A** say what is true today, not what is planned. **Not decided** needs
a check first, which the last column names. Silver needs every
MUST to be Met or N/A. An unmet SHOULD needs a reason, which the last column gives. The
form wants full URLs: add `https://github.com/UCSLabs/veil/blob/main/` to a file's path.

## What still blocks silver

| Criterion | What is missing |
|---|---|
| `access_continuity` | A second organisation owner ([#141](https://github.com/UCSLabs/veil/issues/141)) |
| `coding_standards_enforced` | `cargo fmt --check` in CI ([#140](https://github.com/UCSLabs/veil/issues/140)) |
| `build_repeatable` | Bit-for-bit repeatable builds ([#139](https://github.com/UCSLabs/veil/issues/139)) |
| `regression_tests_added50` | A count of the last six months' closed bugs that got a test |
| `test_statement_coverage80` | 63% today ([#138](https://github.com/UCSLabs/veil/issues/138)) |
| `documentation_current` | Known errors in the README and RELEASING.md, listed below |
| `dependency_monitoring` | A regular check of the bundled libopus, which no tool watches |
| `signed_releases` | A decision on where the signing key is kept, explained below |

## Basics

| Criterion | Level | Answer | Evidence or reason |
|---|---|---|---|
| `achieve_passing` | MUST | Met | [Project 17506](https://www.bestpractices.dev/projects/17506) has the passing badge |
| `contribution_requirements` | MUST | Met | [CONTRIBUTING.md](../CONTRIBUTING.md#what-a-good-pull-request-has) |
| `dco` | SHOULD | Unmet | No sign-off or contributor agreement is asked for. [CONTRIBUTING.md](../CONTRIBUTING.md#licence) states the licence of contributions, which is not the author's assertion that they may give it |
| `governance` | MUST | Met | [GOVERNANCE.md](../GOVERNANCE.md#how-decisions-are-made) |
| `code_of_conduct` | MUST | Met | [CODE_OF_CONDUCT.md](../CODE_OF_CONDUCT.md) |
| `roles_responsibilities` | MUST | Met | [GOVERNANCE.md](../GOVERNANCE.md#roles) names who holds each role |
| `access_continuity` | MUST | Unmet | One organisation owner. Other maintainers can merge and tag, but not change settings, secrets or branch protection. See [GOVERNANCE.md](../GOVERNANCE.md#continuity) |
| `bus_factor` | SHOULD | Unmet | More than one maintainer knows the code, but administration rests on one person |
| `documentation_roadmap` | MUST | Met | [ROADMAP.md](ROADMAP.md), with [what Veil does and does not promise](ROADMAP.md#what-the-mission-does-and-does-not-promise). Its milestones carry no dates: confirm that they cover the next year |
| `documentation_architecture` | MUST | Met | [ARCHITECTURE.md](ARCHITECTURE.md) |
| `documentation_security` | MUST | Met | [TRANSPARENCY.md](TRANSPARENCY.md) and the [threat model](ARCHITECTURE.md#52-threat-model) |
| `documentation_quick_start` | MUST | Met | [GETTING_STARTED.md](GETTING_STARTED.md#make-your-first-call) |
| `documentation_current` | MUST | Unmet | [CONTRIBUTING.md](../CONTRIBUTING.md#what-a-good-pull-request-has) asks for it, but the README still says Windows files are unsigned and names SignPath, against [CODE_SIGNING.md](CODE_SIGNING.md). [RELEASING.md](RELEASING.md#verify-the-draft) expects nine packages and leaves out Android; 0.1.20 has ten |
| `documentation_achievements` | MUST | Met | Badges at the top of the [README](../README.md) |
| `accessibility_best_practices` | SHOULD | Unmet | Controls carry screen-reader labels through AccessKit, and the tests in `crates/veil-app/src/tests/ui.rs` find controls by those names. No accessibility review by a person, and no test with a real screen reader, is recorded |
| `internationalization` | SHOULD | Unmet | Interface text is English and written in the code |
| `sites_password_security` | MUST | N/A | The project's sites are on GitHub. Veil stores no passwords for users |

## Change control and reporting

| Criterion | Level | Answer | Evidence or reason |
|---|---|---|---|
| `maintenance_or_update` | MUST | Met | Only the latest release is supported ([SECURITY.md](../SECURITY.md#supported-versions)). The app offers the update, and [CHANGELOG.md](../CHANGELOG.md) says when every device must update |
| `report_tracker` | MUST | Met | [GitHub issues](https://github.com/UCSLabs/veil/issues) |
| `vulnerability_report_credit` | MUST | Met | The [published advisories](https://github.com/UCSLabs/veil/security/advisories?state=published) credit their reporter. SECURITY.md also promises credit in the changelog, which gives only the advisory numbers |
| `vulnerability_response_process` | MUST | Met | [SECURITY.md](../SECURITY.md#what-happens-next) |

## Quality

| Criterion | Level | Answer | Evidence or reason |
|---|---|---|---|
| `coding_standards` | MUST | Met | [CONTRIBUTING.md](../CONTRIBUTING.md#coding-standards) |
| `coding_standards_enforced` | MUST | Unmet | CI enforces Clippy but not `rustfmt` |
| `build_standard_variables` | MUST | Met | Not N/A: Veil compiles C. Cargo reads `RUSTFLAGS`, and [`build.rs`](../crates/veil-media/build.rs) builds libopus with the `cc` crate, which reads `CC` and `CFLAGS` |
| `build_preserve_debug` | SHOULD | Unmet | Cargo keeps debug information when a profile asks for it, but [`package.sh`](../packaging/linux/package.sh) always strips the Linux programs |
| `build_non_recursive` | MUST | Met | Cargo builds the workspace from one dependency graph ([`Cargo.toml`](../Cargo.toml)) |
| `build_repeatable` | MUST | Unmet | Not shown for any release. Planned as [REPRO-01](ROADMAP.md#repro-01-let-anyone-check-that-a-release-matches-its-source) |
| `installation_common` | MUST | Met | MSI, DMG, `.deb`, `.rpm`, Arch package, AppImage and APK ([README](../README.md)) |
| `installation_standard_variables` | MUST | N/A | There is no `make install` step. The system's own package manager or installer chooses the place |
| `installation_development_quick` | MUST | Met | Rust through `rustup`, then `cargo build` and `cargo test`. Linux packages are listed in [`ci.yml`](../.github/workflows/ci.yml). See [CONTRIBUTING.md](../CONTRIBUTING.md#build-and-test) |
| `external_dependencies` | MUST | Met | [`Cargo.lock`](../Cargo.lock) and [DEPENDENCIES.md](DEPENDENCIES.md) |
| `dependency_monitoring` | MUST | Unmet | Crates are checked daily by [`audit.yml`](../.github/workflows/audit.yml) and by Dependabot alerts. The criterion also covers bundled copies, and nothing checks libopus in `crates/veil-media/vendor/opus` |
| `updateable_reused_components` | MUST | Met | Crates update through Cargo. [`VENDORED.md`](../crates/veil-media/vendor/opus/VENDORED.md#updating) gives the steps for libopus |
| `interfaces_current` | SHOULD | Met | CI denies deprecation warnings. One exception is allowed and explained, in [`tls.rs`](../crates/veil-net/src/tls.rs) |
| `automated_integration_testing` | MUST | Met | [`ci.yml`](../.github/workflows/ci.yml) runs the tests on every pull request and push to `main` |
| `regression_tests_added50` | MUST | Not decided | Required by [CONTRIBUTING.md](../CONTRIBUTING.md#what-a-good-pull-request-has), but the evidence so far does not show half. Of the 4 commits up to `3bcc797` whose subject starts with "fix", 1 adds a test for its bug (`d8d7489`). `23e2d76` adds tests, but not for the menu bug it fixed; `call_menus.rs` in the UI tests covers that later. `c565715` adds none, and `de3aa9f` only fixes lint. Check the closed bugs of the last six months before answering |
| `test_statement_coverage80` | MUST | Unmet | 63.14% on [Codecov](https://codecov.io/gh/UCSLabs/veil) on 27/12/2026, measured on Linux without the Windows media code |
| `test_policy_mandated` | MUST | Met | [CONTRIBUTING.md](../CONTRIBUTING.md#what-a-good-pull-request-has) |
| `tests_documented_added` | MUST | Met | The same section, and the [pull request template](../.github/pull_request_template.md) |
| `warnings_strict` | MUST | Met | `-D warnings` in [`ci.yml`](../.github/workflows/ci.yml), and the lints in [`Cargo.toml`](../Cargo.toml) |

## Security

Veil does use TLS, so the TLS criteria are not N/A as #142 suggested. Links between devices are
QUIC, which is built on TLS 1.3, and the update check uses HTTPS.

| Criterion | Level | Answer | Evidence or reason |
|---|---|---|---|
| `implement_secure_design` | MUST | Met | [ASSURANCE.md](ASSURANCE.md#secure-design-principles-applied) |
| `crypto_weaknesses` | MUST | Met | MLS with X25519, ChaCha20-Poly1305, SHA-256 and Ed25519 ([ARCHITECTURE.md](ARCHITECTURE.md#51-layers)) |
| `crypto_algorithm_agility` | SHOULD | Unmet | On purpose: one ciphersuite means no downgrade to attack. Changing it needs a new version |
| `crypto_credential_agility` | MUST | Met | The device key is in its own sealed file, apart from settings and logs ([`keyseal.rs`](../crates/veil-app/src/keyseal.rs)). A node's key is in the file its settings name ([example](../crates/veil-node/veil-node.example.toml)). Neither is compiled in |
| `crypto_used_network` | SHOULD | Met | Calls and helper links use QUIC with TLS 1.3, and updates use HTTPS. The exception is asking the home router to open a port: UPnP allows only plain HTTP on the local network ([TRANSPARENCY.md](TRANSPARENCY.md)) |
| `crypto_tls12` | SHOULD | Met | Device links accept TLS 1.3 only ([`tls.rs`](../crates/veil-net/src/tls.rs)). HTTPS uses rustls, which has nothing older than TLS 1.2 |
| `crypto_certificate_verification` | MUST | Met | HTTPS checks certificates against the public root list ([`download.rs`](../crates/veil-app/src/update/download.rs)). Device links have no certificates: the dialler checks the other side's exact public key. One fetch accepts any key, because its answer proves itself ([`tls.rs`](../crates/veil-net/src/tls.rs)) |
| `crypto_verification_private` | MUST | Met | The certificate or key is checked in the handshake, before any request is sent |
| `signed_releases` | MUST | Unmet | Releases are signed, and [RELEASING.md](RELEASING.md#verify-the-draft) shows how to check them. But the criterion says the private key must not be on the site that distributes the software, and it is a GitHub secret while GitHub hosts the downloads. The build provenance uses no stored key and may satisfy this, but no user guide explains it |
| `version_tags_signed` | SUGGESTED | Unmet | Release tags are plain, unsigned tags |
| `input_validation` | MUST | Met | [ASSURANCE.md](ASSURANCE.md#countering-common-weaknesses) and the [fuzz targets](../fuzz/fuzz_targets) |
| `hardening` | SHOULD | Met | Rust with `unsafe` forbidden outside listed modules ([TRANSPARENCY.md](TRANSPARENCY.md#5-code-rust-cannot-check)), and libopus built with its run-time checks on ([`build.rs`](../crates/veil-media/build.rs)) |
| `assurance_case` | MUST | Met | [ASSURANCE.md](ASSURANCE.md) |

## Analysis

| Criterion | Level | Answer | Evidence or reason |
|---|---|---|---|
| `static_analysis_common_vulnerabilities` | MUST | Met | [CodeQL](../.github/workflows/codeql.yml) and Clippy |
| `dynamic_analysis_unsafe` | MUST | Met | [Nightly fuzzing](../.github/workflows/fuzz.yml) with AddressSanitizer. The targets cover Veil's own parsers. They do not reach the C audio and video decoders |
