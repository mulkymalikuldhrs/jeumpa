#!/usr/bin/env python3
"""Export a Jeumpa model bundle to ONNX and write the Python reference.

Contract: docs/model-artifact.md, ADR-0004. The bundle directory is the
first argument (default `runs/002-wdbc-baseline`). The script reads
`model.json` from it, writes `model.onnx` next to it, runs the graph with
ONNX Runtime on the shared fixture, and stores the reference probabilities
in `<bundle>/python_reference.json`.

Two bundle kinds share one graph family:

    softmax_regression: Softmax((features @ W + b) / T)
    mlp:                Softmax((act(... act(features @ W0 + b0) ...) @ Wn + bn) / T)

Every layer is MatMul -> Add, hidden layers add Relu or Tanh, and the
calibrated temperature sits inside the graph so the artifact's output is
the calibrated probability that Gate 2 reports.

Run order is handled by `scripts/parity.sh`.
"""

from __future__ import annotations

import hashlib
import json
import pathlib
import sys

import numpy as np

from validate_bundle import validate_path

ROOT = pathlib.Path(__file__).resolve().parent.parent
DEFAULT_BUNDLE_DIR = ROOT / "runs" / "002-wdbc-baseline"
FIXTURE_PATH = ROOT / "runs" / "003-onnx-parity" / "fixture.json"

OPSET = 17
IR_VERSION = 8
INPUT_NAME = "features"
OUTPUT_NAME = "probabilities"
NUMPY_TOLERANCE = 1e-6
KINDS = ("softmax_regression", "mlp")
ACTIVATIONS = {"relu": "Relu", "tanh": "Tanh"}


