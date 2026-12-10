#!/usr/bin/env bash
# ADR-0006 tahap B: ukur apakah informasi kelas bertahan setelah tokenisasi.
# Latih softmax regression pada fitur hasil rekonstruksi codebook dan
# bandingkan dengan fitur asli, split yang sama, 10 seed, 1/2/3 level x
# 8/16/32 entri. Bukti ditulis ke runs/017-tokenization-probe/.
#
# Usage:
#   ./scripts/tokenization-probe.sh
#   OUT=/tmp/probe ./scripts/tokenization-probe.sh
set -euo pipefail

cd "$(dirname "$0")/.."

export PATH="$HOME/.cargo/bin:$PATH"

OUT="${OUT:-runs/017-tokenization-probe}"

echo "tokenization-probe: logistic on reconstructed versus original features"
cargo run -q --release -p jeumpa-ncm --example tokenization_probe -- "$OUT"

echo "tokenization-probe: passed"
