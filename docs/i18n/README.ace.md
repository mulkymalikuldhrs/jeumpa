# Jeumpa — Probability-first

Jeumpa nyo mesin prediksi probabilitas ngon keputusan nyang terstruktur.
Jeumpa geuteurimong input nyang teuratur, geupeuwoe distribusi
probabilitas, ukuran ketidakpastian, prediction set, ngon keputusan
nyang jeuet geubaca lé kode.

Jeumpa **kon chatbot**. Generasi basa kon inti produk dan kon syarat
keu jalur keputusan versi pertama.

Meunyoe bukti hana cukup atawa input di luwa distribusi nyang geudukung,
Jeumpa jeuet **abstain** — geujaweub "hana tu-oh". Abstain nyan salah
saboh hasil nyang sah.

## Arah utama

**Probability-first. Batas maksimal 40 juta parameter.**

40 juta nyan batas gabungan parameter neural nyang aktif meusajan
dalam saboh konfigurasi inference (encoder, predictor, ngon learned
head), kon target ukuran model dan kon kuota tunggal keu tiep komponen.
Model pertama harus ubeut that di yup batas nyan.

Urutan pembangunan:
1. Fondasi numerik dan baseline predictor nyang transparan.
2. Evaluasi probabilitas, calibration, uncertainty, conformal, abstain.
3. Inference Rust dan parity Python → ONNX → Rust.
4. NCM/hierarchical hanya meunyoe hasil uji held-out leubeh get.
5. Ekstensi time-series/pasar.
6. Serving dan agent tools setelah core stabil.

Attention ngon model hierarchical tetap jeuet pilihan riset; duwa-duwa
kon syarat keu mesin probabilitas.

## Batas ngon keadaan

| Batas | Nilai | Keadaan |
|---|---:|---|
| Parameter neural gabungan saboh konfigurasi | ≤40M | batas keras, geuuji lé tes |
| Inference CPU 8 GB | <500 ms | geu-ukur bak host nyang leubeh ubeut: p95 0,0136 ms (linear) ngon 0,0698 ms (MLP) per batch 57 baris bak 2 vCPU/4 GiB; perangkat acuan 8 GB goh geu-ukur |
| Calibration ECE | <0,15 | rata-rata 10 seed 0,103 (sintetis) ngon 0,039 (WDBC) bak test, 15 bin; seed 1337: 0,101/0,018 |
| RAM puncak | <1,5 GB | geu-ukur 5.524 KB ngon 6.176 KB `VmRSS` bak host nyang saban; perangkat acuan 8 GB goh geu-ukur |
| Jaringan bak `jeumpa-core` | hana | aturan arsitektur |
| `unsafe` | hana bak v1 | aturan proyek |

## Keadaan jinoe

- **Fase 0 (fondasi numerik) ka lulus.** Lam `jeumpa-core` ka na operasi
  matriks, RNG deterministik, SHA-256, dense layer, ngon MLP ngon
  backprop tuléh droeue ngon peuriksa gradien.
- **Fase 1 (baseline probabilitas) lulus bak tugas sintetis.** Prior,
  softmax regression, ngon MLP ubeut geubandeng lam
  `runs/001-probability-baseline/metrics.json`: Brier, NLL, accuracy,
  confusion matrix, lime bagoe split, ngon ECE nyang geuukô.
- Bukti XOR na bak `runs/000-baseline/metrics.json`: 2.000 epoch,
  learning rate 0,5, seed 42, 17 parameter, 4/4 beutoi. Eror akhee
  saban that ngon nol bak `f32` sabab tanh meujeuh; nyan akibat tugas
  peuet titik, kon klaim akurasi.
