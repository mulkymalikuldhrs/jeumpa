#!/usr/bin/env python3
"""Aggregate the Fase 1 baselines over several seeds.

Reads `<run_dir>/synthetic/seed-*/metrics.json` and
`<run_dir>/wdbc/seed-*/metrics.json` (written by
`scripts/seed-sweep.sh`) and writes `<run_dir>/summary.json` with the
mean, variance, standard deviation, standard error, minimum, maximum and
per-seed values of each headline metric.

Only the Python standard library is used so the summary is replayable
offline. This is evaluation code, which AGENTS.md keeps under `train/`.
"""

from __future__ import annotations

import json
import statistics
import sys
from pathlib import Path

TASKS = ("synthetic", "wdbc")


def metric_block(metrics: dict) -> dict:
    """Flatten the fields the sweep compares out of one run's metrics."""
    selected = metrics["model_selection"]["selected"]
    models = metrics["models"]
    conformal = metrics["conformal"]
    abstain = metrics["abstain"]
    calibration = metrics["calibration"]
    return {
        "selected_model": selected,
        "accuracy": models[selected]["test"]["accuracy"],
        "nll": models[selected]["test"]["nll"],
        "brier": models[selected]["test"]["brier"],
        "accuracy_logistic": models["logistic_regression"]["test"]["accuracy"],
        "nll_logistic": models["logistic_regression"]["test"]["nll"],
        "accuracy_mlp": models["mlp"]["test"]["accuracy"],
        "nll_mlp": models["mlp"]["test"]["nll"],
        "ece_uncalibrated": calibration["test_before"]["ece"],
        "ece_calibrated": calibration["test_after"]["ece"],
        "nll_uncalibrated": calibration["test_before"]["metrics"]["nll"],
        "nll_calibrated": calibration["test_after"]["metrics"]["nll"],
        "temperature": calibration["temperature"],
        "conformal_coverage": conformal["empirical_coverage"],
        "conformal_nominal_coverage": conformal["nominal_coverage"],
        "conformal_average_set_size": conformal["average_set_size"],
        "conformal_empty_sets": conformal["empty_sets"],
        "abstention_rate": abstain["abstention_rate"],
        "selective_risk": abstain["selective_risk"],
        "answered_accuracy": abstain["answered_accuracy"],
        "test_samples": conformal["samples"],
    }


def summarise(values: dict) -> dict:
    """Per-metric mean, spread and the raw per-seed values.

    The variance and standard deviation are population values over the seeds
    that were run, not estimates of a wider population. `stderr` is the
    standard error of the mean (population sd / sqrt(n)); it is reported so a
    reader can see how much of a mean-to-mean difference the seed count can
    resolve, and it is not a confidence interval.
    """
    out = {}
    for key, column in values.items():
        if key in ("selected_model", "test_samples", "conformal_nominal_coverage"):
            continue
        out[key] = {
            "mean": statistics.fmean(column),
            "min": min(column),
            "max": max(column),
            "range": max(column) - min(column),
            "variance": statistics.pvariance(column),
            "std": statistics.pstdev(column),
            "stderr": statistics.pstdev(column) / (len(column) ** 0.5),
            "values": column,
        }
    return out


def main() -> int:
    run_dir = Path(sys.argv[1] if len(sys.argv) > 1 else "runs/004-seed-sweep")
    summary: dict = {"session": run_dir.name, "tasks": {}}

    for task in TASKS:
        rows = []
        for path in sorted(run_dir.glob(f"{task}/seed-*/metrics.json")):
            metrics = json.loads(path.read_text())
            block = metric_block(metrics)
            block["seed"] = metrics["seed"]
            block["path"] = str(path)
            rows.append(block)
        if not rows:
            raise SystemExit(f"no {task} metrics under {run_dir}")
        rows.sort(key=lambda row: row["seed"])

        columns: dict = {}
        for key in rows[0]:
            if key in ("seed", "path", "selected_model"):
                continue
            columns[key] = [row[key] for row in rows]

        selected_counts: dict = {}
        for row in rows:
            selected_counts[row["selected_model"]] = (
                selected_counts.get(row["selected_model"], 0) + 1
            )

        nominal = rows[0]["conformal_nominal_coverage"]
        summary["tasks"][task] = {
            "seeds": [row["seed"] for row in rows],
            "runs": len(rows),
            "test_samples_per_seed": rows[0]["test_samples"],
            "selected_models": selected_counts,
            "conformal_nominal_coverage": nominal,
            "conformal_seeds_below_nominal": sum(
                1 for row in rows if row["conformal_coverage"] < nominal
            ),
            "metrics": summarise(columns),
            "per_seed": rows,
        }

    out_path = run_dir / "summary.json"
    out_path.write_text(json.dumps(summary, indent=2) + "\n")

    for task in TASKS:
        block = summary["tasks"][task]
        print(f"{task}: {block['runs']} seeds, test={block['test_samples_per_seed']}")
        for name in ("accuracy", "nll", "ece_calibrated", "conformal_coverage"):
            stats = block["metrics"][name]
            print(
                f"  {name:20s} mean={stats['mean']:.6f} "
                f"sd={stats['std']:.6f} var={stats['variance']:.8f} "
                f"min={stats['min']:.6f} max={stats['max']:.6f}"
            )
    print(f"wrote {out_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
