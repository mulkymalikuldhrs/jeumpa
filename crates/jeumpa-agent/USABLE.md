# jeumpa-agent — USABLE

Status: **kerangka Gate 7**. Dapat dipakai untuk mengusulkan perubahan teks
di dalam satu direktori, membacanya sebagai diff, mencatat review manusia,
lalu menerapkannya dengan audit log berantai hash. Bukan agen otonom: tidak
ada model, tidak ada jaringan, dan tidak ada langkah yang berjalan tanpa
perintah.

Crate ini **tidak** menyentuh jalur keputusan Fase 6. `jeumpa-serve` tidak
bergantung padanya, dan sebaliknya.

## Yang bisa dilakukan sekarang

```bash
# 1. Usul: tulis diff, jangan ubah berkas kerja
cargo run --release -p jeumpa-agent -- plan \
  --root /tmp/kerja --plan plan.json

# 2. Review manusia (approve atau reject)
cargo run --release -p jeumpa-agent -- review \
  --root /tmp/kerja --txn txn-0001 --approve --reviewer owner

# 3. Terapkan, hanya bila sudah di-approve dan berkas belum berubah
cargo run --release -p jeumpa-agent -- apply \
  --root /tmp/kerja --txn txn-0001

# 4. Periksa rantai audit
cargo run --release -p jeumpa-agent -- audit --root /tmp/kerja
```

Bentuk rencana:

```json
{"operations":[
  {"op":"write","path":"docs/notes.md","content":"baris baru\n"},
  {"op":"delete","path":"docs/lama.md"}
]}
```

Keluaran `plan` satu baris JSON: `txn`, jumlah perubahan, `diff_sha256`,
dan tempat diff disimpan (`<root>/.jeumpa/diffs/<txn>.diff`). `apply`
menolak jalan bila review belum `approve`, bila transaksi sudah diterapkan,
atau bila isi berkas berubah sejak usul dibuat.

## Yang dibatasi

- Satu akar direktori. Jalur absolut, `..`, `.jeumpa/`, dan symlink yang
  menunjuk keluar akar ditolak.
- Hanya teks UTF-8, maksimum 256 KiB per berkas dan 32 operasi per rencana.
- Tidak ada kode jaringan di crate ini; tes `tests/no_network.rs` menjaga
  daftar kata terlarang, dan `scripts/agent-sandbox.sh` menjalankan seluruh
  alur di dalam `unshare -rn`.
- Audit log hanya bisa ditambah. Setiap baris memuat hash SHA-256 dari
  `seq|time|action|txn|detail|prev`; satu baris yang diubah membuat log
  gagal dibuka.

## Yang belum bisa

- Ini bukan jail OS. Sandbox membatasi pustaka agen; proses lain di host
  tetap bisa menjangkau berkas.
- Review hanya mencatat nama, bukan identitas terautentikasi.
- `apply` memeriksa semua hash dasar sebelum menulis, tetapi galat disk di
  tengah jalan tidak di-rollback.
- Tidak ada diff biner, tidak ada rename, dan diff tidak untuk `patch`;
  penerapan memakai rencana, bukan teks diff.
- Belum ada tool loop, model pemilih tindakan, atau izin per alat.
- Waktu di audit log membuat hash head berbeda antar-jalan; itu sifat log,
  bukan angka yang bisa dibandingkan antar-run.

## Bukti

`cargo test -p jeumpa-agent` menjalankan 24 tes (12 unit, 10 integrasi,
2 penjaga jaringan). `./scripts/agent-sandbox.sh` menjalankan alur penuh
tanpa antarmuka jaringan dan menulis `runs/023-agent-sandbox/`
(`metrics.json`, `changes.diff`, `audit.jsonl`, `REPORT.md`).
