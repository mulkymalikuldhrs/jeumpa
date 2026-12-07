# Laporan tahap B — predictor NCM coarse-to-fine dan early exit

- Tanggal: 2026-12-06
- Tahap: ADR-0006 tahap B (NCM-2), gerbang Gate 4
- Perangkat: CPU x86-64, Linux, build `--release` (latensi), debug untuk tes
- Perintah: `OUT=runs/004-ncm-baseline ./scripts/ncm-sweep.sh`
  (seed 1337–1346, sintetis + WDBC)
- Bukti: `runs/004-ncm-baseline/{summary.json,replay.txt}` dan
  `runs/004-ncm-baseline/<tugas>/seed-<seed>/metrics.json` (20 berkas)
- Rancangan yang diikuti: `docs/ncm-stage-b.md`

## Catatan jalur berkas

Rancangan §7 menyebut `runs/004-ncm-baseline/`. Run pertama tahap B
(2026-12-05) disimpan di `runs/009-ncm-baseline/` karena nomor direktori
004 sudah dipakai sweep Gate 1/2 (`runs/004-seed-sweep/`). Pada
2026-12-06 harness yang sama dijalankan ulang ke
`runs/004-ncm-baseline/` agar path yang diminta rancangan terisi; angka
per seed identik dengan run 009, hanya latensi dan metadata sesi yang
berbeda. Tahap A tetap di `runs/008-ncm-tokenizer/`.

## Apa yang dibangun

`jeumpa-ncm::predictor` mengimplementasikan rancangan §1–§2:

- codebook residual-VQ 3 level × 16 entri, dilatih dengan k-means residual
  deterministik pada **train split saja** (inisialisasi dari baris train
  berjarak tetap, jarak kembar dimenangkan indeks terkecil);
- coarse head linear pada embedding level pertama;
- fine head satu hidden layer `tanh` (16 unit) pada `[e1, e2, e3, r]`;
- early exit bila `max p_coarse ≥ τ` **dan** margin `p(1) − p(2) ≥ m`;
- `τ`/`m` dipilih pada validation: exit rate tertinggi dengan selective
  risk coarse path ≤ risiko baseline pada validation. Bila tidak ada
  pasangan yang memenuhi, aturan dibuat mustahil dipenuhi (τ = m = 1,0)
  dan exit rate 0 dilaporkan apa adanya.

Temperature difit terpisah per path pada probability-calibration split;
conformal difit terpisah per path pada conformal-calibration split;
evaluasi hanya sekali pada final test.

Parameter gabungan yang benar-benar terhitung (bukan perkiraan tabel):
**530** pada sintetis (`d=4`) dan **3.472** pada WDBC (`d=30`).

## Hasil — sintetis (3 kelas, 120 sampel test per seed)

Rata-rata 10 seed, dengan interval 95 % percentile bootstrap atas seed
sebagai unit (10.000 resampel) dan rentang 10 seed.

| Path | Accuracy | Brier | NLL | ECE | Coverage | Set size | Abstain | Selective risk |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Coarse | 0,6708 | — | 0,7778 | — | — | — | — | — |
| Fine | 0,7067 | — | 0,7006 | — | — | — | — | — |
| Gabungan | 0,7025 | 0,4347 | 0,7507 | 0,0954 | 0,9117 | 1,872 | 0,2825 | 0,2433 |

Interval 95 % gabungan: accuracy 0,678–0,726; Brier 0,415–0,456; NLL
0,722–0,781; ECE 0,079–0,113; coverage 0,894–0,929. Rentang 10 seed:
accuracy 0,633–0,750, NLL 0,682–0,843. Exit rate rata-rata 0,689
(0,433–0,858).

## Hasil — WDBC (biner, 57 sampel test per seed)

| Path | Accuracy | Brier | NLL | ECE | Coverage | Set size | Abstain | Selective risk |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Coarse | 0,9211 | — | 0,2316 | — | — | — | — | — |
| Fine | 0,9544 | — | 0,2387 | — | — | — | — | — |
| Gabungan | 0,9509 | 0,0866 | 0,2277 | 0,0542 | 0,9263 | 0,963 | 0,0404 | 0,0382 |

Interval 95 % gabungan: accuracy 0,935–0,967; Brier 0,065–0,109; NLL
0,138–0,363; ECE 0,046–0,064; coverage 0,905–0,947. Exit rate rata-rata
0,474, tetapi rentangnya 0,000–1,000: lima seed memilih "tidak pernah
keluar" (τ = m = 1,0 karena coarse path tidak pernah memenuhi syarat
risiko), tiga seed keluar 0,68–0,82, satu seed keluar di semua sampel.

Dua kelemahan yang terlihat langsung dari angka, bukan disembunyikan:

- temperature fine path pada seed 1344 jatuh ke **0,080** dan NLL gabungan
  meledak ke 0,778 pada split 57 sampel itu;
- NLL fine path punya SD 0,271 dengan rentang 0,053–1,029, jadi rata-rata
  per-path di WDBC tidak stabil.

## Perbandingan dengan Gate 1/2 (pembanding tercatat, bukan dihitung ulang)

Pembanding adalah logistic regression 10 seed dari
`runs/004-seed-sweep/summary.json`; pada sintetis ia model terpilih di
10/10 seed, pada WDBC NLL-nya menang (0,1189 vs 0,1846) walau akurasinya
sama.

