#!/usr/bin/env bash
# Gate 3 parity pipeline: retrain the recorded model, export it to ONNX,
# rebuild the shared fixture, and compare Python ONNX Runtime with the
# Rust jeumpa-onnx executor. Exits non-zero when parity fails.
set -euo pipefail

cd "$(dirname "$0")/.."

PYTHON="${PYTHON:-.venv/bin/python}"
if [ ! -x "$PYTHON" ]; then
  echo "parity: $PYTHON not found; create the venv and install train/requirements.txt" >&2
  exit 127
fi
if ! "$PYTHON" -c "import onnx, onnxruntime, numpy" >/dev/null 2>&1; then
  echo "parity: onnx, onnxruntime and numpy are required in $PYTHON" >&2
  echo "parity: run $PYTHON -m pip install -r train/requirements.txt" >&2
  exit 2
fi

echo "parity: 1/4 retrain the recorded WDBC model and write the bundle"
cargo run -q -p jeumpa-decide --example wdbc_baseline

echo "parity: 2/4 write the shared fixture from the recorded split"
cargo run -q -p jeumpa-decide --example onnx_parity -- write-fixture

echo "parity: 3/4 export ONNX and record the Python reference"
"$PYTHON" train/export_onnx.py

echo "parity: 4/4 execute the ONNX graph in Rust and compare"
cargo run -q -p jeumpa-decide --example onnx_parity -- check

echo "parity: passed"
