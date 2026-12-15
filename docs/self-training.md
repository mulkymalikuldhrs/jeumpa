# Self-training otonom

Jalur offline yang melatih ulang bundle dari data interaksi dan
memutuskan sendiri apakah kandidat layak menggantikan bundle yang sedang
dilayani. Aturannya di ADR-0010; bukti pertama di
`runs/028-self-training/`.

## Perintah

```bash
python3 -m venv .venv
.venv/bin/python -m pip install -r train/requirements.txt
./scripts/self-train.sh
```

Hasil ditulis ke `runs/028-self-training/`. Skrip keluar non-zero bila satu
langkah gagal. `PYTHON` bisa diarahkan ke interpreter lain yang punya
`onnx`, `onnxruntime`, `numpy`, dan `jsonschema`.

## Empat langkah

| Langkah | Perintah | Isi |
| --- | --- | --- |
| 1 | `self_train simulate` | membangun replay `observations.jsonl` lewat modul `Learning`: baris `train` berlabel asli, baris lain tanpa label, baris `test` hanya ke `eval.jsonl` |
| 2 | `self_train fit` | melatih softmax regression dari baris berlabel + label semu (prediksi bundle lama dengan probabilitas ≥ ambang), mengalibrasi suhu pada 20 % baris berlabel terakhir, menulis `model.json` kandidat |
| 3 | `train/export_onnx.py` | memvalidasi `model.json` terhadap skema bundle dan menulis `model.onnx` |
| 4 | `self_train judge` | menilai bundle lama dan kandidat pada `eval.jsonl`, menulis `metrics.json` dan keputusan promosi |

Contoh memanggil satu langkah langsung:

```bash
cargo run --release -p jeumpa-serve --example self_train -- fit \
  --base runs/002-wdbc-baseline --data /tmp/replay \
  --out /tmp/candidate --min-confidence 0.90 --max-pseudo-ratio 1.0
```

## Aturan promosi

Kandidat hanya dipromosikan bila pada baris evaluasi berlabel asli:

- Brier kandidat lebih rendah dari bundle lama;
- NLL kandidat lebih rendah dari bundle lama;
- ECE kandidat di bawah 0,15.

Bila ketiganya benar, skrip menyalin kandidat ke `promoted/` dan salinan
bundle lama ke `rollback/`, lalu membuktikan bundle kandidat bisa dimuat
`jeumpa-serve predict`. Bila tidak, kandidat disimpan sebagai bukti dan
bundle yang dilayani tidak berubah. Server tidak pernah mengubah bobot
saat inference.

## Hasil 2026-12-15

`runs/028-self-training/`:

- replay 512 baris: 285 berlabel, 227 tanpa label;
- label semu dipakai 221 dari 227 (6 di bawah ambang 0,90);
- eval 57 baris test berlabel;
- bundle lama: Brier 0,019805, NLL 0,029052, ECE 0,018375, akurasi 0,982456;
- kandidat: Brier 0,023053, NLL 0,032529, ECE 0,018000, akurasi 0,982456;
- keputusan: **tidak dipromosikan**.

Akurasi sama dan model lama sudah di langit-langit split (56 dari 57 benar).
Label semu tidak menambah informasi, dan kandidat dilatih pada 228 baris
berlabel ditambah 221 label semu. Rincian dan batas ada di
`runs/028-self-training/REPORT.md`.

## Batas

- Satu dataset (WDBC), satu split, 57 baris test. Tidak ada klaim performa
  di luar itu.
- Label semu berasal dari prediksi model sendiri, jadi hanya dipakai offline
  dan tidak pernah menjadi data evaluasi.
- Ambang keyakinan dan rasio label semu belum diukur sensitivitasnya.
- Promosi ke direktori layanan tetap langkah review; belum otomatis.
- Jalur ini bukan gate baru: Gate 4 dan Gate 5 tetap terbuka.
