#!/usr/bin/env bash
# Pemeriksaan wajib sebelum commit.
set -euo pipefail

cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --all

# MSRV dikunci di Cargo.toml (rust-version = "1.88"). Bila toolchain itu
# terpasang, kompilasi seluruh target dengannya supaya fitur yang lebih baru
# tidak masuk diam-diam.
if command -v rustup >/dev/null 2>&1 &&
  rustup toolchain list 2>/dev/null | grep -q '^1\.88\.0-'; then
  cargo +1.88.0 check --workspace --all-targets
else
  echo "verify: MSRV 1.88 dilewati (rustup toolchain install 1.88.0)"
fi

echo "verify: semua hijau"
