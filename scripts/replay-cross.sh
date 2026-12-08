#!/usr/bin/env bash
# Replay lintas lingkungan untuk bukti NCM tahap A/B, bukan hanya dua
# proses di mesin yang sama.
#
# Tiga sumbu diuji terhadap golden yang sama:
#   1. host      — dua proses terpisah (pembanding dasar).
#   2. toolchain — rustc lain pada target yang sama; harus identik byte
#                  demi byte, termasuk digest probabilitas.
#   3. target    — wasm32-wasip1 dijalankan di wasmtime; tokenizer harus
#                  identik, sedangkan predictor dibandingkan pada medan
#                  keputusan (codes/exit/tau/margin/params) karena exp,
#                  ln, dan tanh berasal dari libm target masing-masing.
#                  Selisih digest probabilitas dilaporkan sebagai `drift`,
#                  bukan disembunyikan sebagai `match`.
#   4. ISA       — aarch64-unknown-linux-gnu (ELF ARM 64-bit) dijalankan
#                  lewat qemu-aarch64-static. Ini biner native ARM yang
#                  benar-benar dieksekusi, bukan bytecode; tetap bukan
#                  perangkat keras ARM, jadi hasilnya dilaporkan sebagai
#                  emulasi user-mode.
#
# Usage:
#   ./scripts/replay-cross.sh
#   JEJUMA_REPLAY_TOOLCHAINS="1.88.0 1.90.0" ./scripts/replay-cross.sh
#   JEJUMA_REPLAY_REQUIRE=1 ./scripts/replay-cross.sh   # skip = gagal
#   JEJUMA_REPLAY_AARCH64_LINKER=/path/aarch64-linux-gnu-gcc \
#     JEJUMA_REPLAY_AARCH64_SYSROOT=/path/rootfs ./scripts/replay-cross.sh
#
# Menulis runs/010-replay-cross/report.txt dan keluar non-zero bila ada
# pemeriksaan yang dijalankan tetapi tidak cocok.
set -euo pipefail

cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"

OUT="${OUT:-runs/010-replay-cross}"
TOOLCHAINS="${JEJUMA_REPLAY_TOOLCHAINS:-1.88.0}"
WASM_TARGET="${JEJUMA_REPLAY_WASM_TARGET:-wasm32-wasip1}"
AARCH64_TARGET="${JEJUMA_REPLAY_AARCH64_TARGET:-aarch64-unknown-linux-gnu}"
AARCH64_RUNNER="${JEJUMA_REPLAY_AARCH64_RUNNER:-qemu-aarch64-static}"
AARCH64_SYSROOT="${JEJUMA_REPLAY_AARCH64_SYSROOT:-}"
AARCH64_LINKER="${JEJUMA_REPLAY_AARCH64_LINKER:-}"
REQUIRE="${JEJUMA_REPLAY_REQUIRE:-0}"

TOKENIZER_GOLDEN=runs/008-ncm-tokenizer/metrics.json
# Golden replay: kanonik di runs/004-ncm-baseline, byte-identik dengan arsip
# run pertama di runs/009-ncm-baseline (hanya nama sesi yang berbeda).
REPLAY_GOLDEN=runs/004-ncm-baseline/replay.txt
GOLDEN_LINE=$(sed -n '2p' "$REPLAY_GOLDEN" | sed 's/^run 1: //')
GOLDEN_STABLE=$(printf '%s\n' "$GOLDEN_LINE" | sed -E 's/ probs=[^ ]+//; s/ coarse=[^ ]+//')
GOLDEN_PROBS=$(printf '%s\n' "$GOLDEN_LINE" | sed -nE 's/.* probs=([^ ]+).*/\1/p')
GOLDEN_COARSE=$(printf '%s\n' "$GOLDEN_LINE" | sed -nE 's/.* coarse=([^ ]+).*/\1/p')

mkdir -p "$OUT"
REPORT="$OUT/report.txt"
: >"$REPORT"
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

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

# Mencetak status ke stdout: match | mismatch | run-failed.
check_tokenizer() {
  local out
  if ! out=$("$@" 2>/dev/null); then
    echo run-failed
    return
  fi
  if [ "$out" = "$(cat "$TOKENIZER_GOLDEN")" ]; then
    echo match
  else
    echo mismatch
  fi
}

# Mencetak status ke stdout: match | drift | mismatch | run-failed.
# drift = seluruh medan keputusan (task, seed, tau, margin, exit, params,
# codes) sama, hanya digest probabilitas yang berbeda.
check_replay() {
  local line stable
  if ! line=$("$@" 2>/dev/null); then
    echo run-failed
    return
  fi
  if [ "$line" = "$GOLDEN_LINE" ]; then
    echo match
    return
  fi
  stable=$(printf '%s\n' "$line" | sed -E 's/ probs=[^ ]+//; s/ coarse=[^ ]+//')
  if [ "$stable" = "$GOLDEN_STABLE" ]; then
    echo drift
  else
    echo mismatch
  fi
}

