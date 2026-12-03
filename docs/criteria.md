# Criteria — syarat gate

Setiap gate wajib memenuhi lima hal: tes hijau, metrik tercatat di
`runs/<session>/metrics.json`, `USABLE.md`, hasil dijelaskan kepada
pemilik, dan commit menyertakan bukti/metrik. Hasil negatif yang terukur
tetap sah; klaim tanpa angka tidak.

## Gate 0 · Fondasi — PASSED
- [x] `cargo test` dan tes numerik fondasi lulus pada baseline yang dicatat.
- [x] Matmul cocok dengan referensi NumPy dalam toleransi yang dicatat.
- [x] XOR 4/4 benar.
- [x] `runs/000-baseline/metrics.json` tersedia.
- [x] `crates/jeumpa-core/USABLE.md` tersedia.

## Gate 1 · Probabilistic baseline
- [ ] Prior/majority baseline dan logistic regression baseline tersedia.
- [ ] Small MLP dibandingkan dengan baseline sederhana.
- [ ] Distribusi klasifikasi finite, non-negative, dan jumlah probabilitas = 1
  dalam toleransi numerik.
- [ ] Brier Score, NLL, accuracy, confusion matrix, sample count tercatat.
- [ ] Train/validation/calibration/conformal-calibration/test dipisahkan.
- [ ] Seed, data revision/hash, label definition, dan config hash tercatat.
- [ ] Tidak ada final-test tuning.
- [ ] `USABLE.md` dan metrics lengkap.

## Gate 2 · Calibration dan uncertainty
- [ ] ECE < 0.15 pada evaluasi yang ditetapkan; jumlah bin, strategi binning,
  dan jumlah sampel dilaporkan.
- [ ] Brier dan NLL sebelum/sesudah calibration dilaporkan.
- [ ] Reliability diagram dan per-bin counts tersedia.
- [ ] Conformal nominal coverage ditetapkan sebelum test.
- [ ] Empirical coverage dan average prediction-set size dilaporkan.
- [ ] Asumsi exchangeability dan keterbatasan distribution shift dinyatakan.
- [ ] Abstention rate dan selective risk dilaporkan; tidak dipaksa ke
  rentang 5–40%.
- [ ] OOD/unbound false-positive dan false-negative dilaporkan.

## Gate 3 · Rust inference
- [ ] ONNX model berhasil dimuat di Rust.
- [ ] Python/Rust parity lulus toleransi numerik yang ditetapkan.
- [ ] Replay untuk fixture identik lulus.
- [ ] Total parameter neural yang aktif ≤40M.
- [ ] Peak RAM <1.5 GB dan jalur cepat <500 ms pada perangkat acuan,
  atau hasil negatif tercatat sebagai gate gagal.
- [ ] Uji offline membuktikan jalur inti tidak membutuhkan network.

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
