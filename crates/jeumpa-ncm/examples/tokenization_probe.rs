//! Probe: does class information survive the residual-VQ tokenizer?
//!
//! Same WDBC split protocol as Gate 1 (five roles, seeds 1337–1346) and the
//! same softmax regression. The only change is the input:
//!
//! - **baseline**: logistic regression on the 30 standardised features.
//! - **tokens**: logistic regression on those features after the codebook
//!   reconstruction, i.e. what the predictor would actually see.
//!
//! The codebook is trained on the train split only, with the real Rust
//! trainer (`jeumpa_ncm::train_codebooks`) and the real tokenizer
//! (`ResidualVq::encode`/`decode`). Class information that survives
//! tokenization should keep test accuracy and NLL close to the baseline;
//! whatever is lost shows up as the gap between the two.
//!
//! Grid: 1/2/3 levels × 8/16/32 entries, the same cells as
//! `runs/016-codebook-size-sweep/`.
//!
//! Writes `runs/017-tokenization-probe/summary.json`.

use jeumpa_core::hash::sha256_hex;
use jeumpa_decide::{
    accuracy, brier_multiclass, nll, Distribution, MetricError, SoftmaxRegression, SplitManifest,
    SplitRole,
};
use jeumpa_ncm::{train_codebooks, ResidualVq};
use std::fs;
use std::path::Path;

const FEATURES: usize = 30;
const CLASSES: usize = 2;
const ITERATIONS: usize = 25;
const CLIP: f32 = 1e-12;
const DATA_PATH: &str = "data/wdbc/wdbc.csv";
const DATASET_CSV_SHA256: &str = "d2b217a64772ce7bedbcc2cc39bbbc5d3ffe728e637cb25971cd945f208f3d1c";
const SEEDS: [u64; 10] = [1337, 1338, 1339, 1340, 1341, 1342, 1343, 1344, 1345, 1346];
const CELLS: [(usize, usize); 9] = [
    (1, 8),
    (2, 8),
    (3, 8),
    (1, 16),
    (2, 16),
    (3, 16),
    (1, 32),
    (2, 32),
    (3, 32),
];

struct Sample {
    features: Vec<f32>,
    label: usize,
}

#[derive(Clone, Copy)]
struct Metrics {
    accuracy: f64,
    nll: f64,
    brier: f64,
}

fn load(path: &Path) -> Vec<Sample> {
    let bytes =
        fs::read(path).unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
    let digest = sha256_hex(&bytes);
    assert_eq!(
        digest, DATASET_CSV_SHA256,
        "WDBC csv does not match the pin"
    );
    let text = String::from_utf8(bytes).expect("utf-8 csv");
    let mut lines = text.lines();
    let header = lines.next().expect("CSV header");
    assert_eq!(
        header.split(',').count(),
        FEATURES + 1,
        "unexpected column count"
    );
    let mut samples = Vec::new();
    for (index, line) in lines.enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let mut fields = line.split(',');
        let label = match fields.next().expect("label field") {
            "M" => 1usize,
            "B" => 0usize,
            other => panic!("row {}: unknown diagnosis {other:?}", index + 2),
        };
        let mut features = Vec::with_capacity(FEATURES);
        for field in fields {
            let value: f32 = field
                .parse()
                .unwrap_or_else(|_| panic!("row {}: unparsable value {field:?}", index + 2));
            assert!(value.is_finite(), "row {}: non-finite value", index + 2);
            features.push(value);
        }
        assert_eq!(features.len(), FEATURES, "row {}: wrong width", index + 2);
        samples.push(Sample { features, label });
    }
    samples
}

