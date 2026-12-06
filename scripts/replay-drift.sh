#!/usr/bin/env bash
# Ukur geseran (drift) metrik NCM lintas lingkungan pada 10 seed, bukan
# hanya satu seed seperti `scripts/replay-cross.sh`.
#
# Untuk tiap seed sintetis 1337–1346 dan tiap lingkungan yang tersedia
# (host native, wasm32-wasip1 di wasmtime, aarch64-unknown-linux-gnu di
# qemu-user) skrip menjalankan:
#   1. `ncm_baseline --replay` — satu baris digest untuk medan keputusan;
#   2. `ncm_baseline` penuh — metrics.json.
# `train/ncm_drift.py` lalu membandingkan setiap lingkungan dengan host
# pada seed yang sama: apakah medan keputusan identik, berapa seed yang
# digest probabilitasnya bergeser, dan sebesar apa selisih numeriknya
# (latency dikecualikan karena memang berbeda antar-mesin).
#
# Usage:
#   ./scripts/replay-drift.sh
#   SEEDS="1337 1338" ./scripts/replay-drift.sh
#   JEJUMA_REPLAY_REQUIRE=1 ./scripts/replay-drift.sh   # skip = gagal
set -euo pipefail

cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"

OUT="${OUT:-runs/011-replay-drift}"
SEEDS="${SEEDS:-1337 1338 1339 1340 1341 1342 1343 1344 1345 1346}"
WASM_TARGET="${JEJUMA_REPLAY_WASM_TARGET:-wasm32-wasip1}"
AARCH64_TARGET="${JEJUMA_REPLAY_AARCH64_TARGET:-aarch64-unknown-linux-gnu}"
AARCH64_RUNNER="${JEJUMA_REPLAY_AARCH64_RUNNER:-qemu-aarch64-static}"
AARCH64_SYSROOT="${JEJUMA_REPLAY_AARCH64_SYSROOT:-}"
AARCH64_LINKER="${JEJUMA_REPLAY_AARCH64_LINKER:-}"
REQUIRE="${JEJUMA_REPLAY_REQUIRE:-0}"

OUT_ABS="$PWD/$OUT"
REPORT="$OUT/report.txt"
mkdir -p "$OUT"
: >"$REPORT"

FAILED=0
note() { printf '%s\n' "$*" >>"$REPORT"; }
fail() {
  printf '%s\n' "$*" >>"$REPORT"
  printf '%s\n' "$*" >&2
  FAILED=1
}
skip() {
  if [ "$REQUIRE" = 1 ]; then
    fail "skip(required): $*"
  else
    note "skip: $*"
  fi
}

note "session: 011-replay-drift"
note "task: synthetic-gaussian-blobs-3class"
note "seeds: $SEEDS"
note "comparison: each environment against host on the same seed; latency fields excluded"
note "host rustc: $(rustc -V)"

cargo build -q --release -p jeumpa-ncm --example ncm_baseline

HOST_BIN="$PWD/target/release/examples/ncm_baseline"
run_host() { "$HOST_BIN" "$@"; }

# --- wasm32-wasip1 ------------------------------------------------------
HAVE_WASM=0
HOST_TARGET=$(rustc -vV | sed -n 's/^host: //p')
if ! rustup target list --installed --toolchain "stable-$HOST_TARGET" 2>/dev/null |
  grep -qx "$WASM_TARGET"; then
  skip "target $WASM_TARGET not installed (rustup target add $WASM_TARGET)"
elif ! command -v wasmtime >/dev/null 2>&1; then
  skip "wasmtime not found in PATH; cannot run $WASM_TARGET"
else
  cargo build -q --release -p jeumpa-ncm --example ncm_baseline --target "$WASM_TARGET"
  WASM_BIN="$PWD/target/$WASM_TARGET/release/examples/ncm_baseline.wasm"
  WASM_RUNNER="wasmtime $(wasmtime --version | awk '{print $2}')"
  run_wasm() { wasmtime run --dir "$OUT_ABS" "$WASM_BIN" "$@"; }
  HAVE_WASM=1
  note "environment: id=$WASM_TARGET runner=$WASM_RUNNER"
fi

