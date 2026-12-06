#!/usr/bin/env bash
# ADR-0006 tahap B: latih codebook residual k-means di train/codebook.py,
# ukur kualitas rekonstruksi pada split held-out, lalu buktikan artefaknya
# sama bit dengan `jeumpa_ncm::train_codebooks`.
#
# Usage:
#   SEEDS="1337 1338" OUT=runs/012-codebook-reconstruction ./scripts/codebook.sh
set -euo pipefail

cd "$(dirname "$0")/.."

export PATH="$HOME/.cargo/bin:$PATH"

SEEDS="${SEEDS:-1337 1338 1339 1340 1341 1342 1343 1344 1345 1346}"
OUT="${OUT:-runs/012-codebook-reconstruction}"
PYTHON="${PYTHON:-python3}"

echo "codebook: 1/3 train residual k-means and measure reconstruction"
"$PYTHON" train/codebook.py --out "$OUT" --seeds $SEEDS

echo "codebook: 2/3 retrain the same rows in Rust for parity"
FIRST_SEED="${SEEDS%% *}"
cargo run -q --release -p jeumpa-ncm --example codebook_parity -- \
  "$OUT/wdbc/seed-$FIRST_SEED/train_features.txt" 3 16 25 \
  >"$OUT/wdbc/seed-$FIRST_SEED/rust_codebook.json"

echo "codebook: 3/3 compare Python and Rust codebooks"
"$PYTHON" train/codebook.py --parity "$OUT/wdbc/seed-$FIRST_SEED"

echo "codebook: passed"
