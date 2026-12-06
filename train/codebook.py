#!/usr/bin/env python3
"""Pipeline codebook residual k-means untuk NCM tahap B (ADR-0006).

Melatih codebook residual-VQ 3 level x 16 entri pada **train split saja**,
menyimpannya sebagai artefak `codebook.json`, lalu mengukur kualitas
rekonstruksinya pada split yang tidak dipakai melatih codebook (validation,
probability-calibration, conformal-calibration, final test) dan pada train
split sebagai pembanding overfit.

Algoritmanya sama dengan `jeumpa_ncm::train_codebooks`:
inisialisasi deterministik dari baris train pada posisi `i * n / entries`,
iterasi Lloyd dengan urutan indeks naik, cluster kosong mempertahankan
pusatnya. Aritmetika ditulis dalam `f32` (setiap operasi dibulatkan ke
`f32`) supaya hasilnya bit-identik dengan implementasi Rust; kesamaan itu
diperiksa `crates/jeumpa-ncm/examples/codebook_parity.rs` dan dicatat di
`parity.json`.

Selain codebook hasil latihan, skrip yang sama mengukur kontrol berupa
codebook acak ber-seed tetap dengan bentuk yang sama, supaya angka
rekonstruksi punya pembanding dan bukan klaim kosong.

Codebook juga ditulis sebagai `codebook.vq` dalam format kanonik
`jeumpa-residual-codebook` v1 (bit `f32`, bukan angka desimal, plus
checksum FNV-1a 64) dan `train_codes.txt` berisi kode tiap baris train.
Keduanya bisa dimuat `jeumpa_ncm::ResidualVq::from_text`; spesifikasi dan
syarat stabilitasnya ada di `docs/codebook-format.md`.

Hanya stdlib. Jalankan lewat `./scripts/codebook.sh`, atau:

    python3 train/codebook.py --out runs/012-codebook-reconstruction
    python3 train/codebook.py --parity runs/012-codebook-reconstruction/wdbc/seed-1337
"""

from __future__ import annotations

import hashlib
import json
import math
import struct
import sys
from pathlib import Path

LEVELS = 3
ENTRIES = 16
ITERATIONS = 25
SEEDS = tuple(range(1337, 1347))
SPLIT_RATIOS = (0.5, 0.15, 0.15, 0.1, 0.1)
SPLIT_ROLES = (
    "train",
    "validation",
    "probability_calibration",
    "conformal_calibration",
    "test",
)
HOLDOUT_ROLES = SPLIT_ROLES[1:]

WDBC_PATH = Path("data/wdbc/wdbc.csv")
WDBC_SHA256 = "d2b217a64772ce7bedbcc2cc39bbbc5d3ffe728e637cb25971cd945f208f3d1c"
WDBC_FEATURES = 30
CONTROL_SEED = 0x5EED_0A51_0000_0003

# Format kanonik codebook (docs/codebook-format.md). Ditulis juga oleh
# `ResidualVq::to_text` di crates/jeumpa-ncm/src/codec.rs; dua sisi harus
# menghasilkan byte yang sama.
CANONICAL_MAGIC = "jeumpa-residual-codebook"
CANONICAL_VERSION = 1
FNV_OFFSET_BASIS = 0xCBF29CE484222325
FNV_PRIME = 0x100000001B3


def f32(value: float) -> float:
    """Bulatkan ke `f32` seperti operasi Rust pada nilai yang sama."""
    return struct.unpack("<f", struct.pack("<f", value))[0]


def f32_add(left: float, right: float) -> float:
    return f32(left + right)


def f32_sub(left: float, right: float) -> float:
    return f32(left - right)


def f32_mul(left: float, right: float) -> float:
    return f32(left * right)


def f32_div(left: float, right: float) -> float:
    return f32(left / right)


def squared_distance(left: list[float], right: list[float]) -> float:
    """Jumlah kuadrat selisih dalam `f32`, urutan akumulasi seperti Rust."""
    total = 0.0
    for a, b in zip(left, right):
        difference = f32_sub(a, b)
        total = f32_add(total, f32_mul(difference, difference))
    if not math.isfinite(total):
        # Rust menolak jarak yang meluap (VqError::DistanceOverflow); tanpa
        # pemeriksaan ini Python diam-diam memilih indeks 0 dan parity
        # encode tidak lagi sama untuk input ekstrem.
        raise ValueError("squared distance overflowed f32; the Rust tokenizer rejects this input")
    return total


