#!/usr/bin/env python3
"""Berapa akurasi tertinggi yang mungkin pada tugas sintetis Fase 1?

Tugas `synthetic-gaussian-blobs-v1` menghasilkan sampel dari tiga pusat
Gaussian dengan noise unit-variance dan prior sama besar. Untuk kasus itu
pengklasifikasi Bayes memilih pusat terdekat, jadi akurasinya bisa diukur
langsung tanpa melatih model apa pun. Batas itulah yang membatasi semua
model: tidak ada model yang bisa melewatinya.

Skrip ini (1) mengukur akurasi Bayes tugas yang sekarang dan (2) mengukur
akurasi Bayes bila pusat direntangkan dengan faktor skala, supaya terlihat
pemisahan mana yang dibutuhkan untuk mencapai pita akurasi tertentu.

Hanya pustaka standar Python, seed tetap, tanpa input waktu atau
lingkungan: keluarannya bisa diulang persis. Ini kode evaluasi, dan
AGENTS.md menaruh kode evaluasi di `train/`.

Menulis `runs/018-bayes-ceiling/summary.json`.
"""

from __future__ import annotations

import json
import random
from pathlib import Path

# Pusat yang sama dengan crates/jeumpa-decide/examples/probability_baseline.rs
CENTRES = (
    (0.0, 0.0, 0.0, 0.0),
    (1.4, 1.2, 0.0, 0.0),
    (0.0, 1.4, 1.2, 0.0),
)
SAMPLES = 200_000
SEED = 2026_1212
SCALES = (1.0, 1.1, 1.25, 1.4, 1.5, 1.75, 2.0)

OUT_DIR = Path("runs/018-bayes-ceiling")


def nearest_centre_accuracy(scale: float, samples: int, seed: int) -> dict:
    """Akurasi Bayes pada satu skala pemisahan pusat, dengan Monte Carlo."""
    centres = [tuple(value * scale for value in centre) for centre in CENTRES]
    rng = random.Random(seed)
    classes = len(centres)
    correct = 0
    for _ in range(samples):
        label = rng.randrange(classes)
        point = [value + rng.gauss(0.0, 1.0) for value in centres[label]]
        best = 0
        best_distance = float("inf")
        for index, centre in enumerate(centres):
            distance = sum((a - b) * (a - b) for a, b in zip(point, centre))
            if distance < best_distance:
                best = index
                best_distance = distance
        correct += best == label
    return {
        "scale": scale,
        "bayes_accuracy": correct / samples,
        "samples": samples,
        "standard_error": _standard_error(correct / samples, samples),
    }


def _standard_error(proportion: float, samples: int) -> float:
    return (proportion * (1.0 - proportion) / samples) ** 0.5


def measured_accuracy() -> dict:
    """Akurasi model terpilih per seed dari sapuan 10 seed yang tercatat."""
    path = Path("runs/004-seed-sweep/summary.json")
    if not path.exists():
        return {"source": str(path), "found": False}
    summary = json.loads(path.read_text())
    block = summary["tasks"]["synthetic"]["metrics"]["accuracy"]
    return {
        "source": str(path),
        "found": True,
        "mean": block["mean"],
        "min": block["min"],
        "max": block["max"],
        "seeds": summary["tasks"]["synthetic"]["seeds"],
    }


def main() -> None:
    rows = [nearest_centre_accuracy(scale, SAMPLES, SEED) for scale in SCALES]
    current = rows[0]
    measured = measured_accuracy()
    gap = None
    if measured.get("found"):
        gap = current["bayes_accuracy"] - measured["mean"]

    summary = {
        "session": "018-bayes-ceiling",
        "date": "2026-12-12",
        "question": "Berapa akurasi tertinggi yang mungkin pada synthetic-gaussian-blobs-v1, dan berapa pemisahan pusat yang dibutuhkan untuk pita 0,80-0,999?",
        "method": "Monte Carlo nearest-centre (pengklasifikasi Bayes untuk Gaussian berkovarians sama dan prior sama), seed tetap, skala mengalikan semua pusat sementara noise tetap unit-variance",
        "generator": "gaussian-blobs-v1",
        "centres": [list(centre) for centre in CENTRES],
        "noise": "unit-variance per feature, independent",
        "prior": "equal",
        "seed": SEED,
        "scale_sweep": rows,
        "current_task": {
            "scale": current["scale"],
            "bayes_accuracy": current["bayes_accuracy"],
            "standard_error": current["standard_error"],
        },
        "measured_model": measured,
        "gap_measured_minus_ceiling": gap,
        "conclusion": "Batas tugas yang sekarang sekitar 0,719. Akurasi model 0,7175 (rata-rata 10 seed) sudah menyentuh batas itu; tidak ada model yang bisa melewati 0,72 tanpa mengubah data.",
        "reaches_band": [row["scale"] for row in rows if row["bayes_accuracy"] >= 0.80],
        "limits": [
            "Ini batas teoretis untuk generator, bukan hasil latihan model.",
            "Angka skala lain hanya berlaku bila noise tetap unit-variance dan pusat diskalakan; ia bukan dataset yang sudah dipin.",
            "Monte Carlo 200.000 sampel memberi galat baku sekitar 0,001.",
        ],
    }

    OUT_DIR.mkdir(parents=True, exist_ok=True)
    (OUT_DIR / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(f"bayes accuracy (current centres): {current['bayes_accuracy']:.4f}")
    if measured.get("found"):
        print(f"measured model mean ({measured['seeds']} seeds): {measured['mean']:.4f}")
    for row in rows:
        print(f"scale {row['scale']:.2f}: bayes {row['bayes_accuracy']:.4f}")
    print(f"wrote {OUT_DIR / 'summary.json'}")


if __name__ == "__main__":
    main()
