# ADR-0006 — Urutan pengerjaan NCM, Laya, dan Kronos

- Status: diterima
- Tanggal: 2026-12-03
- Prinsip: #1, #4, #5, #6, #8

## Konteks

Fase 1–3 sudah memberi baseline probabilitas yang terukur (Gate 1 lulus,
Gate 2 lulus dengan batas, Gate 3 lulus dengan batas). Evaluasi itu
berjalan di atas
WDBC, dataset diagnosis kanker payudara. WDBC adalah **kendaraan evaluasi**:
ia memberi label nyata, lisensi jelas, dan split lima arah, tetapi domain
medis bukan arah produk Jeumpa. Tidak ada rencana menambah dataset medis
baru, dan tidak ada fitur medis yang menjadi ketergantungan crate mana pun.

Tiga kandidat berikutnya sudah disebut di roadmap dengan status berbeda:

- **NCM** — crate `jeumpa-ncm` sudah ada di workspace tetapi masih kerangka
  kosong. Di repo ini NCM berarti **Next-Concept Model**: tokenizer dan
  generator konsep bertahap (coarse-to-fine), sesuai docstring crate.
  Sebelumnya `docs/glossary.md` menyebutnya "Non-autoregressive Concept
  Model", sehingga satu singkatan punya dua arti. ADR ini menetapkan
  definisinya.
- **Laya** (`NandhaKishorM/laya`, Apache-2.0) — decision engine
  non-autoregresif: satu forward pass menghasilkan keputusan bertipe dengan
  probabilitas terkalibrasi, conformal set, abstain, dan unbound flag, dalam
  100+ bahasa. Implementasinya Python + PyTorch dengan checkpoint LLM beku.
- **Kronos** (`shiyu-coder/Kronos`, AAAI 2026) — foundation model untuk
  K-line finansial (OHLCV), dengan model zoo di Hugging Face. Relevan hanya
  untuk Fase 5 (market), bukan untuk tugas klasifikasi tabular.

Dua kendala piagam langsung berlaku. Pertama, jalur keputusan harus Rust dan
offline, sedangkan Laya dan Kronos hanya tersedia sebagai kode Python dengan
bobot besar. Kedua, plafon 40 juta parameter dihitung dari model neural yang
dimuat bersama dalam satu konfigurasi inference; checkpoint Laya yang
berbasis LLM beku jauh melewati plafon itu, dan Kronos hanya layak jika
varian terkecilnya masih di bawah plafon.

## Keputusan

Pengerjaan dilakukan berurutan, satu jalur per waktu, dan setiap jalur hanya
lanjut jika hasil held-out-nya terukur.

1. **NCM lebih dulu, seluruhnya di Rust.** `jeumpa-ncm` menjadi implementasi
   nyata Next-Concept Model: tokenizer residual-VQ dan predictor
   coarse-to-fine, tanpa dependensi jaringan dan tanpa `unsafe`. NCM adalah
   satu-satunya kandidat yang bisa memenuhi bentuk akhir produk (Rust,
   offline, ≤40M parameter).
2. **Laya hanya sebagai pembanding eksternal di `train/`.** Ia tidak masuk
   jalur keputusan dan tidak menjadi dependensi crate Rust mana pun. Yang
   diambil dari Laya adalah protokol evaluasinya dan angka pembanding pada
   tugas yang sama. Setiap pemakaian mencatat versi paket, lisensi,
   jumlah parameter, dan tidak menyimpan bobot di repo.
3. **Kronos menyusul di Fase 5, bukan default.** Kronos hanya diuji setelah
   Fase 5 punya data OHLCV berlisensi, split kronologis, dan baseline per
   horizon. Statusnya pembanding, sesuai blueprint, dan tidak mengubah
   keputusan bahwa prediksi harus berupa distribusi, bukan hanya arah.
4. **Tidak ada jalur yang naik pangkat tanpa bukti.** NCM, Laya, dan Kronos
   tetap kandidat riset sampai ada perbandingan held-out yang menunjukkan
   manfaat atau trade-off yang dapat diterima, sesuai ADR-0005.

## Rencana bertahap

