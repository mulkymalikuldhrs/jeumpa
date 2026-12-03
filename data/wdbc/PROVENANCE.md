# Dataset provenance — WDBC

## Source

- **Dataset:** Breast Cancer Wisconsin (Diagnostic), UCI Machine Learning
  Repository ID 17.
- **Page:** https://archive.ics.uci.edu/dataset/17/breast+cancer+wisconsin+diagnostic
- **Download used:** https://archive.ics.uci.edu/static/public/17/breast+cancer+wisconsin+diagnostic.zip
- **Retrieved:** 2026-12-03.
- **Archive SHA-256:** `bc154869ef13f753f9e2b5a17e248cfe1ba4b6721db7c4da9f4880e40b05d3af`
- **Creators:** Dr. William H. Wolberg, W. Nick Street, Olvi L. Mangasarian
  (University of Wisconsin).
- **Citation:** W. N. Street, W. H. Wolberg, O. L. Mangasarian, "Nuclear
  feature extraction for breast tumor diagnosis", IS&T/SPIE 1993
  International Symposium on Electronic Imaging, vol. 1905, pp. 861–870,
  San Jose, CA, 1993.

## Licence

**CC BY 4.0** (Creative Commons Attribution 4.0 International), as stated
on the UCI dataset page on 2026-12-03. Attribution: the creators above
and the UCI Machine Learning Repository. The derived file in this
directory keeps the same licence; it is redistributed unmodified in
content apart from the transformations listed below.

## File in this repository

`wdbc.csv`

- SHA-256: `d2b217a64772ce7bedbcc2cc39bbbc5d3ffe728e637cb25971cd945f208f3d1c`
- 570 lines: one header plus 569 samples; 31 columns.

## Transformations applied

1. The `ID` column was dropped. It is an identifier, not a measurement,
   and it carries no predictive meaning.
2. Line endings were converted from CRLF to LF.
3. Nothing else was changed: no rows were removed, rescaled, imputed, or
   reordered, and the two-decimal/four-significant-digit values are the
   published ones.

Standardisation for the models is fitted **inside** the run on the train
split only; the CSV itself is not standardised.

## Label definition

The `diagnosis` column holds `M` (malignant) or `B` (benign), from fine
needle aspirate image analysis.

| CSV value | Class index | Meaning | Count |
|---|---:|---|---:|
| `B` | 0 | benign | 357 |
| `M` | 1 | malignant | 212 |

This is the published diagnostic label. It is not a prediction Jeumpa
should act on: see the limits in `runs/002-wdbc-baseline/REPORT.md`.

## Features

Thirty real-valued features in the published order: for each of ten cell
nucleus measurements (radius, texture, perimeter, area, smoothness,
compactness, concavity, concave points, symmetry, fractal dimension) the
**mean**, the **standard error**, and the **worst** value. Column names in
`wdbc.csv` follow the UCI attribute list.

## Data quality checks (2026-12-03)

- 569 samples, 30 features, 2 classes.
- Missing values: none (the UCI attribute file states none, and every
  field parsed as a finite number).
- Exact duplicate feature vectors: 0.

## Split

Not fixed in this file. The run assigns samples with the five-way
seeded splitter (`SplitManifest::from_ratios`, seed 1337, ratios
0.50/0.15/0.15/0.10/0.10) and records the resulting counts in
`runs/002-wdbc-baseline/metrics.json`.
