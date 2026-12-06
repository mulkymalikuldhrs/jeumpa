#!/usr/bin/env bash
# ADR-0006 tahap B: latih codebook residual k-means di train/codebook.py,
# ukur kualitas rekonstruksi pada split held-out, tulis artefak kanonik
# `codebook.vq`, lalu buktikan (a) codebook Python sama bit dengan
# `jeumpa_ncm::train_codebooks` dan (b) berkas kanonik yang dimuat ulang
# menghasilkan berkas dan kode yang sama.
#
# Usage:
#   SEEDS="1337 1338" OUT=runs/012-codebook-reconstruction ./scripts/codebook.sh
set -euo pipefail

cd "$(dirname "$0")/.."

export PATH="$HOME/.cargo/bin:$PATH"

SEEDS="${SEEDS:-1337 1338 1339 1340 1341 1342 1343 1344 1345 1346}"
OUT="${OUT:-runs/012-codebook-reconstruction}"
PYTHON="${PYTHON:-python3}"

echo "codebook: 1/4 train residual k-means, write artifacts, measure reconstruction"
"$PYTHON" train/codebook.py --out "$OUT" --seeds $SEEDS

FIRST_SEED="${SEEDS%% *}"
SEED_DIR="$OUT/wdbc/seed-$FIRST_SEED"

echo "codebook: 2/4 retrain the same rows in Rust for parity"
cargo run -q --release -p jeumpa-ncm --example codebook_parity -- \
  "$SEED_DIR/train_features.txt" 3 16 25 \
  >"$SEED_DIR/rust_codebook.json"

echo "codebook: 3/4 reload codebook.vq in Rust and re-encode the training rows"
for seed in $SEEDS; do
  cargo run -q --release -p jeumpa-ncm --example codebook_reload -- \
    "$OUT/wdbc/seed-$seed" >"$OUT/wdbc/seed-$seed/serialization.json"
done

echo "codebook: 4/4 compare codebooks, canonical file, and codes"
"$PYTHON" train/codebook.py --parity "$SEED_DIR"

echo "codebook: passed"
