#!/usr/bin/env bash
# Fase 5 backtest with spread, fee, slippage, and latency, plus per-regime
# metrics and drift/failure flags for the logistic baseline (ADR-0007 §7).
#
# The Bitstamp CSV is not committed (381 MB, CC BY-SA 4.0); download it from
# the URL pinned in configs/datasets.yaml and check its SHA256 first.
#
# Usage:
#   ./scripts/phase5-backtest.sh
#   CSV=/path/to/btcusd_1-min_data.csv OUT=runs/030-phase5-backtest ./scripts/phase5-backtest.sh
set -euo pipefail

CSV="${CSV:-data/btcusd-bitstamp-1min/btcusd_1-min_data.csv}"
OUT="${OUT:-runs/030-phase5-backtest}"

if [ ! -f "$CSV" ]; then
  printf 'missing %s: download version 802 from configs/datasets.yaml first\n' "$CSV" >&2
  exit 1
fi

cargo run --release -p jeumpa-market --example phase5_backtest -- "$CSV" "$OUT"