- Bak baseline sintetis, model nyang geupiléh nyan softmax regression,
  kon MLP: test accuracy 0,675 lawan 0,625, NLL 0,727 lawan 0,858.
  Model nyang leubeh rayek hana otomatis leubeh get. Bak 10 seed
  (`runs/004-seed-sweep/`), akurasi model nyang geupiléh rata-rata 0,7175
  (0,6250–0,8167) ngon NLL 0,6709; validasi tetap geupiléh softmax
  regression 10/10, ngon NLL 0,6709 lawan MLP 0,7716. Tugas sintetis nyoe
  na cit batas akurasi: pusat kelas jih hanya geupeucré saboh 1,85
  simpangan baku, jadi pengklasifikasi Bayes pun cuma 0,7165
  (`runs/018-bayes-ceiling/`). Rata-rata 0,7175 nyan ka di batas, dan hana
  model nyang jeuet leuwat 0,72 tanpa geuubah data.
- Temperature scaling (T = 1,183) geupeutren test NLL 0,727 → 0,717
  ngon Brier 0,436 → 0,432, tapi ECE naik 0,0979 → 0,1009. Calibration
  kon selalu peubagot tiep metrik, ngon 120 sampel test nyan ubeut that.
  Bak 10 seed, T rata-rata 1,039 (0,847–1,187), NLL 0,6709 → 0,6650 bak
  8/10 seed, tapi ECE 0,0986 → 0,1026 naik; peubahan +0,004 nyan leubeh
  ubeut nibak SD antar-seed ECE (0,017), jadi arah hana jeuet geupeusimpul.
- Split-conformal nominal 0,90: coverage 0,908, rata-rata ukuran
  prediction set 1,80 (120 sampel test). Bak 10 seed: coverage 0,8967
  (0,8333–0,9333), set 1,615, ngon 4/10 seed di yup nominal.
- **Fase 1 geuulang bak data nyata.** WDBC (UCI ID 17, CC BY 4.0, 569
  sampel, 30 fitur): accuracy test 0,982 keu logistic dan 0,965 keu MLP,
  NLL 0,0484 lawan 0,0930; model nyang geupiléh tetap logistic. Temperature
  T = 0,399 geupeutajam probabilitas: NLL turun u 0,0291, ECE 0,0393 →
  0,0184, tapi conformal geupeuwoe 6 set kosong dari 57 sampel test.
  Policy abstain jinoe geupeuwoe set kosong seubagai abstain: 6 dari 57
  sampel abstain, selective risk 0 bak 51 nyang geujaweub.
  Rincian: `runs/002-wdbc-baseline/REPORT.md`. Bak 10 seed: akurasi
  0,9667 (0,9123–1,0000), NLL 0,1459; validasi geupiléh logistic 6/10
  ngon MLP 4/10, akurasi rata-rata dua-dua 0,9649, nyang bida hanya NLL
  (0,1189 lawan 0,1846). Temperature rata-rata 1,672 (0,399–3,341)
  geupeutren NLL 0,1459 → 0,1074 bak 8/10 seed tapi ECE 0,0365 → 0,0386
  naik. Conformal: coverage 0,9158 (0,7895–0,9825), 0–11 set kosong per
  split, 2/10 seed di yup nominal; abstain 6,5% (0–19,3%), selective risk
  0,0202, akurasi 0,9798 bak nyang geujaweub.
- Interval kepercayaan 95 % keu rata-rata 10 seed (percentile bootstrap,
  10.000 resampel, seed/split sabagai unit) na bak `summary.json`:
  sintetis accuracy 0,718 (0,685–0,751), NLL 0,671 (0,624–0,717), ECE
  0,103 (0,093–0,113), coverage 0,897 (0,876–0,916); WDBC accuracy 0,967
  (0,951–0,981), NLL 0,146 (0,088–0,206), ECE 0,039 (0,029–0,048),
  coverage 0,916 (0,883–0,942). Interval nyan mantong meresampel 10 split
  nyang ka geujalankan, kon jaminan populasi. Varians prosedur split ka
  geu-ukur lam 5 lipatan × 5 pengulangan (`runs/014-repeated-kfold/`):
  bootstrap 10 seed leubeh sempit 2,1–2,5× keu ECE ngon coverage.
