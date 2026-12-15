# 024 — Loop pemilih tindakan

Tanggal: 2026-12-14.
Harness: `./scripts/agent-action-loop.sh`.
Bukti mentah: `metrics.json`, `audit.jsonl`, `diffs/`.

## Yang dijalankan

Seluruh alur berjalan di dalam `unshare -rn`, setelah probe TCP keluar
gagal (`unreachable`). Tiga rencana diberikan ke `loop` dengan
`--allow docs`:

1. `docs/notes.md` — di dalam izin.
2. `secrets/keys.md` — di luar izin.
3. `docs/new.md` — di dalam izin.

Loop memilih satu langkah pada satu waktu dan mencatat setiap pilihan
sebagai baris `select` di audit log: usul, review, terapkan, berhenti.
Review memberi `approve` hanya bila semua jalur ada di bawah prefiks izin
dan isi baru di bawah batas byte; selain itu `reject`.

## Hasil

| Hal | Nilai |
| --- | --- |
| Langkah | 8: usul 3, approve 2, reject 1, terapkan 2 |
| Berhenti karena | `no more plans` |
| `docs/notes.md` sebelum / sesudah | `e49c81e2d2f84e259d40e2fb8192f3bcd198b355184845d76d8f58807d0d78ee` / `5559ff4d569658394248ef4c32d7ce486228cff1e98bd4d847b9e6cd60e23e19` |
| `docs/new.md` dibuat | ya |
| `secrets/keys.md` | tidak ada, ditolak sebelum menyentuh berkas |
| Catatan audit | 16 baris, 8 di antaranya `select` |
| Verifikasi rantai | keluar 0, head `e0c79af93552e0d1af63f73daa6aeeb63e30aa658284fbdb6bd77960f38932d5` |
| Jalan ulang dengan rencana yang sama | 0 langkah, berhenti `no more plans` |

Jalan ulang membuktikan posisi dibaca dari audit: rencana yang sudah
dipakai tidak diusulkan lagi.

## Batas

- Pemilih berbasis aturan, bukan model terlatih. "Approve" di sini adalah
  aturan izin jalur dan batas byte, dicatat dengan nama reviewer kebijakan;
  bukan penilaian manusia.
- `--max-steps` membatasi langkah per jalan, bukan waktu atau jumlah jalan.
- Posisi lanjut dibaca dari catatan `select`; audit log yang dihapus
  menghilangkan posisi itu.
- Sandbox membatasi pustaka agen, bukan kernel (sama seperti run 023).
- `apply` tidak atomik terhadap galat disk.