| Metrik | Gate 1/2 sintetis | NCM sintetis | Gate 1/2 WDBC | NCM WDBC |
|---|---:|---:|---:|---:|
| Accuracy | 0,7175 | 0,7025 | 0,9667 | 0,9509 |
| Brier | 0,3951 | 0,4347 | 0,0565 | 0,0866 |
| NLL | 0,6709 | 0,7507 | 0,1189 | 0,2277 |
| ECE (sesudah kalibrasi) | 0,1026 | 0,0954 | 0,0386 | 0,0542 |
| Coverage (nominal 0,90) | 0,8967 | 0,9117 | 0,9158 | 0,9263 |
| Selective risk | 0,2069 | 0,2433 | 0,0202 | 0,0382 |

Selisih NLL dan Brier jauh di luar satu stderr gabungan di kedua tugas
(Brier +0,040 ± 0,011 sintetis dan +0,030 ± 0,011 WDBC; NLL +0,080 ± 0,015
dan +0,109 ± 0,061). Jadi bukan noise.

## Latensi

Build `--release`, satu baris per panggilan, 50 pengulangan setelah
pemanasan, pada host ini saja:

| Path | p95 per baris |
|---|---:|
| Coarse | 0,37–0,54 µs sintetis; 1,13–1,70 µs WDBC |
| Fine | 0,85–1,18 µs sintetis; 2,83–3,30 µs WDBC |

Fine path memang lebih mahal daripada coarse, jadi early exit menurunkan
biaya per sampel yang keluar. Tetapi biayanya sudah mikro detik, dan
manfaat probabilitasnya negatif, sehingga penghematan ini tidak bisa
dipakai sebagai alasan mempertahankan NCM.

**Tambahan 2026-12-07.** Rancangan §4 juga meminta p50/p95 untuk batch
dan satu baris serta pembanding baseline pada harness yang sama; itu
diukur pada seed 1337 di `runs/013-ncm-latency/` tanpa mengubah berkas
ini. Hasilnya: baseline logistic (Rust, fitur mentah) p50 0,047 µs/baris
(sintetis) dan 0,078 µs/baris (WDBC), sedangkan NCM routed 0,944 dan
8,922 µs/baris — 20× dan 114× lebih lambat. Early exit karena itu tidak
pernah membuat NCM lebih murah daripada baseline, dan syarat §6 poin 5
tetap tidak terpenuhi.

## Gate 4

| Syarat (`docs/ncm-stage-b.md` §6) | Hasil |
|---|---|
| 1. Brier & NLL agregat tidak lebih buruk di luar noise | **gagal** — lebih buruk > 1 stderr di kedua tugas |
| 2. ECE < 0,15 dan coverage dalam ±0,03 dari 0,90 | lulus — ECE 0,095/0,054; coverage 0,912/0,926 |
| 3. Selective risk tidak lebih buruk dari Gate 2 | **gagal** — 0,243 vs 0,207 (sintetis), 0,038 vs 0,020 (WDBC) |
| 4. Parameter ≤ 40M dan ≤ 100k | lulus — 530 / 3.472 |
| 5. Ada manfaat yang jelas (Brier/NLL, latensi ≥ 20 % pada metrik setara, atau exit rate tinggi dengan metrik setara) | **tidak ada** — metrik lebih buruk; latensi turun hanya pada sampel yang keluar, tanpa metrik setara |

**Keputusan: berhenti.** NCM tahap B tidak dipromosikan. Sesuai aturan
"hasil negatif yang terukur tetap kontribusi", angka dan penyebabnya
disimpan di sini; Gate 4 tetap `[ ]` dan tidak ada pekerjaan lanjutan
(coarse-to-fine lebih dalam, level tambahan, atau head lebih besar) yang
dijustifikasi oleh data ini.

Kenapa hasilnya negatif, sejauh yang bisa dibaca dari angka: tokenisasi
residual-VQ membuang informasi yang dipakai logistic pada fitur mentah.
Pada sintetis, input adalah empat fitur Gaussian dengan pusat berjarak
1,2–1,4; codebook 16 entri acak tidak menangkap arah pemisah itu, sehingga
fine path pun berhenti di NLL 0,7006 — lebih baik dari coarse, tetap lebih
buruk dari logistic pada fitur mentah. Uji ini tidak memisahkan "NCM
sebagai gagasan" dari "codebook yang tidak dilatih dengan baik"; yang
terukur adalah implementasi ini pada dua tugas ini.

## Batas penggunaan

- Bisa: menunjukkan arah yang konsisten pada dua tugas dengan split sama
  — coarse-to-fine di atas token VQ tidak mengalahkan baseline, dan early
  exit menukar sebagian akurasi/NLL dengan latensi mikro detik.
- Belum bisa: menyimpulkan tentang NCM dengan codebook yang dilatih lebih
  baik, tugas yang lebih besar, atau predictor yang lebih dalam. Itu
  pekerjaan baru dan harus punya rancangan baru, bukan penyesuaian
  diam-diam pada ambang di sini.
- Jangan dipakai untuk: klaim bahwa NCM layak dipakai di produk, atau
  bahwa pendekatan ini gagal secara umum.

## Replay

```bash
SEEDS="1337 1338 1339 1340 1341 1342 1343 1344 1345 1346" \
OUT=runs/004-ncm-baseline ./scripts/ncm-sweep.sh
```

Skrip juga menjalankan `--replay` pada dua proses terpisah untuk seed
1337/sintetis dan membandingkan digest kode serta probabilitas; hasilnya
tersimpan di `runs/004-ncm-baseline/replay.txt` (kedua baris identik).

Replay lintas lingkungan ada di `runs/010-replay-cross/`: rustc 1.88.0
menghasilkan baris replay yang sama persis dengan 1.100.1, sedangkan
`wasm32-wasip1` mempertahankan kode dan medan keputusan tetapi menggeser
digest probabilitas (libm berbeda; metrik agregat ≤5e-5 pada seed 1337).