def sha256(path: pathlib.Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def load_bundle(bundle_dir: pathlib.Path) -> dict:
    path = bundle_dir / "model.json"
    failures = validate_path(path)
    if failures:
        raise SystemExit(
            "bundle violates schemas/model-bundle.schema.json:\n  "
            + "\n  ".join(failures)
        )
    bundle = json.loads(path.read_text())
    if bundle.get("format") != "jeumpa-model-bundle":
        raise SystemExit(f"{path}: unexpected format {bundle.get('format')!r}")
    if bundle.get("format_version") != 1:
        raise SystemExit(f"{path}: unsupported format_version")

    model = bundle["model"]
    kind = model["kind"]
    if kind not in KINDS:
        raise SystemExit(f"{path}: unsupported model.kind {kind!r}")
    features = int(model["features"])
    classes = len(model["classes"])
    if classes < 2:
        raise SystemExit(f"{path}: a bundle needs at least two classes")

    if len(bundle["preprocessing"]["mean"]) != features:
        raise SystemExit(f"{path}: preprocessing.mean has the wrong length")
    if len(bundle["preprocessing"]["std"]) != features:
        raise SystemExit(f"{path}: preprocessing.std has the wrong length")
    temperature = float(bundle["calibration"]["temperature"])
    if not np.isfinite(temperature) or temperature <= 0.0:
        raise SystemExit(f"{path}: temperature must be finite and positive")
    if bundle["calibration"]["method"] != "temperature_scaling":
        raise SystemExit(f"{path}: contract v1 exports temperature scaling only")

    layers = normalize_layers(path, bundle, features, classes)
    learned = sum(layer["values"].size + layer["bias"].size for layer in layers)
    if learned != int(model["params"]):
        raise SystemExit(
            f"{path}: model.params {model['params']} != {learned} layer elements"
        )
    for layer in layers:
        if not np.isfinite(layer["values"]).all() or not np.isfinite(layer["bias"]).all():
            raise SystemExit(f"{path}: weights must be finite")
    return bundle


def normalize_layers(
    path: pathlib.Path, bundle: dict, features: int, classes: int
) -> list[dict]:
    """Returns layers with ONNX-oriented weights (inputs x outputs)."""
    model = bundle["model"]
    weights = bundle["weights"]
    layers: list[dict] = []
    if model["kind"] == "softmax_regression":
        if weights.get("layout") != "classes x features":
            raise SystemExit(f"{path}: linear bundle needs layout 'classes x features'")
        values = np.asarray(weights["values"], dtype=np.float32)
        bias = np.asarray(weights["bias"], dtype=np.float32)
        if values.shape != (classes, features):
            raise SystemExit(
                f"{path}: weights shape {values.shape} != ({classes}, {features})"
            )
        if bias.shape != (classes,):
            raise SystemExit(f"{path}: bias shape {bias.shape} != ({classes},)")
        layers.append({"values": values.T, "bias": bias})
        return layers

    if weights.get("layout") != "layers":
        raise SystemExit(f"{path}: MLP bundle needs layout 'layers'")
    if model.get("hidden_activation") not in ACTIVATIONS:
        raise SystemExit(f"{path}: MLP bundle needs a supported hidden_activation")
    raw_layers = weights.get("layers") or []
    if not raw_layers:
        raise SystemExit(f"{path}: MLP bundle has no layers")
    for index, raw in enumerate(raw_layers):
        values = np.asarray(raw["values"], dtype=np.float32)
        bias = np.asarray(raw["bias"], dtype=np.float32)
        if values.ndim != 2:
            raise SystemExit(f"{path}: layer {index} weights are not rank 2")
        outputs, inputs = values.shape
        if bias.shape != (outputs,):
            raise SystemExit(
                f"{path}: layer {index} bias {bias.shape} != ({outputs},)"
            )
        layers.append({"values": values.T, "bias": bias})
    if layers[0]["values"].shape[0] != features:
        raise SystemExit(f"{path}: first layer does not take {features} features")
    if layers[-1]["values"].shape[1] != classes:
        raise SystemExit(f"{path}: last layer does not emit {classes} classes")
    for index in range(len(layers) - 1):
        if layers[index]["values"].shape[1] != layers[index + 1]["values"].shape[0]:
            raise SystemExit(f"{path}: layer {index} width does not match layer {index + 1}")
    return layers


def node_names(layers: list[dict], activation: str) -> list[str]:
    nodes: list[str] = []
    for _ in range(len(layers) - 1):
        nodes += ["MatMul", "Add", activation]
    nodes += ["MatMul", "Add", "Div", "Softmax"]
    return nodes


def build_onnx(bundle: dict, layers: list[dict]) -> bytes:
    import onnx
    from onnx import TensorProto, helper, numpy_helper

    model = bundle["model"]
    kind = model["kind"]
    features = int(model["features"])
    classes = len(model["classes"])
    declared = bundle["onnx"]
    activation = ACTIVATIONS.get(model.get("hidden_activation"), "")
    nodes = node_names(layers, activation)

    onnx_nodes = []
    initializer = []
    current = INPUT_NAME
    for index, layer in enumerate(layers):
        weights_name = f"layer{index}.weights"
        bias_name = f"layer{index}.bias"
        logits = f"layer{index}.logits"
        biased = f"layer{index}.biased"
        onnx_nodes.append(
            helper.make_node("MatMul", [current, weights_name], [logits], name=f"matmul_{index}")
        )
        onnx_nodes.append(
            helper.make_node("Add", [logits, bias_name], [biased], name=f"add_bias_{index}")
        )
        initializer.append(numpy_helper.from_array(layer["values"], name=weights_name))
        initializer.append(numpy_helper.from_array(layer["bias"], name=bias_name))
        current = biased
        if index < len(layers) - 1:
            activated = f"layer{index}.activated"
            onnx_nodes.append(
                helper.make_node(activation, [current], [activated], name=f"activate_{index}")
            )
            current = activated

    temperature = np.asarray(float(bundle["calibration"]["temperature"]), dtype=np.float32)
    onnx_nodes.append(
        helper.make_node("Div", [current, "temperature"], ["scaled"], name="divide_temperature")
    )
    onnx_nodes.append(
        helper.make_node("Softmax", ["scaled"], [OUTPUT_NAME], name="softmax", axis=1)
    )
    initializer.append(numpy_helper.from_array(temperature, name="temperature"))

    graph = helper.make_graph(
        onnx_nodes,
        f"jeumpa_{kind}",
        [helper.make_tensor_value_info(INPUT_NAME, TensorProto.FLOAT, ["batch", features])],
        [helper.make_tensor_value_info(OUTPUT_NAME, TensorProto.FLOAT, ["batch", classes])],
        initializer=initializer,
    )
    model_proto = helper.make_model(
        graph,
        producer_name="jeumpa-train",
        opset_imports=[helper.make_opsetid("", OPSET)],
    )
    model_proto.ir_version = IR_VERSION
    onnx.checker.check_model(model_proto)

    if [node.op_type for node in model_proto.graph.node] != nodes:
        raise SystemExit("exported graph does not match the declared node list")
    if declared["opset"] != OPSET or declared["nodes"] != nodes:
        raise SystemExit("bundle declares a different ONNX graph contract")
    if declared["input"]["name"] != INPUT_NAME or declared["output"]["name"] != OUTPUT_NAME:
        raise SystemExit("bundle declares different input/output names")
    return model_proto.SerializeToString()


def numpy_forward(bundle: dict, layers: list[dict], rows: np.ndarray) -> np.ndarray:
    hidden = bundle["model"].get("hidden_activation")
    current = rows
    for index, layer in enumerate(layers):
        current = current @ layer["values"] + layer["bias"]
        if index < len(layers) - 1:
            current = np.tanh(current) if hidden == "tanh" else np.maximum(current, 0.0)
    scaled = current / np.float32(float(bundle["calibration"]["temperature"]))
    scaled = scaled - scaled.max(axis=1, keepdims=True)
    exp = np.exp(scaled)
    return exp / exp.sum(axis=1, keepdims=True)


def main(argv: list[str]) -> int:
    import onnx
    import onnxruntime

    bundle_dir = pathlib.Path(argv[1]) if len(argv) > 1 else DEFAULT_BUNDLE_DIR
    if not bundle_dir.is_absolute():
        bundle_dir = ROOT / bundle_dir
    bundle_path = bundle_dir / "model.json"
    onnx_path = bundle_dir / "model.onnx"
    reference_path = bundle_dir / "python_reference.json"

    bundle = load_bundle(bundle_dir)
    layers = normalize_layers(
        bundle_path,
        bundle,
        int(bundle["model"]["features"]),
        len(bundle["model"]["classes"]),
    )
    onnx_path.parent.mkdir(parents=True, exist_ok=True)
    onnx_path.write_bytes(build_onnx(bundle, layers))

    fixture = json.loads(FIXTURE_PATH.read_text())
    if fixture.get("format") != "jeumpa-parity-fixture":
        raise SystemExit(f"{FIXTURE_PATH}: unexpected fixture format")
    rows = np.asarray([row["features"] for row in fixture["rows"]], dtype=np.float32)
    features = int(bundle["model"]["features"])
    if rows.ndim != 2 or rows.shape[1] != features:
        raise SystemExit(f"fixture rows {rows.shape} do not match {features} features")

    session = onnxruntime.InferenceSession(
        str(onnx_path), providers=["CPUExecutionProvider"]
    )
    onnx_probs = session.run([OUTPUT_NAME], {INPUT_NAME: rows})[0]
    numpy_probs = numpy_forward(bundle, layers, rows)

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

    nodes = [node.op_type for node in onnx.load(str(onnx_path)).graph.node]
    reference = {
        "format": "jeumpa-python-reference",
        "format_version": 1,
        "model_kind": bundle["model"]["kind"],
        "layers": len(layers),
        "hidden_activation": bundle["model"].get("hidden_activation"),
        "fixture_sha256": sha256(FIXTURE_PATH),
        "model_json_sha256": sha256(bundle_path),
        "model_onnx_sha256": sha256(onnx_path),
        "onnx": {
            "opset": OPSET,
            "ir_version": IR_VERSION,
            "nodes": nodes,
            "runtime": f"onnxruntime {onnxruntime.__version__}",
            "onnx_python": onnx.__version__,
            "numpy": np.__version__,
        },
        "numpy_max_abs_diff_vs_onnx": numpy_diff,
        "samples": int(rows.shape[0]),
        "probabilities": onnx_probs.astype(np.float64).tolist(),
    }
    reference_path.write_text(json.dumps(reference, indent=2) + "\n")

    print(
        f"exported {onnx_path.relative_to(ROOT)} "
        f"({onnx_path.stat().st_size} bytes, opset {OPSET}, "
        f"{bundle['model']['kind']}, nodes {', '.join(nodes)})"
    )
    print(
        f"reference {reference_path.relative_to(ROOT)}: {rows.shape[0]} rows, "
        f"numpy-vs-onnx max |diff| {numpy_diff:.3e}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
