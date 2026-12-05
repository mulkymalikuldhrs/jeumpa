#!/usr/bin/env bash
# Gate 3 parity pipeline: prove the contract validator rejects bad
# bundles, validate both bundles, retrain the recorded models, export
# them to ONNX, rebuild the shared fixture, and compare Python ONNX
# Runtime with the Rust jeumpa-onnx executor. Exits non-zero when any
# step fails.
set -euo pipefail

cd "$(dirname "$0")/.."

PYTHON="${PYTHON:-.venv/bin/python}"
if [ ! -x "$PYTHON" ]; then
  echo "parity: $PYTHON not found; create the venv and install train/requirements.txt" >&2
  exit 127
fi
if ! "$PYTHON" -c "import onnx, onnxruntime, numpy, jsonschema" >/dev/null 2>&1; then
  echo "parity: onnx, onnxruntime, numpy and jsonschema are required in $PYTHON" >&2
  echo "parity: run $PYTHON -m pip install -r train/requirements.txt" >&2
  exit 2
fi

echo "parity: 1/8 prove the contract validator rejects invalid bundles"
"$PYTHON" train/validate_bundle.py --self-test

echo "parity: 2/8 validate both model.json files against the schema"
"$PYTHON" train/validate_bundle.py

echo "parity: 3/8 retrain the recorded WDBC models and write both bundles"
cargo run -q -p jeumpa-decide --example wdbc_baseline

echo "parity: 4/8 write the shared fixture from the recorded split"
cargo run -q -p jeumpa-decide --example onnx_parity -- write-fixture

echo "parity: 5/8 export the linear bundle and record the Python reference"
"$PYTHON" train/export_onnx.py runs/002-wdbc-baseline

echo "parity: 6/8 export the MLP bundle and record the Python reference"
"$PYTHON" train/export_onnx.py runs/005-wdbc-mlp

echo "parity: 7/8 execute the linear ONNX graph in Rust and compare"
cargo run -q -p jeumpa-decide --example onnx_parity -- check linear

echo "parity: 8/8 execute the MLP ONNX graph in Rust and compare"
cargo run -q -p jeumpa-decide --example onnx_parity -- check mlp

echo "parity: re-validate what the exporter wrote"
"$PYTHON" train/validate_bundle.py

echo "parity: passed"
