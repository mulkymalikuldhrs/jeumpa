#!/usr/bin/env python3
"""Pembanding Kronos untuk Fase 5 (rizat D, ADR-0007).

Model luar hanya perlu menulis `predictions.csv` untuk baris yang ada di
`plan.csv`. Label, ambang kuantil, dan metrik tetap dihitung oleh
`cargo run --release -p jeumpa-market --example phase5_scores -- score`.
Skrip ini melakukan bagian yang tidak bisa dilakukan Rust: menjalankan
Kronos (PyTorch) dan mengubah keluarannya menjadi distribusi kelas.

Cara kerja:

1. Baca `plan.csv` (dari `phase5_scores plan`) untuk horizon, timestamp,
   indeks bar, dan ambang q33/q67.
2. Untuk setiap baris, ambil 512 bar terakhir sebagai konteks OHLCV. Baris
   yang konteksnya melewati celah lebih dari 5 menit dilewati.
3. Jalankan Kronos `--paths` kali, satu jalur per panggilan batch. Setiap
   jalur memberi satu close di t+H, jadi satu label kelas. Probabilitas
   kelas = bagian jalur yang jatuh di kelas itu. Ini Monte Carlo atas
   model generatif, bukan keluaran probabilitas langsung dari Kronos.
4. Tulis `predictions.csv` dan `model.json`, lalu hentikan diri setelah
   `--max-seconds` (bisa dijalankan ulang; baris yang sudah ada dilewati).

Contoh:

    /tmp/kv/bin/python train/kronos_compare.py \
        --plan runs/020-kronos-comparison/plan.csv \
        --out runs/020-kronos-comparison/kronos-mini \
        --horizons 5 --rows 300 --paths 8 --max-seconds 240

Butuh `torch`, `pandas`, `numpy`, `einops`, `safetensors`, dan repo
Kronos di `--kronos-repo`. Bobot diunduh dari Hugging Face (MIT).
"""

from __future__ import annotations

import argparse
import json
import math
import os
import sys
import time

MAX_GAP_SECONDS = 300
CONTEXT = 512


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--csv", default="data/btcusd-bitstamp-1min/btcusd_1-min_data.csv")
    parser.add_argument("--plan", default="runs/020-kronos-comparison/plan.csv")
    parser.add_argument("--out", default="runs/020-kronos-comparison/kronos-mini")
    parser.add_argument("--kronos-repo", default="/tmp/Kronos")
    parser.add_argument("--model", default="NeoQuasar/Kronos-mini")
    parser.add_argument("--tokenizer", default="NeoQuasar/Kronos-Tokenizer-2k")
    parser.add_argument("--max-context", type=int, default=CONTEXT)
    parser.add_argument("--horizons", default="5")
    parser.add_argument("--rows", default="300")
    parser.add_argument("--paths", type=int, default=8)
    parser.add_argument("--chunk", type=int, default=32)
    parser.add_argument("--max-seconds", type=float, default=240.0)
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument(
        "--rollout-blocks",
        action="store_true",
        help=(
            "forecast longer horizons in blocks of --max-context minutes and feed each "
            "block back as context; Kronos cannot decode more than max_context steps in "
            "one call because it decodes the last max_context tokens"
        ),
    )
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


