<p align="center">
  <img src="../../assets/banner.svg" alt="Jeumpa — predictive · concept · decision" width="100%">
</p>

<h1 align="center">Jeumpa</h1>
<p align="center"><b>Meusen prediksi probabilistik nyang ubeut. Probability-first. CPU-first. Offline-first.</b></p>

<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="README.id.md">Indonesia</a> ·
  <a href="README.ace.md">Basa Aceh</a> ·
  <a href="README.zh.md">中文</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.ja.md">日本語</a>
</p>

---

## Peue nyan Jeumpa?

Jeumpa nyan saboh meusen ubeut keu prediksi probabilistik ngon keputusan
nyang teuratur. Geupeutamong observasi teuratur, lalu geupeuwoe
distribusi probabilitas, ukuran ketidakpastian, prediction set, ngon
keputusan nyang jeuet geubaca le mesin.

Jeumpa **kon chatbot**. LLM ngon generasi basa kon inti produk, kon cit
syarat keu jalur keputusan v1. Nyang utama nyan probabilitas nyang jeuet
geuukur, geukalibrasi, geuulang, ngon geuuji.

Meunyo bukti hana cukup atawa input na di luwa distribusi nyang
geudukung, Jeumpa jeuet **abstain**: hana geujaweub keputusan. Abstain
nyan saboh hase nyang sah.

Catatan basa: narit teknis (prediksi, probabilitas, data, model, server,
jaringan, calibration, ngon laen-laen) geungui saban ngon basa Indonesia
atawa basa Inggris, sabab hana narit Aceh keu nyan lam kamus. Narit Aceh
lam dokumen nyoe geucok nibak KBDA (Balai Bahasa Provinsi Aceh) ngon
Kamus Basa Aceh (Daud & Durie, 1999). Ejaan lam dokumen nyoe hana ngui
tanda diakritik.

## Arah utama

**Probability-first. Batas manyang 40 juta parameter.**

40 juta nyan batas keras keu mandum parameter neural nyang aktif
meusaboh lam saboh konfigurasi inference (encoder, predictor, ngon
learned head), kon target ukuran model, ngon kon kuota keu tiep
komponen. Model phon harus ubeut that di yup batas nyan.

Urutan peugot:
1. Fondasi numerik ngon baseline prediktor nyang transparan.
2. Evaluasi probabilitas, calibration, uncertainty, conformal, ngon abstain.
3. Inference Rust ngon parity Python → ONNX → Rust.
4. NCM/hierarchical hanya meunyo leubeh get bak data held-out.
5. Ekstensi time-series ngon pasar.
6. Serving ngon agent tools 'oh ka stabil core.

Attention ngon model hierarchical mantong pilihan riset; duwa-duwa kon
syarat keu meusen probabilitas.

## Batas ngon keadaan

| Batas | Nilai | Keadaan |
|---|---:|---|
| Parameter neural nyang aktif meusaboh lam saboh konfigurasi | ≤40M | batas keras, geuuji le tes |
| Inference CPU 8 GB | <500 ms | geuukur bak host nyang leubeh ubeut: p95 0,0136 ms (linear) ngon 0,0698 ms (MLP) keu tiep batch 57 baris bak 2 vCPU/4 GiB; perangkat acuan 8 GB goh geuukur |
| Calibration ECE | <0,15 | rata-rata 10 seed 0,103 (sintetis) ngon 0,039 (WDBC) bak test, 15 bin; seed 1337: 0,101/0,018 |
| RAM manyang | <1,5 GB | geuukur 5.524 KB ngon 6.176 KB `VmRSS` bak host nyang saban; perangkat acuan 8 GB goh geuukur |
| Jaringan lam `jeumpa-core` | hana | aturan arsitektur |
| `unsafe` | hana lam v1 | aturan proyek |

## Keadaan jinoe

- **Fase 0 (fondasi numerik) ka lulus.** Lam `jeumpa-core` ka na operasi
  matriks, RNG deterministik, SHA-256, dense layer, ngon MLP ngon
  backprop nyang geutuleh droe ngon peuriksa gradien.
