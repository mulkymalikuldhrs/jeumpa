#!/usr/bin/env bash
# Latensi HTTP jeumpa-serve: satu permintaan dan dua permintaan bersamaan.
#
#   ./scripts/http-latency.sh            # OUT=runs/029-http-latency
#   OUT=/tmp/x ./scripts/http-latency.sh
#
# Butuh binary release, karena server dijalankan sebagai proses anak.
set -euo pipefail

OUT="${OUT:-runs/029-http-latency}"
cd "$(dirname "$0")/.."

cargo build --release -p jeumpa-serve
cargo run --release -p jeumpa-serve --example http_latency -- "$OUT"

echo
echo "bukti: $OUT/metrics.json"
