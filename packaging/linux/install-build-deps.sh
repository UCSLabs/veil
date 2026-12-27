#!/usr/bin/env bash
# Install everything package.sh needs on Ubuntu 24.04 besides Rust. Used by release.yml and
# repeatable.yml, so a release and its repeat build cannot use different tools.
#
# Downloads nfpm, appimagetool and the AppImage runtime at pinned versions, checks each by
# SHA-256, and tells package.sh where they are (through GITHUB_ENV in CI, else printed).
#
# Usage: packaging/linux/install-build-deps.sh FOLDER_FOR_THE_TOOLS
set -euo pipefail
tools="${1:?usage: install-build-deps.sh FOLDER_FOR_THE_TOOLS}"

# Headers for eframe's X11 and Wayland back ends, ALSA for cpal, libclang for the v4l
# bindings, and nasm for OpenH264's assembly. Keep in step with ci.yml.
sudo apt-get update
sudo apt-get install -y --no-install-recommends \
  libxkbcommon-dev libwayland-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
  libxcb-randr0-dev libpipewire-0.3-dev libegl-dev libgbm-dev libdrm-dev \
  libasound2-dev libclang-dev nasm pkg-config desktop-file-utils

mkdir -p "$tools"
tools="$(cd "$tools" && pwd)"
fetch() {
  curl -fsSL -o "$tools/$1" "$2"
  echo "$3  $tools/$1" | sha256sum -c -
}
fetch nfpm.deb https://github.com/goreleaser/nfpm/releases/download/v2.49.0/nfpm_2.49.0_amd64.deb \
  45650c5f6109685436fa6ba91958eb93e09a899bb0d65dd5b7c3c66020c056d2
sudo dpkg -i "$tools/nfpm.deb"
fetch appimagetool https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage \
  ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
fetch runtime-x86_64 https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 \
  2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
chmod +x "$tools/appimagetool"
{
  echo "APPIMAGETOOL=$tools/appimagetool"
  echo "APPIMAGE_RUNTIME=$tools/runtime-x86_64"
} >>"${GITHUB_ENV:-/dev/stdout}"