- **Fase 1 (baseline probabilitas) lulus bak tugas sintetis.** Prior,
  softmax regression, ngon MLP ubeut geubandeng lam
  `runs/001-probability-baseline/metrics.json`: Brier, NLL, accuracy,
  confusion matrix, lima split, ngon ECE nyang geuukur.
- Bukti XOR na bak `runs/000-baseline/metrics.json`: 2.000 epoch,
  learning rate 0,5, seed 42, 17 parameter, 4/4 beutoi. Eror akhe
  saban ngon nol bak `f32` sabab tanh ka meujeuh; nyan akibat tugas
  peuet titik, kon klaim akurasi.
- Bak baseline sintetis, model nyang geupileh nyan softmax regression,
  kon MLP: test accuracy 0,675 lawan 0,625, NLL 0,727 lawan 0,858.
  Model nyang leubeh raya hana otomatis leubeh get. Bak 10 seed
  (`runs/004-seed-sweep/`), akurasi model nyang geupileh rata-rata 0,7175
  (0,6250–0,8167) ngon NLL 0,6709; validasi tetap geupileh softmax
  regression 10/10, ngon NLL 0,6709 lawan MLP 0,7716. Tugas sintetis nyoe
  na cit batas akurasi: pusat kelas jih cuma geupeucre kira-kira 1,85
  simpangan baku, jadi pengklasifikasi Bayes pih cuma 0,7165
  (`runs/018-bayes-ceiling/`). Rata-rata 0,7175 nyan ka bak batas, dan
  hana model nyang jeuet leuwat 0,72 tanpa geuubah data.
- Temperature scaling (T = 1,183) geupeutren test NLL 0,727 → 0,717
  ngon Brier 0,436 → 0,432, tapi ECE naik 0,0979 → 0,1009. Calibration
  kon selalu peubagot tiep metrik, ngon 120 sampel test nyan ubeut that.
  Bak 10 seed, T rata-rata 1,039 (0,847–1,187), NLL 0,6709 → 0,6650 bak
  8/10 seed, tapi ECE 0,0986 → 0,1026 naik; perubahan +0,004 nyan leubeh
  ubeut nibak SD antar-seed ECE (0,017), jadi arah hana jeuet geupeusimpul.
- Split-conformal nominal 0,90: coverage 0,908, rata-rata ukuran
  prediction set 1,80 (120 sampel test). Bak 10 seed: coverage 0,8967
  (0,8333–0,9333), set 1,615, ngon 4/10 seed di yup nominal.
- **Fase 1 geuulang bak data nyata.** WDBC (UCI ID 17, CC BY 4.0, 569
  sampel, 30 fitur): accuracy test 0,982 keu logistic dan 0,965 keu MLP,
  NLL 0,0484 lawan 0,0930; model nyang geupileh tetap logistic. Temperature
  T = 0,399 geupeutajam probabilitas: NLL turun u 0,0291, ECE 0,0393 →
  0,0184, tapi conformal geupeuwoe 6 set kosong dari 57 sampel test.
  Policy abstain jinoe geupeuwoe set kosong seubagai abstain: 6 dari 57
  sampel abstain, selective risk 0 bak 51 nyang geujaweub.
  Rincian: `runs/002-wdbc-baseline/REPORT.md`. Bak 10 seed: akurasi
  0,9667 (0,9123–1,0000), NLL 0,1459; validasi geupileh logistic 6/10
  ngon MLP 4/10, akurasi rata-rata duwa-duwa 0,9649, nyang bida cuma NLL
  (0,1189 lawan 0,1846). Temperature rata-rata 1,672 (0,399–3,341)
  geupeutren NLL 0,1459 → 0,1074 bak 8/10 seed tapi ECE 0,0365 → 0,0386
  naik. Conformal: coverage 0,9158 (0,7895–0,9825), 0–11 set kosong keu
  tiep split (rata-rata 3,7), 2/10 seed di yup nominal; abstain 6,5%
  (0–19,3%), selective risk 0,0202, akurasi 0,9798 bak nyang geujaweub.
