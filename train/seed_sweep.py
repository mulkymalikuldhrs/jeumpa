#!/usr/bin/env python3
"""Aggregate the Fase 1 baselines over several seeds.

Reads `<run_dir>/synthetic/seed-*/metrics.json` and
`<run_dir>/wdbc/seed-*/metrics.json` (written by
`scripts/seed-sweep.sh`) and writes `<run_dir>/summary.json` with the
mean, variance, standard deviation, standard error, minimum, maximum and
per-seed values of each headline metric, plus a 95 % confidence interval
for the mean of accuracy, NLL, ECE and conformal coverage.

Two interval methods are reported. The bootstrap resamples the ten seeds
with replacement (the seed is the unit of variation, because each seed is
a different split); the Wilson score interval treats a metric as a count
of successes out of samples, so it applies only to accuracy and coverage.
Both are deterministic: the bootstrap uses a fixed PRNG seed and no
wall-clock or environment input.

Only the Python standard library is used so the summary is replayable
offline. This is evaluation code, which AGENTS.md keeps under `train/`.
"""

from __future__ import annotations

import json
import math
import random
import statistics
import sys
from pathlib import Path

TASKS = ("synthetic", "wdbc")

CI_LEVEL = 0.95
BOOTSTRAP_RESAMPLES = 10_000
BOOTSTRAP_SEED = 20_261_205
Z_95 = 1.959963984540054


def percentile(sorted_values: list[float], probability: float) -> float:
    """Linearly interpolated percentile of an already sorted sample."""
    if not sorted_values:
        raise ValueError("percentile of an empty sample")
    if len(sorted_values) == 1:
        return sorted_values[0]
    position = probability * (len(sorted_values) - 1)
    lower = math.floor(position)
    upper = math.ceil(position)
    if lower == upper:
        return sorted_values[lower]
    weight = position - lower
    return sorted_values[lower] * (1.0 - weight) + sorted_values[upper] * weight


def bootstrap_mean_interval(
    values: list[float],
    *,
    resamples: int = BOOTSTRAP_RESAMPLES,
    level: float = CI_LEVEL,
    seed: int = BOOTSTRAP_SEED,
) -> tuple[float, float]:
    """Percentile bootstrap interval for the mean, resampling whole seeds."""
    if len(values) < 2:
        raise ValueError("a bootstrap interval needs at least two seeds")
    if not 0.0 < level < 1.0:
        raise ValueError("level must be between 0 and 1")
    rng = random.Random(seed)
    count = len(values)
    means = []
    for _ in range(resamples):
        total = 0.0
        for _ in range(count):
            total += values[rng.randrange(count)]
        means.append(total / count)
    means.sort()
    tail = (1.0 - level) / 2.0
    return percentile(means, tail), percentile(means, 1.0 - tail)


def wilson_interval(successes: int, trials: int, z: float = Z_95) -> tuple[float, float]:
    """Wilson score interval for a binomial proportion, including its bounds."""
    if trials <= 0:
        raise ValueError("a Wilson interval needs at least one trial")
    if not 0 <= successes <= trials:
        raise ValueError("successes must be within 0..trials")
    proportion = successes / trials
    denominator = 1.0 + z * z / trials
    centre = (proportion + z * z / (2.0 * trials)) / denominator
    margin = (
        z
        * math.sqrt(proportion * (1.0 - proportion) / trials + z * z / (4.0 * trials * trials))
        / denominator
    )
    return max(0.0, centre - margin), min(1.0, centre + margin)


