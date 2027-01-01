# shellcheck shell=bash
# Settings that make a build give the same bytes on any computer (docs/RELEASING.md,
# "Repeatable builds"). Sourced by packaging/linux/package.sh and packaging/macos/package.sh
# after they set ROOT and CARGO_TARGET_DIR. packaging/repeatable-env.ps1 is the same for Windows
# and Android.
#
# - SOURCE_DATE_EPOCH: the time of the commit being built, for every time a package records.
# - Build folders are replaced in the programs: Rust panic messages and C's __FILE__ hold them.
#   Cargo leaves flags with --remap-path-prefix out of its crate hashes, so the names built
#   from those hashes stay the same too.
# The caller's own RUSTFLAGS, CFLAGS and CXXFLAGS are kept.

if [ -z "${SOURCE_DATE_EPOCH:-}" ]; then
  if ! SOURCE_DATE_EPOCH="$(git -C "$ROOT" -c log.showSignature=false log -1 --format=%ct HEAD)"; then
    echo "error: no git commit to take the time from: set SOURCE_DATE_EPOCH" >&2
    exit 1
  fi
fi
export SOURCE_DATE_EPOCH
export TZ=UTC LC_ALL=C
# Apple's ar, ranlib and linker: write 0 where they would write a file's time.
export ZERO_AR_DATE=1
umask 022

repeatable_env() {
  local cargo_home="${CARGO_HOME:-$HOME/.cargo}" sysroot commit pair flag flags="" sep=$'\x1f'
  sysroot="$(cd "$ROOT" && rustc --print sysroot)"
  commit="$(cd "$ROOT" && rustc -vV | sed -n 's/^commit-hash: //p')"
  # The last match wins, so inner folders come after the folders that hold them.
  local pairs=(
    "$cargo_home=/cargo"
    "$ROOT=/veil"
    "$CARGO_TARGET_DIR=/veil/target"
    "$sysroot=/rust"
    "$sysroot/lib/rustlib/src/rust=/rustc/$commit"
  )
  # CARGO_ENCODED_RUSTFLAGS separates flags with 0x1f, so folders may contain spaces.
  if [ -n "${CARGO_ENCODED_RUSTFLAGS:-}" ]; then
    flags="$CARGO_ENCODED_RUSTFLAGS"
  else
    for flag in ${RUSTFLAGS:-}; do flags="${flags:+$flags$sep}$flag"; done
  fi
  for pair in "${pairs[@]}"; do
    flags="${flags:+$flags$sep}--remap-path-prefix=$pair"
    case "$pair" in
      # shortcut: the cc crate splits CFLAGS at spaces, so such a folder stays in the
      # programs. Build in a folder without spaces to compare hashes.
      *[[:space:]]*) echo "warning: '$pair' has a space: C code keeps the folder's name" >&2 ;;
      *)
        CFLAGS="${CFLAGS:+$CFLAGS }-ffile-prefix-map=$pair"
        CXXFLAGS="${CXXFLAGS:+$CXXFLAGS }-ffile-prefix-map=$pair"
        ;;
    esac
  done
  export CARGO_ENCODED_RUSTFLAGS="$flags" CFLAGS CXXFLAGS
}
repeatable_env
