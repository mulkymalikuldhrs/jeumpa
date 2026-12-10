#!/usr/bin/env python3
"""Ringkas sweep 10 seed tahap B ADR-0006 menjadi summary.json.

Membaca `runs/<sesi>/<tugas>/seed-*/metrics.json` yang ditulis
contoh `ncm_baseline`, lalu menghitung rata-rata, min, maks, SD, stderr,
dan interval kepercayaan bootstrap untuk coarse path, fine path, dan
gabungan. Pembanding Gate 1 dibaca dari `runs/004-seed-sweep/summary.json`
agar tidak ada angka baseline yang dihitung ulang dengan aturan berbeda.

Hanya stdlib. Jalankan: `python3 train/ncm_sweep.py runs/004-ncm-baseline`
(path kanonik ADR-0006 §7). `runs/009-ncm-baseline` adalah arsip run pertama
2026-12-05 dengan angka per seed yang sama, jadi keduanya menghasilkan
ringkasan yang identik kecuali nama sesi.
"""

from __future__ import annotations

import json
import math
import sys
from pathlib import Path

CI_LEVEL = 0.95
BOOTSTRAP_RESAMPLES = 10_000
BOOTSTRAP_SEED = 20_261_205
TASKS = ("synthetic", "wdbc")

METRICS = tuple(
    f"{path}.{metric}"
    for path in ("coarse", "fine", "combined")
    for metric in (
        "accuracy",
        "brier",
        "nll",
        "ece",
        "coverage",
        "average_set_size",
        "abstention_rate",
        "selective_risk",
    )
) + ("exit_rate",)


def percentile(sorted_values: list[float], fraction: float) -> float:
    rank = max(1, math.ceil(len(sorted_values) * fraction))
    return sorted_values[min(rank, len(sorted_values)) - 1]


def bootstrap_mean_interval(values: list[float], seed: int) -> dict:
    """Percentile bootstrap atas seed sebagai unit resampling."""
    state = seed & 0xFFFF_FFFF_FFFF_FFFF or 1

    def next_u64() -> int:
        nonlocal state
        state = (state + 0x9E37_79B9_7F4A_7C15) & 0xFFFF_FFFF_FFFF_FFFF
        value = state
        value = ((value ^ (value >> 30)) * 0xBF58_476D_1CE4_E5B9) & 0xFFFF_FFFF_FFFF_FFFF
        value = ((value ^ (value >> 27)) * 0x94D0_49BB_1331_11EB) & 0xFFFF_FFFF_FFFF_FFFF
        return value ^ (value >> 31)

    means = []
    n = len(values)
    for _ in range(BOOTSTRAP_RESAMPLES):
        total = 0.0
        for _ in range(n):
            total += values[next_u64() % n]
        means.append(total / n)
    means.sort()
    alpha = (1.0 - CI_LEVEL) / 2.0
    return {
        "level": CI_LEVEL,
        "method": "percentile bootstrap over seeds",
        "resamples": BOOTSTRAP_RESAMPLES,
        "lower": round(percentile(means, alpha), 6),
        "upper": round(percentile(means, 1.0 - alpha), 6),
    }


def summarise(values: list[float]) -> dict:
    n = len(values)
    mean = sum(values) / n
    variance = sum((value - mean) ** 2 for value in values) / n
    std = math.sqrt(variance)
    return {
        "mean": round(mean, 6),
        "min": round(min(values), 6),
        "max": round(max(values), 6),
        "sd": round(std, 6),
        "stderr": round(std / math.sqrt(n), 6),
        "ci95": bootstrap_mean_interval(values, BOOTSTRAP_SEED + n),
        "values": [round(value, 6) for value in values],
    }


def flatten(run: dict) -> dict:
    """Satu metrik datar per path, supaya agregasi tidak bersarang dalam."""
    flat = {}
    for path in ("coarse", "fine", "combined"):
        block = run["paths"][path]
        metrics = block["metrics"]
        conformal = block["conformal"]
        abstain = block["abstain"]
        prefix = f"{path}."
        flat[prefix + "accuracy"] = metrics["accuracy"]
        flat[prefix + "brier"] = metrics["brier"]
        flat[prefix + "nll"] = metrics["nll"]
        flat[prefix + "ece"] = block["ece"]
        flat[prefix + "coverage"] = conformal["empirical_coverage"]
        flat[prefix + "average_set_size"] = conformal["average_set_size"]
        flat[prefix + "abstention_rate"] = abstain["abstention_rate"]
        flat[prefix + "selective_risk"] = abstain["selective_risk"]
    flat["exit_rate"] = run["exit_rule"]["test_exit_rate"]
    return flat


