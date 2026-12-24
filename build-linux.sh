#!/bin/sh
# Builds byp for Linux as one file without dependencies, into release/. Needs Docker.
set -eu
cd "$(dirname "$0")"
arch=${1:-x86_64}
case $arch in
    x86_64) platform=linux/amd64 ;;
    aarch64) platform=linux/arm64 ;;
    *) echo "Choose x86_64 or aarch64." >&2; exit 2 ;;
esac
mkdir -p release
here=$(pwd -W 2>/dev/null || pwd)
MSYS_NO_PATHCONV=1 docker run --rm --platform "$platform" -v "$here:/src" -v "byteprint-build-$arch:/build" -v byteprint-cargo:/usr/local/cargo/registry \
    -w /src -e CARGO_TARGET_DIR=/build ${CARGO_BUILD_JOBS:+-e CARGO_BUILD_JOBS=$CARGO_BUILD_JOBS} rust:1.89-alpine \
    sh -ec 'apk add -q musl-dev && cargo build --release --locked && cp /build/release/byp "/src/release/byp-linux-'"$arch"'"'
cd release
{ echo "# byp $(sed -n 's/^version = "\(.*\)"/\1/p' ../Cargo.toml | head -n 1)"; sha256sum byp-*; } > SHA256SUMS
cat SHA256SUMS
