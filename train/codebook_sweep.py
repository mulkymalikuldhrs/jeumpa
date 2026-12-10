#!/usr/bin/env python3
"""Sapu ukuran codebook residual-VQ pada WDBC (ADR-0006 tahap B).

Melatih codebook residual k-means dengan jumlah level 1/2/3 dan jumlah
entri 8/16/32 pada **train split saja**, lalu mengukur kualitas
rekonstruksi pada split held-out untuk melihat di mana tambahan level
atau tambahan entri berhenti memberi manfaat.

Algoritma, split, standardisasi, arti MSE, dan kontrol acak sama persis
dengan `train/codebook.py` (runs/012-codebook-reconstruction/); skrip ini
mengimpor helper dari sana supaya tidak ada implementasi kedua. Yang
berubah hanya `LEVELS`/`ENTRIES` yang disapu.

Catatan tentang level: `train_codebooks` melatih level secara berurutan
(level 2 dilatih pada residual level 1), jadi hasil `codebooks[:k]` dari
pelatihan 3 level identik dengan pelatihan k level. Skrip ini tetap
memeriksa klaim itu pada satu seed (lihat `level_prefix_check`).

Hanya stdlib. Jalankan lewat `./scripts/codebook-sweep.sh`, atau:

    python3 train/codebook_sweep.py --out runs/016-codebook-size-sweep
    python3 train/codebook_sweep.py --out /tmp/sweep --seeds 1337
"""

from __future__ import annotations

import json
import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import codebook as base  # noqa: E402  (jalur diatur di atas)

GRID_LEVELS = (1, 2, 3)
GRID_ENTRIES = (8, 16, 32)
TRAINED_LEVELS = max(GRID_LEVELS)
ITERATIONS = base.ITERATIONS
SEEDS = base.SEEDS
DIM = base.WDBC_FEATURES


def stats(series: list[float]) -> dict:
    mean = sum(series) / len(series)
    variance = sum((value - mean) ** 2 for value in series) / len(series)
    return {
        "mean": round(mean, 6),
        "sd": round(math.sqrt(variance), 6),
        "min": round(min(series), 6),
        "max": round(max(series), 6),
        "values": [round(value, 6) for value in series],
    }


def paired(before: list[float], after: list[float]) -> dict:
    """Selisih berpasangan per seed: after − before (negatif = membaik)."""
    differences = [later - earlier for earlier, later in zip(before, after)]
    return {
        "improved_seeds": sum(1 for value in differences if value < 0),
        "unchanged_seeds": sum(1 for value in differences if value == 0),
        "difference": stats(differences),
        "relative_reduction": stats(
            [
                (earlier - later) / earlier
                for earlier, later in zip(before, after)
            ]
        ),
    }


def level_prefix_check(seed: int, features: list[list[float]], roles: list[int]) -> dict:
    """Buktikan pelatihan k level = prefiks pelatihan 3 level (satu seed)."""
    index = {role: [i for i, a in enumerate(roles) if a == position]
             for position, role in enumerate(base.SPLIT_ROLES)}
    scaled, _, _ = base.standardise(features, index["train"], DIM)
    train_rows = [scaled[i] for i in index["train"]]
    full = base.train_codebooks(train_rows, TRAINED_LEVELS, 16, ITERATIONS)
    short = base.train_codebooks(train_rows, 2, 16, ITERATIONS)
    return {
        "seed": seed,
        "entries": 16,
        "levels_compared": 2,
        "prefix_identical": short == full[:2],
        "short_sha256": base.codebook_digest(short),
        "prefix_sha256": base.codebook_digest(full[:2]),
    }


def sweep_seed(seed: int, features: list[list[float]]) -> dict:
    roles = base.split_roles(len(features), base.SPLIT_RATIOS, seed)
    index = {role: [i for i, a in enumerate(roles) if a == position]
             for position, role in enumerate(base.SPLIT_ROLES)}
    scaled, _, _ = base.standardise(features, index["train"], DIM)
    train_rows = [scaled[i] for i in index["train"]]

    cells = {}
    for entries in GRID_ENTRIES:
        codebooks = base.train_codebooks(train_rows, TRAINED_LEVELS, entries, ITERATIONS)
        control = base.random_codebooks(TRAINED_LEVELS, entries, DIM)
        digest = base.codebook_digest(codebooks)
        measured = {
            role: base.suite(
                [scaled[i] for i in index[role]], codebooks, control
            )
            for role in base.SPLIT_ROLES
        }
        for levels in GRID_LEVELS:
            cells[f"L{levels}-E{entries}"] = {
                "levels": levels,
                "entries": entries,
                "parameters": levels * entries * DIM,
                "codebook_sha256_trained_levels3": digest,
                "splits": {
                    role: {
                        "trained": measured[role]["trained"]["levels"][levels - 1],
                        "random_control": measured[role]["random_control"]["levels"][levels - 1],
                    }
                    for role in base.SPLIT_ROLES
                },
            }
    return {"seed": seed, "split_counts": {r: len(index[r]) for r in base.SPLIT_ROLES}, "cells": cells}


