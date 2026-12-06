#!/usr/bin/env python3
"""Ringkas geseran metrik NCM antar lingkungan pada banyak seed.

Dipakai oleh `scripts/replay-drift.sh`. Struktur yang dibaca:

    <out>/host/seed-<n>/{metrics.json,replay.txt}
    <out>/<target>/seed-<n>/{metrics.json,replay.txt}

Setiap target dibandingkan dengan host pada seed yang sama. Latency
dikecualikan: nilainya memang berbeda antar-mesin dan tidak diklaim
sebagai bagian kontrak replay.
"""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

EXCLUDED_KEYS = {"latency"}
REPLAY_LINE = re.compile(r"^replay seed=(\d+) env=(\S+) (.*)$")
DIGEST_FIELDS = re.compile(r" (probs|coarse)=\S+")


def flatten(node, prefix=""):
    """Ratifikasi JSON menjadi map jalur -> nilai skalar."""
    if isinstance(node, dict):
        out = {}
        for key, value in node.items():
            if key in EXCLUDED_KEYS:
                continue
            out.update(flatten(value, f"{prefix}.{key}" if prefix else key))
        return out
    if isinstance(node, list):
        out = {}
        for index, value in enumerate(node):
            out.update(flatten(value, f"{prefix}.{index}"))
        return out
    return {prefix: node}


def decision_view(metrics):
    """Medan yang menentukan keputusan, bukan besaran probabilitas."""
    paths = metrics["paths"]
    view = {
        "tau": metrics["exit_rule"]["tau"],
        "margin": metrics["exit_rule"]["margin"],
        "test_exit_rate": metrics["exit_rule"]["test_exit_rate"],
        "parameters": metrics["parameters"],
    }
    for name in ("coarse", "fine", "combined"):
        path = paths[name]
        view[name] = {
            "accuracy": path["metrics"]["accuracy"],
            "confusion": path["metrics"]["confusion_actual_rows"],
            "empty_sets": path["conformal"]["empty_sets"],
            "singleton_sets": path["conformal"]["singleton_sets"],
            "abstain": {
                key: path["abstain"][key]
                for key in (
                    "answered",
                    "abstained_empty_set",
                    "abstained_low_confidence",
                    "abstention_rate",
                    "selective_risk",
                    "answered_accuracy",
                )
            },
        }
    return view


def stable_replay(line):
    return DIGEST_FIELDS.sub("", line)


def is_number(value):
    return isinstance(value, (int, float)) and not isinstance(value, bool)


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: ncm_drift.py <run-dir>", file=sys.stderr)
        return 2
    root = Path(sys.argv[1])
    host = root / "host"
    seeds = sorted(int(p.name.split("-")[1]) for p in host.glob("seed-*"))
    if not seeds:
        print(f"no host runs under {host}", file=sys.stderr)
        return 1

    replay_lines = {}
    for path in root.glob("*/seed-*/replay.txt"):
        environment = path.parent.parent.name
        seed = int(path.parent.name.split("-")[1])
        for line in path.read_text().splitlines():
            match = REPLAY_LINE.match(line)
            # Berkas per seed menyimpan baris replay apa adanya; report.txt
            # memakai prefiks `replay seed=... env=...`.
            replay_lines[(environment, seed)] = match.group(3) if match else line.strip()

    environments = sorted(
        p.name for p in root.iterdir() if p.is_dir() and p.name != "host"
    )
    summary = {
        "session": "011-replay-drift",
        "task": "synthetic-gaussian-blobs-3class",
        "seeds": seeds,
        "note": (
            "Each environment is compared with host on the same seed; "
            "latency fields are excluded."
        ),
        "environments": {},
    }

    for environment in environments:
        replay_exact = replay_drift = replay_mismatch = 0
        decision_identical = 0
        compared = differed = 0
        max_abs = 0.0
        max_field = ""
        per_field = {}
        non_numeric_differences = set()
        missing = []

        for seed in seeds:
            host_metrics = json.loads((host / f"seed-{seed}" / "metrics.json").read_text())
            target_metrics_path = root / environment / f"seed-{seed}" / "metrics.json"
            if not target_metrics_path.exists():
                missing.append(seed)
                continue
            target_metrics = json.loads(target_metrics_path.read_text())

            if decision_view(host_metrics) == decision_view(target_metrics):
                decision_identical += 1

            host_flat = flatten(host_metrics)
            target_flat = flatten(target_metrics)
            for field in sorted(set(host_flat) & set(target_flat)):
                left = host_flat[field]
                right = target_flat[field]
                if is_number(left) and is_number(right):
                    compared += 1
                    delta = abs(float(left) - float(right))
                    if delta > 0:
                        differed += 1
                        entry = per_field.setdefault(
                            field, {"seeds": 0, "max_abs_delta": 0.0, "mean_abs_delta": 0.0}
                        )
                        entry["seeds"] += 1
                        if delta > entry["max_abs_delta"]:
                            entry["max_abs_delta"] = delta
                        entry["mean_abs_delta"] += delta
                    if delta > max_abs:
                        max_abs = delta
                        max_field = field
                elif left != right:
                    non_numeric_differences.add(field)

            host_line = replay_lines.get(("host", seed))
            target_line = replay_lines.get((environment, seed))
            if host_line is None or target_line is None:
                replay_mismatch += 1
            elif host_line == target_line:
                replay_exact += 1
            elif stable_replay(host_line) == stable_replay(target_line):
                replay_drift += 1
            else:
                replay_mismatch += 1

        for entry in per_field.values():
            entry["mean_abs_delta"] = round(entry["mean_abs_delta"] / entry["seeds"], 12)
            entry["max_abs_delta"] = round(entry["max_abs_delta"], 12)

        summary["environments"][environment] = {
            "seeds_compared": len(seeds) - len(missing),
            "missing_seeds": missing,
            "replay_exact_seeds": replay_exact,
            "replay_digest_drift_seeds": replay_drift,
            "replay_mismatch_seeds": replay_mismatch,
            "decision_fields_identical_seeds": decision_identical,
            "numeric_fields_compared": compared,
            "numeric_fields_differing": differed,
            "max_abs_delta": round(max_abs, 12),
            "max_abs_delta_field": max_field,
            "non_numeric_differences": sorted(non_numeric_differences),
            "per_field": dict(
                sorted(
                    per_field.items(),
                    key=lambda item: item[1]["max_abs_delta"],
                    reverse=True,
                )
            ),
        }

        print(
            f"{environment}: seeds={len(seeds) - len(missing)}/{len(seeds)} "
            f"decision-identical={decision_identical} "
            f"replay exact/drift/mismatch={replay_exact}/{replay_drift}/{replay_mismatch} "
            f"numeric differing={differed}/{compared} "
            f"max|delta|={max_abs:.3e} ({max_field})"
        )

    (root / "summary.json").write_text(
        json.dumps(summary, indent=2, sort_keys=False) + "\n"
    )
    print(f"summary: {root / 'summary.json'}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