def forecast_paths_in_blocks(args, predictor, bars, timestamps, row, horizon: int):
    """Satu baris, `horizon` menit, dipecah menjadi blok `max_context`.

    `KronosPredictor` hanya bisa men-decode `max_context` langkah terakhir,
    jadi horizon di atas `max_context` dijalankan bertahap: ramalan blok
    pertama menjadi konteks blok berikutnya. Ini rollout, bukan satu
    ramalan panjang; batasnya dicatat di `model.json`.
    """
    import numpy as np
    import pandas as pd

    index = row["index"]
    start = index - args.max_context + 1
    window = bars[start : index + 1]
    stamps = [int(value) for value in timestamps[start : index + 1]]
    close_now = float(bars[index, 3])

    frames = []
    stamp_lists = []
    for _ in range(args.paths):
        frames.append(
            pd.DataFrame(
                {
                    "open": window[:, 0],
                    "high": window[:, 1],
                    "low": window[:, 2],
                    "close": window[:, 3],
                    "volume": window[:, 4],
                }
            )
        )
        stamp_lists.append(list(stamps))

    remaining = horizon
    while remaining > 0:
        step = min(args.max_context, remaining)
        df_list = []
        x_list = []
        y_list = []
        for path in range(args.paths):
            future = [stamp_lists[path][-1] + 60 * (j + 1) for j in range(step)]
            df_list.append(frames[path])
            x_list.append(pd.Series(pd.to_datetime(stamp_lists[path], unit="s")))
            y_list.append(pd.Series(pd.to_datetime(future, unit="s")))
        forecasts = predictor.predict_batch(
            df_list=df_list,
            x_timestamp_list=x_list,
            y_timestamp_list=y_list,
            pred_len=step,
            T=1.0,
            top_k=0,
            top_p=0.9,
            sample_count=1,
            verbose=False,
        )
        for path in range(args.paths):
            result = forecasts[path]
            block = pd.DataFrame(
                {
                    "open": result["open"].values,
                    "high": result["high"].values,
                    "low": result["low"].values,
                    "close": result["close"].values,
                    "volume": result["volume"].values,
                }
            )
            frames[path] = pd.concat([frames[path], block], ignore_index=True).iloc[
                -args.max_context :
            ]
            stamp_lists[path] = stamp_lists[path] + [
                stamp_lists[path][-1] + 60 * (j + 1) for j in range(step)
            ]
            stamp_lists[path] = stamp_lists[path][-args.max_context :]
        remaining -= step

    classes = []
    for path in range(args.paths):
        close_future = float(frames[path]["close"].iloc[-1])
        if not math.isfinite(close_future) or close_future <= 0 or close_now <= 0:
            continue
        classes.append(classify(math.log(close_future / close_now), row["low"], row["high"]))
    return classes


