#!/usr/bin/env python3
"""Aggregate repeated k-fold folds and compare with the 10-seed intervals.

Reads `<run_dir>/<task>/repeat-*/fold-*/metrics.json` written by
`crates/jeumpa-decide/examples/repeated_kfold.rs` and writes
`<run_dir>/summary.json` plus a printed comparison against the percentile
bootstrap intervals in `runs/004-seed-sweep/summary.json`.

Three spreads are reported per metric, because they answer different
questions:

- `fold_sd`: population SD over the R*K fold scores. It treats folds as
  independent, which they are not (folds inside a repeat share all but one
  fifth of their training data), so it is an optimistic lower bound on the
  uncertainty of the mean.
- `repeat_sd`: sample SD over the R repeat means. This captures how much
  the repeated-k-fold mean moves from repeat to repeat.
- `corrected`: the Nadeau-Bengio corrected variance of the repeated k-fold
  estimate, `(1/(R*K) + n_test/n_train) * s2_fold`, where `s2_fold` is the
  sample variance of the R*K fold scores. Its 95 % interval uses Student t
  with R*K - 1 degrees of freedom.

The comparison block quotes the 10-seed bootstrap interval width alongside
the corrected repeated-k-fold width. The two are not the same experiment:
the 10-seed sweep re-draws the split (and, on the synthetic task, the
dataset) per seed, while repeated k-fold keeps one fixed dataset and varies
only the partition. Only the standard library is used.
"""

from __future__ import annotations

import json
import math
import statistics
import sys
from pathlib import Path

TASKS = ("synthetic", "wdbc")
CI_LEVEL = 0.95
BOOTSTRAP_SUMMARY = Path("runs/004-seed-sweep/summary.json")

# Repeated-k-fold metric name -> name in the 10-seed summary. NLL in the
# seed sweep is the selected model's uncalibrated test NLL, so compare like
# with like; the ECE there is the post-calibration ECE.
COMPARISON = {
    "accuracy": "accuracy",
    "nll_uncalibrated": "nll",
    "ece_calibrated": "ece_calibrated",
    "conformal_coverage": "conformal_coverage",
}


def t_critical(df: int) -> float:
    """Two-sided 95 % Student t critical value for small df."""
    table = {
        3: 3.182446305284263,
        4: 2.7764451051977987,
        5: 2.570581835636314,
        8: 2.306004135204166,
        9: 2.2621571628540993,
        19: 2.093024054408263,
        20: 2.0859634472658626,
        24: 2.0638985616280205,
        25: 2.059538552753294,
        29: 2.045229642132703,
        30: 2.0422724563012373,
    }
    if df in table:
        return table[df]
    if df > 30:
        # Normal approximation error at df > 30 is below 0.05.
        return 1.959963984540054
    raise ValueError(f"no t critical value tabulated for df={df}")


def summarise(rows: list[dict], repeats: int, folds: int) -> dict:
    metrics = {}
    for name in COMPARISON:
        values = [row[name] for row in rows]
        n = len(values)
        mean = statistics.fmean(values)
        sample_variance = statistics.variance(values) if n > 1 else 0.0
        repeat_means = []
        for repeat in range(1, repeats + 1):
            group = [row[name] for row in rows if row["repeat"] == repeat]
            repeat_means.append(statistics.fmean(group))
        ratio = statistics.fmean(
            row["test_samples"] / row["train_samples"] for row in rows
        )
        corrected_variance = (1.0 / n + ratio) * sample_variance
        corrected_se = math.sqrt(corrected_variance)
        t = t_critical(n - 1)
        metrics[name] = {
            "mean": mean,
            "min": min(values),
            "max": max(values),
            "fold_sd": statistics.pstdev(values),
            "fold_sample_variance": sample_variance,
            "repeat_means": repeat_means,
            "repeat_sd": statistics.stdev(repeat_means) if len(repeat_means) > 1 else 0.0,
            "n_test_over_n_train": ratio,
            "corrected_variance_of_mean": corrected_variance,
            "corrected_se": corrected_se,
            "corrected_ci95": [
                mean - t * corrected_se,
                mean + t * corrected_se,
            ],
            "corrected_ci95_width": 2.0 * t * corrected_se,
            "values": values,
        }
    return {
        "repeats": repeats,
        "folds": folds,
        "evaluations": len(rows),
        "interval": {
            "level": CI_LEVEL,
            "method": (
                "Nadeau-Bengio corrected resampled variance: "
                "(1/(R*K) + n_test/n_train) * sample variance of the R*K fold "
                "scores; Student t with R*K-1 df"
            ),
            "t_critical": t_critical(len(rows) - 1),
        },
        "metrics": metrics,
    }


