#!/usr/bin/env bash
# Latensi CLI jeumpa-serve (Fase 6): muat bundle, per baris, dan proses penuh.
#
#   ./scripts/cli-latency.sh            # OUT=runs/021-cli-latency
#   OUT=/tmp/x ./scripts/cli-latency.sh
#
# Butuh binary release, karena angka proses penuh memakai binary itu.
set -euo pipefail

OUT="${OUT:-runs/021-cli-latency}"
cd "$(dirname "$0")/.."

cargo build --release -p jeumpa-serve
cargo run --release -p jeumpa-serve --example cli_latency -- "$OUT"

echo
echo "bukti: $OUT/metrics.json"