def nearest(centres: list[list[float]], point: list[float]) -> int:
    best = 0
    best_distance = math.inf
    for index, centre in enumerate(centres):
        distance = squared_distance(centre, point)
        if distance < best_distance:
            best = index
            best_distance = distance
    return best


def train_codebooks(
    features: list[list[float]], levels: int, entries: int, iterations: int
) -> list[list[list[float]]]:
    if not features:
        raise SystemExit("codebook: empty training set")
    dim = len(features[0])
    if dim == 0:
        raise SystemExit("codebook: zero dimension")
    if levels == 0 or entries == 0:
        raise SystemExit("codebook: levels and entries must be positive")
    residuals = [row[:] for row in features]
    codebooks: list[list[list[float]]] = []
    for _ in range(levels):
        centres = [
            residuals[entry * len(residuals) // entries][:] for entry in range(entries)
        ]
        for _ in range(iterations):
            sums = [[0.0] * dim for _ in range(entries)]
            counts = [0] * entries
            for row in residuals:
                code = nearest(centres, row)
                counts[code] += 1
                for column in range(dim):
                    sums[code][column] = f32_add(sums[code][column], row[column])
            for code, centre in enumerate(centres):
                if counts[code] > 0:
                    divisor = f32(float(counts[code]))
                    for column in range(dim):
                        centre[column] = f32_div(sums[code][column], divisor)
        for row in residuals:
            code = nearest(centres, row)
            for column in range(dim):
                row[column] = f32_sub(row[column], centres[code][column])
        codebooks.append(centres)
    return codebooks


class SplitMix64:
    """PRNG acak untuk kontrol saja; seed tetap, bukan sumber acak run."""

    def __init__(self, seed: int) -> None:
        self.state = seed & 0xFFFF_FFFF_FFFF_FFFF

    def next_u64(self) -> int:
        self.state = (self.state + 0x9E37_79B9_7F4A_7C15) & 0xFFFF_FFFF_FFFF_FFFF
        value = self.state
        value = ((value ^ (value >> 30)) * 0xBF58_476D_1CE4_E5B9) & 0xFFFF_FFFF_FFFF_FFFF
        value = ((value ^ (value >> 27)) * 0x94D0_49BB_1331_11EB) & 0xFFFF_FFFF_FFFF_FFFF
        return value ^ (value >> 31)

    def next_unit(self) -> float:
        return (self.next_u64() >> 40) / float(1 << 24)


class Rng:
    """xorshift64*, port dari `jeumpa_core::Rng` (pemilik split)."""

    MASK = 0xFFFF_FFFF_FFFF_FFFF

    def __init__(self, seed: int) -> None:
        self.state = seed if seed != 0 else 0x9E37_79B9_7F4A_7C15

    def next_u64(self) -> int:
        x = self.state
        x ^= x >> 12
        x &= self.MASK
        x ^= (x << 25) & self.MASK
        x ^= x >> 27
        self.state = x
        return (x * 0x2545_F491_4F6C_DD1D) & self.MASK

    def shuffle(self, items: list[int]) -> None:
        for index in range(len(items) - 1, 0, -1):
            other = self.next_u64() % (index + 1)
            items[index], items[other] = items[other], items[index]


def round_half_away(value: float) -> int:
    """`f64::round` Rust: setengah dibulatkan menjauhi nol."""
    if value >= 0.0:
        return math.floor(value + 0.5)
    return math.ceil(value - 0.5)


def split_roles(rows: int, ratios: tuple[float, ...], seed: int) -> list[int]:
    """Port `SplitManifest::from_ratios`: satu peran per indeks sampel."""
    order = list(range(rows))
    Rng(seed).shuffle(order)
    sizes = [0] * 5
    cumulative = 0.0
    allocated = 0
    for index, ratio in enumerate(ratios):
        cumulative += ratio
        if index == 4:
            boundary = rows
        else:
            boundary = min(round_half_away(cumulative * rows), rows)
        sizes[index] = max(boundary - allocated, 0)
        allocated = boundary
    assigned = sum(sizes)
    if assigned < rows:
        sizes[0] += rows - assigned
    elif assigned > rows:
        sizes[0] -= assigned - rows
    if any(size == 0 for size in sizes):
        raise SystemExit("codebook: split ratio leaves a role empty")
    roles = [0] * rows
    cursor = 0
    for index, size in enumerate(sizes):
        for _ in range(size):
            roles[order[cursor]] = index
            cursor += 1
    return roles


def read_wdbc() -> tuple[list[list[float]], list[int], str]:
    raw = WDBC_PATH.read_bytes()
    digest = hashlib.sha256(raw).hexdigest()
    if digest != WDBC_SHA256:
        raise SystemExit(
            f"codebook: {WDBC_PATH} sha256 {digest} does not match the pinned {WDBC_SHA256}"
        )
    lines = raw.decode("utf-8").splitlines()
    header = lines[0]
    if len(header.split(",")) != WDBC_FEATURES + 1:
        raise SystemExit("codebook: unexpected WDBC column count")
    features: list[list[float]] = []
    labels: list[int] = []
    for number, line in enumerate(lines[1:], start=2):
        if not line.strip():
            continue
        fields = line.split(",")
        label = {"M": 1, "B": 0}.get(fields[0])
        if label is None:
            raise SystemExit(f"codebook: row {number}: unknown diagnosis {fields[0]!r}")
        row = [f32(float(field)) for field in fields[1:]]
        if len(row) != WDBC_FEATURES:
            raise SystemExit(f"codebook: row {number}: wrong width")
        features.append(row)
        labels.append(label)
    return features, labels, digest


def standardise(
    features: list[list[float]], train: list[int], width: int
) -> tuple[list[list[float]], list[float], list[float]]:
    """z-score f64 dari train split saja, lalu simpan sebagai f32."""
    mean = [0.0] * width
    for index in train:
        for column in range(width):
            mean[column] += features[index][column]
    for column in range(width):
        mean[column] /= len(train)
    variance = [0.0] * width
    for index in train:
        for column in range(width):
            difference = features[index][column] - mean[column]
            variance[column] += difference * difference
    for column in range(width):
        variance[column] /= len(train)
    std = [math.sqrt(value) for value in variance]
    scaled = [
        [f32((value - mean[column]) / max(std[column], 1e-6)) for column, value in enumerate(row)]
        for row in features
    ]
    return scaled, mean, std


def encode(row: list[float], codebooks: list[list[list[float]]]) -> tuple[list[int], list[list[float]]]:
    """Kode per level dan rekonstruksi kumulatif setelah tiap level."""
    residual = row[:]
    codes: list[int] = []
    reconstructions: list[list[float]] = []
    rebuilt = [0.0] * len(row)
    for centres in codebooks:
        code = nearest(centres, residual)
        codes.append(code)
        for column in range(len(row)):
            rebuilt[column] = f32_add(rebuilt[column], centres[code][column])
            residual[column] = f32_sub(residual[column], centres[code][column])
        reconstructions.append(rebuilt[:])
    return codes, reconstructions


def random_codebooks(levels: int, entries: int, dim: int) -> list[list[list[float]]]:
    rng = SplitMix64(CONTROL_SEED)
    return [
        [
            [f32(rng.next_unit() * 2.0 - 1.0) for _ in range(dim)]
            for _ in range(entries)
        ]
        for _ in range(levels)
    ]


def percentile(sorted_values: list[float], fraction: float) -> float:
    rank = max(1, math.ceil(len(sorted_values) * fraction))
    return sorted_values[min(rank, len(sorted_values)) - 1]


def quality(
    rows: list[list[float]], codebooks: list[list[list[float]]]
) -> dict:
    """MSE rekonstruksi kumulatif per level, dihitung f64 atas nilai f32."""
    dim = len(rows[0])
    mean = [sum(row[column] for row in rows) / len(rows) for column in range(dim)]
    total_sum_squares = sum(
        (row[column] - mean[column]) ** 2 for row in rows for column in range(dim)
    )
    levels = []
    for level in range(1, len(codebooks) + 1):
        errors = []
        codes_by_level = [[] for _ in range(level)]
        for row in rows:
            codes, reconstructions = encode(row, codebooks[:level])
            rebuilt = reconstructions[level - 1]
            errors.append(sum((row[column] - rebuilt[column]) ** 2 for column in range(dim)))
            for index, code in enumerate(codes):
                codes_by_level[index].append(code)
        errors.sort()
        sum_squares = sum(errors)
        used = [len(set(codes)) for codes in codes_by_level]
        levels.append(
            {
                "level": level,
                "mse_mean": round(sum_squares / len(rows), 6),
                "mse_median": round(percentile(errors, 0.5), 6),
                "mse_p95": round(percentile(errors, 0.95), 6),
                "mse_max": round(errors[-1], 6),
                "rmse_per_component": round(math.sqrt(sum_squares / len(rows) / dim), 6),
                "variance_explained": round(1.0 - sum_squares / total_sum_squares, 6)
                if total_sum_squares > 0.0
                else None,
                "used_entries_per_level": used,
                "most_used_share_per_level": [
                    round(max(codes.count(code) for code in set(codes)) / len(codes), 6)
                    for codes in codes_by_level
                ],
                "unused_entries": [len(codebooks[index]) - used[index] for index in range(level)],
            }
        )
    return {
        "samples": len(rows),
        "dimension": dim,
        "total_sum_squares": round(total_sum_squares, 6),
        "levels": levels,
    }


def suite(rows: list[list[float]], codebooks: list[list[list[float]]], control: list[list[list[float]]]) -> dict:
    reference = quality(rows, codebooks)
    random = quality(rows, control)
    return {
        "trained": reference,
        "random_control": random,
        "level3_improvement_over_random": round(
            1.0 - reference["levels"][-1]["mse_mean"] / random["levels"][-1]["mse_mean"], 6
        ),
    }


def codebook_payload(codebooks: list[list[list[float]]]) -> bytes:
    """Bit `f32` little-endian, level → entri → dimensi."""
    return b"".join(
        struct.pack("<f", value)
        for level in codebooks
        for entry in level
        for value in entry
    )


def codebook_digest(codebooks: list[list[list[float]]]) -> str:
    return hashlib.sha256(codebook_payload(codebooks)).hexdigest()


def fnv1a64(payload: bytes) -> int:
    """FNV-1a 64, checksum yang tertulis di akhir berkas kanonik."""
    digest = FNV_OFFSET_BASIS
    for byte in payload:
        digest ^= byte
        digest = (digest * FNV_PRIME) & 0xFFFFFFFFFFFFFFFF
    return digest


def canonical_text(codebooks: list[list[list[float]]]) -> str:
    """Teks kanonik format v1; bit `f32`, bukan angka desimal."""
    dim = len(codebooks[0][0])
    lines = [
        f"{CANONICAL_MAGIC} {CANONICAL_VERSION}",
        f"dim {dim}",
        f"levels {len(codebooks)}",
    ]
    for index, level in enumerate(codebooks):
        lines.append(f"level {index} entries {len(level)}")
        for entry in level:
            lines.append(
                " ".join(
                    f"{struct.unpack('<I', struct.pack('<f', value))[0]:08x}"
                    for value in entry
                )
            )
    lines.append(f"checksum {fnv1a64(codebook_payload(codebooks)):016x}")
    return "\n".join(lines) + "\n"


def codes_text(rows: list[list[float]], codebooks: list[list[list[float]]]) -> str:
    """Satu baris kode per baris fitur, urutan yang sama dengan masukan."""
    return "".join(
        " ".join(str(code) for code in encode(row, codebooks)[0]) + "\n" for row in rows
    )


def file_digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def train_seed(seed: int, out_root: Path) -> dict:
    features, labels, csv_digest = read_wdbc()
    width = WDBC_FEATURES
    roles = split_roles(len(features), SPLIT_RATIOS, seed)
    index_by_role = {
        role: [index for index, assigned in enumerate(roles) if assigned == position]
        for position, role in enumerate(SPLIT_ROLES)
    }
    for role in SPLIT_ROLES:
        if not index_by_role[role]:
            raise SystemExit(f"codebook: split {role} is empty at seed {seed}")
    scaled, mean, std = standardise(features, index_by_role["train"], width)
    train_rows = [scaled[index] for index in index_by_role["train"]]

    codebooks = train_codebooks(train_rows, LEVELS, ENTRIES, ITERATIONS)
    control = random_codebooks(LEVELS, ENTRIES, width)
    digest = codebook_digest(codebooks)

    seed_dir = out_root / "wdbc" / f"seed-{seed}"
    seed_dir.mkdir(parents=True, exist_ok=True)
    feature_path = seed_dir / "train_features.txt"
    feature_path.write_text(
        "".join(" ".join(repr(value) for value in row) + "\n" for row in train_rows),
        encoding="utf-8",
    )

    canonical_path = seed_dir / "codebook.vq"
    canonical_path.write_bytes(canonical_text(codebooks).encode("ascii"))
    codes_path = seed_dir / "train_codes.txt"
    codes_path.write_bytes(codes_text(train_rows, codebooks).encode("ascii"))

    artifact_path = seed_dir / "codebook.json"
    artifact = {
        "format": "jeumpa-residual-codebook",
        "format_version": 1,
        "created": "2026-12-06",
        "task": "wdbc-binary",
        "dataset": {
            "name": "breast-cancer-wisconsin-diagnostic",
            "source": "UCI ML Repository dataset 17",
            "csv": str(WDBC_PATH),
            "csv_sha256": csv_digest,
            "license": "CC BY 4.0",
            "samples": len(features),
            "features": width,
            "classes": 2,
            "label_definition": "M=1 (malignant), B=0 (benign)",
        },
        "split": {
            "seed": seed,
            "ratios": list(SPLIT_RATIOS),
            "roles": list(SPLIT_ROLES),
            "counts": {role: len(index_by_role[role]) for role in SPLIT_ROLES},
            "train_indices": index_by_role["train"],
        },
        "preprocessing": {
            "type": "z-score",
            "fit_split": "train",
            "mean": [round(value, 12) for value in mean],
            "std": [round(value, 12) for value in std],
        },
        "config": {
            "levels": LEVELS,
            "entries": ENTRIES,
            "iterations": ITERATIONS,
            "initialisation": "centre i is training row at index i * n / entries; no RNG",
            "algorithm": "residual k-means (Lloyd), empty clusters keep their previous centre",
            "arithmetic": "f32 with the same operation order as jeumpa_ncm::train_codebooks",
        },
        "codebook_sha256": digest,
        "parameters": sum(len(level) * len(level[0]) for level in codebooks),
        "canonical": {
            "format": CANONICAL_MAGIC,
            "format_version": CANONICAL_VERSION,
            "file": canonical_path.name,
            "file_sha256": file_digest(canonical_path),
            "checksum_fnv1a64": f"{fnv1a64(codebook_payload(codebooks)):016x}",
            "value_encoding": "IEEE-754 f32 bits as 8 lowercase hex digits",
            "codes_file": codes_path.name,
            "codes_sha256": file_digest(codes_path),
        },
        "codebooks": codebooks,
    }
    artifact_path.write_text(json.dumps(artifact, indent=2) + "\n", encoding="utf-8")

    splits = {
        role: suite(
            [scaled[index] for index in index_by_role[role]],
            codebooks,
            control,
        )
        for role in SPLIT_ROLES
    }

    metrics = {
        "session": out_root.name,
        "stage": "ADR-0006 tahap B, codebook residual k-means",
        "date": "2026-12-06",
        "task": "wdbc-binary",
        "seed": seed,
        "dataset_csv_sha256": csv_digest,
        "codebook_sha256": digest,
        "codebook_file_sha256": file_digest(artifact_path),
        "canonical_file_sha256": artifact["canonical"]["file_sha256"],
        "canonical_checksum_fnv1a64": artifact["canonical"]["checksum_fnv1a64"],
        "train_codes_sha256": artifact["canonical"]["codes_sha256"],
        "parameters": artifact["parameters"],
        "config": artifact["config"],
        "split_counts": artifact["split"]["counts"],
        "metric_definition": (
            "MSE is the sum of squared differences across the 30 dimensions for one row, "
            "averaged over rows; computed in f64 over the f32 values the pipeline produced. "
            "variance_explained is 1 - SSE/SST about the split's own mean vector."
        ),
        "splits": splits,
        "limits": [
            "One dataset: WDBC (UCI 17), 569 rows; test split is 57 rows.",
            "Codebooks are trained on the train split only; held-out splits are never used for fitting.",
            "The random control is a shape-matched codebook drawn from SplitMix64, not a tuned VQ baseline.",
            "Reconstruction error says nothing about class separability; it is a tokenizer property, not a model metric.",
        ],
    }
    (seed_dir / "metrics.json").write_text(json.dumps(metrics, indent=2) + "\n", encoding="utf-8")
    return {
        "seed": seed,
        "codebook_sha256": digest,
        "codebook_file_sha256": metrics["codebook_file_sha256"],
        "canonical_file_sha256": metrics["canonical_file_sha256"],
        "canonical_checksum_fnv1a64": metrics["canonical_checksum_fnv1a64"],
        "train_codes_sha256": metrics["train_codes_sha256"],
        "split_counts": metrics["split_counts"],
        "splits": splits,
    }


def summarise(runs: list[dict], out_root: Path) -> dict:
    def values(role: str, path: str) -> list[float]:
        return [run["splits"][role]["trained"]["levels"][-1][path] for run in runs]

    def stat(series: list[float]) -> dict:
        mean = sum(series) / len(series)
        variance = sum((value - mean) ** 2 for value in series) / len(series)
        return {
            "mean": round(mean, 6),
            "min": round(min(series), 6),
            "max": round(max(series), 6),
            "sd": round(math.sqrt(variance), 6),
            "values": [round(value, 6) for value in series],
        }

    levels = {}
    for level in range(1, LEVELS + 1):
        levels[str(level)] = {
            role: {
                "trained_mse_mean": stat(
                    [run["splits"][role]["trained"]["levels"][level - 1]["mse_mean"] for run in runs]
                ),
                "random_mse_mean": stat(
                    [run["splits"][role]["random_control"]["levels"][level - 1]["mse_mean"] for run in runs]
                ),
                "trained_variance_explained": stat(
                    [
                        run["splits"][role]["trained"]["levels"][level - 1]["variance_explained"]
                        for run in runs
                    ]
                ),
            }
            for role in SPLIT_ROLES
        }

    summary = {
        "session": out_root.name,
        "stage": "ADR-0006 tahap B, codebook residual k-means (10 seed)",
        "date": "2026-12-06",
        "seeds": [run["seed"] for run in runs],
        "config": {"levels": LEVELS, "entries": ENTRIES, "iterations": ITERATIONS},
        "serialization": {
            "format": f"{CANONICAL_MAGIC} {CANONICAL_VERSION}",
            "files_per_seed": [
                "codebook.vq",
                "train_codes.txt",
                "serialization.json",
                "parity.json",
            ],
            "checksum": (
                "FNV-1a 64 over the same little-endian f32 payload as codebook_sha256; "
                "values are stored as f32 bits so loading is exact"
            ),
        },
        "split_counts": runs[0]["split_counts"],
        "levels": levels,
        "level3": {
            role: {
                "trained_mse_mean": stat(
                    [run["splits"][role]["trained"]["levels"][-1]["mse_mean"] for run in runs]
                ),
                "random_mse_mean": stat(
                    [run["splits"][role]["random_control"]["levels"][-1]["mse_mean"] for run in runs]
                ),
                "improvement_over_random": stat(
                    [run["splits"][role]["level3_improvement_over_random"] for run in runs]
                ),
            }
            for role in SPLIT_ROLES
        },
        "control_seed": hex(CONTROL_SEED),
        "limits": [
            "10 seeds change the split and therefore the training rows; they are not 10 independent datasets.",
            "The random control is shape-matched and seeded, not an optimised VQ baseline.",
            "No claim is made about downstream accuracy; the stage B predictor result stays negative.",
        ],
    }
    (out_root / "summary.json").write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
    return summary


def write_parity(seed_dir: Path) -> int:
    artifact = json.loads((seed_dir / "codebook.json").read_text(encoding="utf-8"))
    rust_path = seed_dir / "rust_codebook.json"
    serialization_path = seed_dir / "serialization.json"
    for missing in (rust_path, serialization_path):
        if not missing.exists():
            print(f"parity: {missing} is missing; run scripts/codebook.sh first", file=sys.stderr)
            return 2
    rust = json.loads(rust_path.read_text(encoding="utf-8"))
    serialization = json.loads(serialization_path.read_text(encoding="utf-8"))
    canonical = artifact["canonical"]

    matched = (
        rust["codebook_sha256"] == artifact["codebook_sha256"]
        and rust["levels"] == artifact["config"]["levels"]
        and rust["entries"] == artifact["config"]["entries"]
        and rust["iterations"] == artifact["config"]["iterations"]
        and rust["dim"] == len(artifact["codebooks"][0][0])
    )
    reload_matched = (
        serialization["text_identical"]
        and serialization["codes_identical"]
        and serialization["file_sha256"] == canonical["file_sha256"]
        and serialization["reloaded_codebook_sha256"] == canonical["file_sha256"]
        and serialization["reloaded_codes_sha256"] == canonical["codes_sha256"]
        and serialization["checksum_fnv1a64"] == canonical["checksum_fnv1a64"]
        and serialization["rows"] == len(artifact["split"]["train_indices"])
        and serialization["dim"] == len(artifact["codebooks"][0][0])
        and serialization["levels"] == artifact["config"]["levels"]
        and serialization["entries"] == artifact["config"]["entries"]
    )
    payload = {
        "python_codebook_sha256": artifact["codebook_sha256"],
        "rust_codebook_sha256": rust["codebook_sha256"],
        "rows": rust["rows"],
        "dim": rust["dim"],
        "levels": rust["levels"],
        "entries": rust["entries"],
        "iterations": rust["iterations"],
        "identical": matched,
        "serialization": {
            "format": f"{CANONICAL_MAGIC} {CANONICAL_VERSION}",
            "file_sha256": serialization["file_sha256"],
            "reloaded_codebook_sha256": serialization["reloaded_codebook_sha256"],
            "reloaded_codes_sha256": serialization["reloaded_codes_sha256"],
            "checksum_fnv1a64": serialization["checksum_fnv1a64"],
            "text_identical": serialization["text_identical"],
            "codes_identical": serialization["codes_identical"],
            "identical": reload_matched,
            "note": (
                "The Rust example loads codebook.vq with ResidualVq::from_text, writes it back "
                "with to_text, and re-encodes train_features.txt. Both hashes here are Rust's "
                "output; this block checks them against the files the Python pipeline wrote."
            ),
        },
        "note": (
            "Both digests are SHA-256 over the concatenated little-endian f32 bytes of the "
            "codebook, level by level, entry by entry. The Rust side trains "
            "jeumpa_ncm::train_codebooks on train_features.txt, the rows the Python pipeline used."
        ),
    }
    (seed_dir / "parity.json").write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")
    if not matched:
        print("parity: Python and Rust codebooks differ", file=sys.stderr)
        return 1
    if not reload_matched:
        print("parity: reloaded codebook or codes differ", file=sys.stderr)
        return 1
    print(f"parity: identical codebook {artifact['codebook_sha256'][:16]}...")
    print(
        "parity: codebook.vq reload reproduces the same file and the same "
        f"{serialization['rows']} x {serialization['levels']} codes"
    )
    return 0


def main() -> int:
    args = sys.argv[1:]
    if args and args[0] == "--parity":
        if len(args) != 2:
            print("usage: codebook.py --parity <seed dir>", file=sys.stderr)
            return 2
        return write_parity(Path(args[1]))

    out_root = Path("runs/012-codebook-reconstruction")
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

    out_root.mkdir(parents=True, exist_ok=True)
    runs = []
    for seed in seeds:
        run = train_seed(seed, out_root)
        runs.append(run)
        level3 = run["splits"]["test"]["trained"]["levels"][-1]
        control = run["splits"]["test"]["random_control"]["levels"][-1]
        print(
            f"seed {seed}: train={run['split_counts']['train']} test={run['split_counts']['test']} "
            f"test mse={level3['mse_mean']:.4f} random={control['mse_mean']:.4f} "
            f"R2={level3['variance_explained']:.4f}"
        )
    summary = summarise(runs, out_root)
    test = summary["level3"]["test"]
    print(
        f"summary: test mse {test['trained_mse_mean']['mean']:.4f} "
        f"(sd {test['trained_mse_mean']['sd']:.4f}) vs random "
        f"{test['random_mse_mean']['mean']:.4f}; "
        f"R2 {summary['levels']['3']['test']['trained_variance_explained']['mean']:.4f}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
