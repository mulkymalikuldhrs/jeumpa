#!/usr/bin/env python3
"""Export the selected Jeumpa model bundle to ONNX and write the Python reference.

Contract: docs/model-artifact.md, ADR-0004. Reads
`runs/002-wdbc-baseline/model.json`, writes `model.onnx` next to it, runs the
graph with ONNX Runtime on the shared fixture, and stores the reference
probabilities in `runs/003-onnx-parity/python_reference.json`.

The graph is deliberately tiny and auditable:

    probabilities = Softmax((features @ W + b) / T, axis=1)

Run order is handled by `scripts/parity.sh`.
"""

from __future__ import annotations

import hashlib
import json
import pathlib
import sys

import numpy as np

ROOT = pathlib.Path(__file__).resolve().parent.parent
BUNDLE_PATH = ROOT / "runs" / "002-wdbc-baseline" / "model.json"
ONNX_PATH = ROOT / "runs" / "002-wdbc-baseline" / "model.onnx"
FIXTURE_PATH = ROOT / "runs" / "003-onnx-parity" / "fixture.json"
REFERENCE_PATH = ROOT / "runs" / "003-onnx-parity" / "python_reference.json"

OPSET = 17
IR_VERSION = 8
NODES = ["MatMul", "Add", "Div", "Softmax"]
INPUT_NAME = "features"
OUTPUT_NAME = "probabilities"
NUMPY_TOLERANCE = 1e-6


