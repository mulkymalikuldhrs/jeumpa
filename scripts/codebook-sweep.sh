#!/usr/bin/env bash
# ADR-0006 tahap B: sapu ukuran codebook (1/2/3 level x 8/16/32 entri) pada
# WDBC, ukur rekonstruksi di split held-out, tulis bukti ke runs/.
#
# Usage:
#   ./scripts/codebook-sweep.sh
#   SEEDS="1337 1338" OUT=runs/016-codebook-size-sweep ./scripts/codebook-sweep.sh
set -euo pipefail

cd "$(dirname "$0")/.."

SEEDS="${SEEDS:-1337 1338 1339 1340 1341 1342 1343 1344 1345 1346}"
OUT="${OUT:-runs/016-codebook-size-sweep}"
PYTHON="${PYTHON:-python3}"

echo "codebook-sweep: train 1/2/3 levels x 8/16/32 entries on the train split"
"$PYTHON" train/codebook_sweep.py --out "$OUT" --seeds $SEEDS

echo "codebook-sweep: passed"