- Interval kepercayaan 95 % keu rata-rata 10 seed (percentile bootstrap,
  10.000 resampel, seed/split seubagai unit, jeuet geuulang) na bak
  `summary.json`: sintetis accuracy 0,718 (0,685–0,751), NLL 0,671
  (0,624–0,717), ECE 0,103 (0,093–0,113), coverage 0,897 (0,876–0,916);
  WDBC accuracy 0,967 (0,951–0,981), NLL 0,146 (0,088–0,206), ECE 0,039
  (0,029–0,048), coverage 0,916 (0,883–0,942). Interval nyan mantong
  meuresampel 10 split nyang ka geujalankan, kon jaminan populasi. Varians
  prosedur split ka geuukur lam 5 lipat × 5 ulang
  (`runs/014-repeated-kfold/`): bootstrap 10 seed leubeh sempit 2,1–2,5×
  keu ECE ngon coverage.
- **Fase 3 ka geuukur.** Kepala keputusan na seubagai pustaka dan
  hase jih lolos `schemas/decision.schema.json`; parity ONNX/Rust
  lulus bak toleransi 1e-5, replay lintas proses saban, p95 0,0136/0,0698
  ms keu tiep batch 57 baris, ngon RAM manyang 5.524/6.176 KB bak host
  2 vCPU/4 GiB. Validasi hase ngon skema keputusan ka na lam CLI
  `decide` ngon `POST /decision`; nyang goh lom na: model time-series; CLI
  prediksi dan endpoint HTTP ubeut ka na lam `jeumpa-serve`.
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
  0,971/0,857. Bak perubahan distribusi nyata, duwa detektor nyan mantong
  lemah that.
- Snapshot nyoe hana memuat implementasi attention dan hana crate
  `jeumpa-aceh`. Dokumentasi ung nyang peugah seubalek nyan ka
  geupeubeutoi disino. `main` geubaca bak 2026-12-10 di lhee host dan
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
geuulang run nyang ka geucatat. Daftar pariksa rilis: `docs/release.md`.
Mandum parintah nyoe jalan offline dan cuma peureulee toolchain Rust:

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
`prediction_index`. Meunyo `--json` hana, baris geubaca nibak standard
input, dan input nyang salah teubiet ngon kode 2. Hana peureulee jaringan.

Latensi jalur CLI ka geuukur lam `runs/021-cli-latency/`. Bak sandbox
Linux 4 vCPU ngon 8 GiB (gVisor) ngon bundle WDBC 62 parameter, muat
bundle 0,082 ms bak p50 (p95 0,119 ms), saboh baris `predict` 0,0038 ms,
saboh baris `decide` 0,0257 ms, ngon saboh proses penoh 3,19 ms
(`predict`) atawa 3,30 ms (`decide`) bak p50, ngon bida sampai ±0,7 ms
antar lhee kali jalan. Host nyoe kon host
`runs/006-replay-latency-offline/` (2 vCPU, 4 GiB), jadi bandeng bentuk
jih, kon angka mutlak, dan ngui rentang, kon saboh angka proses.

Self-training geujak offline dan hana geuubah model nyang geulayani droe.
`./scripts/self-train.sh` geupeugot replay nibak interaksi, geubri label
seum pada baris tanpa label cuma nibak prediksi model jino (probabilitas
ateueh ≥ 0,90), geulatih kandidat softmax regression, geuekspor u ONNX,
lalu geupromosi cuma meunyo kandidat lebeh got nibak bundle nyang
geulayani bak data berlabel asli: Brier ngon NLL lebeh miyub, ECE di miyub
0,15. Jalan phon (`runs/028-self-training/`) geutehan kandidat: bak 57
baris tes WDBC bundle layanan meuteumeung Brier 0,0198 / NLL 0,0291 /
ECE 0,0184 dan kandidat 0,0231 / 0,0325 / 0,0180, akurasi saban 0,9825.
Jadi bundle layanan teutap `runs/002-wdbc-baseline`; eu
[`docs/self-training.md`](../self-training.md).

Prediksi nyang saban na cit lewat HTTP:

