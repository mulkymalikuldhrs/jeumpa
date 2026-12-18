<p align="center">
  <img src="../../assets/banner.svg" alt="Jeumpa — predictive · concept · decision" width="100%">
</p>

<h1 align="center">Jeumpa</h1>
<p align="center"><b>Mesin kecerdasan probabilistik kecil. Probability-first. CPU-first. Offline-first.</b></p>

<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="README.id.md">Indonesia</a> ·
  <a href="README.ace.md">Aceh</a> ·
  <a href="README.zh.md">中文</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.ja.md">日本語</a>
</p>

---

## Apa itu Jeumpa?

Jeumpa adalah mesin prediksi probabilistik dan pengambilan keputusan terstruktur. Ia menerima observasi terstruktur lalu menghasilkan distribusi probabilitas, estimasi ketidakpastian, prediction set, dan keputusan yang dapat dibaca mesin.

Jeumpa **bukan chatbot**. LLM dan generasi bahasa bukan inti produk atau prasyarat jalur keputusan v1. Prioritasnya adalah probabilitas yang dapat diukur, dikalibrasi, direproduksi, dan diuji.

Jika bukti tidak cukup atau input berada di luar distribusi yang didukung, Jeumpa boleh melakukan **abstain**: tidak memberikan keputusan.

## Arah utama

**Probability-first. Maksimal 40 juta parameter.**

40 juta adalah batas keras gabungan seluruh parameter neural yang aktif bersama dalam satu konfigurasi inference, bukan target ukuran dan bukan kuota terpisah per komponen. Model awal harus sekecil mungkin selama mampu menyelesaikan tugas dengan hasil terukur.

Urutan pembangunan:
1. Fondasi numerik dan baseline prediktor transparan.
2. Evaluasi probabilitas, calibration, uncertainty, conformal prediction, dan abstain.
3. Inference Rust serta parity Python → ONNX → Rust.
4. NCM/hierarchical predictor hanya jika unggul pada data held-out.
5. Ekstensi domain seperti time-series dan market forecasting.
6. Serving dan agent tooling setelah core stabil.

Attention dan model hierarkis tetap menjadi opsi riset; keduanya bukan prasyarat mesin probabilitas.

## Batas dan status

| Batas | Nilai | Status |
|---|---:|---|
| Total parameter neural yang aktif bersama | ≤40M | batas desain |
| Jalur inference cepat | <500 ms pada CPU 8 GB | diukur pada host lebih kecil: p95 0,0136 ms (linear) dan 0,0698 ms (MLP) per batch 57 baris di 2 vCPU/4 GiB; perangkat acuan 8 GB belum diukur |
| Calibration ECE | <0,15 | rata-rata 10 seed 0,103 (sintetis) dan 0,039 (WDBC) pada test, 15 bin; seed 1337 memberi 0,101/0,018 |
| Peak RAM | <1,5 GB | diukur 5.524 KB dan 6.176 KB `VmRSS` di host yang sama; perangkat acuan 8 GB belum diukur |
| Network di `jeumpa-core` | nol | aturan arsitektur |
| `unsafe` pada v1 | tidak digunakan | aturan proyek |

**Fase 0 — fondasi numerik telah lulus.** Bukti XOR tersedia di
`runs/000-baseline/metrics.json`: 2.000 epoch, learning rate 0,5,
seed 42, 17 parameter, 4/4 benar. Error akhir tepat nol pada presisi
`f32` karena tanh menjenuh; itu artefak tugas empat titik, bukan klaim
akurasi umum.

**Fase 1 — probability baseline lulus pada tugas sintetis.** Prior,
logistic regression, dan MLP kecil dibandingkan di
`runs/001-probability-baseline/metrics.json`: accuracy test 0,275 / 0,675
/ 0,625, NLL 1,1032 / 0,7272 / 0,8577. Model terpilih adalah logistic
regression, bukan MLP. Itu satu seed; pada sweep 10 seed
(`runs/004-seed-sweep/`) akurasi model terpilih rata-rata 0,7175
(0,6250–0,8167) dengan NLL 0,6709, validasi tetap memilih logistic di
10/10 seed, dan NLL logistic (0,6709) lebih baik dari MLP (0,7716).
Tugas sintetis ini juga punya batas akurasi: pusat kelasnya hanya terpisah
sekitar 1,85 simpangan baku, jadi pengklasifikasi Bayes pun cuma mencapai
0,7165 (`runs/018-bayes-ceiling/`). Rata-rata 0,7175 berarti sudah di
batas, dan tidak ada model yang bisa melewati 0,72 tanpa mengubah data.