def compare(task: str, block: dict, seed_summary: dict) -> dict:
    out = {}
    for name, seed_name in COMPARISON.items():
        seed_metric = seed_summary["tasks"][task]["confidence_intervals"]["metrics"][
            seed_name
        ]
        low, high = seed_metric["bootstrap_mean_ci95"]
        seed_width = high - low
        ours = block["metrics"][name]
        out[name] = {
            "seed_sweep_mean": seed_metric["mean"],
            "seed_sweep_ci95": [low, high],
            "seed_sweep_ci95_width": seed_width,
            "repeated_kfold_mean": ours["mean"],
            "repeated_kfold_corrected_ci95": ours["corrected_ci95"],
            "repeated_kfold_corrected_ci95_width": ours["corrected_ci95_width"],
            "width_ratio_kfold_over_seed": (
                ours["corrected_ci95_width"] / seed_width if seed_width else None
            ),
        }
    return out


def main() -> int:
    run_dir = Path(sys.argv[1] if len(sys.argv) > 1 else "runs/014-repeated-kfold")
    summary: dict = {
        "session": run_dir.name,
        "design": (
            "repeated k-fold on one fixed dataset; the same five-role pipeline "
            "as the Gate 1 baselines, with a held-out fold as final test"
        ),
        "tasks": {},
    }

    for task in TASKS:
        rows = []
        for path in sorted(run_dir.glob(f"{task}/repeat-*/fold-*/metrics.json")):
            rows.append(json.loads(path.read_text()))
        if not rows:
            raise SystemExit(f"no {task} fold metrics under {run_dir}")
        repeats = max(row["repeat"] for row in rows)
        folds = max(row["fold"] for row in rows)
        block = summarise(rows, repeats, folds)
        block["selected_models"] = {}
        for row in rows:
            block["selected_models"][row["selected_model"]] = (
                block["selected_models"].get(row["selected_model"], 0) + 1
            )
        block["folds_below_nominal_coverage"] = sum(
            1 for row in rows if row["conformal_coverage"] < row["conformal_nominal_coverage"]
        )
        summary["tasks"][task] = block

    seed_summary = json.loads(BOOTSTRAP_SUMMARY.read_text())
    for task, block in summary["tasks"].items():
        block["comparison_with_10_seed_bootstrap"] = compare(task, block, seed_summary)

    out_path = run_dir / "summary.json"
    out_path.write_text(json.dumps(summary, indent=2) + "\n")

    for task, block in summary["tasks"].items():
        print(f"{task}: {block['evaluations']} folds, selected {block['selected_models']}")
        for name, metric in block["metrics"].items():
            seed = block["comparison_with_10_seed_bootstrap"][name]
            print(
                f"  {name:16s} mean={metric['mean']:.4f} "
                f"fold_sd={metric['fold_sd']:.4f} "
                f"repeat_sd={metric['repeat_sd']:.4f} "
                f"corrected95=[{metric['corrected_ci95'][0]:.4f},"
                f"{metric['corrected_ci95'][1]:.4f}] "
                f"seed95_width={seed['seed_sweep_ci95_width']:.4f} "
                f"ratio={seed['width_ratio_kfold_over_seed']:.2f}"
            )
    print(f"wrote {out_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
