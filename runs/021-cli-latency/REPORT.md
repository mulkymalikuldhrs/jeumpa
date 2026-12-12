# 021 — Latensi CLI `jeumpa-serve`

Tanggal: 12 Desember 2026.
Harness: `crates/jeumpa-serve/examples/cli_latency.rs`.
Perintah: `./scripts/cli-latency.sh` (default `OUT=runs/021-cli-latency`).
Bukti mentah: `metrics.json` plus dua ulangan `repeat-2.json`, `repeat-3.json`.

## Yang diukur

| Ukuran | Definisi |
| --- | --- |
| `load_ms` | Satu `Bundle::load` penuh: baca `model.json`, baca graph ONNX, hitung `config_hash`. 30 sampel dalam satu proses. |
| `per_row_ms.predict_line` | Satu baris lewat jalur yang dipakai CLI `predict`: parse JSON, preprocessing, forward, bentuk keluaran pendek. 57 baris × 20 putaran = 1140 sampel. |
| `per_row_ms.decide_line` | Satu baris lewat jalur `decide`: sama seperti di atas, ditambah kepala keputusan dan pemeriksaan skema. 1140 sampel. |
| `process_ms` | Satu proses `jeumpa-serve` dijalankan sebagai anak proses dengan satu baris. Termasuk start proses, muat bundle, prediksi, dan keluar. 20 sampel per perintah. |

Persentil memakai nearest-rank: `sorted[ceil(p·n)-1]`. Waktu diukur dengan `std::time::Instant`.

## Host

| Hal | Nilai |
| --- | --- |
| CPU | GenuineIntel family 6 model 167 (`model name` di `/proc/cpuinfo` berisi `unknown`) |
| Core terlihat | 4 |
| RAM | 8 388 608 kB (8 GiB) |
| Kernel | `Linux version 4.19.0-gvisor` (sandbox gVisor) |
| Puncak RSS proses harness | 6 036 kB |

**Ini bukan mesin yang sama dengan `runs/006-replay-latency-offline`.** Run itu
mencatat 2 core dan 4 GiB. Jadi angka di sini tidak boleh dibandingkan langsung
dengan angka Gate 3; yang bisa dibandingkan hanya bentuknya (beban muat kecil,
biaya per baris di orde mikrodetik, biaya proses di orde milidetik).

## Bundle

| Hal | Nilai |
| --- | --- |
| Path | `runs/002-wdbc-baseline` |
| Nama | `logistic_regression` |
| Sesi | `002-wdbc-baseline` |
| `config_hash` | `b55a07de080ab45aa41eb5a2897f69ae7166fe2a29a206dbfdfffa0667517030` |
| Fitur | 30 (WDBC) |

## Hasil (run utama, `metrics.json`)

| Ukuran | p50 | p95 | min | max |
| --- | --- | --- | --- | --- |
| Muat bundle | 0,0816 ms | 0,1185 ms | 0,0744 ms | 0,1379 ms |
| Per baris, `predict_line` | 0,00378 ms | 0,00619 ms | 0,00337 ms | 0,01039 ms |
| Per baris, `decide_line` | 0,02571 ms | 0,03150 ms | 0,02349 ms | 0,04532 ms |
| Proses penuh, `predict` | 3,187 ms | 3,850 ms | 2,547 ms | 4,080 ms |
| Proses penuh, `decide` | 3,304 ms | 4,204 ms | 2,683 ms | 5,725 ms |

Muat pertama dalam proses: 0,1379 ms, yaitu batas atas sampel muat, bukan
angka terpisah. Setelah halaman berkas ada di cache, muat turun ke ±0,08 ms.

## Sebaran antar tiga kali jalan

| Ukuran | run 1 p50 | run 2 p50 | run 3 p50 |
| --- | --- | --- | --- |
| Muat bundle | 0,0816 ms | 0,0996 ms | 0,0986 ms |
| `predict_line` | 0,00378 ms | 0,00413 ms | 0,00395 ms |
| `decide_line` | 0,02571 ms | 0,02729 ms | 0,02609 ms |
| Proses `predict` | 3,187 ms | 2,797 ms | 2,475 ms |
| Proses `decide` | 3,304 ms | 2,875 ms | 2,583 ms |

Sebaran kecil untuk jalur dalam proses (di bawah 10 %). Untuk proses penuh,
selisih sampai ±0,7 ms, karena start proses di mesin bersama bergantung pada
beban host. Jangan memakai satu angka proses penuh sebagai janji; pakai
rentangnya.

## Yang bisa dan tidak bisa disimpulkan

Bisa:

- Muat bundle dan satu prediksi jauh di bawah 1 ms; biaya satu baris bukan
  penghalang untuk pemakaian CLI.
- Pemeriksaan skema pada `decide` menambah sekitar 22 µs per baris dibanding
  `predict` (0,0257 ms lawan 0,0038 ms). Itu ±0,7 % dari biaya satu proses
  penuh, jadi memeriksa skema tidak mahal.
- Start proses (±3 ms) mendominasi biaya satu pemanggilan CLI. Pemakaian
  berulang sebaiknya lewat proses yang hidup (`serve`), bukan CLI baru per baris.

Tidak bisa:

- Klaim untuk MLP atau graph yang lebih besar: bundle ini punya 62 parameter.
- Klaim untuk HTTP, permintaan bersamaan, atau TLS; tidak ada yang diukur di sini.
- Klaim memori untuk beban nyata: angka RSS di atas milik proses harness
  (satu bundle, 1140 prediksi), bukan batas atas server.
- Klaim bahwa host ini sama dengan host Gate 3; lihat bagian Host.

## Cara mengulang

```bash
./scripts/cli-latency.sh                          # tulis runs/021-cli-latency/metrics.json
OUT=/tmp/lat-x ./scripts/cli-latency.sh           # tulis ke direktori lain
```

Skrip membangun binary release lebih dulu, karena angka proses penuh memakai
binary itu. Angka berubah bila host atau bundle berubah; tulis ulang berkas ini
bila itu terjadi.
