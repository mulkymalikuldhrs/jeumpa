#!/usr/bin/env bash
# Build the Fase 5 chronological split and anti-lookahead evidence.
#
# The Bitstamp CSV is not committed (381 MB, CC BY-SA 4.0); download it from
# the URL pinned in configs/datasets.yaml and check its SHA256 first.
#
# Usage:
#   ./scripts/phase5-split.sh
#   CSV=/path/to/btcusd_1-min_data.csv OUT=runs/015-phase5-split ./scripts/phase5-split.sh
set -euo pipefail

CSV="${CSV:-data/btcusd-bitstamp-1min/btcusd_1-min_data.csv}"
OUT="${OUT:-runs/015-phase5-split}"

if [ ! -f "$CSV" ]; then
  printf 'missing %s: download version 802 from configs/datasets.yaml first\n' "$CSV" >&2
  exit 1
fi

cargo run --release -p jeumpa-market --example phase5_split -- "$CSV" "$OUT"
