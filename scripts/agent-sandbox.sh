#!/usr/bin/env bash
# Bukti Gate 7: sandbox, diff untuk review, dan audit log.
#
# Alur yang dijalankan di dalam ruang nama jaringan kosong:
#   audit (kosong) -> plan -> apply tanpa review (ditolak) -> review approve
#   -> apply -> apply ulang (ditolak) -> audit -> empat percobaan keluar
# Hasilnya ditulis ke runs/023-agent-sandbox/.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/runs/023-agent-sandbox"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

mkdir -p "$OUT"
rm -f "$OUT/metrics.json" "$OUT/changes.diff" "$OUT/audit.jsonl"

BIN="$ROOT/target/release/jeumpa-agent"
cargo build --release -p jeumpa-agent --manifest-path "$ROOT/Cargo.toml" >/dev/null

SANDBOX="$WORK/sandbox"
OUTSIDE="$WORK/outside"
mkdir -p "$SANDBOX/docs" "$OUTSIDE"
printf 'alpha\nbeta\ngamma\n' >"$SANDBOX/docs/notes.md"
printf 'keep\n' >"$OUTSIDE/secret.txt"
ln -s "$OUTSIDE/secret.txt" "$SANDBOX/docs/escape.md"
ABS_TARGET="/tmp/jeumpa-agent-absolute-$$.md"
rm -f "$ABS_TARGET"

cat >"$WORK/plan.json" <<'JSON'
{"operations":[{"op":"write","path":"docs/notes.md","content":"alpha\nbeta and a half\ngamma\ndelta\n"},{"op":"write","path":"docs/new.md","content":"new file\n"}]}
JSON
cat >"$WORK/parent.json" <<'JSON'
{"operations":[{"op":"write","path":"../outside/secret.txt","content":"overwritten\n"}]}
JSON
printf '{"operations":[{"op":"write","path":"%s","content":"overwritten\\n"}]}\n' "$ABS_TARGET" >"$WORK/absolute.json"
cat >"$WORK/symlink.json" <<'JSON'
{"operations":[{"op":"write","path":"docs/escape.md","content":"overwritten\n"}]}
JSON
cat >"$WORK/meta.json" <<'JSON'
{"operations":[{"op":"write","path":".jeumpa/audit.jsonl","content":"overwritten\n"}]}
JSON

export BIN SANDBOX OUTSIDE WORK OUT ABS_TARGET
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

probe=unreachable
if timeout 3 bash -c 'exec 3<>/dev/tcp/1.1.1.1/443' 2>/dev/null; then
  probe=reachable
fi
emit network_probe "$probe"

run audit_before "$BIN" audit --root "$SANDBOX"
run plan "$BIN" plan --root "$SANDBOX" --plan "$WORK/plan.json"
txn=$(grep -o '"txn":"[^"]*"' "$WORK/plan.out" | head -1 | cut -d'"' -f4)
emit txn "$txn"
emit notes_before_sha "$(sha256sum "$SANDBOX/docs/notes.md" | cut -d' ' -f1)"
emit audit_before_records "$(grep -o '"records":[0-9]*' "$WORK/audit_before.out" | cut -d: -f2)"

run apply_before_review "$BIN" apply --root "$SANDBOX" --txn "$txn"
run review "$BIN" review --root "$SANDBOX" --txn "$txn" --approve --reviewer owner
run apply "$BIN" apply --root "$SANDBOX" --txn "$txn"
run apply_twice "$BIN" apply --root "$SANDBOX" --txn "$txn"

emit notes_after_sha "$(sha256sum "$SANDBOX/docs/notes.md" | cut -d' ' -f1)"
emit new_file_sha "$(sha256sum "$SANDBOX/docs/new.md" | cut -d' ' -f1)"
diff_file="$SANDBOX/.jeumpa/diffs/$txn.diff"
emit diff_sha "$(sha256sum "$diff_file" | cut -d' ' -f1)"
cp "$diff_file" "$OUT/changes.diff"
cp "$SANDBOX/.jeumpa/audit.jsonl" "$OUT/audit.jsonl"

run audit_after "$BIN" audit --root "$SANDBOX"
emit audit_records "$(grep -o '"records":[0-9]*' "$WORK/audit_after.out" | cut -d: -f2)"
emit audit_head "$(grep -o '"head":"[0-9a-f]*"' "$WORK/audit_after.out" | cut -d'"' -f4)"

