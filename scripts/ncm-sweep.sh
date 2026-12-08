#!/usr/bin/env bash
# Tahap B ADR-0006: jalankan predictor NCM coarse-to-fine pada 10 seed,
# periksa replay dua proses, lalu agregasi ke `<out>/summary.json`.
#
# Tiap seed mengulang seluruh jalur: split lima arah, latih codebook
# residual-VQ dan kedua head pada train, pilih tau/m pada validation, fit
# temperature pada probability-calibration, fit conformal pada
# conformal-calibration, lalu satu evaluasi pada final test.
#
# OUT default adalah path kanonik ADR-0006 §7 (runs/004-ncm-baseline).
# runs/009-ncm-baseline adalah arsip run pertama 2026-12-05 dengan angka per
# seed yang sama; jangan jadikan OUT default agar arsip itu tidak tertimpa.
#
# Usage: SEEDS="1337 1338" OUT=runs/004-ncm-baseline ./scripts/ncm-sweep.sh
set -euo pipefail

cd "$(dirname "$0")/.."

export PATH="$HOME/.cargo/bin:$PATH"

SEEDS="${SEEDS:-1337 1338 1339 1340 1341 1342 1343 1344 1345 1346}"
OUT="${OUT:-runs/004-ncm-baseline}"
BIN=./target/release/examples/ncm_baseline

cargo build -q --release -p jeumpa-ncm --example ncm_baseline

for seed in $SEEDS; do
  echo "== seed $seed =="
  "$BIN" "$seed" "$OUT/synthetic/seed-$seed" synthetic >/dev/null
  "$BIN" "$seed" "$OUT/wdbc/seed-$seed" wdbc >/dev/null
done

# Replay dua proses: digest kode dan probabilitas harus identik. Latensi
# tidak dibandingkan karena memang berbeda antar-jalan.
echo "== replay =="
FIRST=$("$BIN" 1337 "$OUT/synthetic/seed-1337" synthetic --replay)
SECOND=$("$BIN" 1337 "$OUT/synthetic/seed-1337" synthetic --replay)
if [ "$FIRST" != "$SECOND" ]; then
  echo "REPLAY MISMATCH" >&2
  echo "$FIRST" >&2
  echo "$SECOND" >&2
  exit 1
fi
{
  echo "two separate processes, same seed 1337, synthetic, replay mode"
  echo "run 1: $FIRST"
  echo "run 2: $SECOND"
  echo "result: identical"
} >"$OUT/replay.txt"
echo "replay identical"

python3 train/ncm_sweep.py "$OUT"