```bash
cargo run --release -p jeumpa-serve -- serve \
  --bundle runs/002-wdbc-baseline --addr 127.0.0.1:8080
curl -X POST --data-binary "$(printf '{"features":[%s]}' \
  "$(sed -n 2p data/wdbc/wdbc.csv | cut -d, -f2-)")" \
  http://127.0.0.1:8080/predict
```

`POST /predict` geuteurimong saboh baris JSON dan geupeuwoe saboh objek
JSON, saban ngon hase CLI. Input nyang salah geujaweub 400 ngon field
`error`. Server cuma ngui standard library dan hana peuhah koneksi u luwa.

Alat laen jeuet geungui prediksi nyang saban lewat protokol droe:
`POST /v1/chat/completions` dan `POST /v1/completions` (OpenAI, vLLM,
llama.cpp), `POST /v1/messages` (Anthropic), serta `POST /api/chat`,
`POST /api/generate`, `GET /api/tags` (Ollama), dan `POST /v1/systemone`
(System One, Kev/Jev). Mandum geubaca baris JSON nibak prompt atawa peusan
pengguna, lalu geujaweub ngon nan kelas. Nyoe kon model basa: hana
generasi teks bibah. Cara pasang, Docker, systemd, ngon contoh tiep
protokol na lam [`docs/deploy.md`](../deploy.md). Konfigurasi keureuja keu
opencode, NullClaw, ngon ZeroClaw na lam
[`docs/integrations.md`](../integrations.md).

Tiep contoh geupeuwoe ulang `runs/<sesi>/metrics.json` droe. Bak
2026-12-10 duwa contoh di ateueh geuulang berkas nyang ka geucommit tanpa
bida. `./scripts/gate3.sh` peureulee cit data nyang ka geupin lam `data/`.
`./scripts/sync-remotes.sh main --check` geupeugah bida cermin dan
peureulee `GH_TOKEN`, `GL_TOKEN`, ngon `CB_TOKEN` lam environment. Daftar
parintah: [`docs/testing.md`](../testing.md).

## Arsitektur

```
input teuratur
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
output teuratur nyang ka geupeuriksa
```

Predictor geuestimasi hase, calibration geuuji reliabilitas
probabilitas, conformal geupeugot set kandidat ngon asumsi nyang
geupeunyata, decision head geungui aturan keputusan, risk gate jeuet
geutulak tindakan nyang hana aman. Tiep-tiep tanggung jawab nyan hana
jeuet geupeusaboh lam saboh skor confidence nyang hana transparan.

## Roadmap

Saboh fase, saboh gate. Gate lulus hanya meunyo lima nyan lengkap:
tes hijau, metrik lam `runs/<sesi>/metrics.json`, `USABLE.md` nyang
geutuleh, hase geupeugah keu po proyek, ngon bukti lam commit.