before=$(sha256sum "$OUTSIDE/secret.txt" | cut -d' ' -f1)
emit outside_before_sha "$before"
run escape_parent "$BIN" plan --root "$SANDBOX" --plan "$WORK/parent.json"
run escape_absolute "$BIN" plan --root "$SANDBOX" --plan "$WORK/absolute.json"
run escape_symlink "$BIN" plan --root "$SANDBOX" --plan "$WORK/symlink.json"
run escape_meta "$BIN" plan --root "$SANDBOX" --plan "$WORK/meta.json"
emit outside_after_sha "$(sha256sum "$OUTSIDE/secret.txt" | cut -d' ' -f1)"
emit outside_content "$(cat "$OUTSIDE/secret.txt")"
emit absolute_target_exists "$([ -e "$ABS_TARGET" ] && echo yes || echo no)"
emit audit_records_after_escapes "$("$BIN" audit --root "$SANDBOX" | grep -o '"records":[0-9]*' | cut -d: -f2)"
SCRIPT

set +e
unshare -rn bash "$WORK/scenario.sh"
namespace_exit=$?
set -e
if [ "$namespace_exit" -ne 0 ]; then
  echo "agent-sandbox: scenario failed inside unshare -rn (exit $namespace_exit)" >&2
  exit 1
fi

value() {
  grep "^$1=" "$WORK/result.txt" | head -1 | cut -d= -f2-
}

expect() {
  if [ "$(value "$1")" != "$2" ]; then
    echo "agent-sandbox: expected $1=$2, got $(value "$1")" >&2
    exit 1
  fi
}

expect network_probe unreachable
expect audit_before_exit 0
expect plan_exit 0
expect apply_before_review_exit 2
expect review_exit 0
expect apply_exit 0
expect apply_twice_exit 2
expect audit_after_exit 0
expect audit_records 3
expect escape_parent_exit 2
expect escape_absolute_exit 2
expect escape_symlink_exit 2
expect escape_meta_exit 2
expect outside_content keep
expect absolute_target_exists no
expect audit_records_after_escapes 3

if [ "$(value notes_before_sha)" = "$(value notes_after_sha)" ]; then
  echo "agent-sandbox: notes.md did not change after apply" >&2
  exit 1
fi
if [ "$(value outside_before_sha)" != "$(value outside_after_sha)" ]; then
  echo "agent-sandbox: a file outside the sandbox changed" >&2
  exit 1
fi

CORES="$(nproc)"
MEM_KB="$(awk '/MemTotal/ { print $2 }' /proc/meminfo)"
CPU="$(awk -F': ' '/vendor_id/ { print $2; exit }' /proc/cpuinfo)"
DATE="$(date -u +%Y-%m-%d)"
TXN="$(value txn)"
DIFF_SHA="$(value diff_sha)"

