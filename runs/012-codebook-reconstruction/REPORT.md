# Laporan — pipeline codebook residual k-means dan kualitas rekonstruksi

- Tanggal: 2026-12-06
- Tahap: ADR-0006 tahap B, komponen tokenizer (codebook)
- Perintah: `./scripts/codebook.sh`
- Bukti: `runs/012-codebook-reconstruction/summary.json`, 10 ×
  `runs/012-codebook-reconstruction/wdbc/seed-<n>/{codebook.json,codebook.vq,metrics.json,train_features.txt,train_codes.txt,serialization.json,parity.json}`
- Kode: `train/codebook.py`, `scripts/codebook.sh`,
  `crates/jeumpa-ncm/examples/codebook_parity.rs`,
  `crates/jeumpa-ncm/examples/codebook_reload.rs`,
  `crates/jeumpa-ncm/src/codec.rs`

## Mengapa run ini ada

Tahap B sudah diukur dan hasilnya negatif (`runs/004-ncm-baseline/`), tetapi
`crates/jeumpa-ncm/USABLE.md` mencatat satu pertanyaan yang tidak terjawab:
codebook dilatih pada train split, tetapi kualitas codebook itu tidak pernah
dipisahkan dari kegagalan arsitektur predictor. Angka rekonstruksi yang ada
(`runs/008-ncm-tokenizer/`) memakai codebook acak, bukan hasil latihan.

Run ini menutup celah itu. Isinya hanya kualitas **tokenizer**: seberapa baik
codebook hasil latihan merekonstruksi vektor yang tidak dipakai melatihnya.
Tidak ada klaim tentang akurasi model, dan status Gate 4 tidak berubah.

## Pipeline

`train/codebook.py` memakai stdlib saja dan mengulang alur tahap B:

1. Baca WDBC dari `data/wdbc/wdbc.csv` dan periksa SHA-256 terhadap nilai
   yang dipin (`d2b217a6…f3d1c`).
2. Split lima arah dengan rasio `[0,5; 0,15; 0,15; 0,1; 0,1]` dan seed
   1337–1346, memakai port `jeumpa_decide::SplitManifest` dan
   `jeumpa_core::Rng` (xorshift64\*). Jumlah per split sama dengan run tahap
   B: 285 / 85 / 85 / 57 / 57.
3. z-score dari **train split saja** (mean dan simpangan baku f64), semua
   split memakai statistik yang sama.
4. Latih residual k-means 3 level × 16 entri × 25 iterasi pada baris train.
   Inisialisasi deterministik (pusat `i` = baris train ke-`i·n/16`), tanpa
   RNG; cluster kosong mempertahankan pusatnya. Aritmetika f32 dengan urutan
   operasi yang sama seperti `jeumpa_ncm::train_codebooks`.
5. Tulis `codebook.json` (artefak), `codebook.vq` (format kanonik
   `jeumpa-residual-codebook` v1, lihat `docs/codebook-format.md`), dan
   `train_codes.txt` berisi kode tiap baris train. Lalu ukur rekonstruksi
   pada kelima split.

Artefak `codebook.json` memuat format `jeumpa-residual-codebook` versi 1,
dataset + hash CSV, split + indeks train, statistik z-score, konfigurasi,
`codebook_sha256`, jumlah parameter, dan `codebooks[level][entry][dim]`.
`metrics.json` mencatat hash berkas artefak itu sendiri.

## Bukti parity dengan Rust

Pipeline tidak boleh menghasilkan codebook yang berbeda dari yang nanti
dipakai tokenizer Rust. `codebook_parity` membaca
`train_features.txt` (baris latih yang persis dipakai pipeline), memanggil
`jeumpa_ncm::train_codebooks` dengan konfigurasi yang sama, lalu mencetak
SHA-256 atas byte f32 little-endian codebook. `train/codebook.py --parity`
membandingkannya dengan hash di artefak.

Hasil seed 1337: kedua sisi menghasilkan
`2cf56de3bbf903c03023fb7907a450dda2b84e7459350d3f99c281f4ebe960af`.
`parity.json` mencatat `"identical": true`. Sepuluh seed memakai algoritma
yang sama; yang diperiksa satu seed karena parity bersifat algoritmik, bukan
per-seed.

## Bukti simpan dan muat ulang codebook

Codebook yang disimpan harus menghasilkan kode yang sama saat dimuat di
mesin lain, jadi artefaknya bukan JSON berisi angka desimal: `codebook.vq`
menyimpan **bit `f32`** sebagai 8 digit heksadesimal per nilai, ditutup
checksum FNV-1a 64 atas payload bit yang sama dengan `codebook_sha256`.
Spesifikasinya di `docs/codebook-format.md`.

`codebook_reload` memuat `codebook.vq` dengan
`jeumpa_ncm::ResidualVq::from_text`, menulisnya kembali dengan `to_text`,
mem-encode ulang `train_features.txt`, dan membandingkan hasilnya dengan
`train_codes.txt` yang ditulis Python. `train/codebook.py --parity`
memeriksa hash kedua keluaran Rust terhadap hash berkas Python dan mencatat
hasilnya di `parity.json`.

Hasil untuk 10 seed (285 baris train × 3 level per seed):

- `text_identical` dan `codes_identical` `true` di semua seed;
- `serialization.json` setiap seed mencatat `file_sha256`,
  `reloaded_codebook_sha256` (sama nilainya), dan `reloaded_codes_sha256`;
