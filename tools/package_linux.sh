#!/bin/bash
# Builds the portable Linux archive: tools/package_linux.sh OUTPUT_FOLDER
#
# The build runs in an Ubuntu 22.04 container with the Rust toolchain of this machine. The older glibc
# there lets the game start on older systems, and no path of this machine ends up in the program.
set -euo pipefail
cd "$(dirname "$0")/.."
out=${1:?usage: tools/package_linux.sh OUTPUT_FOLDER}
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1 | tr + .)
name=Thunderwake_${version}_linux-x86_64

cargo fetch --locked
mkdir -p target/portable "$out"
# Only the downloaded libraries are visible inside, not the rest of ~/.cargo.
podman run --rm --security-opt label=disable \
    -v "$PWD":/build:ro -v "$PWD/target/portable":/target \
    -v "$(rustc --print sysroot)":/rust:ro \
    -v "${CARGO_HOME:-$HOME/.cargo}/registry":/cargo/registry:ro \
    -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/target -w /build \
    docker.io/library/ubuntu:22.04 bash -euc '
        apt-get -qq update
        DEBIAN_FRONTEND=noninteractive apt-get -qq install -y --no-install-recommends \
            gcc libc6-dev pkg-config libudev-dev libwayland-dev libxkbcommon-dev \
            libasound2-dev >/dev/null
        PATH=/rust/bin:$PATH cargo build --release --locked --offline'

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir "$stage/$name"
cp target/portable/release/thunderwake "$stage/$name/"
cp docs/release/README-player.md "$stage/$name/README.md"
git ls-files assets | xargs cp --parents -t "$stage/$name"
python3 tools/third_party_licenses.py > "$stage/$name/THIRD_PARTY_LICENSES.txt"
rm -f "$out/$name.zip"
archive=$(realpath "$out")/$name.zip
(cd "$stage" && zip -qrX "$archive" "$name")
(cd "$out" && sha256sum "$name.zip" | tee "$name.zip.sha256")