| Tahap | Isi | Bukti yang harus ada | Gerbang |
|---|---|---|---|
| A · NCM-1 | Tokenizer residual-VQ deterministik di `jeumpa-ncm`: codebook, encode/decode, tes kontrak | Tes unit untuk round-trip, kode stabil antar-jalan, dan penolakan input non-finite | Tes hijau, tanpa klaim metrik |
| B · NCM-2 | Predictor coarse-to-fine dan early exit, lalu bandingkan Brier, NLL, ECE, coverage, set size, abstain, dan latency terhadap baseline Gate 1 | `runs/004-ncm-baseline/` (`REPORT.md`, `summary.json`, dan `<tugas>/seed-<seed>/metrics.json` untuk 20 run) pada tugas sintetis, dengan WDBC sebagai kendaraan kedua bila relevan; run pertama 2026-12-05 ada di `runs/009-ncm-baseline/` | Gate 4: hanya lulus jika ada manfaat atau trade-off yang jelas, parameter gabungan ≤40M |
| C · Laya | Harness `train/` yang menjalankan Laya pada fixture yang sama, dengan versi dan lisensi dipin | Tabel pembanding di `runs/`, catatan parameter dan lisensi, ADR tetap melarang masuk jalur keputusan | Keputusan lanjut/hentikan berbasis angka, bukan kesan |
| D · Kronos | Dataset OHLCV berlisensi, baseline per horizon, split kronologis, anti-lookahead, lalu Kronos varian terkecil sebagai pembanding | `runs/` untuk Fase 5, termasuk spread/fee/slippage dan risk gate terpisah | Gate 5; tidak ada live execution |
| E · Keputusan | Tinjau hasil tiap tahap sebelum tahap berikutnya dimulai | Ringkasan lulus/hentikan per jalur | Tidak ada penggabungan otomatis ke inti |

Urutan A → B → C → D tidak boleh dilompati, karena C dan D membutuhkan
protokol evaluasi dan baseline yang sama; membandingkan Laya atau Kronos
dengan baseline yang belum stabil hanya menghasilkan angka yang tidak dapat
ditafsirkan.

## Konsekuensi

- `jeumpa-ncm` berubah dari kerangka kosong menjadi crate berisi kode dan
  tes; `docs/architecture.md` dan `USABLE.md` crate itu harus ikut diperbarui
  saat tahap A selesai.
- Laya dan Kronos menambah ketergantungan Python **hanya** di `train/`, dan
  bobot model tidak disimpan di repo: yang dicatat adalah nama, versi, hash,
  dan lisensi.
- Glosarium memakai satu definisi NCM: Next-Concept Model.
- WDBC tetap dipakai sebagai kendaraan benchmark Gate 1/2 yang sudah ada;
  tidak ada dataset medis baru yang ditambahkan.
- Batas 40M, larangan `unsafe`, dan aturan offline tidak berubah.

## Alternatif yang ditolak

- **Mengerjakan Laya lebih dulu** karena konsepnya paling dekat dengan
  Jeumpa: ditolak karena jalur keputusan harus Rust dan offline, dan
  checkpoint-nya melewati plafon parameter. Laya tetap berguna sebagai
  pembanding, bukan sebagai inti.
- **Menjalankan ketiganya paralel**: ditolak karena tidak ada baseline
  pembanding yang stabil, sehingga hasilnya tidak dapat dibandingkan.
- **Menambah dataset medis baru untuk memperkuat Gate 2**: ditolak karena
  domain medis bukan arah produk dan tidak menambah bukti tentang NCM, Laya,
  atau Kronos.

## Revisi (2026-12-08)

Tahap B sudah dijalankan dan **dihentikan**. Predictor coarse-to-fine dan
early exit diukur pada 10 seed sintetis + WDBC (`runs/004-ncm-baseline/`,
run pertama `runs/009-ncm-baseline/`): NLL 0,751/0,228 versus 0,671/0,119
untuk baseline Gate 1, Brier lebih buruk di luar satu stderr, selective
risk 0,2433/0,0382 versus 0,2069/0,0202. Parameter gabungan 530/3.472 lolos
batas ≤40M dan ≤100k, tetapi syarat manfaat pada §6 rancangan tidak
terpenuhi, jadi Gate 4 tetap `[ ]` dan tidak ada model NCM yang lebih besar
yang dilanjutkan dari data ini. Catatan ini tidak mengubah urutan A→B→C→D
untuk jalur lain: tahap C (Laya) sudah dijalankan dan berhenti sebagai
kolaps (`runs/007-laya-comparison/`), sedangkan tahap D belum punya angka
model.

Rujukan bukti tahap B yang benar adalah berkas di dalam direktori run,
bukan `metrics.json` di akar direktori: 20 berkas
`<tugas>/seed-<seed>/metrics.json`, `summary.json`, dan `REPORT.md`.