def sha256(path: pathlib.Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def load_bundle() -> dict:
    bundle = json.loads(BUNDLE_PATH.read_text())
    if bundle.get("format") != "jeumpa-model-bundle":
        raise SystemExit(f"{BUNDLE_PATH}: unexpected format {bundle.get('format')!r}")
    if bundle.get("format_version") != 1:
        raise SystemExit(f"{BUNDLE_PATH}: unsupported format_version")

    model = bundle["model"]
    if model["kind"] != "softmax_regression":
        raise SystemExit(f"{BUNDLE_PATH}: contract v1 exports softmax_regression only")
    weights = np.asarray(bundle["weights"]["values"], dtype=np.float32)
    bias = np.asarray(bundle["weights"]["bias"], dtype=np.float32)
    temperature = float(bundle["calibration"]["temperature"])
    features = int(model["features"])
    classes = len(model["classes"])
    if weights.shape != (classes, features):
        raise SystemExit(f"weights shape {weights.shape} != ({classes}, {features})")
    if bias.shape != (classes,):
        raise SystemExit(f"bias shape {bias.shape} != ({classes},)")
    if int(model["params"]) != features * classes + classes:
        raise SystemExit("model.params does not match the weight shapes")
    if not np.isfinite(weights).all() or not np.isfinite(bias).all():
        raise SystemExit("weights must be finite")
    if not np.isfinite(temperature) or temperature <= 0.0:
        raise SystemExit("temperature must be finite and positive")
    if len(bundle["preprocessing"]["mean"]) != features:
        raise SystemExit("preprocessing.mean has the wrong length")
    if len(bundle["preprocessing"]["std"]) != features:
        raise SystemExit("preprocessing.std has the wrong length")
    return bundle


def build_onnx(bundle: dict) -> bytes:
    import onnx
    from onnx import TensorProto, helper, numpy_helper

    model = bundle["model"]
    features = int(model["features"])
    classes = len(model["classes"])
    declared = bundle["onnx"]

    # Rust stores weights as classes x features; MatMul needs features x classes.
    weights = np.asarray(bundle["weights"]["values"], dtype=np.float32).T
    bias = np.asarray(bundle["weights"]["bias"], dtype=np.float32)
    temperature = np.asarray(float(bundle["calibration"]["temperature"]), dtype=np.float32)

    nodes = [
        helper.make_node("MatMul", [INPUT_NAME, "weights"], ["logits"], name="matmul"),
        helper.make_node("Add", ["logits", "bias"], ["biased"], name="add_bias"),
        helper.make_node("Div", ["biased", "temperature"], ["scaled"], name="divide_temperature"),
        helper.make_node("Softmax", ["scaled"], [OUTPUT_NAME], name="softmax", axis=1),
    ]
    graph = helper.make_graph(
        nodes,
        "jeumpa_softmax_regression",
        [helper.make_tensor_value_info(INPUT_NAME, TensorProto.FLOAT, ["batch", features])],
        [helper.make_tensor_value_info(OUTPUT_NAME, TensorProto.FLOAT, ["batch", classes])],
        initializer=[
            numpy_helper.from_array(weights, name="weights"),
            numpy_helper.from_array(bias, name="bias"),
            numpy_helper.from_array(temperature, name="temperature"),
        ],
    )
    model_proto = helper.make_model(
        graph,
        producer_name="jeumpa-train",
        opset_imports=[helper.make_opsetid("", OPSET)],
    )
    model_proto.ir_version = IR_VERSION
    onnx.checker.check_model(model_proto)

    if [node.op_type for node in model_proto.graph.node] != NODES:
        raise SystemExit("exported graph does not match the declared node list")
    if declared["opset"] != OPSET or declared["nodes"] != NODES:
        raise SystemExit("bundle declares a different ONNX graph contract")
    if declared["input"]["name"] != INPUT_NAME or declared["output"]["name"] != OUTPUT_NAME:
        raise SystemExit("bundle declares different input/output names")
    return model_proto.SerializeToString()


def main() -> int:
    import onnx
    import onnxruntime

    bundle = load_bundle()
    ONNX_PATH.parent.mkdir(parents=True, exist_ok=True)
    ONNX_PATH.write_bytes(build_onnx(bundle))

    fixture = json.loads(FIXTURE_PATH.read_text())
    if fixture.get("format") != "jeumpa-parity-fixture":
        raise SystemExit(f"{FIXTURE_PATH}: unexpected fixture format")
    rows = np.asarray([row["features"] for row in fixture["rows"]], dtype=np.float32)
    features = int(bundle["model"]["features"])
    if rows.ndim != 2 or rows.shape[1] != features:
        raise SystemExit(f"fixture rows {rows.shape} do not match {features} features")

    session = onnxruntime.InferenceSession(
        str(ONNX_PATH), providers=["CPUExecutionProvider"]
    )
    onnx_probs = session.run([OUTPUT_NAME], {INPUT_NAME: rows})[0]

    weights = np.asarray(bundle["weights"]["values"], dtype=np.float32)
    bias = np.asarray(bundle["weights"]["bias"], dtype=np.float32)
    temperature = float(bundle["calibration"]["temperature"])
    logits = rows @ weights.T + bias
    scaled = logits / np.float32(temperature)
    scaled = scaled - scaled.max(axis=1, keepdims=True)
    exp = np.exp(scaled)
    numpy_probs = exp / exp.sum(axis=1, keepdims=True)

    numpy_diff = float(np.max(np.abs(numpy_probs - onnx_probs)))
    if numpy_diff > NUMPY_TOLERANCE:
        raise SystemExit(
            f"ONNX graph disagrees with the bundle weights: max |diff| {numpy_diff:.3e}"
        )
    if not np.isfinite(onnx_probs).all():
        raise SystemExit("ONNX produced non-finite probabilities")
    sums = onnx_probs.sum(axis=1)
    if float(np.max(np.abs(sums - 1.0))) > 1e-5:
        raise SystemExit("ONNX probabilities do not sum to one")

    reference = {
        "format": "jeumpa-python-reference",
        "format_version": 1,
        "fixture_sha256": sha256(FIXTURE_PATH),
        "model_json_sha256": sha256(BUNDLE_PATH),
        "model_onnx_sha256": sha256(ONNX_PATH),
        "onnx": {
            "opset": OPSET,
            "ir_version": IR_VERSION,
            "nodes": NODES,
            "runtime": f"onnxruntime {onnxruntime.__version__}",
            "onnx_python": onnx.__version__,
            "numpy": np.__version__,
        },
        "numpy_max_abs_diff_vs_onnx": numpy_diff,
        "samples": int(rows.shape[0]),
        "probabilities": onnx_probs.astype(np.float64).tolist(),
    }
    REFERENCE_PATH.parent.mkdir(parents=True, exist_ok=True)
    REFERENCE_PATH.write_text(json.dumps(reference, indent=2) + "\n")

    print(
        f"exported {ONNX_PATH.relative_to(ROOT)} "
        f"({ONNX_PATH.stat().st_size} bytes, opset {OPSET}, "
        f"nodes {', '.join(NODES)})"
    )
    print(
        f"reference {REFERENCE_PATH.relative_to(ROOT)}: {rows.shape[0]} rows, "
        f"numpy-vs-onnx max |diff| {numpy_diff:.3e}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
