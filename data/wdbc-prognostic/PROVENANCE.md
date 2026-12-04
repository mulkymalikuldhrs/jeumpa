# Dataset provenance — WDBC Prognostic (external OOD set)

## Source

- **Dataset:** Breast Cancer Wisconsin (Prognostic), UCI Machine Learning
  Repository ID 16.
- **Page:** https://archive.ics.uci.edu/dataset/16/breast+cancer+wisconsin+prognostic
- **Download used:** https://archive.ics.uci.edu/static/public/16/breast+cancer+wisconsin+prognostic.zip
- **Retrieved:** 2026-12-03.
- **Archive SHA-256:** `730c9fa3030704c25f0acb936154595197c34334b816e7d706f342ff7710f09a`
- **Creators:** Dr. William H. Wolberg, W. Nick Street, Olvi L. Mangasarian
  (University of Wisconsin).
- **Citation:** W. Wolberg, W. Street, O. Mangasarian (1995), *Breast Cancer
  Wisconsin (Prognostic)*, UCI Machine Learning Repository,
  https://doi.org/10.24432/C5GK50. Related paper: W. N. Street, W. H.
  Wolberg, O. L. Mangasarian, "Nuclear feature extraction for breast tumor
  diagnosis", IS&T/SPIE 1993, vol. 1905, pp. 861–870.

## Licence

**CC BY 4.0** (Creative Commons Attribution 4.0 International), as stated
on the UCI dataset page on 2026-12-03. Attribution: the creators above and
the UCI Machine Learning Repository. The derived file in this directory
keeps the same licence.

## File in this repository

`wdbc-prognostic.csv`

- SHA-256: `a9e6c6bf13098de502914bfeb59aa20ef03bf0579a6dcc0d373acdd1baf28e01`
- 199 lines: one header plus 198 samples; 30 columns.
- Column names are the WDBC names, in the published feature order.

## Transformations applied

1. Fields 1–3 of `wpbc.data` (ID, outcome `R`/`N`, time to recurrence) were
   dropped: they are identifiers/outcomes, not measurements.
2. Fields 34–35 (tumor size, lymph node status) were dropped. They are not
   part of the 30 nucleus features the diagnostic model consumes.
3. Fields 4–33 — the 30 real-valued nucleus features, published in the same
   order and units as WDBC — were kept unmodified. No row was rescaled,
   imputed, deduplicated at file level, or reordered.
4. Line endings: LF. Comma-separated, one header line.
5. Four published rows carry `?` in field 34/35 (tumor size or lymph node
   status). That field is not part of the 30 features, so no feature value
   in this file is missing.

## Overlap with WDBC — why the run excludes rows

Both UCI datasets were extracted from the same image database, and their
feature vectors overlap exactly: **156 of the 198 prognostic rows carry a
30-feature vector that also appears in `data/wdbc/wdbc.csv`**. Those rows
are the same measurements, so they are in-distribution by construction and
would make an OOD false-negative rate meaningless.

The run therefore keeps every published row in this file and drops rows
whose 30-feature vector appears in WDBC **at evaluation time**, matching on
the parsed feature values. The count of dropped rows (156) and evaluated
rows (41) is recorded in `runs/002-wdbc-baseline/metrics.json` under `ood`.
The 30 columns are kept as published so the exclusion rule can be audited
and replayed; the file itself is not pre-filtered.

## Why this is an OOD set, and what it is not

- The remaining 42 cases are consecutive patients from a **different cohort
  and a different clinical endpoint** (recurrence/prognosis, 1984–1995
  follow-up) that do not appear in the diagnostic set.
- It is the same measurement modality and feature definition as WDBC, so it
  tests **covariate shift within one feature space**, not a new modality
  (images, text, sensors) and not a different feature schema.
- The 42 rows are the residue after removing duplicates, so they are not a
  random sample of the prognostic cohort. The false-negative rate on them
  is an estimate with a 2.4-point granularity, not a population parameter.

## Labels

The prognostic label (`R` = recur, `N` = non-recur) is **not** used: the
OOD evaluation only asks whether each detector flags the input, not whether
the model would classify it correctly. No relabelling is applied.
