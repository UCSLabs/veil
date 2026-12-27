# Contributing to Veil

Thank you for helping. Veil is a small project, so a short issue before a large change saves
everyone time.

## Before you start

Every Veil session opens the live roadmap and updates its shared work state. Follow
[AGENTS.md](AGENTS.md) and start with `python tools/roadmap.py start --session <id> --title "<task>"`.
The highlighted next action, work states and completion evidence are shared across sessions;
the generated HTML also remains available as an offline snapshot. See
[Roadmap tracking](docs/ROADMAP_TRACKING.md) for commands and live-preview behaviour.

- **Security holes:** do not open an issue. See [SECURITY.md](SECURITY.md).
- **Bugs and ideas:** open an issue with the template. Say what you expected and what happened.
- **Large changes:** open an issue first, so we can agree the approach before you build it.
- **New here?** Small starter tasks are labelled
  [`good first issue`](https://github.com/UCSLabs/veil/issues?q=is%3Aissue%20is%3Aopen%20label%3A%22good%20first%20issue%22).
  If none is open, open an issue saying what you would like to work on.

Read [GOVERNANCE.md](GOVERNANCE.md) for who decides what, [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for the design,
[docs/ASSURANCE.md](docs/ASSURANCE.md) for why it is secure, and
[docs/HANDOFF.md](docs/HANDOFF.md) for what is done and what is next.
The handoff also contains historical notes; its current snapshot and the code take
precedence over old next-step lists. User setup is in
[Getting started](docs/GETTING_STARTED.md), node setup in
[Self-hosting](docs/SELF_HOSTING.md), and release maintenance in
[Releasing](docs/RELEASING.md).

## Build and test

Veil builds on Windows, Linux and macOS with Rust 1.98.1. `rust-toolchain.toml` pins
that version for local builds, CI and releases. Media uses
Media Foundation and WASAPI on Windows, Video4Linux2 and ALSA on Linux, and AVFoundation and
Core Audio on macOS. Linux also needs the development packages listed in
`.github/workflows/ci.yml`; released Linux binaries need glibc 2.39 or later.

```bash
cargo build -p veil-app --release
cargo test -p veil-security -p veil-topology
cargo clippy --workspace --all-targets --locked
python tools/licences.py --check
python tools/spdx_headers.py --check
```

The full test suite is large. Run the tests for the crates you changed. CI runs everything.
Tests marked `#[ignore]` need a camera, microphone or open ports.

The synthetic call suite uses generated video and silent speaker playback, with no camera
or microphone capture. On Windows, run it explicitly with:

```bash
cargo test -p veil-app engine::loopback -- --ignored --test-threads=1
```

This exercises admission, raised hands, chat/reactions, screen changes and call shutdown on
localhost. It does not replace a call between separate devices or networks. Do not run all
ignored tests casually: other tests can capture the camera or microphone or map router ports.

For a desktop UI-only demo, build with `--features dev-ui`, set `VEIL_START=call` and
`VEIL_DEV_NO_CAPTURE=1`. The latter keeps real camera/microphone capture off while inspecting
layouts and simulated joins. Both variables are development features, ignored by normal builds.

UI changes follow the shared UCSLabs UI guidelines (kept privately; ask a maintainer) and
[Veil's profile](docs/design/profiles/veil.md). Cite rule IDs in reviews.

CI runs the full workspace tests on Windows, Clippy on all three operating systems, and
debug builds on Linux/macOS. The release workflow builds and packages optimised binaries.
Normal CI does not run the ignored hardware or real-network tests.

## What a good pull request has

- **One change.** A fix or a feature, not both.
- **Tests with the code.** This is required: new functionality and bug fixes must add tests
  to the automated suite in the same pull request, above all for pure functions and anything
  security relevant. A pull request without them needs a reason in its description.
- **Clippy clean.** CI builds with `-D warnings`.
- **Docs kept true.** If your change alters what Veil protects, what it depends on, or what other
  parties can see, update [docs/TRANSPARENCY.md](docs/TRANSPARENCY.md) in the same pull request.
- **No new `unsafe`** outside `veil-media`'s documented FFI modules and the Android launcher's
  single exported entry-point attribute (see Transparency), and no new dependency for a few
  lines of code. A new dependency must pass `tools/licences.py`.
- **Small files.** Aim for under 500 lines per file. Split by responsibility.

## Code review

Every pull request needs an approving review from a person other than its author, after the
last change that matters. At least one approval must come from a maintainer
([GOVERNANCE.md](GOVERNANCE.md#roles)). A review by a bot helps, but does not count as the approval.
For a pull request a bot opened, such as Dependabot's, the maintainer who merges it reviews it.

GitHub requires the `test`, `supply-chain` and CodeQL checks on `main`. It does not enforce the
approval, so whoever merges checks for it. [CODEOWNERS](.github/CODEOWNERS) asks the right maintainers.

The reviewer reads the change itself, not only the description, and checks that:

- **It does what it says**, solves the problem at its cause, and does one thing.
- **Errors are handled**, and input from the network, files or other members is validated and bounded.
- **Trust rules hold:** identity checks, admission, removal and privacy settings are not weakened
  or bypassed. Changes to the paths CODEOWNERS marks as keys, encryption, updates or build
  and release should be reviewed by both owners listed.
- **Tests come with it**, and would fail without the change. A missing test has a stated reason.
- **The points under "What a good pull request has" are met**, including new `unsafe`,
  dependencies and `docs/TRANSPARENCY.md`.
- **It is readable:** clear names, small files, and comments that say why.
- **CI passes**, and what CI cannot test (a real camera, a real network, a phone) is stated as
  tested by hand or not tested.

Reviewers mark what must change before merging and what is only a suggestion. The author
answers every point. Disagreements follow [GOVERNANCE.md](GOVERNANCE.md#how-decisions-are-made).

## Coding standards

Rust code follows the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/) and
the [Rust style guide](https://doc.rust-lang.org/style-guide/), formatted with `rustfmt` (not
yet enforced in CI, see #140). Clippy enforces the rest: CI runs it on all targets with
`-D warnings`. Python tools follow [PEP 8](https://peps.python.org/pep-0008/) (not checked).

## Writing style

Docs and interface text use plain English: short sentences, one idea each, UK spelling. Say
what something does, then why. Interface labels are short; detail goes in tooltips.

## Licence

Unless you say otherwise, anything you submit is dual licensed under
[Apache-2.0](LICENSE-APACHE) and [MIT](LICENSE-MIT), as the rest of Veil.

Every source file starts with a licence and copyright line. For a new file, `git add` it and run
`python tools/spdx_headers.py`, which adds them. CI checks it.