def summarise(runs: list[dict], out_root: Path, prefix_check: dict) -> dict:
    cell_keys = list(runs[0]["cells"].keys())
    cells = {}
    for key in cell_keys:
        reference = runs[0]["cells"][key]
        cells[key] = {
            "levels": reference["levels"],
            "entries": reference["entries"],
            "parameters": reference["parameters"],
            "splits": {
                role: {
                    "trained_mse_mean": stats(
                        [run["cells"][key]["splits"][role]["trained"]["mse_mean"] for run in runs]
                    ),
                    "trained_variance_explained": stats(
                        [
                            run["cells"][key]["splits"][role]["trained"]["variance_explained"]
                            for run in runs
                        ]
                    ),
                    "random_mse_mean": stats(
                        [
                            run["cells"][key]["splits"][role]["random_control"]["mse_mean"]
                            for run in runs
                        ]
                    ),
                    "unused_entries": stats(
                        [
                            float(
                                sum(
                                    run["cells"][key]["splits"][role]["trained"]["unused_entries"]
                                )
                            )
                            for run in runs
                        ]
                    ),
                }
                for role in base.SPLIT_ROLES
            },
        }

    def mse(levels: int, entries: int, role: str = "test") -> list[float]:
        return cells[f"L{levels}-E{entries}"]["splits"][role]["trained_mse_mean"]["values"]

    level_steps = {}
    for entries in GRID_ENTRIES:
        first = mse(1, entries)
        second = mse(2, entries)
        third = mse(3, entries)
        level_steps[f"E{entries}"] = {
            "level1_to_level2": paired(first, second),
            "level2_to_level3": paired(second, third),
            "level1_to_level3": paired(first, third),
        }

    entry_steps = {}
    for levels in GRID_LEVELS:
        eight = mse(levels, 8)
        sixteen = mse(levels, 16)
        thirty_two = mse(levels, 32)
        entry_steps[f"L{levels}"] = {
            "entries8_to_entries16": paired(eight, sixteen),
            "entries16_to_entries32": paired(sixteen, thirty_two),
            "entries8_to_entries32": paired(eight, thirty_two),
        }

    test_mse = {
        key: cells[key]["splits"]["test"]["trained_mse_mean"]["mean"] for key in cell_keys
    }
    best_key = min(test_mse, key=lambda key: test_mse[key])
    default_key = "L3-E16"

    return {
        "session": out_root.name,
        "stage": "ADR-0006 tahap B, sapu ukuran codebook (level × entri)",
        "date": "2026-12-10",
        "task": "wdbc-binary",
        "dataset": {
            "csv": str(base.WDBC_PATH),
            "csv_sha256": base.WDBC_SHA256,
            "samples": 569,
            "features": DIM,
        },
        "protocol": {
            "seeds": [run["seed"] for run in runs],
            "split_ratios": list(base.SPLIT_RATIOS),
            "split_roles": list(base.SPLIT_ROLES),
            "iterations": ITERATIONS,
            "grid_levels": list(GRID_LEVELS),
            "grid_entries": list(GRID_ENTRIES),
            "trained_levels_per_entries": TRAINED_LEVELS,
            "codebook_trained_on": "train split only",
            "metric": (
                "MSE is the sum of squared differences across the 30 dimensions for one row, "
                "averaged over rows, computed in f64 over the f32 values the pipeline produced. "
                "variance_explained is 1 - SSE/SST about the split's own mean vector."
            ),
            "level_prefix_check": prefix_check,
            "note_on_levels": (
                "A cell Lk-Em reads the first k levels of the 3-level codebook trained with m "
                "entries. Residual k-means trains level 2 on the residual of level 1, so this "
                "equals training k levels directly; the prefix check verifies that on one seed."
            ),
        },
        "split_counts": runs[0]["split_counts"],
        "cells": cells,
        "steps": {"levels": level_steps, "entries": entry_steps},
        "best_test_mse": {"cell": best_key, "mse_mean": test_mse[best_key]},
        "default_cell": {
            "cell": default_key,
            "note": "runs/012-codebook-reconstruction/ uses 3 levels × 16 entries",
            "mse_mean": test_mse[default_key],
        },
        "limits": [
            "One dataset: WDBC (UCI 17), 569 rows; final test is 57 rows and train 285 rows.",
            "10 seeds change the split and therefore the training rows; they are not 10 datasets.",
            "The random control is shape-matched and seeded, not an optimised VQ baseline.",
            "Reconstruction error says nothing about class separability; no accuracy is claimed.",
            "Grid stops at 3 levels and 32 entries; beyond that is not measured here.",
        ],
    }


def main() -> int:
    args = sys.argv[1:]
    out_root = Path("runs/016-codebook-size-sweep")
    seeds = list(SEEDS)
    index = 0
    while index < len(args):
        if args[index] == "--out" and index + 1 < len(args):
            out_root = Path(args[index + 1])
            index += 2
        elif args[index] == "--seeds":
            seeds = []
            index += 1
            while index < len(args) and not args[index].startswith("--"):
                seeds.append(int(args[index]))
                index += 1
        else:
            print(__doc__)
            return 2

    features, _labels, digest = base.read_wdbc()
    if digest != base.WDBC_SHA256:
        raise SystemExit("codebook-sweep: CSV hash does not match the pin")

    out_root.mkdir(parents=True, exist_ok=True)
    prefix_check = level_prefix_check(seeds[0], features, base.split_roles(len(features), base.SPLIT_RATIOS, seeds[0]))

    runs = []
    for seed in seeds:
        run = sweep_seed(seed, features)
        runs.append(run)
        test = {key: run["cells"][key]["splits"]["test"]["trained"]["mse_mean"] for key in run["cells"]}
        print(
            f"seed {seed}: " + " ".join(f"{key}={value:.4f}" for key, value in test.items()),
            flush=True,
        )

    summary = summarise(runs, out_root, prefix_check)
    (out_root / "summary.json").write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
    (out_root / "per_seed.json").write_text(json.dumps(runs, indent=2) + "\n", encoding="utf-8")
    print(
        f"summary: best test MSE {summary['best_test_mse']['cell']} "
        f"{summary['best_test_mse']['mse_mean']:.4f}; L3-E16 "
        f"{summary['default_cell']['mse_mean']:.4f}; prefix check "
        f"{'identical' if prefix_check['prefix_identical'] else 'DIFFERENT'}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
