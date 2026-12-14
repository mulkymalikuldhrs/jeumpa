#!/usr/bin/env bash
# Bukti validasi skema untuk keluaran jeumpa-serve (Gate 6).
#
#   ./scripts/decision-schema.sh              # OUT=runs/025-decision-schema
#   OUT=/tmp/x ./scripts/decision-schema.sh
#
# Memeriksa CLI `decide`, `predict --decision`, POST /decision (jawaban dan
# abstain), seluruh 57 baris fixture, dan dua kontrol negatif terhadap
# `schemas/decision.schema.json`. Butuh binary release, karena dua jalur
# dijalankan sebagai proses.
set -euo pipefail

OUT="${OUT:-runs/025-decision-schema}"
cd "$(dirname "$0")/.."

cargo build --release -p jeumpa-serve
cargo run --release -p jeumpa-serve --example schema_evidence -- "$OUT"

echo
echo "bukti: $OUT/metrics.json"