Temperature scaling pada seed 1337 (T = 1,183) menurunkan NLL test
0,7272 → 0,7173 dan Brier 0,4362 → 0,4315, tetapi ECE naik 0,0979 →
0,1009. Split-conformal pada nominal 0,90 menghasilkan coverage 0,9083
dengan rata-rata set 1,80. Pada 10 seed, T rata-rata 1,039
(0,847–1,187), NLL turun 0,6709 → 0,6650 di 8/10 seed, tetapi ECE
0,0986 → 0,1026 juga naik; pergeseran +0,004 itu lebih kecil dari SD
antar-seed ECE (0,017), jadi arahnya tidak dapat disimpulkan. Coverage
10 seed 0,8967 (0,8333–0,9333) dengan set 1,615, dan 4/10 seed berada di
bawah nominal.

**Fase 1 juga diulang pada data nyata.** WDBC (UCI ID 17, CC BY 4.0, 569
sampel, 30 fitur) memberi accuracy test 0,982 untuk logistic regression
dan 0,965 untuk MLP; NLL 0,0484 lawan 0,0930. Model terpilih tetap
logistic. Temperature T = 0,399 justru mempertajam probabilitas dan
menurunkan NLL ke 0,0291 serta ECE dari 0,0393 ke 0,0184, tetapi
conformal menghasilkan 6 set kosong dari 57 sampel test; policy abstain
sekarang memperlakukan set kosong sebagai abstain, jadi 6 dari 57 sampel
abstain dan selective risk pada 51 yang dijawab adalah 0. Rincian:
`runs/002-wdbc-baseline/REPORT.md`.

Angka itu juga satu split. Pada 10 seed akurasi 0,9667
(0,9123–1,0000) dan NLL 0,1459; validasi memilih logistic 6/10 dan MLP
4/10, akurasi rata-rata kedua arsitektur sama (0,9649), dan hanya NLL
yang memisahkan (0,1189 lawan 0,1846). Temperature rata-rata 1,672
(0,399–3,341) menurunkan NLL 0,1459 → 0,1074 di 8/10 seed tetapi ECE
0,0365 → 0,0386 naik. Conformal 10 seed: coverage 0,9158
(0,7895–0,9825), 0–11 set kosong per split (rata-rata 3,7), 2/10 seed di
bawah nominal; abstain 6,5% (0–19,3%) dengan selective risk 0,0202 dan
akurasi 0,9798 pada sampel yang dijawab.

Interval kepercayaan 95 % untuk rata-rata 10 seed dihitung dengan
percentile bootstrap (10.000 resampel, seed/split sebagai unit; hasilnya
replayable) dan disimpan di `summary.json`: sintetis accuracy 0,718
(0,685–0,751), NLL 0,671 (0,624–0,717), ECE 0,103 (0,093–0,113), coverage
0,897 (0,876–0,916); WDBC accuracy 0,967 (0,951–0,981), NLL 0,146
(0,088–0,206), ECE 0,039 (0,029–0,048), coverage 0,916 (0,883–0,942).
Interval ini hanya meresampel 10 split yang dijalankan, bukan jaminan
populasi. Varians prosedur split sudah diukur terpisah pada 5 lipatan ×
5 pengulangan (`runs/014-repeated-kfold/`): bootstrap 10 seed lebih sempit
2,1–2,5× untuk ECE dan coverage, 1,4–1,6× untuk NLL, dan hampir sama untuk
accuracy.

Reliability bins kini tersimpan di `metrics.json`. Baseline OOD/unbound
memakai ambang pada target false-positive 0,05: pada test WDBC detektor
confidence menandai 6 dari 57 sampel (FPR 0,105) dan detektor jarak fitur
4 dari 57 (0,070). Set OOD kini data nyata: **WDBC Prognostic** (UCI ID
16, CC BY 4.0), 30 fitur inti sel yang sama dengan pasien dan endpoint
berbeda. Karena 156 dari 198 barisnya mengulang vektor fitur WDBC, baris
itu dibuang saat evaluasi dan tersisa 42 kasus; confidence mendeteksi
2/42 (FNR 0,952) dan jarak fitur 6/42 (FNR 0,857). Pada 10 seed FPR
rata-rata 0,046 dan 0,065. Deteksi eksternal gabungan 0,029 (rentang per
seed 0–0,048) dan 0,143 (0,048–0,262), yaitu FNR 0,971 dan 0,857. Pada pergeseran nyata,
kedua detektor hampir buta.

