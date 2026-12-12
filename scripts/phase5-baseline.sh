#!/usr/bin/env bash
# Fase 5 baseline per horizon: class prior and softmax regression on the
# chronological split from runs/015-phase5-split.
#
# The Bitstamp CSV is not committed (381 MB, CC BY-SA 4.0); download it from
# the URL pinned in configs/datasets.yaml and check its SHA256 first.
#
# Usage:
#   ./scripts/phase5-baseline.sh
#   CSV=/path/to/btcusd_1-min_data.csv OUT=runs/019-phase5-baseline ./scripts/phase5-baseline.sh
set -euo pipefail

CSV="${CSV:-data/btcusd-bitstamp-1min/btcusd_1-min_data.csv}"
OUT="${OUT:-runs/019-phase5-baseline}"

if [ ! -f "$CSV" ]; then
  printf 'missing %s: download version 802 from configs/datasets.yaml first\n' "$CSV" >&2
  exit 1
fi

cargo run --release -p jeumpa-market --example phase5_baseline -- "$CSV" "$OUT"