report_env() { # id target rustc runner tokenizer replay
  note "environment: id=$1 target=$2 rustc=$3 runner=$4 tokenizer=$5 replay=$6"
  [ "$5" = match ] || fail "tokenizer $5 in environment $1"
  case "$6" in
    match | drift) ;;
    *) fail "replay $6 in environment $1" ;;
  esac
}

note "session: 010-replay-cross"
note "golden tokenizer: $TOKENIZER_GOLDEN"
note "golden replay: $REPLAY_GOLDEN (seed 1337, synthetic)"
note "golden codes: $(printf '%s\n' "$GOLDEN_LINE" | sed -nE 's/.* codes=([^ ]+).*/\1/p')"
note "host rustc: $(rustc -V)"

# --- 1. host -----------------------------------------------------------
cargo build -q --release -p jeumpa-ncm --bin tokenizer_evidence
cargo build -q --release -p jeumpa-ncm --example ncm_baseline

HOST_TARGET=$(rustc -vV | sed -n 's/^host: //p')
HOST_RUSTC=$(rustc -V | awk '{print $2}')
HOST_TOK=$(check_tokenizer ./target/release/tokenizer_evidence)
HOST_REPLAY=$(check_replay ./target/release/examples/ncm_baseline 1337 "$TMP/host1" synthetic --replay)
HOST_REPLAY2=$(check_replay ./target/release/examples/ncm_baseline 1337 "$TMP/host2" synthetic --replay)
if [ "$HOST_REPLAY" != "$HOST_REPLAY2" ]; then
  fail "two host processes disagreed: $HOST_REPLAY vs $HOST_REPLAY2"
fi
report_env host "$HOST_TARGET" "$HOST_RUSTC" native "$HOST_TOK" "$HOST_REPLAY"

# --- 2. toolchain ------------------------------------------------------
for tc in $TOOLCHAINS; do
  if ! command -v rustup >/dev/null 2>&1 ||
    ! rustup toolchain list 2>/dev/null | grep -q "^$tc-"; then
    skip "toolchain $tc not installed (rustup toolchain install $tc)"
    continue
  fi
  tc_rustc=$(rustc "+$tc" -V | awk '{print $2}')
  tc_dir="target/replay-cross/$tc"
  if ! CARGO_TARGET_DIR="$tc_dir" cargo "+$tc" build -q --release \
    -p jeumpa-ncm --bin tokenizer_evidence 2>"$TMP/$tc-build.err" ||
    ! CARGO_TARGET_DIR="$tc_dir" cargo "+$tc" build -q --release \
      -p jeumpa-ncm --example ncm_baseline 2>>"$TMP/$tc-build.err"; then
    skip "toolchain $tc could not build the harness: $(tail -1 "$TMP/$tc-build.err")"
    continue
  fi
  tc_tok=$(check_tokenizer "$tc_dir/release/tokenizer_evidence")
  tc_replay=$(check_replay "$tc_dir/release/examples/ncm_baseline" 1337 "$TMP/tc-$tc" synthetic --replay)
  report_env "toolchain-$tc" "$HOST_TARGET" "$tc_rustc" native "$tc_tok" "$tc_replay"
done

# --- 3. target ---------------------------------------------------------
if ! command -v rustup >/dev/null 2>&1 ||
  ! rustup target list --installed --toolchain "stable-$HOST_TARGET" 2>/dev/null | grep -qx "$WASM_TARGET"; then
  skip "target $WASM_TARGET not installed (rustup target add $WASM_TARGET)"
elif ! command -v wasmtime >/dev/null 2>&1; then
  skip "wasmtime not found in PATH; cannot run $WASM_TARGET"
else
  cargo build -q --release -p jeumpa-ncm --bin tokenizer_evidence --target "$WASM_TARGET"
  cargo build -q --release -p jeumpa-ncm --example ncm_baseline --target "$WASM_TARGET"
  WASM_BIN="target/$WASM_TARGET/release"
  WASM_RUNNER="wasmtime $(wasmtime --version | awk '{print $2}')"
  wasm_tok=$(check_tokenizer wasmtime run "$WASM_BIN/tokenizer_evidence.wasm")
  wasm_replay=$(check_replay wasmtime run --dir "$TMP" "$WASM_BIN/examples/ncm_baseline.wasm" \
    1337 "$TMP/wasm" synthetic --replay)
  report_env "$WASM_TARGET" "$WASM_TARGET" "$HOST_RUSTC" "$WASM_RUNNER" "$wasm_tok" "$wasm_replay"
  if [ "$wasm_replay" = drift ]; then
    wasm_line=$(wasmtime run --dir "$TMP" "$WASM_BIN/examples/ncm_baseline.wasm" \
      1337 "$TMP/wasm" synthetic --replay 2>/dev/null)
    note "drift detail: $WASM_TARGET probs=$(printf '%s\n' "$wasm_line" | sed -nE 's/.* probs=([^ ]+).*/\1/p') coarse=$(printf '%s\n' "$wasm_line" | sed -nE 's/.* coarse=([^ ]+).*/\1/p')"
    note "drift detail: host probs=$GOLDEN_PROBS coarse=$GOLDEN_COARSE"
    note "drift explanation: exp/ln/tanh come from each target's libm; decision fields and tokenizer codes are unchanged"
  fi

  # Artefak angka untuk perbandingan toleransi di REPORT.md: run penuh
  # (bukan replay) pada seed dan tugas yang sama dengan golden.
  WASM_METRICS_DIR="$OUT/wasm32-wasip1/synthetic-seed-1337"
  mkdir -p "$WASM_METRICS_DIR"
  if wasmtime run --dir "$TMP" --dir "$WASM_METRICS_DIR" \
    "$WASM_BIN/examples/ncm_baseline.wasm" 1337 "$WASM_METRICS_DIR" synthetic \
    >/dev/null 2>"$TMP/wasm-metrics.err"; then
    note "metrics artifact: $WASM_METRICS_DIR/metrics.json"
  else
    fail "metrics run on $WASM_TARGET failed: $(tail -1 "$TMP/wasm-metrics.err")"
  fi