- seed 1337: `file_sha256`
  `05fb6b04cc03385c3d512e883ac0b53483a912b15d28bbf9bc1c3cb52b88ec77`,
  checksum `b93dd04ad93b1ed8`, dan `parity.json` berisi blok
  `serialization` dengan `"identical": true`.

Checksum tiap seed berbeda karena isinya berbeda: `b93dd04a…` (1337),
`82c5e13d…` (1338), `79225c05…` (1339), `0339ac01…` (1340),
`2c5458f8…` (1341), `1eb771c3…` (1342), `7b1a16aa…` (1343),
`91b242cc…` (1344), `6850f56f…` (1345), `1f03c98b…` (1346).

Yang dibuktikan: berkas kanonik yang ditulis pipeline bisa dimuat tokenizer
Rust, ditulis ulang byte-identik, dan memulihkan semua kode train tanpa
perubahan. Yang tidak dibuktikan: codec lain, kompresi, atau kompatibilitas
format versi selain ini.

## Metrik

Untuk satu baris, error rekonstruksi adalah jumlah kuadrat selisih pada 30
dimensi; `mse_mean` adalah rata-rata atas baris split itu, dihitung f64 atas
nilai f32 yang dihasilkan pipeline. `variance_explained` = 1 − SSE/SST
terhadap mean vektor split itu sendiri. Level 1/2/3 berarti rekonstruksi
memakai 1/2/3 level pertama.

Kontrol: codebook acak ber-seed tetap (`SplitMix64` seed
`0x5eed0a5100000003`) dengan bentuk 3 × 16 × 30, seragam pada `[−1, 1)`.
Kontrol ini sengaja sederhana: ia membuktikan latihan menangkap struktur,
bukan bahwa codebook ini mendekati codec terbaik.

## Hasil 10 seed (rata-rata ± SD)

MSE, level 3:

| Split | Baris | Hasil latihan | Kontrol acak | R² latihan |
|---|---:|---:|---:|---:|
| Train (fit) | 285 | 3,663 ± 0,129 | 28,716 | 0,878 |
| Validation | 85 | 6,660 ± 1,724 | 28,811 | 0,776 |
| Probability-calibration | 85 | 6,801 ± 1,519 | 29,327 | 0,774 |
| Conformal-calibration | 57 | 7,003 ± 1,739 | 28,957 | 0,767 |
| Final test | 57 | 6,212 ± 1,147 | 27,307 | 0,777 |

Progresi level pada final test:

| Level | MSE | R² | Perbaikan vs level sebelumnya |
|---:|---:|---:|---:|
| 1 | 12,060 ± 1,862 | 0,566 | — |
| 2 | 8,221 ± 1,464 | 0,705 | +0,139 R² |
| 3 | 6,212 ± 1,147 | 0,777 | +0,072 R² |

Kodebook menurunkan MSE 77,4 % dibanding kontrol acak pada final test
(rentang antar-seed 73,1–79,9 %). Pada train split angkanya 87,2 %, jadi ada
jarak overfit yang terlihat: 3,66 di train versus 6,21 di held-out. Jarak
itu tetap jauh lebih baik dari kontrol di split mana pun.

Perilaku kode: pada train split semua 16 entri terpakai di ketiga level; pada
final test 15, 15, dan 13 entri terpakai. Entri level 3 yang tidak terpakai di
test berarti codebook sedikit lebih halus daripada 57 baris test, bukan bahwa
entri itu rusak.

Sebaran error final test (seed 1337, level 3): median 3,29, p95 24,54,
RMSE per komponen 0,442. Distribusinya berekor panjang — sebagian kecil baris
jauh dari pusat mana pun.

## Tafsir dan batas

- **Bisa:** menunjukkan bahwa pipeline `train/` menghasilkan codebook yang
  deterministik, bit-identik dengan `train_codebooks` Rust, dan bahwa
  codebook itu merekonstruksi data nyata yang tidak dipakai melatihnya jauh
  lebih baik daripada codebook acak. Artefaknya memuat semua yang dibutuhkan
  `ResidualVq::new`, dan bentuk kanoniknya bisa disimpan lalu dimuat ulang
  dengan kode yang sama (dibuktikan pada 10 seed).
- **Belum bisa:** menyimpulkan bahwa tokenizer ini cukup untuk klasifikasi.
  Rekonstruksi yang baik tidak berarti kelas terpisah; tahap B tetap negatif
  karena alasan arsitektur dan metrik, bukan hanya tokenisasi. Probe itu
  kemudian diukur di `runs/017-tokenization-probe/`: akurasi pada fitur hasil
  rekonstruksi 0,9509 versus 0,9649 pada fitur asli (L3-E32), jadi kelas
  sebagian besar bertahan, tetapi NLL naik 0,119 → 0,201 dan Brier
  0,056 → 0,083. Kualitas probabilitas, bukan pemisahan kelas, yang paling
  banyak hilang.
- Satu dataset, 569 baris; final test 57 baris. Selisih antar-seed besar
  (SD 1,15 pada test MSE) karena tiap seed memilih baris train yang berbeda.
- Kontrol acak bukan pembanding VQ yang disetel; persentase perbaikan tidak
  boleh dibaca sebagai margin terhadap codec lain.
- Status Gate 4 tidak berubah: `[ ]`. Run ini tidak mempromosikan NCM dan
  tidak mengulang eksperimen yang sudah dinyatakan berhenti.

## Cara replay

```bash
./scripts/codebook.sh
# atau sebagian:
SEEDS="1337 1338" OUT=runs/012-codebook-reconstruction ./scripts/codebook.sh
python3 train/codebook.py --out /tmp/codebook --seeds 1337
```