/// z-score fitted on the train split only, then written back as `f32`.
fn standardise(samples: &[Sample], train: &[usize]) -> Vec<Vec<f32>> {
    let mut mean = vec![0.0f64; FEATURES];
    for &index in train {
        for (column, value) in samples[index].features.iter().enumerate() {
            mean[column] += f64::from(*value);
        }
    }
    for value in &mut mean {
        *value /= train.len() as f64;
    }
    let mut variance = vec![0.0f64; FEATURES];
    for &index in train {
        for (column, value) in samples[index].features.iter().enumerate() {
            let difference = f64::from(*value) - mean[column];
            variance[column] += difference * difference;
        }
    }
    for value in &mut variance {
        *value /= train.len() as f64;
    }
    let scale: Vec<f64> = variance
        .iter()
        .map(|value| value.sqrt().max(1e-6))
        .collect();
    samples
        .iter()
        .map(|sample| {
            sample
                .features
                .iter()
                .enumerate()
                .map(|(column, value)| (f64::from(*value) - mean[column]) / scale[column])
                .collect::<Vec<f64>>()
                .into_iter()
                .map(|value| value as f32)
                .collect()
        })
        .collect()
}

fn evaluate(
    model: &SoftmaxRegression,
    rows: &[Vec<f32>],
    labels: &[usize],
) -> Result<Metrics, MetricError> {
    let distributions: Vec<Distribution> = rows
        .iter()
        .map(|row| model.predict(row).expect("valid logits"))
        .collect();
    let predictions: Vec<usize> = distributions.iter().map(Distribution::argmax).collect();
    Ok(Metrics {
        accuracy: f64::from(accuracy(&predictions, labels)?),
        nll: f64::from(nll(&distributions, labels, CLIP)?),
        brier: f64::from(brier_multiclass(&distributions, labels)?),
    })
}

fn fit_and_evaluate(
    seed: u64,
    train_rows: &[Vec<f32>],
    train_labels: &[usize],
    test_rows: &[Vec<f32>],
    test_labels: &[usize],
) -> Metrics {
    let mut model = SoftmaxRegression::new(FEATURES, CLASSES, seed);
    model.fit(train_rows, train_labels).expect("logistic fit");
    evaluate(&model, test_rows, test_labels).expect("test metrics")
}

/// Mean, population SD, min, and max of a series.
fn stat(values: &[f64]) -> (f64, f64, f64, f64) {
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    let variance = values
        .iter()
        .map(|value| (value - mean).powi(2))
        .sum::<f64>()
        / values.len() as f64;
    (
        mean,
        variance.sqrt(),
        values.iter().cloned().fold(f64::INFINITY, f64::min),
        values.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
    )
}

fn stat_json(values: &[f64]) -> String {
    let (mean, sd, min, max) = stat(values);
    let values: Vec<String> = values.iter().map(|value| format!("{value:.6}")).collect();
    format!(
        "{{\"mean\": {mean:.6}, \"sd\": {sd:.6}, \"min\": {min:.6}, \"max\": {max:.6}, \"values\": [{}]}}",
        values.join(", ")
    )
}

fn cell_key(levels: usize, entries: usize) -> String {
    format!("L{levels}-E{entries}")
}

