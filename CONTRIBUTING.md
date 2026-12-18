# Berkontribusi ke Jeumpa

Jeumpa adalah mesin prediksi probabilistik dan keputusan terstruktur.
Kontribusi dokumentasi, pengujian, data, laporan bug, terjemahan, dan hasil
negatif yang terukur sama berharganya dengan kode.

Terima kasih sudah mau membantu. Panduan ini menjelaskan cara menyiapkan
lingkungan, membuat perubahan, membuka pull request, dan apa yang diperiksa
sebelum perubahan digabung.

## Sebelum mulai

Baca dokumen singkat ini:

- [`AGENTS.md`](AGENTS.md) — piagam, batas 40M parameter, aturan data dan gate.
- [`docs/adr/0005-probability-first.md`](docs/adr/0005-probability-first.md)
  — arah probability-first.
- [`docs/architecture.md`](docs/architecture.md) — batas komponen.
- [`docs/criteria.md`](docs/criteria.md) — syarat gate.
- [`docs/security.md`](docs/security.md) — keamanan data dan model.
- [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md) — cara berkomunikasi di proyek ini.

Jangan menganggap roadmap sebagai implementasi yang sudah selesai. Periksa
kode dan bukti di `runs/`.

## Area kontribusi

1. **Probability baseline:** distribusi binary/multiclass, baseline
   sederhana, Brier Score, NLL, dan evaluasi.
2. **Calibration dan uncertainty:** ECE, reliability, conformal,
   abstention, OOD.
3. **Rust inference:** ONNX, parity, replay, latency, dan RAM.
4. **Serving:** CLI, HTTP, protokol kompatibel (OpenAI, Anthropic, Ollama,
   System One), dan dokumentasi rute.
5. **Agen:** sandbox, diff, review, audit log, dan loop pemilih tindakan.
6. **Data:** provenance, label definition, split manifest, dan
   anti-leakage.
7. **Dokumentasi dan terjemahan:** jelaskan kemampuan, batas, dan hasil
   yang benar-benar sudah diverifikasi.
8. **Eksperimen model kompleks:** NCM, attention, Transformer, dan
   time-series harus dibandingkan dengan baseline held-out.

## Menyiapkan lingkungan

Prasyarat: Git dan Rust (MSRV `1.88`, lihat `rust-toolchain.toml`). Python
hanya diperlukan bila mengubah skrip di `train/`.

```bash
git clone https://github.com/mulkymalikuldhrs/jeumpa.git
cd jeumpa
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --all
./scripts/verify.sh
```

`./scripts/verify.sh` menjalankan format, clippy `-D warnings`, semua tes,
dan pemeriksaan MSRV 1.88 bila toolchain itu terpasang. Tidak ada layanan
hosted yang diperlukan; jalur inti berjalan offline.

## Alur kerja

1. Cari atau buka issue lebih dulu untuk perubahan besar. Untuk perbaikan
   kecil (typo, tes, dokumen), langsung buka pull request juga boleh.
2. Fork repo di GitHub, lalu clone fork-mu (atau pakai clone yang sudah ada
   bila kamu punya akses tulis).
3. Buat branch baru dari `main`:

   ```bash
   git checkout main
   git pull --ff-only
   git checkout -b feat/nama-singkat
   ```

   Contoh nama branch: `feat/risk-gate`, `fix/http-413`, `docs/contributing`,
   `test/compat-show`. Satu branch/PR sebaiknya punya satu tujuan.

4. Ubah kode atau dokumen, tambahkan atau perbarui tes bila perilaku
   berubah.
5. Jalankan pemeriksaan:

   ```bash
   ./scripts/verify.sh
   ```

