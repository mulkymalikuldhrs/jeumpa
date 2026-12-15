# 029 — Latensi HTTP `jeumpa-serve`

Tanggal: 15 Desember 2026.
Git SHA: `ae9e63b5b7a2725c29190624486f8dc5ee86121b`.
Harness: `crates/jeumpa-serve/examples/http_latency.rs`.
Perintah: `./scripts/http-latency.sh` (default `OUT=runs/029-http-latency`).
Bukti mentah: `metrics.json` plus dua ulangan `repeat-2.json`, `repeat-3.json`.

## Yang diukur

Server release dijalankan sebagai proses anak pada `127.0.0.1:0` (port
dipilih sistem) dengan bundle `runs/002-wdbc-baseline`. Klien mengirim
permintaan HTTP sungguhan lewat TCP dan membaca balasan sampai habis. Setiap
permintaan membuka koneksi baru karena server menutup koneksi setelah satu
permintaan.

| Ukuran | Definisi |
| --- | --- |
| `single_ms` | Satu permintaan selesai sebelum yang berikutnya. 20 permintaan pemanasan, lalu 200 sampel per jalur. Waktu mulai sebelum `connect` dan berhenti setelah badan balasan terbaca penuh. |
| `concurrent_per_request_ms` | Dua utas klien menunggu di satu barrier, lalu masing-masing mengirim satu permintaan pada saat yang sama. 100 pasangan per jalur, jadi 200 sampel latensi per permintaan. |
| `concurrent_pair_wall_ms` | Waktu dinding satu pasangan: dari sesaat setelah barrier lepas sampai kedua balasan terbaca penuh. 100 sampel per jalur. |

Semua balasan berstatus `200`; `errors` = 0.

Persentil memakai nearest-rank: `sorted[ceil(p·n)-1]`. Waktu diukur dengan
`std::time::Instant`.

## Host

| Hal | Nilai |
| --- | --- |
| CPU | GenuineIntel family 6 model 167 (`model name` di `/proc/cpuinfo` berisi `unknown`) |
| Core terlihat | 4 |
| RAM | 8 388 608 kB (8 GiB) |
| Kernel | `Linux version 4.19.0-gvisor` (sandbox gVisor) |
| Puncak RSS harness | 7 328 kB |
| Puncak RSS server | 8 360 kB |

Klien dan server memakai 4 core yang sama pada host gVisor ini.

## Bundle

| Hal | Nilai |
| --- | --- |
| Path | `runs/002-wdbc-baseline` |
| Nama | `logistic_regression` |
| Sesi | `002-wdbc-baseline` |
| `config_hash` | `b55a07de080ab45aa41eb5a2897f69ae7166fe2a29a206dbfdfffa0667517030` |
| Fitur | 30 (WDBC) |

## Hasil (run utama, `metrics.json`)

Satu permintaan:

| Jalur | n | p50 (ms) | p95 (ms) | p99 (ms) | max (ms) |
| --- | ---: | ---: | ---: | ---: | ---: |
| `POST /predict` | 200 | 0,864 | 1,431 | 4,568 | 7,104 |
| `POST /decision` | 200 | 0,928 | 1,465 | 1,787 | 7,201 |
| `GET /health` | 200 | 0,817 | 1,319 | 1,786 | 5,261 |

Dua permintaan bersamaan, latensi per permintaan dan waktu dinding pasangan:

| Jalur | n per permintaan | p50 per permintaan (ms) | p95 per permintaan (ms) | p99 per permintaan (ms) | max per permintaan (ms) | p50 waktu dinding (ms) | p95 waktu dinding (ms) | max waktu dinding (ms) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `POST /predict` | 200 | 1,410 | 2,224 | 5,242 | 5,385 | 1,820 | 2,503 | 5,668 |
| `POST /decision` | 200 | 1,800 | 8,486 | 19,503 | 52,366 | 2,153 | 12,064 | 52,596 |

## Tiga kali jalan (p50, ms)

| Ukuran | run 1 | run 2 | run 3 |
| --- | ---: | ---: | ---: |
| Satu permintaan, `/predict` | 0,864 | 1,007 | 1,401 |
| Satu permintaan, `/decision` | 0,928 | 1,079 | 1,507 |
| Satu permintaan, `/health` | 0,817 | 0,930 | 1,298 |
| Bersamaan, per permintaan `/predict` | 1,410 | 1,369 | 1,934 |
| Bersamaan, per permintaan `/decision` | 1,800 | 1,722 | 2,499 |
| Bersamaan, waktu dinding `/predict` | 1,820 | 1,681 | 2,361 |
| Bersamaan, waktu dinding `/decision` | 2,153 | 2,104 | 3,256 |

Ketiga run mencatat `errors` = 0 dan Git SHA yang sama.

## Yang mengejutkan

- p50 tetap di bawah 2 ms untuk semua kasus, jauh di bawah target 500 ms.
- Saat dua permintaan bersamaan, latensi per permintaan naik kira-kira
  1,6× untuk `/predict` dan 1,9× untuk `/decision` dibanding satu permintaan,
  padahal hitungannya hanya beberapa mikrodetik. Sebagian besar waktu ada di
  pembukaan koneksi TCP, penjadwalan utas, dan biaya sandbox gVisor, bukan di
  prediksi.
- Ekor `/decision` saat bersamaan lebih berat: p95 8,5 ms dan max 52,4 ms
  pada run utama, dibanding p95 1,5 ms saat satu permintaan. Penyebab yang
  terlihat: dua utas klien dan utas server berbagi 4 core, dan host dipakai
  bersama proses lain.

## Yang belum diukur

- Koneksi keep-alive dan pipelining (server selalu menutup koneksi).
- Lebih dari dua permintaan bersamaan, batas laju, dan perilaku saat beban
  penuh.
- TLS, permintaan berbadan besar (misalnya prompt puluhan kilobyte), dan
  rute selain `/predict`, `/decision`, `/health`.
- RAM dan latensi untuk graph MLP atau model yang lebih besar.

## Batas penggunaan

- Bisa: menunjukkan orde latensi HTTP pada satu host gVisor 4 core / 8 GiB
  untuk satu bundle WDBC 62 parameter, untuk satu permintaan dan untuk dua
  permintaan bersamaan.
- Belum bisa: mewakili beban banyak klien, keep-alive, TLS, atau model besar.
- Jangan dipakai untuk: menjanjikan batas latensi produksi atau membandingkan
  langsung dengan host lain (misalnya host Gate 3 yang 2 core / 4 GiB).

## Langkah berikutnya

Satu langkah: ukur kasus keep-alive dan lebih dari dua permintaan bersamaan
bila server akan dipakai di depan lebih dari satu klien.
