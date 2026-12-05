#!/usr/bin/env bash
# Repeats the Fase 1 baselines (synthetic + WDBC) across several seeds.
#
# Each seed reruns the whole pipeline: data generation/split, model fit,
# validation-based selection, temperature fitting, conformal fitting, and
# final-test evaluation. Per-seed metrics land in
# `<out>/<task>/seed-<seed>/metrics.json`, then `train/seed_sweep.py`
# aggregates mean/min/max into `<out>/summary.json`.
#
# Usage: SEEDS="1337 1338" OUT=runs/004-seed-sweep ./scripts/seed-sweep.sh
set -euo pipefail

cd "$(dirname "$0")/.."

export PATH="$HOME/.cargo/bin:$PATH"

SEEDS="${SEEDS:-1337 1338 1339 1340 1341 1342 1343 1344 1345 1346}"
OUT="${OUT:-runs/004-seed-sweep}"

cargo build -q -p jeumpa-decide --examples

for seed in $SEEDS; do
  echo "== seed $seed =="
  ./target/debug/examples/probability_baseline "$seed" "$OUT/synthetic/seed-$seed" \
    >/dev/null
  ./target/debug/examples/wdbc_baseline "$seed" "$OUT/wdbc/seed-$seed" >/dev/null
done

python3 train/seed_sweep.py "$OUT"