def metric_block(metrics: dict) -> dict:
    """Flatten the fields the sweep compares out of one run's metrics."""
    selected = metrics["model_selection"]["selected"]
    models = metrics["models"]
    conformal = metrics["conformal"]
    abstain = metrics["abstain"]
    calibration = metrics["calibration"]
    confusion = models[selected]["test"]["confusion_actual_rows"]
    correct = sum(
        confusion[index][index] for index in range(min(len(confusion), len(confusion[0])))
    )
    return {
        "selected_model": selected,
        "accuracy_correct": correct,
        "coverage_covered": round(conformal["empirical_coverage"] * conformal["samples"]),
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
        if key in (
            "selected_model",
            "test_samples",
            "conformal_nominal_coverage",
            "accuracy_correct",
            "coverage_covered",
            "accuracy_wilson_ci95",
            "coverage_wilson_ci95",
        ):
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


def confidence_intervals(columns: dict, rows: list, seed: int) -> dict:
    """Bootstrap intervals for every headline metric, Wilson for proportions."""
    metrics = {}
    for name in ("accuracy", "nll", "ece_uncalibrated", "ece_calibrated", "conformal_coverage"):
        low, high = bootstrap_mean_interval(columns[name], seed=seed)
        metrics[name] = {
            "mean": statistics.fmean(columns[name]),
            "bootstrap_mean_ci95": [low, high],
        }
    for name, count_key in (
        ("accuracy", "accuracy_correct"),
        ("conformal_coverage", "coverage_covered"),
    ):
        successes = sum(row[count_key] for row in rows)
        trials = sum(row["test_samples"] for row in rows)
        low, high = wilson_interval(successes, trials)
        metrics[name]["pooled_wilson"] = {
            "successes": successes,
            "trials": trials,
            "wilson_ci95": [low, high],
            "note": (
                "descriptive binomial interval over the pooled per-seed counts; "
                "it ignores that seeds reuse overlapping samples, so the "
                "bootstrap interval over seeds is the one to quote"
            ),
        }
    return {
        "level": CI_LEVEL,
        "method": (
            "percentile bootstrap of the mean across seeds, 10000 resamples, "
            "fixed PRNG seed; the seed (split) is the resampling unit"
        ),
        "bootstrap_resamples": BOOTSTRAP_RESAMPLES,
        "bootstrap_seed": seed,
        "wilson": "Wilson score interval at the same level, accuracy and coverage only",
        "metrics": metrics,
    }


def paired_differences(rows: list, seed: int) -> dict:
    """Paired logistic-minus-MLP differences on each seed's own test split.

    Both architectures see the same test rows within a seed, so subtracting
    them removes the split effect that makes the two separate means noisy.
    The interval is a percentile bootstrap of the mean paired difference over
    seeds; each resample keeps the two models from a split together.
    """
    accuracy = [row["accuracy_logistic"] - row["accuracy_mlp"] for row in rows]
    nll = [row["nll_logistic"] - row["nll_mlp"] for row in rows]
    block: dict = {
        "definition": (
            "logistic_regression minus mlp on the same test split within a seed; "
            "positive accuracy favours logistic, negative nll favours logistic"
        ),
        "method": (
            "percentile bootstrap of the mean paired difference across seeds, "
            "10000 resamples, fixed PRNG seed; a resample keeps both models "
            "from the same split together, so the split variance cancels"
        ),
        "per_seed": [
            {"seed": row["seed"], "accuracy": accuracy_delta, "nll": nll_delta}
            for row, accuracy_delta, nll_delta in zip(rows, accuracy, nll)
        ],
    }
    for name, values, favour in (("accuracy", accuracy, 1.0), ("nll", nll, -1.0)):
        low, high = bootstrap_mean_interval(
            values, seed=seed + (0 if name == "accuracy" else 1)
        )
        block[name] = {
            "mean_delta": statistics.fmean(values),
            "bootstrap_mean_ci95": [low, high],
            "sd": statistics.pstdev(values),
            "stderr": statistics.pstdev(values) / (len(values) ** 0.5),
            "min": min(values),
            "max": max(values),
            "seeds_logistic_better": sum(1 for value in values if value * favour > 1e-12),
            "seeds_tied": sum(1 for value in values if abs(value) <= 1e-12),
            "seeds_mlp_better": sum(1 for value in values if value * favour < -1e-12),
            "ci_excludes_zero": low > 0.0 or high < 0.0,
        }
    return block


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
        for row in rows:
            row["accuracy_wilson_ci95"] = list(
                wilson_interval(row["accuracy_correct"], row["test_samples"])
            )
            row["coverage_wilson_ci95"] = list(
                wilson_interval(row["coverage_covered"], row["test_samples"])
            )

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
            "confidence_intervals": confidence_intervals(
                columns, rows, BOOTSTRAP_SEED + 1000 * TASKS.index(task)
            ),
            "paired_logistic_vs_mlp": paired_differences(
                rows, BOOTSTRAP_SEED + 5000 + 1000 * TASKS.index(task)
            ),
            "per_seed": rows,
        }

    out_path = run_dir / "summary.json"
    out_path.write_text(json.dumps(summary, indent=2) + "\n")

    for task in TASKS:
        block = summary["tasks"][task]
        print(f"{task}: {block['runs']} seeds, test={block['test_samples_per_seed']}")
        for name in ("accuracy", "nll", "ece_calibrated", "conformal_coverage"):
            stats = block["metrics"][name]
            low, high = block["confidence_intervals"]["metrics"][name][
                "bootstrap_mean_ci95"
            ]
            print(
                f"  {name:20s} mean={stats['mean']:.6f} "
                f"ci95=[{low:.6f}, {high:.6f}] "
                f"sd={stats['std']:.6f} var={stats['variance']:.8f} "
                f"min={stats['min']:.6f} max={stats['max']:.6f}"
            )
        paired = block["paired_logistic_vs_mlp"]
        for name in ("accuracy", "nll"):
            entry = paired[name]
            low, high = entry["bootstrap_mean_ci95"]
            print(
                f"  paired {name:13s} mean={entry['mean_delta']:+.6f} "
                f"ci95=[{low:+.6f}, {high:+.6f}] "
                f"logistic_better={entry['seeds_logistic_better']}/"
                f"{entry['seeds_logistic_better'] + entry['seeds_tied'] + entry['seeds_mlp_better']}"
            )
    print(f"wrote {out_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