Fase 3 sudah terukur: kepala keputusan ada sebagai pustaka dan keluarannya
lolos `schemas/decision.schema.json`; parity ONNX/Rust lulus pada toleransi
1e-5, replay lintas proses identik, p95 0,0136/0,0698 ms per batch 57 baris,
dan peak RAM 5.524/6.176 KB pada host 2 vCPU/4 GiB. Validasi keluaran terhadap skema keputusan sudah ada di CLI `decide` dan
`POST /decision`; yang belum ada adalah envelope `state`/`question`, model
time-series, dan serving produksi. Snapshot ini juga
tidak memuat implementasi attention maupun crate `jeumpa-aceh`;
dokumentasi lama menyebutnya ada, dan itu keliru. `main` dibaca pada
2026-12-10 di ketiga host dan mengembalikan commit yang sama di GitHub,
Codeberg, dan GitLab; setiap push berupa fast-forward dan tidak ada force
push. Branch `gate3-replay-offline` dibaca pada hari yang sama dengan
`git ls-remote` dan bernilai `414da23` di GitHub, GitLab, Codeberg, dan
`origin` — commit yang sama dengan ref lokal, dan merupakan ancestor dari
`main`. Baca ulang hash itu sebelum mengutipnya (`docs/mirrors.md`).

## Pakai sekarang

Ada CLI kecil (`jeumpa-serve predict`) dan endpoint HTTP kecil
(`POST /predict`). API keputusan yang divalidasi skema sudah ada lewat
`decide` dan `POST /decision`, dan Gate 6 lulus dengan batas. Bagian lain
yang sudah jalan adalah library Rust, CLI itu, dan contoh yang
mereproduksi run tercatat. Daftar periksa rilis: `docs/release.md`.
Semua perintah ini berjalan offline dan hanya butuh toolchain Rust:

```bash
cargo test --all                                               # semua tes
./scripts/verify.sh                                            # fmt, clippy, tes, dokumen
cargo run --release -p jeumpa-core   --example xor_baseline     # Gate 0
cargo run --release -p jeumpa-decide --example wdbc_baseline    # Gate 1–2
./scripts/gate3.sh                                             # parity, replay, latency
```

CLI memuat bundle tercatat dan menilai satu baris fitur mentah:

```bash
# satu baris JSON berisi 30 angka dari baris pertama WDBC
printf '{"features":[%s]}\n' "$(sed -n 2p data/wdbc/wdbc.csv | cut -d, -f2-)" \
  | cargo run --release -p jeumpa-serve -- predict --bundle runs/002-wdbc-baseline
```

Keluarnya satu baris JSON berisi `probabilities`, `prediction`, dan
`prediction_index`. Tanpa `--json`, baris dibaca dari standard input.
Input yang salah keluar dengan kode 2. Tidak butuh jaringan.

Latensi jalur CLI sudah diukur di `runs/021-cli-latency/`. Pada sandbox
Linux 4 vCPU dan 8 GiB (gVisor) dengan bundle WDBC 62 parameter, muat
bundle 0,082 ms pada p50 (p95 0,119 ms), satu baris `predict` 0,0038 ms,
satu baris `decide` 0,0257 ms, dan satu proses penuh 3,19 ms (`predict`)
atau 3,30 ms (`decide`) pada p50, dengan selisih sampai ±0,7 ms antar tiga
kali jalan. Host ini bukan host `runs/006-replay-latency-offline/`
(2 vCPU, 4 GiB), jadi bandingkan bentuknya, bukan angka mutlaknya, dan
pakai rentang, bukan satu angka proses.

