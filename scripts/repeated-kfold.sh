#!/usr/bin/env bash
# Measures the variance of the repeated k-fold split procedure.
#
# Dataset is fixed; only the partition changes. For every fold the held-out
# fold is the final test and the rest is split with the same five-role
# protocol as the Gate 1 baselines. `train/repeated_kfold.py` aggregates the
# R*K fold metrics and compares the corrected interval with the 10-seed
# bootstrap in runs/004-seed-sweep.
#
# Usage: OUT=runs/014-repeated-kfold REPEATS=5 FOLDS=5 ./scripts/repeated-kfold.sh
set -euo pipefail

cd "$(dirname "$0")/.."

export PATH="$HOME/.cargo/bin:$PATH"

OUT="${OUT:-runs/014-repeated-kfold}"
REPEATS="${REPEATS:-5}"
FOLDS="${FOLDS:-5}"

cargo build -q -p jeumpa-decide --examples

for task in synthetic wdbc; do
  echo "== $task: $FOLDS folds x $REPEATS repeats =="
  ./target/debug/examples/repeated_kfold "$task" "$OUT" "$REPEATS" "$FOLDS"
done

python3 train/repeated_kfold.py "$OUT"
