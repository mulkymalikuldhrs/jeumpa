#!/usr/bin/env bash
# Gate 3: cross-process replay with model/config/input hashes, CPU latency
# and peak RSS measurement, and an offline run inside a network namespace.
# Writes runs/006-replay-latency-offline/ and exits non-zero on failure.
set -euo pipefail

cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"

cargo run -q --release -p jeumpa-onnx --example gate3 -- orchestrate