Self-training berjalan offline dan tidak mengubah model yang dilayani
sendiri. `./scripts/self-train.sh` membangun replay dari interaksi, memberi
label semu pada baris tanpa label hanya dari prediksi model saat ini
(probabilitas teratas ≥ 0,90), melatih kandidat softmax regression,
mengekspornya ke ONNX, lalu mempromosikannya hanya bila kandidat lebih baik
dari bundle yang dilayani pada data berlabel asli: Brier dan NLL lebih
rendah, ECE di bawah 0,15. Jalan pertama (`runs/028-self-training/`) menahan
kandidat: pada 57 baris test WDBC bundle layanan mendapat Brier 0,0198 /
NLL 0,0291 / ECE 0,0184 dan kandidat 0,0231 / 0,0325 / 0,0180, akurasi sama
0,9825. Jadi bundle layanan tetap `runs/002-wdbc-baseline`; lihat
[`docs/self-training.md`](../self-training.md).

Prediksi yang sama tersedia lewat HTTP:

```bash
cargo run --release -p jeumpa-serve -- serve \
  --bundle runs/002-wdbc-baseline --addr 127.0.0.1:8080
curl -X POST --data-binary "$(printf '{"features":[%s]}' \
  "$(sed -n 2p data/wdbc/wdbc.csv | cut -d, -f2-)")" \
  http://127.0.0.1:8080/predict
```

`POST /predict` menerima satu baris JSON dan mengembalikan satu objek
JSON, sama dengan keluaran CLI. Input salah dijawab 400 dengan field
`error`. Server hanya memakai standard library dan tidak membuka
koneksi keluar.

Alat lain bisa memanggil prediksi yang sama lewat protokolnya sendiri:
`POST /v1/chat/completions` dan `POST /v1/completions` (OpenAI, vLLM,
llama.cpp), `POST /v1/messages` (Anthropic), serta `POST /api/chat`,
`POST /api/generate`, `GET /api/tags` (Ollama), dan `POST /v1/systemone`
(System One, Kev/Jev). Semuanya membaca baris
JSON dari prompt atau pesan pengguna, lalu menjawab dengan nama kelas.
Ini bukan model bahasa: tidak ada generasi teks bebas. Cara pasang,
Docker, systemd, dan contoh per protokol ada di
[`docs/deploy.md`](../deploy.md). Konfigurasi yang berfungsi untuk opencode,
NullClaw, dan ZeroClaw ada di [`docs/integrations.md`](../integrations.md).

Setiap contoh menulis ulang `runs/<sesi>/metrics.json` miliknya. Pada
2026-12-10 kedua contoh di atas mereproduksi berkas yang sudah di-commit
tanpa selisih. `./scripts/gate3.sh` juga butuh data terpin di `data/`.
`./scripts/sync-remotes.sh main --check` melaporkan selisih cermin dan
butuh `GH_TOKEN`, `GL_TOKEN`, dan `CB_TOKEN` di environment. Daftar
perintah: [`docs/testing.md`](../testing.md).

## Alur arsitektur

```
input terstruktur
    ↓
codec / feature encoder
    ↓
probabilistic predictor
    ↓
calibration
    ↓
uncertainty + conformal prediction
    ↓
decision head + abstain policy
    ↓
output terstruktur
```

Predictor mengestimasi hasil. Calibration menguji reliabilitas
probabilitas. Conformal membentuk prediction set berdasarkan asumsi
metode. Decision head menerapkan aturan keputusan. Risk gate membatasi
tindakan lanjutan.

## Roadmap