# --- aarch64-unknown-linux-gnu (native ELF, emulasi user-mode) ----------
HAVE_AARCH64=0
if [ -z "$AARCH64_LINKER" ]; then
  if [ -x scripts/replay-aarch64-linker.sh ] && command -v zig >/dev/null 2>&1; then
    AARCH64_LINKER="$PWD/scripts/replay-aarch64-linker.sh"
  elif command -v aarch64-linux-gnu-gcc >/dev/null 2>&1; then
    AARCH64_LINKER=aarch64-linux-gnu-gcc
  fi
fi
run_aarch64() {
  if [ -n "$AARCH64_SYSROOT" ]; then
    "$AARCH64_RUNNER" -L "$AARCH64_SYSROOT" "$@"
  else
    "$AARCH64_RUNNER" "$@"
  fi
}
if ! rustup target list --installed --toolchain "stable-$HOST_TARGET" 2>/dev/null |
  grep -qx "$AARCH64_TARGET"; then
  skip "target $AARCH64_TARGET not installed (rustup target add $AARCH64_TARGET)"
elif ! command -v "$AARCH64_RUNNER" >/dev/null 2>&1; then
  skip "$AARCH64_RUNNER not found in PATH; cannot run $AARCH64_TARGET"
elif [ -z "$AARCH64_LINKER" ]; then
  skip "no aarch64 cross linker (install zig, or set JEJUMA_REPLAY_AARCH64_LINKER)"
else
  linker_var="CARGO_TARGET_$(printf '%s' "$AARCH64_TARGET" | tr 'a-z-' 'A-Z_')_LINKER"
  if env "$linker_var=$AARCH64_LINKER" cargo build -q --release \
    -p jeumpa-ncm --example ncm_baseline --target "$AARCH64_TARGET" 2>"$OUT/aarch64-build.err"; then
    A64_BIN="$PWD/target/$AARCH64_TARGET/release/examples/ncm_baseline"
    HAVE_AARCH64=1
    note "environment: id=$AARCH64_TARGET runner=$(basename "$AARCH64_RUNNER") (user-mode)"
  else
    skip "$AARCH64_TARGET could not build the harness: $(tail -1 "$OUT/aarch64-build.err")"
  fi
fi

# --- jalankan tiap seed di tiap lingkungan -----------------------------
record() { # env seed line
  local env="$1" seed="$2" line="$3"
  note "replay seed=$seed env=$env $line"
  mkdir -p "$OUT/$env/seed-$seed"
  printf '%s\n' "$line" >"$OUT/$env/seed-$seed/replay.txt"
}

for seed in $SEEDS; do
  echo "== seed $seed =="
  host_dir="$OUT_ABS/host/seed-$seed"
  if ! line=$(run_host "$seed" "$host_dir" synthetic --replay 2>&1); then
    fail "host replay failed for seed $seed: $line"
    continue
  fi
  record host "$seed" "$line"
  run_host "$seed" "$host_dir" synthetic >/dev/null

  if [ "$HAVE_WASM" = 1 ]; then
    if ! line=$(run_wasm "$seed" "$OUT_ABS/$WASM_TARGET/seed-$seed" synthetic --replay 2>&1); then
      fail "wasm replay failed for seed $seed: $line"
    else
      record "$WASM_TARGET" "$seed" "$line"
      run_wasm "$seed" "$OUT_ABS/$WASM_TARGET/seed-$seed" synthetic >/dev/null
    fi
  fi

  if [ "$HAVE_AARCH64" = 1 ]; then
    if ! line=$(run_aarch64 "$A64_BIN" "$seed" "$OUT_ABS/$AARCH64_TARGET/seed-$seed" synthetic --replay 2>&1); then
      fail "aarch64 replay failed for seed $seed: $line"
    else
      record "$AARCH64_TARGET" "$seed" "$line"
      run_aarch64 "$A64_BIN" "$seed" "$OUT_ABS/$AARCH64_TARGET/seed-$seed" synthetic >/dev/null
    fi
  fi
done

# --- ringkas ------------------------------------------------------------
if [ "$FAILED" -ne 0 ]; then
  note "result: FAILED before summarising"
  cat "$REPORT"
  exit 1
fi

{
  echo "== drift summary =="
  python3 train/ncm_drift.py "$OUT"
} | tee -a "$REPORT"

echo "report: $REPORT"
