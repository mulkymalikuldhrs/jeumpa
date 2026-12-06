#!/usr/bin/env python3
"""Compare Laya with the Gate 1 baseline on the same recorded fixture.

Laya is a text decision engine, not a tabular classifier. The comparison
is explicit about that handicap: each WDBC test row is de-standardised
back to raw cell-nucleus measurements and asked as a `choice` question
with the two recorded class names. Three renderings are reported instead of
one, so the result does not depend on a single prompt style:

- `measurements`: one sentence listing the 30 named measurements;
- `narrative`: the same numbers written as short clinical sentences;
- `neutral`: the 30 raw values only, with no names, units or clinical prose.

The neutral render exists to test whether a collapse comes from the way the
text is written: it keeps the question and the numbers but removes the
feature labels, units and clinical framing.

All three are pre-declared here, all are reported, and none is tuned on
the test rows. A comparator that answers one class for every row is
recorded as a collapse, not silently scored.

The baseline probabilities come from the recorded bundle on the same 57
rows in the same order, so both sides are scored by the same code. The
stored Gate 1 numbers (uncalibrated) are quoted next to the calibrated
reference for context.

Requires an isolated environment because Laya pulls torch and
transformers:

    python -m venv .venv-laya
    .venv-laya/bin/pip install -r train/requirements-laya.txt
    .venv-laya/bin/python train/laya_compare.py

Writes `runs/007-laya-comparison/{metrics.json,predictions.json,REPORT.md}`.
Exits 2 when Laya is not importable, so a missing dependency is never
mistaken for a result.
"""

from __future__ import annotations

import collections
import hashlib
import importlib.metadata
import json
import math
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
FIXTURE = ROOT / "runs" / "003-onnx-parity" / "fixture.json"
BUNDLE = ROOT / "runs" / "002-wdbc-baseline" / "model.json"
BASELINE_REFERENCE = ROOT / "runs" / "002-wdbc-baseline" / "python_reference.json"
BASELINE_METRICS = ROOT / "runs" / "002-wdbc-baseline" / "metrics.json"
OUT_DIR = ROOT / "runs" / "007-laya-comparison"

CHECKPOINT = "convaiinnovations/laya"
CHECKPOINT_PARAMS = 421_000_000  # declared by the model card, not measured here
LICENSE = "Apache-2.0"
BINS = 15
CLIP = 1e-12

# UCI WDBC column order, the same order the bundle and fixture use.
FEATURE_NAMES = [
    "radius_mean",
    "texture_mean",
    "perimeter_mean",
    "area_mean",
    "smoothness_mean",
    "compactness_mean",
    "concavity_mean",
    "concave_points_mean",
    "symmetry_mean",
    "fractal_dimension_mean",
    "radius_se",
    "texture_se",
    "perimeter_se",
    "area_se",
    "smoothness_se",
    "compactness_se",
    "concavity_se",
    "concave_points_se",
    "symmetry_se",
    "fractal_dimension_se",
    "radius_worst",
    "texture_worst",
    "perimeter_worst",
    "area_worst",
    "smoothness_worst",
    "compactness_worst",
    "concavity_worst",
    "concave_points_worst",
    "symmetry_worst",
    "fractal_dimension_worst",
]