fn main() {
    const DEFAULT_DIR: &str = "runs/017-tokenization-probe";
    let out_dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| DEFAULT_DIR.to_string());
    let out = Path::new(&out_dir);
    fs::create_dir_all(out).expect("create output directory");

    let samples = load(Path::new(DATA_PATH));
    assert_eq!(samples.len(), 569, "WDBC has 569 samples");

    // metric name -> per-seed values, for the baseline and for each cell
    let mut baseline = [Vec::new(), Vec::new(), Vec::new()];
    // Majority-class floor: how much accuracy asks no feature at all.
    let mut prior_accuracy: Vec<f64> = Vec::new();
    let mut cells: Vec<[Vec<f64>; 3]> = (0..CELLS.len())
        .map(|_| [Vec::new(), Vec::new(), Vec::new()])
        .collect();
    let mut per_seed_json: Vec<String> = Vec::new();

    for &seed in &SEEDS {
        let manifest = SplitManifest::from_ratios(569, [0.5, 0.15, 0.15, 0.1, 0.1], seed)
            .expect("split ratios fit");
        manifest
            .validate(569)
            .expect("manifest partitions the data");
        let train = manifest.indices(SplitRole::Train);
        let test = manifest.indices(SplitRole::Test);
        let scaled = standardise(&samples, &train);
        let labels: Vec<usize> = samples.iter().map(|sample| sample.label).collect();

        let train_rows: Vec<Vec<f32>> = train.iter().map(|&index| scaled[index].clone()).collect();
        let test_rows: Vec<Vec<f32>> = test.iter().map(|&index| scaled[index].clone()).collect();
        let train_labels: Vec<usize> = train.iter().map(|&index| labels[index]).collect();
        let test_labels: Vec<usize> = test.iter().map(|&index| labels[index]).collect();

        let mut class_counts = [0usize; CLASSES];
        for &label in &train_labels {
            class_counts[label] += 1;
        }
        let majority = usize::from(class_counts[1] > class_counts[0]);
        let prior_correct = test_labels
            .iter()
            .filter(|&&label| label == majority)
            .count();
        prior_accuracy.push(prior_correct as f64 / test_labels.len() as f64);

        // Baseline: the same classifier on the untouched features.
        let base = fit_and_evaluate(seed, &train_rows, &train_labels, &test_rows, &test_labels);
        baseline[0].push(base.accuracy);
        baseline[1].push(base.nll);
        baseline[2].push(base.brier);

        // One 3-level codebook per entry count; a k-level cell reads the
        // prefix, which is exactly what training k levels produces.
        let mut trained: Vec<(usize, Vec<Vec<Vec<f32>>>)> = Vec::new();
        for entries in [8usize, 16, 32] {
            let codebooks =
                train_codebooks(&train_rows, 3, entries, ITERATIONS).expect("codebook fit");
            trained.push((entries, codebooks));
        }

        let mut seed_cells: Vec<String> = Vec::new();
        for (position, &(levels, entries)) in CELLS.iter().enumerate() {
            let codebooks = trained
                .iter()
                .find(|(count, _)| *count == entries)
                .map(|(_, codebooks)| codebooks[..levels].to_vec())
                .expect("entries were trained");
            let tokenizer = ResidualVq::new(FEATURES, codebooks).expect("valid codebook");
            let reconstruct = |rows: &[Vec<f32>]| -> Vec<Vec<f32>> {
                rows.iter()
                    .map(|row| tokenizer.quantize(row).expect("encode").1)
                    .collect()
            };
            let metrics = fit_and_evaluate(
                seed,
                &reconstruct(&train_rows),
                &train_labels,
                &reconstruct(&test_rows),
                &test_labels,
            );
            cells[position][0].push(metrics.accuracy);
            cells[position][1].push(metrics.nll);
            cells[position][2].push(metrics.brier);
            seed_cells.push(format!(
                "\"{}\": {{\"accuracy\": {:.6}, \"nll\": {:.6}, \"brier\": {:.6}}}",
                cell_key(levels, entries),
                metrics.accuracy,
                metrics.nll,
                metrics.brier
            ));
        }

        per_seed_json.push(format!(
            "  {{\"seed\": {seed}, \"train\": {}, \"test\": {},\n   \"baseline\": {{\"accuracy\": {:.6}, \"nll\": {:.6}, \"brier\": {:.6}}},\n   \"cells\": {{{}}}}}",
            train.len(),
            test.len(),
            base.accuracy,
            base.nll,
            base.brier,
            seed_cells.join(", ")
        ));
        println!(
            "seed {seed}: baseline acc={:.4} nll={:.4} | L3E16 acc={:.4} nll={:.4}",
            base.accuracy,
            base.nll,
            cells[CELLS.len() - 4][0].last().unwrap(),
            cells[CELLS.len() - 4][1].last().unwrap()
        );
    }

    let base_acc = stat(&baseline[0]).0;
    let mut cell_json: Vec<String> = Vec::new();
    for (position, &(levels, entries)) in CELLS.iter().enumerate() {
        let accuracy = &cells[position][0];
        let loss = &cells[position][1];
        let brier = &cells[position][2];
        let accuracy_delta: Vec<f64> = accuracy
            .iter()
            .zip(&baseline[0])
            .map(|(reconstructed, original)| reconstructed - original)
            .collect();
        let nll_delta: Vec<f64> = loss
            .iter()
            .zip(&baseline[1])
            .map(|(reconstructed, original)| reconstructed - original)
            .collect();
        let worse = accuracy_delta
            .iter()
            .filter(|value| **value < -1e-9)
            .count();
        let better = accuracy_delta.iter().filter(|value| **value > 1e-9).count();
        cell_json.push(format!(
            "  \"{}\": {{\"levels\": {levels}, \"entries\": {entries}, \"parameters\": {},\n   \"accuracy\": {},\n   \"nll\": {},\n   \"brier\": {},\n   \"paired_accuracy_delta\": {},\n   \"paired_nll_delta\": {},\n   \"seeds_accuracy_worse\": {worse}, \"seeds_accuracy_better\": {better},\n   \"accuracy_retained\": {:.6}}}",
            cell_key(levels, entries),
            levels * entries * FEATURES,
            stat_json(accuracy),
            stat_json(loss),
            stat_json(brier),
            stat_json(&accuracy_delta),
            stat_json(&nll_delta),
            stat(accuracy).0 / base_acc
        ));
    }

    let json = format!(
        "{{\n \"session\": \"{}\",\n \"stage\": \"ADR-0006 tahap B, probe informasi kelas setelah tokenisasi\",\n \"date\": \"2026-12-10\",\n \"task\": \"wdbc-binary\",\n \"dataset\": {{\"csv\": \"{}\", \"csv_sha256\": \"{}\", \"samples\": 569, \"features\": {}}},\n \"protocol\": {{\n  \"seeds\": {:?},\n  \"split_ratios\": [0.5, 0.15, 0.15, 0.1, 0.1],\n  \"iterations\": {},\n  \"classifier\": \"softmax regression, lr 0.5, 600 epochs, l2 1e-3, seed = split seed\",\n  \"input_baseline\": \"30 standardised features\",\n  \"input_tokens\": \"same features after residual-VQ reconstruction (quantize then decode)\",\n  \"codebook_trained_on\": \"train split only\",\n  \"note_on_levels\": \"a k-level cell reads the first k levels of the 3-level codebook; residual k-means trains each level on the previous residual, so this equals training k levels\"\n }},\n \"baseline_original_features\": {{\"accuracy\": {}, \"nll\": {}, \"brier\": {}}},\n \"prior_majority_accuracy\": {},\n \"cells\": {{\n{}\n }},\n \"per_seed\": [\n{}\n ],\n \"limits\": [\n  \"One dataset: WDBC (UCI 17), 569 rows; final test is 57 rows and train 285 rows.\",\n  \"Only softmax regression is probed; a different classifier could use the same tokens differently.\",\n  \"Reconstruction is one-step VQ of standardised features, not the stage-B predictor.\",\n  \"No calibration or conformal is applied; the numbers are raw softmax outputs.\",\n  \"10 seeds change the split and the codebook; they are not 10 datasets.\"\n ]\n}}\n",
        out.file_name().and_then(|name| name.to_str()).unwrap_or("017-tokenization-probe"),
        DATA_PATH,
        DATASET_CSV_SHA256,
        FEATURES,
        SEEDS,
        ITERATIONS,
        stat_json(&baseline[0]),
        stat_json(&baseline[1]),
        stat_json(&baseline[2]),
        stat_json(&prior_accuracy),
        cell_json.join(",\n"),
        per_seed_json.join(",\n")
    );
    let path = out.join("summary.json");
    fs::write(&path, json).expect("write summary");
    println!("wrote {}", path.display());
}
