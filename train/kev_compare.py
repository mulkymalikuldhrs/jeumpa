#!/usr/bin/env python3
"""Pembanding Kev untuk Fase 5 (ADR-0007, tahap D).

Kev membaca satu dokumen (`state`) dan pertanyaan bertipe, lalu mengembalikan
probabilitas terkalibrasi per opsi. Skrip ini mengubah 512 bar OHLCV terakhir
menjadi dokumen teks, menanyakan kelas `down`/`flat`/`up` pada horizon yang
sama dengan `plan.csv`, dan menulis `predictions.csv` supaya label dan metrik
tetap dihitung oleh `phase5_scores score`.

Kontrak berkas sama dengan `train/kronos_compare.py`:

    predictions.csv : horizon_minutes,timestamp_unix,p_down,p_flat,p_up
    model.json      : name, version, license, source, notes

Contoh:

    /tmp/kv2/bin/python train/kev_compare.py \
        --plan runs/026-kronos-1440/plan.csv \
        --out runs/027-kev-1440/kev-0.8b \
        --horizons 1440 --rows 4

Butuh `torch`, `transformers`, `peft`, dan paket `kev` dari
https://github.com/jaredpalmer/kev (Apache-2.0). Bobot dan basis diunduh
dari Hugging Face pada pemakaian pertama dan tidak disimpan di repo.
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import time

MAX_GAP_SECONDS = 300
CONTEXT = 512


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--csv", default="data/btcusd-bitstamp-1min/btcusd_1-min_data.csv")
    parser.add_argument("--plan", default="runs/026-kronos-1440/plan.csv")
    parser.add_argument("--out", default="runs/027-kev-1440/kev-0.8b")
    parser.add_argument("--run", default="jaredpalmer/kev-0.8b")
    parser.add_argument("--device", default="cpu")
    parser.add_argument(
        "--dtype",
        default="bf16",
        choices=["bf16", "fp32"],
        help=(
            "bf16 halves the memory and is faster on CPU; Kev's own reported numbers use the "
            "fp32 path, so a bf16 read is not bit-identical to them"
        ),
    )
    parser.add_argument(
        "--max-context",
        type=int,
        default=64,
        help=(
            "bars shown to Kev; each bar costs about 20 token, and Kev-0.8B is only "
            "validated to 8192 tokens, so 64 bars keeps the document inside that limit"
        ),
    )
    parser.add_argument("--max-state", type=int, default=8192)
    parser.add_argument("--max-branch", type=int, default=8192)
    parser.add_argument("--horizons", default="1440")
    parser.add_argument("--rows", default="4")
    parser.add_argument("--max-seconds", type=float, default=240.0)
    return parser.parse_args()


def load_bars(path: str):
    """Baca CSV dengan aturan bersih yang sama seperti `jeumpa-market`."""
    import numpy as np

    timestamps: list[int] = []
    rows: list[tuple[float, float, float, float, float]] = []
    with open(path, "r", encoding="utf-8") as handle:
        header = True
        for line in handle:
            line = line.strip()
            if not line:
                continue
            if header and line.startswith("Timestamp"):
                header = False
                continue
            header = False
            fields = line.split(",")
            if len(fields) < 6:
                continue
            try:
                stamp = int(float(fields[0]))
                open_, high, low, close, volume = (float(value) for value in fields[1:6])
            except ValueError:
                continue
            if volume == 0.0 and open_ == high == low == close:
                continue
            timestamps.append(stamp)
            rows.append((open_, high, low, close, volume))
    return timestamps, np.asarray(rows, dtype=np.float64)


def read_plan(path: str, horizons: list[int], rows: dict[int, int]):
    plan: dict[int, list[dict]] = {horizon: [] for horizon in horizons}
    with open(path, "r", encoding="utf-8") as handle:
        next(handle)
        for line in handle:
            fields = line.strip().split(",")
            if len(fields) != 6:
                continue
            horizon = int(fields[0])
            if horizon not in plan:
                continue
            plan[horizon].append(
                {
                    "horizon": horizon,
                    "timestamp": int(fields[1]),
                    "index": int(fields[2]),
                    "low": float(fields[3]),
                    "high": float(fields[4]),
                    "label": int(fields[5]),
                }
            )
    for horizon in horizons:
        plan[horizon] = plan[horizon][: rows[horizon]]
    return plan


def state_text(timestamps, bars, start: int, index: int, horizon: int, low: float, high: float) -> str:
    """Dokumen untuk Kev: bar terakhir sebagai teks, lalu definisi target."""
    lines = [
        "Bitcoin/USD 1-minute bars from the Bitstamp exchange, oldest first.",
        "Each line is: timestamp_unix, open, high, low, close, volume.",
        "",
    ]
    for position in range(start, index + 1):
        bar = bars[position]
        lines.append(
            "%d,%.2f,%.2f,%.2f,%.2f,%.6f"
            % (timestamps[position], bar[0], bar[1], bar[2], bar[3], bar[4])
        )
    lines += [
        "",
        "The last close is %.2f at timestamp %d." % (bars[index, 3], timestamps[index]),
        "The question asks for the class of the log return ln(close(t+%d minutes) / close(t))." % horizon,
        "Class boundaries are the 33rd and 67th percentiles of the training split: "
        "down below %.12f, flat between %.12f and %.12f, up above %.12f."
        % (low, low, high, high),
    ]
    return "\n".join(lines)


def existing(out_dir: str) -> set[tuple[int, int]]:
    path = os.path.join(out_dir, "predictions.csv")
    done: set[tuple[int, int]] = set()
    if not os.path.exists(path):
        return done
    with open(path, "r", encoding="utf-8") as handle:
        header = True
        for line in handle:
            line = line.strip()
            if not line:
                continue
            if header and line.startswith("horizon_minutes"):
                header = False
                continue
            header = False
            fields = line.split(",")
            if len(fields) == 5:
                done.add((int(fields[0]), int(fields[1])))
    return done


def main() -> int:
    args = parse_args()
    horizons = [int(value) for value in args.horizons.split(",") if value.strip()]
    per_horizon_rows = {}
    values = [int(value) for value in args.rows.split(",") if value.strip()]
    for index, horizon in enumerate(horizons):
        per_horizon_rows[horizon] = values[min(index, len(values) - 1)]

    import torch
    from kev.checkpoint import LoadOptions
    from kev.predictors import LocalPredictor

    started = time.time()
    timestamps, bars = load_bars(args.csv)
    plan = read_plan(args.plan, horizons, per_horizon_rows)

    dtype = torch.bfloat16 if args.dtype == "bf16" else torch.float32
    predictor = LocalPredictor(
        args.run,
        args.device,
        LoadOptions(dtype=dtype, merge=True),
        context={
            "max_state": args.max_state,
            "max_branch": args.max_branch,
            "max_packed": args.max_state + args.max_branch,
        },
    )
    checkpoint = predictor.checkpoint
    meta = checkpoint.meta
    parameters = sum(p.numel() for p in predictor.model.parameters())

    os.makedirs(args.out, exist_ok=True)
    pred_path = os.path.join(args.out, "predictions.csv")
    done = existing(args.out)
    new_file = not os.path.exists(pred_path)
    handle = open(pred_path, "a", encoding="utf-8")
    if new_file:
        handle.write("horizon_minutes,timestamp_unix,p_down,p_flat,p_up\n")
        handle.flush()

    stats = {"scored": 0, "already_done": 0, "skipped_short_context": 0, "skipped_gap": 0}
    stop = False
    for horizon in horizons:
        if stop:
            break
        rows = plan[horizon]
        for position, row in enumerate(rows):
            if time.time() - started > args.max_seconds:
                stop = True
                break
            if (horizon, row["timestamp"]) in done:
                stats["already_done"] += 1
                continue
            index = row["index"]
            start = index - args.max_context + 1
            if start < 0:
                stats["skipped_short_context"] += 1
                continue
            window = timestamps[start : index + 1]
            gap = max(
                (window[i + 1] - window[i] for i in range(len(window) - 1)),
                default=0,
            )
            if gap > MAX_GAP_SECONDS:
                stats["skipped_gap"] += 1
                continue

            record = {
                "state": state_text(
                    timestamps, bars, start, index, horizon, row["low"], row["high"]
                ),
                "questions": {
                    "outcome": {
                        "type": "choice",
                        "instructions": (
                            "Use only the bars in the state. Return the class of "
                            "ln(close(t+%d minutes)/close(t)) with the stated boundaries."
                            % horizon
                        ),
                        "criteria": {
                            "down": "log return below %.12f" % row["low"],
                            "flat": "log return between %.12f and %.12f"
                            % (row["low"], row["high"]),
                            "up": "log return above %.12f" % row["high"],
                        },
                        # `materialize` needs one label per question for bookkeeping;
                        # it does not enter the forward pass. The real label stays
                        # in plan.csv and is applied by `phase5_scores score`.
                        "label": "flat",
                        "src": "phase5-plan",
                    }
                },
            }
            result = predictor(record)
            probabilities = result["probabilities"]["outcome"]
            handle.write(
                "%d,%d,%.6f,%.6f,%.6f\n"
                % (
                    horizon,
                    row["timestamp"],
                    probabilities.get("down", 0.0),
                    probabilities.get("flat", 0.0),
                    probabilities.get("up", 0.0),
                )
            )
            handle.flush()
            stats["scored"] += 1
            print(
                "horizon %d: row %d/%d, %d input tokens, %.0fs"
                % (horizon, position + 1, len(rows), result["input_tokens"], time.time() - started),
                flush=True,
            )

    handle.close()

    metadata = {
        "name": args.run,
        "version": "Kev 1.0 (%s)" % checkpoint.requested,
        "license": "Apache-2.0",
        "source": "https://github.com/jaredpalmer/kev",
        "weights": "https://huggingface.co/%s" % args.run,
        "base_model": meta.base if hasattr(meta, "base") else "Qwen/Qwen3.5-0.8B-Base",
        "parameters": parameters,
        "context_bars": args.max_context,
        "max_state_tokens": args.max_state,
        "dtype": args.dtype,
        "temperature": predictor.temperature,
        "method": (
            "Kev reads the last %d one-minute bars as a text document and answers one Choice "
            "question with three options; the returned probabilities are used as the class "
            "distribution" % args.max_context
        ),
        "notes": [
            "Kev is a decision model for English documents and typed questions; 1-minute OHLCV bars are out of its training distribution, so this measures a ready-made model on a new task, not a model fitted to it",
            "no sampling: one forward pass per row, temperature from the checkpoint",
            "CPU only, no GPU",
            "runtime library: torch %s, transformers %s" % (__import__("torch").__version__, __import__("transformers").__version__),
        ],
        "command": " ".join(["python3", "train/kev_compare.py"] + sys.argv[1:]),
    }
    with open(os.path.join(args.out, "model.json"), "w", encoding="utf-8") as out:
        json.dump(metadata, out, indent=2)
        out.write("\n")

    print(json.dumps({**stats, "seconds": round(time.time() - started, 1)}))
    if stop:
        print("time budget reached; run again to continue")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
