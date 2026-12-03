#!/usr/bin/env bash
# Pemeriksaan wajib sebelum commit.
set -euo pipefail

cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --all
echo "verify: semua hijau"