6. Commit dengan format di bawah, lalu push branch-mu.
7. Buka pull request ke branch `main` di
   [github.com/mulkymalikuldhrs/jeumpa](https://github.com/mulkymalikuldhrs/jeumpa)
   dan isi templat yang muncul.

## Pull request

Setiap pull request otomatis menjalankan CI (`.github/workflows/ci.yml`):
`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, dan
`cargo test --all`.

Isi templat PR (`.github/PULL_REQUEST_TEMPLATE.md`):

- **Apa yang berubah** — satu atau dua kalimat.
- **Mengapa** — alasan pendekatan ini, termasuk alternatif yang ditolak.
- **Jenis** — bug, fitur, tes, dokumentasi, performa, atau refactor.
- **Pemeriksaan** — centang yang benar-benar sudah dijalankan.
- **Angka** — wajib bila menyentuh performa atau metrik: mesin, perintah,
  sebelum, sesudah.
- **Gate** — isi lima syarat gate bila PR menutup fase: tes hijau, angka di
  `runs/`, `USABLE.md`, penjelasan, dan pesan commit dengan angka.
- **Catatan untuk reviewer** — hal yang masih ragu atau sengaja ditinggalkan.

Judul PR mengikuti format commit, misalnya `feat(market): add pure risk
gate`. Bila PR menutup issue, tulis `Closes #12` di deskripsi.

Hal yang mempercepat review:

- PR kecil dan satu tujuan; pisahkan refactor format massal dari perubahan
  perilaku.
- Tes baru untuk perilaku baru, dan tes lama tetap hijau tanpa dilemahkan.
- Klaim angka disertai artefak di `runs/`; tidak ada angka tanpa bukti.
- Dokumen yang terdampak ikut diperbarui (README, `USABLE.md`, `docs/`,
  `CHANGELOG.md` bila perlu).
- Tidak ada kredensial, data mentah, model besar, atau berkas hasil build
  di commit.

### Review dan penggabungan

- Reviewer bisa meminta perubahan; push commit tambahan ke branch yang sama.
- Review melihat kebenaran, bukti, batas yang dinyatakan, dan apakah
  perubahan bertabrakan dengan piagam di `AGENTS.md`.
- PR digabung ke `main` setelah CI hijau dan reviewer setuju. Proyek ini
  memakai riwayat linear; hindari merge commit yang tidak perlu.
- Jangan pernah memakai `--force` untuk push ke `main` atau ke remote
  cermin (GitHub, GitLab, Codeberg). Lihat `docs/mirrors.md`.

## Standar teknis

- Rust untuk core, inference, dan serving. MSRV dikunci `1.88`
  (`rust-version` di `Cargo.toml`); `./scripts/verify.sh` mengompilasi
  seluruh target dengan toolchain itu bila terpasang.
- Python hanya di `train/` untuk training/evaluasi.
- ONNX sebagai kontrak model.
- Total parameter neural yang dimuat bersama tidak boleh melebihi 40M.
- 40M adalah plafon, bukan target.
- Jalur keputusan v1 tidak bergantung pada LLM atau network.
- Tidak ada bobot yang diperbarui diam-diam di produksi.
- Setiap dependensi baru wajib memiliki alasan, lisensi kompatibel, dan
  catatan ADR.
- `unsafe` dilarang di v1.
- Jangan menambah network I/O ke `jeumpa-core`.

## Standar data dan metrik

Setiap eksperimen mencatat dataset revision/hash, lisensi, label
definition, split, seed, config hash, environment, dan metrik.

Pisahkan train, validation/model-selection, probability-calibration,
conformal-calibration, dan final test. Untuk time-series gunakan split
kronologis dan anti-lookahead.

Jangan gunakan accuracy sebagai pengganti metrik probabilitas. Laporkan
Brier, NLL, ECE (termasuk binning dan jumlah sampel), reliability,
coverage, average set size, abstention rate, dan selective risk sesuai
jenis tugas.

## Gate

Gate lulus hanya jika:
1. Tes hijau.
2. Metrik tersimpan di `runs/<session>/metrics.json`.
3. `USABLE.md` menjelaskan bisa/belum bisa/jangan dipakai untuk apa.
4. Hasil dijelaskan kepada pemilik.
5. Commit menyertakan angka atau referensi bukti.

Hasil negatif yang terukur tetap kontribusi. Klaim tanpa bukti tidak.

## Keamanan dan batas

- Jangan commit credential, model besar, atau data mentah. Kredensial hanya
  di Secrets; jangan menaruhnya di kode, log, issue, atau PR.
- Jangan menambahkan network I/O ke `jeumpa-core`.
- Jangan menggunakan dependensi dengan lisensi yang tidak kompatibel.
- Tidak ada live-money execution atau transaksi otomatis.
- Prediction bukan order; risk gate tetap terpisah.
- Agen bekerja dalam sandbox dan menghasilkan diff untuk review.
- Bila menemukan credential di repo atau log, perlakukan sebagai insiden:
  jangan disebarkan, cabut/rotasi di layanan asal, lalu beri tahu pemilik.

## Menulis ADR

Gunakan `docs/adr/0000-template.md`. Nomor berikutnya harus mengikuti
ADR tertinggi yang sudah ada. Jangan mengubah ADR historis untuk
menyembunyikan keputusan lama; buat ADR baru yang menyatakan keputusan
yang menggantikan atau memperjelasnya.

## Commit

Gunakan format `type(scope): summary`, misalnya:
- `feat(decide): add multiclass Brier score`
- `test(calibration): cover temperature scaling`
- `docs(architecture): clarify probability pipeline`

Satu commit berisi satu perubahan logis. Pesan commit menjelaskan mengapa,
bukan hanya apa. Untuk perubahan yang menyentuh gate atau angka, sebutkan
artefak `runs/` yang relevan.

## Melaporkan bug

Buka issue lewat templat di `.github/ISSUE_TEMPLATE/bug_report.md`. Sertakan
commit/versi, OS/perangkat, perintah, input minimal, hasil aktual, hasil yang
diharapkan, dan toleransi numerik bila relevan. Jangan menempel kredensial
atau data pribadi.

Usulan fitur memakai `.github/ISSUE_TEMPLATE/feature_request.md`; jawab tiga
pertanyaan piagam di templat itu.

## Kode etik dan pengakuan

Semua diskusi mengikuti [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md). Kritik
ditujukan pada kode dan gagasan, tidak pada orangnya.

Nama kontributor ditambahkan ke [`CONTRIBUTORS.md`](CONTRIBUTORS.md) setelah
pull request pertama digabung, bila kamu mau dicantumkan. Lihat berkas itu
untuk kategorinya.