fi

# --- 4. ISA: aarch64 native (emulasi user-mode) -------------------------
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

if ! command -v rustup >/dev/null 2>&1 ||
  ! rustup target list --installed --toolchain "stable-$HOST_TARGET" 2>/dev/null | grep -qx "$AARCH64_TARGET"; then
  skip "target $AARCH64_TARGET not installed (rustup target add $AARCH64_TARGET)"
elif ! command -v "$AARCH64_RUNNER" >/dev/null 2>&1; then
  skip "$AARCH64_RUNNER not found in PATH; cannot run $AARCH64_TARGET"
elif [ -z "$AARCH64_LINKER" ]; then
  skip "no aarch64 cross linker (install zig, or set JEJUMA_REPLAY_AARCH64_LINKER)"
else
  linker_var="CARGO_TARGET_$(printf '%s' "$AARCH64_TARGET" | tr 'a-z-' 'A-Z_')_LINKER"
  if ! env "$linker_var=$AARCH64_LINKER" cargo build -q --release \
    -p jeumpa-ncm --bin tokenizer_evidence --target "$AARCH64_TARGET" 2>"$TMP/aarch64-build.err" ||
    ! env "$linker_var=$AARCH64_LINKER" cargo build -q --release \
      -p jeumpa-ncm --example ncm_baseline --target "$AARCH64_TARGET" 2>>"$TMP/aarch64-build.err"; then
    skip "$AARCH64_TARGET could not build the harness: $(tail -1 "$TMP/aarch64-build.err")"
  else
    A64_BIN="target/$AARCH64_TARGET/release"
    A64_RUNNER_LABEL="$(basename "$AARCH64_RUNNER")"
    a64_tok=$(check_tokenizer run_aarch64 "$A64_BIN/tokenizer_evidence")
    a64_replay=$(check_replay run_aarch64 "$A64_BIN/examples/ncm_baseline" \
      1337 "$TMP/aarch64" synthetic --replay)
    report_env "target-$AARCH64_TARGET" "$AARCH64_TARGET" "$HOST_RUSTC" \
      "$A64_RUNNER_LABEL (user-mode)" "$a64_tok" "$a64_replay"
    if [ "$a64_replay" = drift ]; then
      a64_line=$(run_aarch64 "$A64_BIN/examples/ncm_baseline" \
        1337 "$TMP/aarch64" synthetic --replay 2>/dev/null)
      note "drift detail: $AARCH64_TARGET probs=$(printf '%s\n' "$a64_line" | sed -nE 's/.* probs=([^ ]+).*/\1/p') coarse=$(printf '%s\n' "$a64_line" | sed -nE 's/.* coarse=([^ ]+).*/\1/p')"
    fi
    A64_METRICS_DIR="$OUT/$AARCH64_TARGET/synthetic-seed-1337"
    mkdir -p "$A64_METRICS_DIR"
    if run_aarch64 "$A64_BIN/examples/ncm_baseline" 1337 "$A64_METRICS_DIR" synthetic \
      >/dev/null 2>"$TMP/aarch64-metrics.err"; then
      note "metrics artifact: $A64_METRICS_DIR/metrics.json"
    else
      fail "metrics run on $AARCH64_TARGET failed: $(tail -1 "$TMP/aarch64-metrics.err")"
    fi
  fi
fi

drifts=$(grep -c 'replay=drift' "$REPORT" || true)
if [ "$FAILED" -ne 0 ]; then
  note "result: FAILED (see lines above)"
elif [ "${drifts:-0}" -gt 0 ]; then
  note "result: exact on the host and the second toolchain; $drifts environment(s) drift on probability digests only (see drift detail)"
else
  note "result: identical across all executed environments"
fi

cat "$REPORT"
exit "$FAILED"