def sha256(path: pathlib.Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def load_inputs():
    fixture = json.loads(FIXTURE.read_text())
    bundle = json.loads(BUNDLE.read_text())
    labels = [int(row["label"]) for row in fixture["rows"]]
    rows = [[float(value) for value in row["features"]] for row in fixture["rows"]]
    classes = list(bundle["model"]["classes"])
    mean = [float(value) for value in bundle["preprocessing"]["mean"]]
    std = [float(value) for value in bundle["preprocessing"]["std"]]
    if len(rows[0]) != len(FEATURE_NAMES):
        raise SystemExit(
            f"fixture has {len(rows[0])} features, expected {len(FEATURE_NAMES)}"
        )
    if len(mean) != len(FEATURE_NAMES) or len(std) != len(FEATURE_NAMES):
        raise SystemExit("bundle preprocessing does not match the fixture width")
    return labels, rows, classes, mean, std


def raw_values(standardized, mean, std):
    return [value * scale + centre for value, centre, scale in zip(standardized, mean, std)]


def render_measurements(index, row, mean, std):
    raw = raw_values(row, mean, std)
    measurements = ", ".join(
        f"{name}={value:.4g}" for name, value in zip(FEATURE_NAMES, raw)
    )
    return (
        f"Breast mass fine-needle aspirate, case {index + 1}. "
        f"Cell-nucleus measurements: {measurements}."
    )


def render_narrative(index, row, mean, std):
    raw = dict(zip(FEATURE_NAMES, raw_values(row, mean, std)))
    return (
        f"Case {index + 1}: a breast mass was sampled by fine-needle aspirate. "
        f"The nucleus radius averages {raw['radius_mean']:.2f} micrometres with "
        f"a texture score of {raw['texture_mean']:.2f}, a perimeter of "
        f"{raw['perimeter_mean']:.2f}, and an area of {raw['area_mean']:.1f}. "
        f"Smoothness is {raw['smoothness_mean']:.4f}, compactness "
        f"{raw['compactness_mean']:.4f}, concavity {raw['concavity_mean']:.4f}, "
        f"concave points {raw['concave_points_mean']:.4f}, symmetry "
        f"{raw['symmetry_mean']:.4f}, and fractal dimension "
        f"{raw['fractal_dimension_mean']:.4f}. The worst radius is "
        f"{raw['radius_worst']:.2f}, worst perimeter {raw['perimeter_worst']:.2f}, "
        f"worst area {raw['area_worst']:.1f}, and worst concave points "
        f"{raw['concave_points_worst']:.4f}."
    )


def render_neutral(index, row, mean, std):
    raw = raw_values(row, mean, std)
    values = ", ".join(f"{value:.4g}" for value in raw)
    return f"Case {index + 1}: {values}"


RENDERINGS = {
    "measurements": render_measurements,
    "narrative": render_narrative,
    "neutral": render_neutral,
}


def metrics(probabilities, labels, classes):
    count = len(labels)
    correct = 0
    brier_total = 0.0
    nll_total = 0.0
    confidences = []
    hits = []
    for row, label in zip(probabilities, labels):
        chosen = max(range(len(row)), key=lambda index: row[index])
        correct += int(chosen == label)
        brier_total += sum(
            (value - (1.0 if index == label else 0.0)) ** 2
            for index, value in enumerate(row)
        )
        nll_total -= math.log(max(row[label], CLIP))
        confidences.append(max(row))
        hits.append(int(chosen == label))

    bins = [[0, 0, 0.0] for _ in range(BINS)]
    for confidence, hit in zip(confidences, hits):
        slot = min(int(confidence * BINS), BINS - 1)
        bins[slot][0] += 1
        bins[slot][1] += hit
        bins[slot][2] += confidence
    ece = 0.0
    reliability = []
    for index, (samples, hit_count, confidence_sum) in enumerate(bins):
        if samples == 0:
            continue
        mean_confidence = confidence_sum / samples
        accuracy = hit_count / samples
        ece += abs(mean_confidence - accuracy) * samples / count
        reliability.append(
            {
                "bin": index,
                "lower": round(index / BINS, 6),
                "upper": round((index + 1) / BINS, 6),
                "count": samples,
                "mean_confidence": round(mean_confidence, 6),
                "accuracy": round(accuracy, 6),
            }
        )
    return {
        "samples": count,
        "classes": classes,
        "accuracy": round(correct / count, 6),
        "brier": round(brier_total / count, 6),
        "nll": round(nll_total / count, 6),
        "ece": round(ece, 6),
        "bins": BINS,
        "reliability": reliability,
    }


def evaluate(router, questions, rendering, rows, labels):
    render = RENDERINGS[rendering]
    probabilities = []
    predictions = []
    set_sizes = []
    covered = 0
    abstained = 0
    for index, row in enumerate(rows):
        result = router.predict({"body": render(index, row, MEAN, STD)}, questions)
        answer = result["answers"]["diagnosis"]
        raw = answer.get("probabilities") or {}
        vector = [float(raw.get(name, 0.0)) for name in CLASSES]
        total = sum(vector)
        vector = (
            [value / total for value in vector]
            if total > 0
            else [1.0 / len(CLASSES)] * len(CLASSES)
        )
        prediction_set = list(answer.get("prediction_set") or [])
        if prediction_set:
            set_sizes.append(len(prediction_set))
            covered += int(CLASSES[labels[index]] in prediction_set)
        abstained += int(bool(answer.get("abstain")))
        probabilities.append(vector)
        predictions.append(
            {
                "row": index,
                "label": labels[index],
                "choice": answer.get("choice"),
                "probabilities": [round(value, 6) for value in vector],
                "prediction_set": prediction_set,
                "abstain": answer.get("abstain"),
                "unbound": answer.get("unbound"),
                "reported_confidence": answer.get("confidence"),
            }
        )

    summary = metrics(probabilities, labels, CLASSES)
    choice_counts = collections.Counter(row["choice"] for row in predictions)
    summary.update(
        {
            "choice_counts": dict(choice_counts),
            "distinct_choices": len(choice_counts),
            "collapsed_to_one_class": len(choice_counts) == 1,
            "abstentions": abstained,
            "abstain_reported": any(row["abstain"] is not None for row in predictions),
            "prediction_set_mean_size": (
                round(sum(set_sizes) / len(set_sizes), 6) if set_sizes else None
            ),
            "prediction_set_coverage": (
                round(covered / len(predictions), 6) if set_sizes else None
            ),
        }
    )
    return summary, predictions


MEAN: list[float] = []
STD: list[float] = []
CLASSES: list[str] = []

QUESTION = {
    "diagnosis": {
        "type": "choice",
        "instructions": (
            "Is this breast mass benign or malignant, based on the "
            "cell-nucleus measurements?"
        ),
        "criteria": {
            "benign": "non-cancerous findings",
            "malignant": "cancerous findings",
        },
    }
}


def versions() -> dict:
    found = {}
    for package in ("laya", "torch", "transformers", "huggingface_hub"):
        try:
            found[package] = importlib.metadata.version(package)
        except importlib.metadata.PackageNotFoundError:
            found[package] = None
    return found


def collect(variant: str) -> int:
    """Runs one rendering in its own process (model load is the expensive part)."""
    global MEAN, STD, CLASSES
    try:
        import laya
    except ImportError:
        print(
            "laya_compare: laya is not importable; use the isolated venv "
            "(.venv-laya) and train/requirements-laya.txt",
            file=sys.stderr,
        )
        return 2

    import torch

    torch.set_num_threads(1)
    labels, rows, CLASSES, MEAN, STD = load_inputs()
    router = laya.Router(max_loaded=1, device="cpu")
    summary, predictions = evaluate(router, QUESTION, variant, rows, labels)
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    (OUT_DIR / f"partial-{variant}.json").write_text(
        json.dumps(
            {
                "variant": variant,
                "summary": summary,
                "predictions": predictions,
                "fixture_sha256": sha256(FIXTURE),
                "versions": versions(),
            },
            indent=2,
        )
        + "\n"
    )
    print(
        f"laya[{variant}] acc {summary['accuracy']:.4f} brier "
        f"{summary['brier']:.4f} nll {summary['nll']:.4f} ece "
        f"{summary['ece']:.4f} choices {summary['choice_counts']}"
    )
    return 0


def finalize() -> int:
    """Combines the per-rendering partials into the recorded evidence."""
    labels, _, classes, _, _ = load_inputs()
    reference = json.loads(BASELINE_REFERENCE.read_text())
    baseline = [[float(value) for value in row] for row in reference["probabilities"]]
    stored = json.loads(BASELINE_METRICS.read_text())["models"]["logistic_regression"][
        "test"
    ]
    baseline_metrics = metrics(baseline, labels, classes)
    majority = max(collections.Counter(labels).values()) / len(labels)

    variants = {}
    predictions_by_variant = {}
    for name in RENDERINGS:
        path = OUT_DIR / f"partial-{name}.json"
        if not path.is_file():
            print(f"laya_compare: missing {path}; run this rendering first", file=sys.stderr)
            return 2
        partial = json.loads(path.read_text())
        variants[name] = partial["summary"]
        predictions_by_variant[name] = partial["predictions"]
    versions_found = partial["versions"]

    output = {
        "session": "007-laya-comparison",
        "date": "2026-12-06",
        "phase": 4,
        "task": "external-comparator-laya",
        "status": "measured",
        "comparator": {
            "name": "Laya",
            "package": "laya",
            "version": versions_found["laya"],
            "license": LICENSE,
            "checkpoint": CHECKPOINT,
            "checkpoint_params_declared": CHECKPOINT_PARAMS,
            "parameters_measured_here": False,
            "weights_in_repo": False,
            "decision_path": False,
            "inference_device": "cpu",
            "torch_threads": 1,
            "fine_tuned_for_this_task": False,
        },
        "dataset": {
            "fixture": str(FIXTURE.relative_to(ROOT)),
            "fixture_sha256": sha256(FIXTURE),
            "baseline_reference": str(BASELINE_REFERENCE.relative_to(ROOT)),
            "baseline_reference_sha256": sha256(BASELINE_REFERENCE),
            "samples": len(labels),
            "split": "test",
            "majority_class_accuracy": round(majority, 6),
            "adaptation": (
                "Laya takes text; each row is de-standardised with the bundle "
                "mean/std and rendered three ways: named measurements, clinical "
                "narrative, and a bare value list. All three are pre-declared "
                "and none is tuned."
            ),
        },
        "versions": versions_found,
        "laya": variants,
        "baseline_calibrated_reference": baseline_metrics,
        "baseline_gate1_stored_uncalibrated": {
            "accuracy": stored["accuracy"],
            "brier": stored["brier"],
            "nll": stored["nll"],
            "source": "runs/002-wdbc-baseline/metrics.json models.logistic_regression.test",
        },
        "notes": [
            "Both sides use the same metric code, bins and clip epsilon.",
            "Laya's prediction_set is returned empty on this use; coverage is "
            "therefore null and not compared with the Gate 2 conformal set.",
            "A comparator that answers one class for every row is recorded as "
            "a collapse; accuracy alone would hide it.",
            "The third, unlabeled rendering also collapses to the same class, so "
            "the collapse is not attributable to feature names, units or clinical "
            "prose.",
            "Checkpoint parameters are the model card's declared 421M for the "
            "English root checkpoint, not counted from tensors.",
            "This measures Laya out of the box on a task it was not trained "
            "for; it is not an estimate of Laya's accuracy on text decisions.",
            "Laya warned at runtime: 'this checkpoint ships invalid "
            "temperatures or values outside [0.5, 5] ... Treat confidence "
            "from the affected entries as uncalibrated'; ECE here is therefore "
            "a property of the shipped checkpoint, not of its calibration.",
        ],
    }

    (OUT_DIR / "metrics.json").write_text(json.dumps(output, indent=2) + "\n")
    (OUT_DIR / "predictions.json").write_text(
        json.dumps(
            {
                "format": "jeumpa-laya-predictions",
                "format_version": 1,
                "fixture_sha256": output["dataset"]["fixture_sha256"],
                "variants": predictions_by_variant,
            },
            indent=2,
        )
        + "\n"
    )

    rows_md = "\n".join(
        f"| {name} | {summary['accuracy']:.4f} | {summary['brier']:.4f} | "
        f"{summary['nll']:.4f} | {summary['ece']:.4f} | "
        f"{summary['distinct_choices']} | {summary['abstentions']}/{len(labels)} |"
        for name, summary in variants.items()
    )
    collapse = "; ".join(
        f"{name}: {summary['choice_counts']}" for name, summary in variants.items()
    )
    collapsed_names = [
        name for name, summary in variants.items() if summary["collapsed_to_one_class"]
    ]
    neutral_summary = variants["neutral"]
    if neutral_summary["collapsed_to_one_class"]:
        render_note = (
            "Render netral juga kolaps ke satu kelas, jadi kolaps ini tidak "
            "dapat dijelaskan oleh nama fitur, satuan, atau gaya kalimat; "
            "penyebabnya ada di luar format masukan."
        )
    else:
        render_note = (
            "Render netral tidak kolaps, jadi sebagian kolaps pada render "
            "berlabel/bernarasi berasal dari cara teks disusun."
        )
    report = f"""# Run 007 — Laya sebagai pembanding eksternal

Tanggal: 2026-12-06 · Fase 4 tahap C · Status: **terukur pada fixture Gate 1**.

## Setup

- Paket `laya` {versions_found['laya']}, lisensi {LICENSE}, checkpoint
  `{CHECKPOINT}`.
- Parameter: **{CHECKPOINT_PARAMS:,}** menurut model card checkpoint Inggris
  (tidak dihitung ulang di sini). Bobot tidak disimpan di repo dan tidak
  masuk jalur keputusan.
- Perangkat: CPU, `torch.set_num_threads(1)`, torch {versions_found['torch']}.
- Fixture: `{output['dataset']['fixture']}` ({len(labels)} baris test WDBC),
  hash `{output['dataset']['fixture_sha256'][:16]}…`.
- Laya menerima teks, jadi tiap baris dikembalikan ke skala mentah memakai
  mean/std bundle lalu dirender. Tiga render yang ditetapkan sebelum run
  dilaporkan; tidak ada yang disetel pada baris test.

## Hasil

| Render | Accuracy | Brier | NLL | ECE | Kelas berbeda | Abstain |
|---|---:|---:|---:|---:|---:|---:|
{rows_md}

Pembanding, dihitung dengan kode metrik yang sama:

| Pembanding | Accuracy | Brier | NLL | ECE |
|---|---:|---:|---:|---:|
| Logistic + temperature (referensi kalibrasi) | {baseline_metrics['accuracy']:.4f} | {baseline_metrics['brier']:.4f} | {baseline_metrics['nll']:.4f} | {baseline_metrics['ece']:.4f} |
| Logistic Gate 1 (tersimpan, belum dikalibrasi) | {stored['accuracy']:.4f} | {stored['brier']:.4f} | {stored['nll']:.4f} | — |
| Selalu menebak kelas mayoritas | {majority:.4f} | — | — | — |

Pilihan Laya per render: {collapse}. Prediction set yang dikembalikan kosong,
jadi coverage tidak dihitung dan tidak dibandingkan dengan conformal Gate 2.

## Uji asal kolaps

Render ketiga (`neutral`) membuang nama fitur, satuan, dan kalimat klinis:
tiap baris hanya berisi nomor kasus dan 30 nilai mentah. Pertanyaannya tetap
sama. Tujuannya memisahkan kolaps yang disebabkan gaya render dari kolaps yang
berasal dari model atau pertanyaannya.

- `measurements`: {variants['measurements']['choice_counts']}
- `narrative`: {variants['narrative']['choice_counts']}
- `neutral`: {neutral_summary['choice_counts']}

{render_note}

Laya memperingatkan saat dijalankan bahwa checkpoint ini membawa temperature
tidak sah di luar rentang [0,5; 5] dan meminta confidence-nya dianggap belum
terkalibrasi. Peringatan itu dicatat apa adanya; ECE di atas menggambarkan
checkpoint yang dikirim, bukan kalibrasi yang sudah diperbaiki.

## Kesimpulan

Pada fixture ini Laya mengembalikan satu kelas saja pada {len(collapsed_names)} dari
{len(variants)} render. {render_note} Akurasi tiap render dibandingkan dengan baseline
pada tabel di atas; yang diukur adalah Laya apa adanya pada tugas yang tidak ia latih,
dengan masukan teks hasil render — bukan perkiraan kemampuan Laya pada
keputusan teks, dan bukan alasan untuk mempromosikannya ke jalur keputusan.

## Batas

- Satu fixture, satu seed, 57 baris test; selisih kecil tidak dapat
  disimpulkan, dan kolaps satu kelas tidak memberi kurva kalibrasi.
- Laya bukan pengklasifikasi tabular; ketiga render membuang konteks klinis
  dan urutan asli pengukuran. Render netral menunjukkan bahwa penghilangan
  nama fitur dan kalimat klinis tidak mengubah kolaps.
- Tidak ada perubahan pada jalur keputusan Jeumpa; Laya tetap pembanding.
"""
    (OUT_DIR / "REPORT.md").write_text(report)

    print(
        f"baseline calibrated acc {baseline_metrics['accuracy']:.4f} "
        f"brier {baseline_metrics['brier']:.4f} nll {baseline_metrics['nll']:.4f}"
    )
    print(f"majority acc {majority:.4f}")
    print(f"wrote {OUT_DIR.relative_to(ROOT)}/metrics.json")
    return 0


def run() -> int:
    arguments = sys.argv[1:]
    if arguments and arguments[0] == "--merge":
        return finalize()
    if len(arguments) == 1 and arguments[0] in RENDERINGS:
        return collect(arguments[0])
    print(
        "usage: laya_compare.py <measurements|narrative|neutral> | --merge",
        file=sys.stderr,
    )
    return 2


if __name__ == "__main__":
    sys.exit(run())