def load_seeds(root: Path, task: str) -> list[dict]:
    runs = []
    for path in sorted((root / task).glob("seed-*/metrics.json")):
        with path.open() as handle:
            runs.append(json.load(handle))
    return runs


def baseline_reference(root: Path, task: str) -> dict:
    """Angka logistic 10 seed dari runs/004-seed-sweep, pembanding tercatat."""
    summary_path = root.parent / "004-seed-sweep" / "summary.json"
    if not summary_path.exists():
        return {}
    with summary_path.open() as handle:
        summary = json.load(handle)
    key = "synthetic" if task == "synthetic" else "wdbc"
    block = summary.get("tasks", {}).get(key, {})
    metrics = block.get("metrics", {})
    # Nama metrik di run 004 memakai akhiran untuk varian khusus; yang
    # dibandingkan di sini hanya logistic (model terpilih pada sintetis,
    # dan yang NLL-nya menang di kedua tugas).
    mapping = {
        "accuracy": "accuracy_logistic",
        "brier": "brier",
        "nll": "nll_logistic",
        "coverage": "conformal_coverage",
    }
    out = {}
    for metric, source in mapping.items():
        if source in metrics:
            out[metric] = metrics[source]["mean"]
    return out


def main() -> int:
    root = Path(sys.argv[1] if len(sys.argv) > 1 else "runs/004-ncm-baseline")
    payload = {
        "session": root.name,
        "stage": "ADR-0006 tahap B aggregate",
        "ci": {
            "level": CI_LEVEL,
            "method": "percentile bootstrap over seeds, 10 seeds as resampling unit",
            "resamples": BOOTSTRAP_RESAMPLES,
        },
        "tasks": {},
    }

    for task in TASKS:
        runs = load_seeds(root, task)
        if not runs:
            continue
        flat = [flatten(run) for run in runs]
        metrics = {}
        for metric in METRICS:
            values = [row[metric] for row in flat]
            metrics[metric] = summarise(values)
        tasks_block = {
            "seeds": [run["seed"] for run in runs],
            "samples": runs[0]["dataset"]["samples"],
            "split_counts": runs[0]["split_counts"],
            "parameters": runs[0]["parameters"],
            "exit_rule": {
                "tau_values": [run["exit_rule"]["tau"] for run in runs],
                "margin_values": [run["exit_rule"]["margin"] for run in runs],
                "baseline_validation_risk": [
                    run["exit_rule"]["baseline_validation_risk"] for run in runs
                ],
            },
            "metrics": metrics,
            "gate1_reference": baseline_reference(root, task),
        }

        # Selisih gabungan terhadap logistic 10 seed, memakai stderr gabungan
        # sebagai ukuran noise; ini yang dipakai untuk syarat Gate 4 poin 1.
        reference = tasks_block["gate1_reference"]
        deltas = {}
        for metric in ("brier", "nll"):
            if metric in reference:
                mean = metrics[f"combined.{metric}"]["mean"]
                stderr = metrics[f"combined.{metric}"]["stderr"]
                delta = mean - reference[metric]
                deltas[metric] = {
                    "mean_minus_reference": round(delta, 6),
                    "combined_stderr": stderr,
                    "within_one_stderr": abs(delta) <= stderr,
                    "better": delta < 0,
                }
        tasks_block["gate4_probe"] = {
            "deltas_vs_gate1": deltas,
            "ece_below_0_15": metrics["combined.ece"]["mean"] < 0.15,
            "coverage_within_0_03": abs(metrics["combined.coverage"]["mean"] - 0.90) <= 0.03,
            "parameters_below_100k": runs[0]["parameters"]["total"] < 100_000,
        }
        payload["tasks"][task] = tasks_block

    out_path = root / "summary.json"
    with out_path.open("w") as handle:
        json.dump(payload, handle, indent=2)
        handle.write("\n")
    print(f"wrote {out_path}")
    for task, block in payload["tasks"].items():
        metrics = block["metrics"]
        print(
            f"{task}: seeds={len(block['seeds'])} "
            f"acc={metrics['combined.accuracy']['mean']:.4f} "
            f"nll={metrics['combined.nll']['mean']:.4f} "
            f"ece={metrics['combined.ece']['mean']:.4f} "
            f"coverage={metrics['combined.coverage']['mean']:.4f} "
            f"exit={metrics['exit_rate']['mean']:.3f}"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