- **Fase 3 ka-ukur.** Kepala keputusan na seubagai pustaka dan
  keluarannya lolos `schemas/decision.schema.json`; parity ONNX/Rust
  lulus bak toleransi 1e-5, replay lintas proses saban, p95 0,0136/0,0698
  ms per batch 57 baris, ngon peak RAM 5.524/6.176 KB bak host 2 vCPU/4
  GiB. Nyang goh na: validasi keluaran ngon skema keputusan, ngon model
time-series; CLI prediksi dan endpoint HTTP ubeut ka na lam `jeumpa-serve`.
- Reliability bins ka geusimpan lam `metrics.json`. Baseline OOD/unbound
  geupasang ambang false-positive 0,05 bak validation: bak test WDBC
  detektor confidence geutanda 6 dari 57 (FPR 0,105), detektor jarak fitur
  4 dari 57 (0,070). Set OOD jinoe data nyata: **WDBC Prognostic** (UCI ID
  16, CC BY 4.0), 30 fitur inti sel nyang saban, pasien ngon endpoint laen.
  Sabab 156 dari 198 baris geuulang vektor fitur WDBC, baris nyan
  geupeubuang 'oh geuevaluasi, tinggai 42 kasus. Detektor confidence
  geutanda 2 dari 42 (FNR 0,952), jarak fitur 6 dari 42 (FNR 0,857).
  Bak 10 seed FPR rata-rata 0,046/0,065. Deteksi eksternal gabungan
  0,029 (rentang per seed 0–0,048) dan 0,143 (0,048–0,262), yaitu FNR
  0,971/0,857.
  Bak pergeseran nyata, dua detektor nyan hana jeuet that.
- Snapshot nyoe hana memuat implementasi attention dan hana crate
  `jeumpa-aceh`. Dokumentasi yamun nyang peugah seubalek nyan ka
  geupeubeutoi disino. `main` geubaca bak 2026-12-10 di lhèe host dan
  geupeuwoe commit nyang saban bak GitHub, Codeberg, ngon GitLab; tiep
  push nyan fast-forward dan hana force push. Branch `gate3-replay-offline`
  geubaca uroe nyang saban ngon `git ls-remote` dan nyan `414da23` bak
  GitHub, GitLab, Codeberg, ngon `origin` — commit nyang saban ngon ref
  lokal, dan nyan saboh ancestor nibak `main`. Baca ulang hash nyan
  sigohlom geuquote (`docs/mirrors.md`).

## Pakai jinoe

Na CLI ubeut (`jeumpa-serve predict`) ngon endpoint HTTP ubeut
(`POST /predict`). API keputusan nyang ka geupeuriksa ngon skema ka na
lewat `decide` ngon `POST /decision`, dan Gate 6 lulus ngon batas. Bagian
laen nyang ka jalan nyan library Rust, CLI nyan, ngon contoh nyang
geuulang run nyang ka geucatat. Daftar pariksa rilis: `docs/release.md`. Mandum
paréntah nyoe jalan offline dan hanya peureulèe toolchain Rust:

```bash
cargo test --all                                               # mandum tes
./scripts/verify.sh                                            # fmt, clippy, tes, dokumen
cargo run --release -p jeumpa-core   --example xor_baseline     # Gate 0
cargo run --release -p jeumpa-decide --example wdbc_baseline    # Gate 1–2
./scripts/gate3.sh                                             # parity, replay, latency
```

CLI geumuah bundle nyang ka geucatat dan geunilai saboh baris fitur mentah:

```bash
# saboh baris JSON ngon 30 angka nibak baris phon WDBC
printf '{"features":[%s]}\n' "$(sed -n 2p data/wdbc/wdbc.csv | cut -d, -f2-)" \
  | cargo run --release -p jeumpa-serve -- predict --bundle runs/002-wdbc-baseline
```