def classify(change: float, low: float, high: float) -> int:
    if change < low:
        return 0
    if change > high:
        return 2
    return 1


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

    sys.path.insert(0, args.kronos_repo)
    import numpy as np
    import pandas as pd
    import torch
    from model import Kronos, KronosPredictor, KronosTokenizer

    torch.manual_seed(args.seed)
    np.random.seed(args.seed)
    torch.set_num_threads(max(1, (os.cpu_count() or 2)))

    started = time.time()
    timestamps, bars = load_bars(args.csv)
    plan = read_plan(args.plan, horizons, per_horizon_rows)

    tokenizer = KronosTokenizer.from_pretrained(args.tokenizer)
    model = Kronos.from_pretrained(args.model)
    predictor = KronosPredictor(model, tokenizer, device="cpu", max_context=args.max_context)
    parameters = sum(p.numel() for p in model.parameters())
    if not args.rollout_blocks:
        too_long = [value for value in horizons if value > args.max_context]
        if too_long:
            print(
                "horizon %s is longer than max_context %d; Kronos decodes only the "
                "last max_context tokens, so pass --rollout-blocks"
                % (too_long, args.max_context),
                file=sys.stderr,
            )
            return 2

    os.makedirs(args.out, exist_ok=True)
    pred_path = os.path.join(args.out, "predictions.csv")
    done = existing(args.out)
    new_file = not os.path.exists(pred_path)
    handle = open(pred_path, "a", encoding="utf-8")
    if new_file:
        handle.write("horizon_minutes,timestamp_unix,p_down,p_flat,p_up\n")
        handle.flush()

    stats = {
        "skipped_short_context": 0,
        "skipped_gap": 0,
        "scored": 0,
        "already_done": 0,
    }
    stop = False
    for horizon in horizons:
        if stop:
            break
        positions = [i for i in range(len(timestamps) - 1)]
        series = []
        for row in plan[horizon]:
            index = row["index"]
            if (horizon, row["timestamp"]) in done:
                stats["already_done"] += 1
                continue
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
            future = timestamps[index + 1 : index + horizon + 1]
            if len(future) != horizon:
                stats["skipped_short_context"] += 1
                continue
            series.append((row, start, index, future))

        del positions
        for offset in range(0, len(series), args.chunk):
            if time.time() - started > args.max_seconds:
                stop = True
                break
            chunk = series[offset : offset + args.chunk]
            if args.rollout_blocks and horizon > args.max_context:
                for row, _start, _index, _future in chunk:
                    classes = forecast_paths_in_blocks(
                        args, predictor, bars, timestamps, row, horizon
                    )
                    if not classes:
                        continue
                    counts = [classes.count(0), classes.count(1), classes.count(2)]
                    total = float(len(classes))
                    handle.write(
                        "%d,%d,%.6f,%.6f,%.6f\n"
                        % (
                            horizon,
                            row["timestamp"],
                            counts[0] / total,
                            counts[1] / total,
                            counts[2] / total,
                        )
                    )
                    stats["scored"] += 1
                handle.flush()
                print(
                    "horizon %d: %d/%d rows, %.0fs"
                    % (
                        horizon,
                        min(offset + args.chunk, len(series)),
                        len(series),
                        time.time() - started,
                    ),
                    flush=True,
                )
                continue
            frames = []
            x_stamps = []
            y_stamps = []
            for row, start, index, future in chunk:
                window = bars[start : index + 1]
                frame = pd.DataFrame(
                    {
                        "open": window[:, 0],
                        "high": window[:, 1],
                        "low": window[:, 2],
                        "close": window[:, 3],
                        "volume": window[:, 4],
                    }
                )
                frames.append(frame)
                x_stamps.append(
                    pd.Series(pd.to_datetime(timestamps[start : index + 1], unit="s"))
                )
                y_stamps.append(pd.Series(pd.to_datetime(future, unit="s")))

            # `--paths` salinan baris yang sama dalam satu batch: setiap baris
            # disampel sendiri oleh Kronos, jadi keluarannya jalur berbeda.
            df_list = []
            x_list = []
            y_list = []
            for path in range(args.paths):
                del path
                df_list.extend(frames)
                x_list.extend(x_stamps)
                y_list.extend(y_stamps)
            forecasts = predictor.predict_batch(
                df_list=df_list,
                x_timestamp_list=x_list,
                y_timestamp_list=y_list,
                pred_len=horizon,
                T=1.0,
                top_k=0,
                top_p=0.9,
                sample_count=1,
                verbose=False,
            )
            for position, (row, start, index, future) in enumerate(chunk):
                close_now = bars[index, 3]
                classes = []
                for path in range(args.paths):
                    result = forecasts[path * len(chunk) + position]
                    close_future = float(result["close"].iloc[-1])
                    if not math.isfinite(close_future) or close_future <= 0 or close_now <= 0:
                        continue
                    change = math.log(close_future / close_now)
                    classes.append(classify(change, row["low"], row["high"]))
                if not classes:
                    continue
                counts = [classes.count(0), classes.count(1), classes.count(2)]
                total = float(len(classes))
                handle.write(
                    "%d,%d,%.6f,%.6f,%.6f\n"
                    % (horizon, row["timestamp"], counts[0] / total, counts[1] / total, counts[2] / total)
                )
                stats["scored"] += 1
            handle.flush()
            print(
                "horizon %d: %d/%d rows, %.0fs"
                % (horizon, min(offset + args.chunk, len(series)), len(series), time.time() - started),
                flush=True,
            )

    handle.close()

    metadata = {
        "name": args.model,
        "version": "Kronos-1.0 (NeoQuasar)",
        "license": "MIT",
        "source": "https://github.com/shiyu-coder/Kronos",
        "tokenizer": args.tokenizer,
        "parameters": parameters,
        "context_bars": args.max_context,
        "paths_per_row": args.paths,
        "seed": args.seed,
        "method": "Monte Carlo: each of the %d single-path forecasts is turned into one class label at t+H; class probability = share of paths in that class" % args.paths,
        "rollout": (
            "blocks of %d minutes: each block is conditioned on the previous forecast, because one call decodes at most max_context steps" % args.max_context
            if args.rollout_blocks
            else "single call"
        ),
        "notes": [
            "Kronos returns a point forecast, not a probability distribution; the distribution here comes from repeated sampling at T=1.0, top_p=0.9",
            "CPU only, no GPU; pred_len equals the horizon",
            "runtime library: torch %s, pandas %s" % (torch.__version__, pd.__version__),
        ],
        "command": " ".join(["python3", "train/kronos_compare.py"] + sys.argv[1:]),
    }
    with open(os.path.join(args.out, "model.json"), "w", encoding="utf-8") as out:
        json.dump(metadata, out, indent=2)
        out.write("\n")

    print(json.dumps({**stats, "seconds": round(time.time() - started, 1)}))
    if stop:
        print("time budget reached; run again to continue")
        return 0
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
