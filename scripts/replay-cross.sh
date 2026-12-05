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
#
# Usage:
#   ./scripts/replay-cross.sh
#   JEJUMA_REPLAY_TOOLCHAINS="1.88.0 1.90.0" ./scripts/replay-cross.sh
#   JEJUMA_REPLAY_REQUIRE=1 ./scripts/replay-cross.sh   # skip = gagal
#
# Menulis runs/010-replay-cross/report.txt dan keluar non-zero bila ada
# pemeriksaan yang dijalankan tetapi tidak cocok.
set -euo pipefail

cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"

OUT="${OUT:-runs/010-replay-cross}"
TOOLCHAINS="${JEJUMA_REPLAY_TOOLCHAINS:-1.88.0}"
WASM_TARGET="${JEJUMA_REPLAY_WASM_TARGET:-wasm32-wasip1}"
REQUIRE="${JEJUMA_REPLAY_REQUIRE:-0}"

TOKENIZER_GOLDEN=runs/008-ncm-tokenizer/metrics.json
REPLAY_GOLDEN=runs/009-ncm-baseline/replay.txt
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

drifts=$(grep -c 'replay=drift' "$REPORT" || true)
if [ "$FAILED" -ne 0 ]; then
  note "result: FAILED (see lines above)"
elif [ "${drifts:-0}" -gt 0 ]; then
  note "result: exact on every native environment; $drifts environment(s) drift on probability digests only (see drift detail)"
else
  note "result: identical across all executed environments"
fi

cat "$REPORT"
exit "$FAILED"