Geupeuwoe saboh baris JSON ngon `probabilities`, `prediction`, ngon
`prediction_index`. Meunyoe `--json` hana, baris geubaca nibak standard
input, dan input nyang salah teubiet ngon kode 2. Hana peureulèe jaringan.

Prediksi nyang saban na cit lewat HTTP:

```bash
cargo run --release -p jeumpa-serve -- serve \
  --bundle runs/002-wdbc-baseline --addr 127.0.0.1:8080
curl -X POST --data-binary "$(printf '{"features":[%s]}' \
  "$(sed -n 2p data/wdbc/wdbc.csv | cut -d, -f2-)")" \
  http://127.0.0.1:8080/predict
```

`POST /predict` geuteurimong saboh baris JSON dan geupeuwoe saboh objek
JSON, saban ngon keluaran CLI. Input nyang salah geujaweub 400 ngon field
`error`. Server hanya nganggön standard library dan hana peuhah koneksi
keu luwa.

Alat laen jeuet geupikeu prediksi nyang saban lewat protokol droe:
`POST /v1/chat/completions` dan `POST /v1/completions` (OpenAI, vLLM,
llama.cpp), `POST /v1/messages` (Anthropic), serta `POST /api/chat`,
`POST /api/generate`, `GET /api/tags` (Ollama), dan `POST /v1/systemone`
(System One, Kev/Jev). Mandum geubaca baris JSON
nibak prompt atawa peusan pengguna, lalu geujaweub ngon nan kelas. Nyoe
kon model basa: hana generasi teks bibah. Cara pasang, Docker, systemd,
gon contoh per protokol na lam [`docs/deploy.md`](../deploy.md).
Konfigurasi keurija keu opencode, NullClaw, ngon ZeroClaw na lam
[`docs/integrations.md`](../integrations.md).

Tiep contoh geupeuwoe ulang `runs/<sesi>/metrics.json` droe. Bak
2026-12-10 dua contoh di ateuh geuulang berkas nyang ka geucommit tanpa
bida. `./scripts/gate3.sh` peureulèe cit data nyang ka geupin lam `data/`.
`./scripts/sync-remotes.sh main --check` geupeugah bida cermin dan
peureulèe `GH_TOKEN`, `GL_TOKEN`, ngon `CB_TOKEN` lam environment. Daftar
paréntah: [`docs/testing.md`](../testing.md).

