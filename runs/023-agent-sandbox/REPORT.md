# 023 — Kerangka agen: sandbox, diff, audit

Tanggal: 2026-12-13.
Harness: `./scripts/agent-sandbox.sh`.
Bukti mentah: `metrics.json`, `changes.diff`, `audit.jsonl`.

## Yang dijalankan

Seluruh alur berjalan di dalam `unshare -rn`, setelah probe TCP keluar
gagal (`unreachable`). Di dalamnya:

1. `audit` membaca log kosong.
2. `plan` membaca rencana dua operasi dan menulis diff ke
   `.jeumpa/diffs/txn-0001.diff`. Berkas kerja belum berubah.
3. `apply` sebelum review ditolak (kode 2).
4. `review --approve --reviewer owner` mencatat keputusan manusia.
5. `apply` menulis dua berkas. `apply` kedua ditolak (kode 2).
6. `audit` membaca ulang rantai dari disk: 3 catatan,
   head `352be5e4875dbb4aea235c47423af84ea3f1077806dd3ff76ff5b43e8f8a3639`.
7. Empat percobaan keluar ditolak dengan kode 2: `../`, jalur absolut,
   symlink ke luar akar, dan `.jeumpa/`.

## Hasil

| Hal | Nilai |
| --- | --- |
| Isolasi | `unshare -rn`, probe keluar: unreachable |
| Diff | `changes.diff`, SHA-256 `09eca08862b2aa35f3d6cc18edfae89c72dc2e6f1539c9ecf83b483960019fef` |
| `docs/notes.md` sebelum / sesudah | `4fdbc441ea7b546100e086ac1e4fc5ae6749b7314311c99db05be450eca12996` / `a07e679bbbc1e39909007f7bb9532bfc632313d2713ca834ae6be4dec2c6543f` |
| Catatan audit | 3: plan, review, apply |
| Verifikasi rantai | keluar 0, head cocok |
| Percobaan keluar | 4/4 ditolak, kode 2 |
| Berkas di luar sandbox | tidak berubah (`keep`) |

`changes.diff` dan `audit.jsonl` disalin ke direktori ini apa adanya.

## Batas

- Sandbox ini membatasi pustaka agen, bukan kernel. Proses lain di host
  tetap bisa menjangkau berkas; ini kerangka, bukan jail OS.
- Review hanya mencatat nama; belum ada identitas terautentikasi.
- `apply` memeriksa semua hash dasar sebelum menulis, tetapi galat disk di
  tengah jalan tidak di-rollback.
- Diff hanya untuk teks UTF-8, maksimum 256 KiB per berkas dan 32 operasi
  per rencana.
- Waktu di audit log membuat hash head berbeda antar-jalan; hash diff tetap.
