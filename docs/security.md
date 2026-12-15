# Keamanan

## Yang dilindungi

Dataset, model/checkpoint, hash konfigurasi, log keputusan, kredensial,
dan sistem downstream yang dapat mengambil tindakan berdasarkan output.

## Aturan

- Kredensial hanya di Secrets. Tidak di kode, notebook, commit, log,
  stdout, atau percakapan.
- `.gitignore` wajib mengecualikan data mentah, checkpoint model,
  `.env*`, token, dan file credential.
- Core tidak memiliki network I/O.
- Agen berjalan di sandbox dan menghasilkan diff untuk review.
- Tidak ada eksekusi transaksi tanpa konfirmasi manusia.
- Input/dataset tidak pernah dianggap sebagai instruksi sistem.
- Log hanya menyimpan metadata yang diperlukan; minimalkan data pribadi.

## Ancaman model dan data

| Ancaman | Dampak | Mitigasi |
|---|---|---|
| Dataset poisoning/mislabeled | probabilitas menyesatkan | provenance, hash, label audit, baseline, held-out test |
| Data leakage | metrik terlalu optimistis | split terpisah, chronology, anti-lookahead |
| Calibration leakage | ECE palsu/optimistis | calibration split terpisah, final test terkunci |
| Distribution shift | probabilitas memburuk | drift monitoring, OOD, abstain, evaluasi per regime |
| Prompt/instruction injection di data | perilaku tidak aman | data diperlakukan sebagai data, bukan perintah |
| Model artifact tampering | inference berubah | hash/signature, pinned artifact, versioning |
| Self-training feedback loop | error/model collapse | tidak ada online self-update; self-training hanya offline (ADR-0010), label semu di atas ambang keyakinan, promosi hanya bila Brier dan NLL lebih rendah dan ECE < 0,15 pada data berlabel asli, rollback menyimpan bundle lama (`docs/self-training.md`) |
| Secret exposure | akun disalahgunakan | secret manager, redaction, rotate/revoke |
| Agent filesystem/network abuse | kehilangan data/eksfiltrasi | sandbox, least privilege, diff review |

## Promosi model

1. Training dan calibration dilakukan offline.
2. Model dibekukan dan dievaluasi pada held-out data.
3. Artefak, config, data manifest, dan metrics diberi versi/hash.
4. Promotion membutuhkan review/approval.
5. Rollback ke model sebelumnya harus tersedia.

## Uang dan tindakan

Jeumpa menghasilkan estimasi dan keputusan terstruktur, bukan otorisasi
transaksi. Tidak ada live-money execution atau automatic transaction.
Risk gate tidak boleh dilewati oleh output model.

## Jika terjadi insiden

Jangan menyalin atau mengulang kredensial. Cabut/rotasi di layanan asal,
catat dampak, dan perbaiki sumber paparan setelah akses diamankan.