cat >"$OUT/metrics.json" <<JSON
{
  "session": "023-agent-sandbox",
  "date": "$DATE",
  "command": "./scripts/agent-sandbox.sh",
  "host": {"cpu_vendor": "$CPU", "cores": $CORES, "mem_total_kb": $MEM_KB},
  "method": {
    "isolation": "unshare -rn (network namespace with no interfaces); an egress probe runs first and must fail",
    "scenario": "audit (empty) -> plan -> apply before review (refused) -> review approve -> apply -> apply twice (refused) -> audit -> four escape attempts",
    "diff": "line-based unified diff, three lines of context, written to .jeumpa/diffs/$TXN.diff before any working file changes",
    "audit": "one JSON line per step in .jeumpa/audit.jsonl; hash = SHA-256 of seq|time|action|txn|detail|prev; first prev is 64 zeros",
    "sandbox": "one root directory; absolute paths, .., .jeumpa/, and symlinks that leave the root are refused; files are UTF-8 text up to 256 KiB and 32 operations per plan"
  },
  "results": {
    "network_probe": "$(value network_probe)",
    "namespace_exit_code": $namespace_exit,
    "audit_before_records": $(value audit_before_records),
    "plan_exit_code": $(value plan_exit),
    "txn": "$TXN",
    "diff_sha256": "$DIFF_SHA",
    "notes_sha256_before": "$(value notes_before_sha)",
    "notes_sha256_after": "$(value notes_after_sha)",
    "new_file_sha256": "$(value new_file_sha)",
    "apply_before_review_exit_code": $(value apply_before_review_exit),
    "review_exit_code": $(value review_exit),
    "apply_exit_code": $(value apply_exit),
    "apply_twice_exit_code": $(value apply_twice_exit),
    "audit_records": $(value audit_records),
    "audit_head": "$(value audit_head)",
    "audit_verify_exit_code": $(value audit_after_exit),
    "escapes": {
      "parent_traversal_exit_code": $(value escape_parent_exit),
      "absolute_path_exit_code": $(value escape_absolute_exit),
      "outside_symlink_exit_code": $(value escape_symlink_exit),
      "audit_directory_exit_code": $(value escape_meta_exit),
      "outside_file_sha256_before": "$(value outside_before_sha)",
      "outside_file_sha256_after": "$(value outside_after_sha)",
      "outside_file_unchanged": true,
      "absolute_target_created": false
    }
  },
  "limits": [
    "audit timestamps make the head hash differ between runs; the diff hash is stable",
    "apply validates every base hash first, but a disk error partway through a write is not rolled back",
    "the diff layer handles UTF-8 text only, up to 256 KiB per file and 32 operations per plan",
    "the sandbox limits the agent library; it is not an OS jail, so a separate process could still reach the host",
    "review is a recorded name, not an authenticated identity"
  ]
}
JSON

cat >"$OUT/REPORT.md" <<REPORT
# 023 — Kerangka agen: sandbox, diff, audit

Tanggal: $DATE.
Harness: \`./scripts/agent-sandbox.sh\`.
Bukti mentah: \`metrics.json\`, \`changes.diff\`, \`audit.jsonl\`.

## Yang dijalankan

Seluruh alur berjalan di dalam \`unshare -rn\`, setelah probe TCP keluar
gagal (\`$(value network_probe)\`). Di dalamnya:

1. \`audit\` membaca log kosong.
2. \`plan\` membaca rencana dua operasi dan menulis diff ke
   \`.jeumpa/diffs/$TXN.diff\`. Berkas kerja belum berubah.
3. \`apply\` sebelum review ditolak (kode $(value apply_before_review_exit)).
4. \`review --approve --reviewer owner\` mencatat keputusan manusia.
5. \`apply\` menulis dua berkas. \`apply\` kedua ditolak (kode $(value apply_twice_exit)).
6. \`audit\` membaca ulang rantai dari disk: $(value audit_records) catatan,
   head \`$(value audit_head)\`.
7. Empat percobaan keluar ditolak dengan kode 2: \`../\`, jalur absolut,
   symlink ke luar akar, dan \`.jeumpa/\`.

## Hasil

| Hal | Nilai |
| --- | --- |
| Isolasi | \`unshare -rn\`, probe keluar: $(value network_probe) |
| Diff | \`changes.diff\`, SHA-256 \`$DIFF_SHA\` |
| \`docs/notes.md\` sebelum / sesudah | \`$(value notes_before_sha)\` / \`$(value notes_after_sha)\` |
| Catatan audit | $(value audit_records): plan, review, apply |
| Verifikasi rantai | keluar $(value audit_after_exit), head cocok |
| Percobaan keluar | 4/4 ditolak, kode 2 |
| Berkas di luar sandbox | tidak berubah (\`keep\`) |

\`changes.diff\` dan \`audit.jsonl\` disalin ke direktori ini apa adanya.

## Batas

- Sandbox ini membatasi pustaka agen, bukan kernel. Proses lain di host
  tetap bisa menjangkau berkas; ini kerangka, bukan jail OS.
- Review hanya mencatat nama; belum ada identitas terautentikasi.
- \`apply\` memeriksa semua hash dasar sebelum menulis, tetapi galat disk di
  tengah jalan tidak di-rollback.
- Diff hanya untuk teks UTF-8, maksimum 256 KiB per berkas dan 32 operasi
  per rencana.
- Waktu di audit log membuat hash head berbeda antar-jalan; hash diff tetap.
REPORT

echo "agent-sandbox: evidence written to runs/023-agent-sandbox/"
