#!/usr/bin/env bash
# Jalur keputusan tanpa jaringan (Gate 6).
#
# Menjalankan CLI `decide` di dalam ruang nama jaringan kosong (`unshare -rn`).
# Bila perintah tetap keluar 0 dan keluarannya lolos skema, jalur keputusan
# tidak butuh jaringan. Bukti ditulis ke runs/022-decision-offline/.
set -euo pipefail

OUT="${OUT:-runs/022-decision-offline}"
cd "$(dirname "$0")/.."

cargo build --release -p jeumpa-serve >/dev/null
BIN="./target/release/jeumpa-serve"
LINE="$(printf '{"features":[%s]}' "$(sed -n 2p data/wdbc/wdbc.csv | cut -d, -f2-)")"
mkdir -p "$OUT"

ISOLATION="none"
STATUS="not_measured"
CODE=""
HASH=""
if command -v unshare >/dev/null 2>&1 && unshare -rn true 2>/dev/null; then
  ISOLATION="unshare -rn (network namespace with no interfaces)"
  set +e
  unshare -rn "$BIN" decide --bundle runs/002-wdbc-baseline --json "$LINE" \
    >"$OUT/decide-output.json" 2>"$OUT/decide-stderr.txt"
  CODE=$?
  set -e
  if [ "$CODE" -eq 0 ]; then
    STATUS="passed"
  else
    STATUS="failed"
  fi
  HASH="$(sha256sum "$OUT/decide-output.json" | cut -d' ' -f1)"
fi

HOST_CPU="$(grep -m1 'vendor_id' /proc/cpuinfo | cut -d: -f2- | xargs || true)"
CORES="$(nproc)"
MEM_KB="$(grep -m1 'MemTotal' /proc/meminfo | tr -s ' ' | cut -d' ' -f2)"

cat >"$OUT/metrics.json" <<JSON
{
  "session": "022-decision-offline",
  "date": "2026-12-12",
  "command": "./scripts/decision-offline.sh",
  "bundle": {"path": "runs/002-wdbc-baseline", "row": "data/wdbc/wdbc.csv line 2"},
  "host": {"cpu_vendor": "$HOST_CPU", "cores": $CORES, "mem_total_kb": $MEM_KB},
  "method": {
    "isolation": "$ISOLATION",
    "what_runs": "jeumpa-serve decide --bundle runs/002-wdbc-baseline --json <one row> with no network interface",
    "output": "runs/022-decision-offline/decide-output.json, checked against schemas/decision.schema.json by the CLI before printing"
  },
  "results": {
    "decide_without_network": "$STATUS",
    "exit_code": ${CODE:-null},
    "output_sha256": "${HASH:-null}"
  },
  "limits": [
    "one bundle and one row; the isolation run proves the CLI path needs no network, not that every future path will",
    "the HTTP route was not run inside the namespace, because loopback is down there; /decision is tested in crates/jeumpa-serve/tests/http.rs"
  ]
}
JSON

echo "status: $STATUS (exit ${CODE:-?}), isolation: $ISOLATION"
echo "bukti: $OUT/metrics.json"