| Fase | Isi | Status |
|---|---|---|
| 0 · Fondasi | tensor, ops, Linear/MLP, XOR | **lulus** |
| 1 · Probability baseline | distribusi binary/multiclass, logistic regression, MLP kecil, Brier/NLL | **lulus (sintetis + data nyata WDBC)** |
| 2 · Calibration & uncertainty | temperature scaling, ECE, reliability, conformal, abstain, OOD | **lulus dengan batas**: semua terukur; OOD pada kohort eksternal nyata, tetapi kedua detektor masih lemah (FNR 0,971/0,857) |
| 3 · Rust inference | ONNX, parity, replay, latency/RAM | **lulus dengan batas**: parity 1e-5, replay lintas proses identik, p95 0,0136/0,0698 ms dan ~6 MB RAM, replay offline identik; host 2 vCPU/4 GiB dan graph kecil |
| 4 · Hierarchical/NCM | model bertingkat hanya jika terbukti bermanfaat | riset opsional: Tahap A terukur (`runs/008-ncm-tokenizer/`); Tahap B diukur pada 10 seed dan **dihentikan** — NLL 0,751/0,228 versus 0,671/0,119 untuk baseline Gate 1, jadi Gate 4 tetap terbuka (`runs/004-ncm-baseline/`, kanonik; arsip run pertama di `runs/009-ncm-baseline/`). Sapuan ukuran codebook (`runs/016-codebook-size-sweep/`) menurunkan MSE test di setiap langkah pada 10/10 seed (13,49 pada 1 level × 8 entri menjadi 5,28 pada 3 × 32, 2.880 parameter), tetapi imbalan per parameter turun sekitar 23 kali, dan 3 level × 8 entri (720 parameter, MSE 7,65) mengalahkan 1 level × 32 entri (960 parameter, MSE 10,66). Probe kelas (`runs/017-tokenization-probe/`) mempertahankan akurasi 0,9509 versus 0,9649 pada fitur asli, tetapi NLL memburuk menjadi 0,201 dari 0,119 dan Brier menjadi 0,083 dari 0,055 |
| 5 · Domain extension | time-series/market, backtest, anti-leakage, risk gate | **berjalan**: target, horizon (5/60/1.440 menit), split kronologis per tahun dengan embargo satu hari (`runs/015-phase5-split/`), baseline logistic (`runs/019-phase5-baseline/`), serta backtest berbiaya fee/spread/slippage/latency dengan metrik per tahun dan bendera drift/kegagalan (`runs/030-phase5-backtest/`) sudah terukur. Biaya dasar rugi di ketiga horizon. Risk gate ada sebagai pustaka murni (`jeumpa_market::risk`), tetapi coverage, abstain, dan temperature scaling belum diukur; Gate 5 tetap `[ ]` |
| 6 · Serving | structured API dan CLI; WASM belakangan | **lulus dengan batas**: `jeumpa-serve predict` dan `POST /predict` memuat bundle lalu menilai satu baris JSON; `decide` dan `POST /decision` mengeluarkan objek keputusan yang diperiksa terhadap `schemas/decision.schema.json` (77 tes, empat lewat soket sungguhan, termasuk dua permintaan bersamaan); jalur keputusan berjalan di `unshare -rn` (`runs/022-decision-offline/`). Envelope `state`/`question`, batas jumlah koneksi, TLS, akun per pengguna, batas laju, dan WASM belum ada; satu kunci API bersama sudah ada |
| 7 · Agent tools | sandbox, diff review, audit log | **kerangka lulus dengan batas**: `jeumpa-agent` membatasi satu akar direktori, menulis unified diff untuk setiap perubahan, menolak apply tanpa review, dan menyimpan audit log berantai SHA-256 (`runs/023-agent-sandbox/`). Loop pemilih tindakan berbasis aturan memilih usul, review, terapkan, atau berhenti dari audit log, dan hanya meng-approve jalur di `--allow` (`runs/024-action-loop/`, 34 tes) |

Daftar tugas: [`TODO.md`](../../TODO.md). Syarat gate:
[`docs/criteria.md`](../criteria.md). Keputusan: [`docs/adr/`](../adr/).

## Aturan teknis

- Rust untuk core, inference, dan serving.
- Python hanya di `train/`; ONNX menjadi kontrak ekspor.
- Jalur keputusan v1 tidak membutuhkan LLM atau jaringan.
- Training dan promosi model dilakukan offline; tidak ada perubahan bobot diam-diam.
- Train, validation, probability-calibration, conformal-calibration,
  dan final test wajib dipisah.
- Prediksi bukan perintah transaksi. Tidak ada eksekusi uang nyata otomatis.

Dokumen utama dan versi paling lengkap: [`README.md`](../../README.md).
Lisensi Apache-2.0.

## Kontribusi

Kontribusi datang lewat pull request ke branch `main`. Langkah lengkap,
aturan commit, dan daftar periksa PR ada di [`CONTRIBUTING.md`](../../CONTRIBUTING.md).
Laporkan masalah lewat templat di `.github/ISSUE_TEMPLATE/`. Kode etik:
[`CODE_OF_CONDUCT.md`](../../CODE_OF_CONDUCT.md). Nama kontributor dicatat
di [`CONTRIBUTORS.md`](../../CONTRIBUTORS.md).