## Arsitektur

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
output terstruktur nyang ka geupeuriksa
```

Predictor geu-estimasi hasil, calibration geuuji reliabilitas
probabilitas, conformal geupeugot set kandidat ngon asumsi nyang
geupeunyata, decision head geupake aturan, risk gate jeuet geutulak
tindakan nyang hana aman. Tiep-tiep tanggung jawab nyan hana jeuet
geupeusaboh lam saboh skor confidence nyang hana transparan.

## Roadmap

Saboh fase, saboh gate. Gate lulus hanya meunyoe lime nyan lengkap:
tes hijau, metrik lam `runs/<session>/metrics.json`, `USABLE.md` nyang
geutuléh, hasil geupeugah keu po proyek, ngon bukti lam commit.

| Fase | Isi | Keadaan |
|---|---|---|
| 0 · Fondasi | tensor, ops, Linear/MLP, XOR | **lulus** |
| 1 · Probability baseline | distribusi binary/multiclass, logistic, MLP ubeut, Brier/NLL | **lulus (sintetis + data nyata WDBC)** |
| 2 · Calibration & uncertainty | temperature scaling, ECE, reliability, conformal, abstain, OOD | **lulus ngon batas**: mandum ka geuukô; OOD bak kohort eksternal nyata, tapi dua detektor mantong lemah (FNR 0,971/0,857) |
| 3 · Rust inference | ONNX, parity, replay, latency/RAM | **lulus ngon batas**: parity 1e-5, replay lintas proses saban, p95 0,0136/0,0698 ms dan ~6 MB RAM, replay offline saban; host 2 vCPU/4 GiB ngon graph ubeut |
| 4 · Hierarchical/NCM | hanya meunyoe benchmark geubuktikan manfaat | riset opsional: Tahap A ka-ukur (`runs/008-ncm-tokenizer/`); Tahap B ka-ukur bak 10 seed dan **geupeuhe** — NLL 0,751/0,228 lawan 0,671/0,119 baseline Gate 1, jadi Gate 4 mantong teuhah (`runs/004-ncm-baseline/`, kanonik; arsip run pertama bak `runs/009-ncm-baseline/`). Sapuan ukuran codebook (`runs/016-codebook-size-sweep/`) geupeutren MSE uji bak tiep langkah bak 10/10 seed (13,49 bak 1 level × 8 entri jeuet keu 5,28 bak 3 × 32, 2.880 parameter), tapi imbalan per parameter tren sikitar 23 go, dan 3 level × 8 entri (720 parameter, MSE 7,65) lawan 1 level × 32 entri (960 parameter, MSE 10,66) leubeh get. Probe kelas (`runs/017-tokenization-probe/`) meukeusud akurasi 0,9509 lawan 0,9649 bak fitur asli, tapi NLL jeuet leubeh brôk u 0,201 dari 0,119 dan Brier u 0,083 dari 0,055 |
| 5 · Domain extension | time-series/pasar, backtest, anti-leakage, risk gate | **teungoh geujalankan**: target, horizon (5/60/1.440 menit), ngon split kronologis meunutoi thon ngon embargo saboh uroe ka-ukur bak dataset Bitstamp nyang geupin (`runs/015-phase5-split/`); baseline, biaya backtest, ngon model gohlom na, jadi Gate 5 mantong `[ ]` |
| 6 · Serving | API terstruktur dan CLI; WASM leupah | **lulus ngon batas**: `jeumpa-serve predict` ngon `POST /predict` geumuah bundle dan geunilai saboh baris JSON; `decide` ngon `POST /decision` geupeuwoe objek keputusan nyang geupeuriksa ngon `schemas/decision.schema.json` (63 tes, lheue lewat soket, ngon dua permintaan bersamaan); jalur keputusan geujalankan di `unshare -rn` (`runs/022-decision-offline/`). Envelope `state`/`question`, batas jumlah koneksi, TLS, autentikasi, ngon WASM gohlom na |
| 7 · Agent tools | sandbox, diff review, audit log | **kerangka lulus ngon batas**: `jeumpa-agent` membatasi saboh akar direktori, geupeutuléh unified diff keu tiep perubahan, geutulak apply tanpa review, dan geusimpan audit log berantai SHA-256 (`runs/023-agent-sandbox/`). Loop pemilih tindakan berbasis aturan geupeulih usul, review, terapkan, atau berhenti dari audit log, dan hanya geu-approve jalur di `--allow` (`runs/024-action-loop/`, 34 tes) |

Dokumen utama: [README](../../README.md). Daftar tugas:
[`TODO.md`](../../TODO.md). Syarat gate:
[`docs/criteria.md`](../criteria.md). Keputusan: [`docs/adr/`](../adr/).

## Aturan teknis

- Rust keu core, inference, ngon serving. Python hanya lam `train/`.
  ONNX nyan format pertukaran.
- Jalur keputusan v1 hana peureulèe LLM atawa jaringan.
- Training geupeugot offline, terpisah dari inference produksi. Hana
  peubahan bobot diam-diam.
- Hana angka tanpa bukti nyang jeuet geuulang lam `runs/`.
- Train, model-selection, probability-calibration,
  conformal-calibration, ngon final test wajib geupisah.
- Hana eksekusi uang nyata otomatis. Prediksi kon paréntah transaksi.

Aturan lengkap: [`AGENTS.md`](../../AGENTS.md). Lisensi Apache-2.0.
