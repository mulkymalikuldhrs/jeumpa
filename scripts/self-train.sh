#!/usr/bin/env bash
# Self-training otonom (offline) dengan gerbang promosi pada data berlabel asli.
#
# Alur:
#   1. simulate  — bangun replay jeumpa-serve dari split WDBC yang sama dengan
#                  runs/002-wdbc-baseline (train berlabel, sisanya tanpa label,
#                  test hanya ke eval.jsonl)
#   2. fit       — latih model baru: label asli + label semu (prediksi model
#                  lama di atas ambang keyakinan)
#   3. export    — train/export_onnx.py membuat model.onnx kandidat
#   4. judge     — nilai model lama vs kandidat pada test berlabel; promosikan
#                  hanya bila Brier dan NLL lebih rendah dan ECE < 0,15
#
# Hasil: runs/028-self-training/. Keluar non-zero bila satu langkah gagal.
set -euo pipefail

cd "$(dirname "$0")/.."

PYTHON="${PYTHON:-.venv/bin/python}"
if [ ! -x "$PYTHON" ]; then
  echo "self-train: $PYTHON not found; create the venv and install train/requirements.txt" >&2
  exit 127
fi
if ! "$PYTHON" -c "import onnx, onnxruntime, numpy, jsonschema" >/dev/null 2>&1; then
  echo "self-train: onnx, onnxruntime, numpy and jsonschema are required in $PYTHON" >&2
  exit 2
fi

OUT="${OUT:-runs/028-self-training}"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
rm -rf "$OUT"
mkdir -p "$OUT/candidate"
LOG="$OUT/monitor.log"
: >"$LOG"

say() {
  printf '%s %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$*" | tee -a "$LOG"
}

BIN="./target/release/jeumpa-serve"
say "build: jeumpa-serve release"
cargo build --release -p jeumpa-serve --bins --examples >/dev/null

say "1/4 simulate: replay from WDBC split (seed 1337)"
cargo run --release -q -p jeumpa-serve --example self_train -- simulate \
  --bundle runs/002-wdbc-baseline \
  --data "$WORK/replay" \
  --eval "$WORK/eval.jsonl" \
  --csv data/wdbc/wdbc.csv --seed 1337 | tee -a "$LOG"

say "2/4 fit: labels from feedback plus pseudo-labels (confidence >= 0.90)"
cargo run --release -q -p jeumpa-serve --example self_train -- fit \
  --base runs/002-wdbc-baseline \
  --data "$WORK/replay" \
  --out "$OUT/candidate" \
  --min-confidence 0.90 --max-pseudo-ratio 1.0 --fit-fraction 0.8 \
  --seed 1337 --date "$(date -u +%Y-%m-%d)" | tee -a "$LOG"

say "3/4 export: candidate model.onnx via train/export_onnx.py"
"$PYTHON" train/export_onnx.py "$OUT/candidate" | tee -a "$LOG"

say "4/4 judge: held-out comparison and promotion decision"
cargo run --release -q -p jeumpa-serve --example self_train -- judge \
  --base runs/002-wdbc-baseline \
  --candidate "$OUT/candidate" \
  --eval "$WORK/eval.jsonl" \
  --out "$OUT" --date "$(date -u +%Y-%m-%d)" | tee -a "$LOG"

if grep -q '"promote": true' "$OUT/metrics.json"; then
  say "promote: yes — copy candidate to $OUT/promoted, keep base copy as rollback"
  mkdir -p "$OUT/promoted" "$OUT/rollback"
  cp "$OUT/candidate/model.json" "$OUT/candidate/model.onnx" \
     "$OUT/candidate/python_reference.json" "$OUT/promoted/"
  cp runs/002-wdbc-baseline/model.json runs/002-wdbc-baseline/model.onnx \
     "$OUT/rollback/"
  ROW="$(head -1 "$WORK/eval.jsonl" | sed 's/,"label":"[^"]*"//')"
  "$BIN" predict --bundle "$OUT/promoted" --json "$ROW" | tee -a "$LOG"
  echo "promote=yes" >>"$LOG"
else
  say "promote: no — candidate held; the served bundle stays runs/002-wdbc-baseline"
  echo "promote=no" >>"$LOG"
fi
say "done: evidence in $OUT/metrics.json"
echo "self-train: evidence written to $OUT/"