| Fase | Isi | Keadaan |
|---|---|---|
| 0 · Fondasi | tensor, ops, Linear/MLP, XOR | **lulus** |
| 1 · Probability baseline | distribusi binary/multiclass, logistic, MLP ubeut, Brier/NLL | **lulus (sintetis + data nyata WDBC)** |
| 2 · Calibration & uncertainty | temperature scaling, ECE, reliability, conformal, abstain, OOD | **lulus ngon batas**: mandum ka geuukur; OOD bak kohort eksternal nyata, tapi duwa detektor mantong lemah (FNR 0,971/0,857) |
| 3 · Rust inference | ONNX, parity, replay, latency/RAM | **lulus ngon batas**: parity 1e-5, replay lintas proses saban, p95 0,0136/0,0698 ms dan ~6 MB RAM, replay offline saban; host 2 vCPU/4 GiB ngon graph ubeut |
| 4 · Hierarchical/NCM | hanya meunyo benchmark geubuktikan manfaat | riset opsional: Tahap A ka geuukur (`runs/008-ncm-tokenizer/`); Tahap B ka geuukur bak 10 seed dan **geupeuhe** — NLL 0,751/0,228 lawan 0,671/0,119 baseline Gate 1, jadi Gate 4 mantong teuhah (`runs/004-ncm-baseline/`, kanonik; arsip run phon bak `runs/009-ncm-baseline/`). Sapuan ukuran codebook (`runs/016-codebook-size-sweep/`) geupeutren MSE uji bak tiep langkah bak 10/10 seed (13,49 bak 1 level × 8 entri jeuet keu 5,28 bak 3 × 32, 2.880 parameter), tapi imbalan per parameter tren kira-kira 23 go, dan 3 level × 8 entri (720 parameter, MSE 7,65) lawan 1 level × 32 entri (960 parameter, MSE 10,66) leubeh get. Probe kelas (`runs/017-tokenization-probe/`) akurasi mantong 0,9509 lawan 0,9649 bak fitur asli, tapi NLL jeuet leubeh brok u 0,201 dari 0,119 dan Brier u 0,083 dari 0,055 |
| 5 · Domain extension | time-series/pasar, backtest, anti-leakage, risk gate | **teungoh geujalankan**: target, horizon (5/60/1.440 menit), split kronologis meunurot thon ngon embargo saboh uroe (`runs/015-phase5-split/`), baseline logistic (`runs/019-phase5-baseline/`), ngon backtest biaya fee/spread/slippage/latency ngon metrik per thon ngon bendera drift/kegagalan (`runs/030-phase5-backtest/`) ka geuukur. Biaya dasar rugi di ketiga horizon. Risk gate ka na lam pustaka murni (`jeumpa_market::risk`), tapi coverage, abstain, ngon temperature scaling goh lom geuukur; Gate 5 mantong `[ ]` |
| 6 · Serving | API teuratur dan CLI; WASM leupah | **lulus ngon batas**: `jeumpa-serve predict` ngon `POST /predict` geumuah bundle dan geunilai saboh baris JSON; `decide` ngon `POST /decision` geupeuwoe objek keputusan nyang geupeuriksa ngon `schemas/decision.schema.json` (77 tes, 4 nyang lewat soket, ngon duwa permintaan bersamaan); jalur keputusan geujalankan di `unshare -rn` (`runs/022-decision-offline/`). Envelope `state`/`question`, batas jumlah koneksi, TLS, akun ureueng, batas laju, ngon WASM goh lom na; kunci API bersama ka na |
| 7 · Agent tools | sandbox, diff review, audit log | **kerangka lulus ngon batas**: `jeumpa-agent` membatasi saboh akar direktori, geupeutuleh unified diff keu tiep perubahan, geutulak apply tanpa review, dan geusimpan audit log berantai SHA-256 (`runs/023-agent-sandbox/`). Loop pemilih tindakan berbasis aturan geupileh usul, review, terapkan, atawa berhenti dari audit log, dan cuma geuapprove jalur di `--allow` (`runs/024-action-loop/`, 34 tes) |

Dokumen utama: [README](../../README.md). Daftar tugas:
[`TODO.md`](../../TODO.md). Syarat gate:
[`docs/criteria.md`](../criteria.md). Keputusan: [`docs/adr/`](../adr/).

## Aturan teknis

- Rust keu core, inference, ngon serving. Python hanya lam `train/`.
  ONNX nyan format peukaran.
- Jalur keputusan v1 hana peureulee LLM atawa jaringan.
- Training geupeugot offline, geupisah nibak inference produksi. Hana
  perubahan bobot diam-diam.
- Hana angka tanpa bukti nyang jeuet geuulang lam `runs/`.
- Train, model-selection, probability-calibration,
  conformal-calibration, ngon final test wajib geupisah.
- Hana eksekusi uang nyata otomatis. Prediksi kon parintah transaksi.

Aturan lengkap: [`AGENTS.md`](../../AGENTS.md). Lisensi Apache-2.0.

## Kontribusi

Kontribusi lewat pull request u branch `main`. Langkah, aturan commit, ngon
daftar periksa PR na di [`CONTRIBUTING.md`](../../CONTRIBUTING.md). Masalah
geulapor lewat templat di `.github/ISSUE_TEMPLATE/`. Kode etik:
[`CODE_OF_CONDUCT.md`](../../CODE_OF_CONDUCT.md). Nama kontributor geucatat
di [`CONTRIBUTORS.md`](../../CONTRIBUTORS.md).
