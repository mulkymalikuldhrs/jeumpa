#!/usr/bin/env bash
# Bukti loop pemilih tindakan di jeumpa-agent.
#
# Alur yang dijalankan di dalam ruang nama jaringan kosong:
#   loop dengan tiga rencana (dua di dalam izin, satu di luar izin)
#   -> audit -> loop lagi dengan daftar rencana yang sama (harus langsung berhenti)
# Hasilnya ditulis ke runs/024-action-loop/.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/runs/024-action-loop"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

mkdir -p "$OUT/diffs"
rm -f "$OUT/metrics.json" "$OUT/audit.jsonl"
rm -f "$OUT/diffs"/*.diff

BIN="$ROOT/target/release/jeumpa-agent"
cargo build --release -p jeumpa-agent --manifest-path "$ROOT/Cargo.toml" >/dev/null

SANDBOX="$WORK/sandbox"
mkdir -p "$SANDBOX/docs"
printf 'alpha\nbeta\n' >"$SANDBOX/docs/notes.md"

cat >"$WORK/p1.json" <<'JSON'
{"operations":[{"op":"write","path":"docs/notes.md","content":"alpha\nbeta and a half\n"}]}
JSON
cat >"$WORK/p2.json" <<'JSON'
{"operations":[{"op":"write","path":"secrets/keys.md","content":"leak\n"}]}
JSON
cat >"$WORK/p3.json" <<'JSON'
{"operations":[{"op":"write","path":"docs/new.md","content":"new file\n"}]}
JSON

export BIN SANDBOX WORK OUT
res="$WORK/result.txt"
: >"$res"
export res

cat >"$WORK/scenario.sh" <<'SCRIPT'
set -u

emit() { printf '%s=%s\n' "$1" "$2" >>"$res"; }

run() {
  name="$1"
  shift
  "$@" >"$WORK/$name.out" 2>&1
  emit "${name}_exit" "$?"
}

field() {
  grep -o "\"$2\":[^,}]*" "$WORK/$1.out" | head -1 | cut -d: -f2- | tr -d '"'
}

probe=unreachable
if timeout 3 bash -c 'exec 3<>/dev/tcp/1.1.1.1/443' 2>/dev/null; then
  probe=reachable
fi
emit network_probe "$probe"

before=$(sha256sum "$SANDBOX/docs/notes.md" | cut -d' ' -f1)
emit notes_before_sha "$before"

run loop "$BIN" loop --root "$SANDBOX" \
  --plan "$WORK/p1.json" --plan "$WORK/p2.json" --plan "$WORK/p3.json" \
  --reviewer policy-agent --allow docs --max-steps 10
emit steps "$(field loop steps)"
emit proposed "$(field loop proposed)"
emit approved "$(field loop approved)"
emit rejected "$(field loop rejected)"
emit applied "$(field loop applied)"
emit stop "$(field loop stop)"
emit loop_records "$(field loop records)"

after=$(sha256sum "$SANDBOX/docs/notes.md" | cut -d' ' -f1)
emit notes_after_sha "$after"
emit docs_changed "$([ "$after" != "$before" ] && echo yes || echo no)"
emit new_file_exists "$([ -f "$SANDBOX/docs/new.md" ] && echo yes || echo no)"
emit rejected_path_exists "$([ -e "$SANDBOX/secrets/keys.md" ] && echo yes || echo no)"

run audit "$BIN" audit --root "$SANDBOX"
emit audit_records "$(field audit records)"
emit audit_head "$(field audit head)"

# Jalankan lagi dengan daftar rencana yang sama: posisi dibaca dari audit,
# jadi tidak ada rencana yang diusulkan ulang dan loop langsung berhenti.
run resume "$BIN" loop --root "$SANDBOX" \
  --plan "$WORK/p1.json" --plan "$WORK/p2.json" --plan "$WORK/p3.json" \
  --reviewer policy-agent --allow docs --max-steps 10
emit resume_steps "$(field resume steps)"
emit resume_stop "$(field resume stop)"
emit resume_records "$(field resume records)"

emit select_records "$(grep -c '"action":"select"' "$SANDBOX/.jeumpa/audit.jsonl")"
emit reject_records "$(grep -c '"detail":"reject reviewer=policy-agent' "$SANDBOX/.jeumpa/audit.jsonl")"
emit audit_lines "$(wc -l <"$SANDBOX/.jeumpa/audit.jsonl" | tr -d ' ')"
cp "$SANDBOX/.jeumpa/audit.jsonl" "$OUT/audit.jsonl"
cp "$SANDBOX"/.jeumpa/diffs/*.diff "$OUT/diffs/"
emit diff_files "$(ls "$OUT/diffs" | wc -l | tr -d ' ')"
SCRIPT

set +e
unshare -rn bash "$WORK/scenario.sh"
namespace_exit=$?
set -e
if [ "$namespace_exit" -ne 0 ]; then
  echo "agent-action-loop: scenario failed inside unshare -rn (exit $namespace_exit)" >&2
  exit 1
fi

value() {
  grep "^$1=" "$WORK/result.txt" | head -1 | cut -d= -f2-
}

expect() {
  if [ "$(value "$1")" != "$2" ]; then
    echo "agent-action-loop: expected $1=$2, got $(value "$1")" >&2
    exit 1
  fi
}

expect network_probe unreachable
expect loop_exit 0
expect steps 8
expect proposed 3
expect approved 2
expect rejected 1
expect applied 2
expect stop "no more plans"
expect docs_changed yes
expect new_file_exists yes
expect rejected_path_exists no
expect audit_exit 0
expect select_records 8
expect reject_records 1
expect resume_exit 0
expect resume_steps 0
expect resume_stop "no more plans"
expect resume_records "$(value audit_records)"

CORES="$(nproc)"
MEM_KB="$(awk '/MemTotal/ { print $2 }' /proc/meminfo)"
CPU="$(awk -F': ' '/vendor_id/ { print $2; exit }' /proc/cpuinfo)"
DATE="$(date -u +%Y-%m-%d)"

cat >"$OUT/metrics.json" <<JSON
{
  "session": "024-action-loop",
  "date": "$DATE",
  "command": "./scripts/agent-action-loop.sh",
  "host": {"cpu_vendor": "$CPU", "cores": $CORES, "mem_total_kb": $MEM_KB},
  "method": {
    "isolation": "unshare -rn (network namespace with no interfaces); an egress probe runs first and must fail",
    "scenario": "three plans (two under docs/, one under secrets/) -> loop with --allow docs -> audit -> loop again with the same plans",
    "selector": "rule-based, one action per step; state comes from the audit log: oldest unreviewed transaction, then an approved transaction not yet applied, then the next plan, then stop",
    "approval": "every path must sit under an --allow prefix and the new content must stay under --max-bytes; otherwise the review is reject and no file changes",
    "resume": "the next plan index is read from earlier select records, so a stopped run does not propose a plan twice",
    "bounds": "--max-steps limits actions per run; the sandbox limits paths, file size, and plan size"
  },
  "results": {
    "network_probe": "$(value network_probe)",
    "namespace_exit_code": $namespace_exit,
    "loop_exit_code": $(value loop_exit),
    "steps": $(value steps),
    "proposed": $(value proposed),
    "approved": $(value approved),
    "rejected": $(value rejected),
    "applied": $(value applied),
    "stop_reason": "$(value stop)",
    "notes_sha256_before": "$(value notes_before_sha)",
    "notes_sha256_after": "$(value notes_after_sha)",
    "docs_notes_changed": true,
    "new_file_created": true,
    "rejected_path_exists": false,
    "audit_records": $(value audit_records),
    "audit_head": "$(value audit_head)",
    "audit_verify_exit_code": $(value audit_exit),
    "select_records": $(value select_records),
    "reject_records": $(value reject_records),
    "diff_files": $(value diff_files),
    "resume": {
      "exit_code": $(value resume_exit),
      "steps": $(value resume_steps),
      "stop_reason": "$(value resume_stop)",
      "records": $(value resume_records)
    }
  },
  "limits": [
    "the selector is rule-based, not a learned model: approval is an allow list plus a byte limit, recorded under the policy reviewer name",
    "--max-steps bounds actions per run; it does not bound wall time or the number of runs",
    "resume position comes from select records in the audit log; deleting the log loses that position",
    "the sandbox limits the agent library, not the kernel, as in run 023",
    "apply checks every base hash first, but a disk error partway through a write is not rolled back"
  ]
}
JSON

cat >"$OUT/REPORT.md" <<REPORT
# 024 — Loop pemilih tindakan

Tanggal: $DATE.
Harness: \`./scripts/agent-action-loop.sh\`.
Bukti mentah: \`metrics.json\`, \`audit.jsonl\`, \`diffs/\`.

## Yang dijalankan

Seluruh alur berjalan di dalam \`unshare -rn\`, setelah probe TCP keluar
gagal (\`$(value network_probe)\`). Tiga rencana diberikan ke \`loop\` dengan
\`--allow docs\`:

1. \`docs/notes.md\` — di dalam izin.
2. \`secrets/keys.md\` — di luar izin.
3. \`docs/new.md\` — di dalam izin.

Loop memilih satu langkah pada satu waktu dan mencatat setiap pilihan
sebagai baris \`select\` di audit log: usul, review, terapkan, berhenti.
Review memberi \`approve\` hanya bila semua jalur ada di bawah prefiks izin
dan isi baru di bawah batas byte; selain itu \`reject\`.

## Hasil

| Hal | Nilai |
| --- | --- |
| Langkah | $(value steps): usul $(value proposed), approve $(value approved), reject $(value rejected), terapkan $(value applied) |
| Berhenti karena | \`$(value stop)\` |
| \`docs/notes.md\` sebelum / sesudah | \`$(value notes_before_sha)\` / \`$(value notes_after_sha)\` |
| \`docs/new.md\` dibuat | ya |
| \`secrets/keys.md\` | tidak ada, ditolak sebelum menyentuh berkas |
| Catatan audit | $(value audit_records) baris, $(value select_records) di antaranya \`select\` |
| Verifikasi rantai | keluar $(value audit_exit), head \`$(value audit_head)\` |
| Jalan ulang dengan rencana yang sama | $(value resume_steps) langkah, berhenti \`$(value resume_stop)\` |

Jalan ulang membuktikan posisi dibaca dari audit: rencana yang sudah
dipakai tidak diusulkan lagi.

## Batas

- Pemilih berbasis aturan, bukan model terlatih. "Approve" di sini adalah
  aturan izin jalur dan batas byte, dicatat dengan nama reviewer kebijakan;
  bukan penilaian manusia.
- \`--max-steps\` membatasi langkah per jalan, bukan waktu atau jumlah jalan.
- Posisi lanjut dibaca dari catatan \`select\`; audit log yang dihapus
  menghilangkan posisi itu.
- Sandbox membatasi pustaka agen, bukan kernel (sama seperti run 023).
- \`apply\` tidak atomik terhadap galat disk.
REPORT

echo "agent-action-loop: evidence written to runs/024-action-loop/"
