# Criteria — syarat gate

Setiap gate wajib memenuhi lima hal: tes hijau, metrik tercatat di
`runs/<session>/metrics.json`, `USABLE.md`, hasil dijelaskan kepada
pemilik, dan commit menyertakan bukti/metrik. Hasil negatif yang terukur
tetap sah; klaim tanpa angka tidak.

## Gate 0 · Fondasi — PASSED
- [x] `cargo test` dan tes numerik fondasi lulus pada baseline yang dicatat.
- [x] Matmul cocok dengan referensi NumPy dalam toleransi yang dicatat
  (`runs/000-baseline/numpy_parity.json`, toleransi 1e-5, selisih
  maksimum 5,67e-8, NumPy 2.5.5).
- [x] XOR 4/4 benar.
- [x] `runs/000-baseline/metrics.json` tersedia.
- [x] `crates/jeumpa-core/USABLE.md` tersedia.

## Gate 1 · Probabilistic baseline — PASSED pada tugas sintetis dan pada data nyata WDBC
- [x] Prior/majority baseline dan logistic regression baseline tersedia.
- [x] Small MLP dibandingkan dengan baseline sederhana.
- [x] Distribusi klasifikasi finite, non-negative, dan jumlah probabilitas = 1
  dalam toleransi numerik.
- [x] Brier Score, NLL, accuracy, confusion matrix, sample count tercatat.
- [x] Train/validation/calibration/conformal-calibration/test dipisahkan.
- [x] Seed, data revision/hash, label definition, dan config hash tercatat.
- [x] Tidak ada final-test tuning.
- [x] `USABLE.md` dan metrics lengkap.

Bukti: `runs/001-probability-baseline/metrics.json` dan `REPORT.md`
(tugas sintetis), serta `runs/002-wdbc-baseline/metrics.json` dan
`REPORT.md` (WDBC, UCI ID 17, CC BY 4.0, label dan split tercatat).
Satu seed per tugas. Tidak ada klaim di luar kedua dataset itu; test
WDBC hanya 57 sampel dan datasetnya benchmark diagnostik publik.

## Gate 2 · Calibration dan uncertainty — PASSED dengan batas
- [x] ECE < 0.15 pada evaluasi yang ditetapkan; jumlah bin, strategi binning,
  dan jumlah sampel dilaporkan. Hasil: 0,0184 (WDBC) dan 0,1009 (sintetis),
  15 bin equal-width, 57 dan 120 sampel test.
- [x] Brier dan NLL sebelum/sesudah calibration dilaporkan.
- [x] Per-bin counts dan statistik bin tersimpan di `metrics.json`
  (reliability diagram sebagai gambar belum dibuat).
- [x] Conformal nominal coverage ditetapkan sebelum test (0,90).
- [x] Empirical coverage dan average prediction-set size dilaporkan,
  termasuk jumlah set kosong.
- [x] Asumsi exchangeability dan keterbatasan distribution shift dinyatakan.
- [x] Abstention rate dan selective risk dilaporkan; tidak dipaksa ke
  rentang 5–40%. Hasil WDBC: 6/57 abstain (0,1053) dengan selective risk
  0 pada 51 yang dijawab; sintetis: 0,3417 dengan selective risk 0,2278.
- [x] Policy abstain memperlakukan prediction set kosong sebagai abstain,
  menghitung alasan secara terpisah (`abstained_empty_set`,
  `abstained_low_confidence`), dan tetap melaporkan hasil policy
  `max_prob` saja sebagai pembanding di `metrics.json`.
- [x] OOD/unbound false-positive dan false-negative dilaporkan untuk dua
  detektor dan dua set unbound. **Batas:** set unbound adalah korupsi
  sintetis dari baris test, bukan data dari domain lain, jadi ini bukti
  bahwa pengukuran berjalan, bukan bukti kemampuan OOD di lapangan.

Bukti: `runs/002-wdbc-baseline/metrics.json` bagian `reliability` dan
`ood`, serta `runs/001-probability-baseline/metrics.json` bagian
`reliability`. Satu hal yang belum ditutup: pengukuran OOD pada data OOD
nyata.

## Gate 3 · Rust inference — SEBAGIAN
- [x] Kontrak artefak model v1 tercatat dan dapat diperiksa
  (`docs/model-artifact.md`, `schemas/model-bundle.schema.json`, ADR-0004).
- [x] ONNX model berhasil dimuat dan dijalankan di Rust melalui
  `jeumpa-onnx` (subset `MatMul`/`Add`/`Div`/`Softmax`, bukan runtime ONNX
  umum).
- [x] Python/Rust parity lulus toleransi numerik yang ditetapkan (1e-5):
  selisih maksimum 1,19e-7 pada 114 nilai, argmax identik 57/57, hasil
  eksekusi ulang identik.
- [ ] Replay untuk fixture identik lulus lintas proses (dengan hash
  model/config/input).
- [x] Total parameter neural yang aktif ≤40M: model v1 62 parameter,
  dicatat di `parity.json`. Ini belum menjadi uji untuk model besar.
- [ ] Peak RAM <1.5 GB dan jalur cepat <500 ms pada perangkat acuan,
  atau hasil negatif tercatat sebagai gate gagal.
- [ ] Uji offline membuktikan jalur inti tidak membutuhkan network.

Bukti: `runs/002-wdbc-baseline/model.json` dan `model.onnx`,
`runs/003-onnx-parity/parity.json` dan `metrics.json`. Gate belum lulus
karena replay lintas proses, latency/RAM, dan uji offline belum diukur.

## Gate 4 · Hierarchical/NCM — opsional
- [ ] Ada baseline lulus sebagai pembanding.
- [ ] Total parameter gabungan ≤40M.
- [ ] Metrik probabilitas dan latency dibandingkan pada data held-out.
- [ ] Early exit tidak merusak coverage/calibration di luar toleransi.
- [ ] Kompleksitas hanya dipertahankan bila manfaatnya terukur.

## Gate 5 · Time-series/market
- [ ] Split kronologis dan anti-lookahead tests hijau.
- [ ] Target/horizon/unit didefinisikan.
- [ ] Spread, fee, slippage, dan latency dimasukkan ke backtest.
- [ ] Brier/NLL/calibration per horizon dan regime dilaporkan.
- [ ] Drift dan kegagalan model dicatat.
- [ ] Tidak ada live execution atau transaksi otomatis.

## Gate 6 · Serving
- [ ] Output sesuai JSON Schema.
- [ ] Jalur decide tidak memanggil LLM atau network.
- [ ] Model/config/schema version tercatat.
- [ ] Uji API dan CLI berhasil.

## Gate 7 · Agent
- [ ] Sandbox membatasi filesystem dan network.
- [ ] Semua perubahan menghasilkan diff.
- [ ] Audit log dan human review tersedia.

## Catatan metrik

- Brier Score mengukur kualitas probabilitas; definisi multiclass yang
  dipakai harus ditulis.
- NLL menghukum probabilitas sangat yakin yang salah.
- ECE bergantung pada strategi binning; jangan laporkan angka tanpa
  definisi bin dan count.
- Accuracy tidak menggantikan metrik probabilitas.
- Conformal coverage adalah sifat prosedur pada asumsi tertentu, bukan
  confidence individual pada satu prediksi.
