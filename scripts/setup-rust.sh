#!/bin/bash
set -euo pipefail
rustup toolchain install stable --profile minimal
rustup default stable
if [[ "${TARGET_ARCH:-}" == arm64 && "$(uname -m)" != arm64 ]]; then
  rustup target add aarch64-apple-darwin
fi
rustc --version
