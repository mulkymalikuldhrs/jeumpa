//! Fase 5 baseline per horizon (ADR-0007 §6): class prior from train, then a
//! softmax regression on the four `jeumpa-market` features.
//!
//! Usage: `phase5_baseline [csv] [out_dir]`
//!
//! The chronological split, the purge, and the "gap > 5 minutes" rule come
//! from `runs/015-phase5-split/` (`jeumpa-market`). Features are standardised
//! with train statistics only; the test split is never used for fitting,
//! scaling, or threshold choice.
//!
//! The fit uses every `stride`-th train row, so the run stays inside the
//! five-minute command budget. The stride and the exact row count are written
//! to the JSON; the evaluation uses every labelled row of each role.
//!
//! Writes `<out_dir>/metrics.json`.

use jeumpa_core::hash::sha256_hex;
use jeumpa_decide::{
    accuracy, brier_multiclass, expected_calibration_error, nll, Distribution, SoftmaxRegression,
};
use jeumpa_market::{
    calendar_splits, class_thresholds, classify, is_tradable, log_return_features,
    log_return_label, next_big_gap, parse_bar_line, purge, window_without_big_gap, Bar,
    HORIZONS_MINUTES, MAX_GAP_SECONDS, PURGE_BARS, SPLIT_NAMES,
};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

const DEFAULT_CSV: &str = "data/btcusd-bitstamp-1min/btcusd_1-min_data.csv";
const DEFAULT_OUT: &str = "runs/019-phase5-baseline";
const SESSION: &str = "019-phase5-baseline";
const DATE: &str = "2026-12-12";
const CLIP_EPSILON: f32 = 1e-12;
const BINS: usize = 15;
const FIT_ROW_CAP: usize = 300_000;
const EPOCHS: usize = 500;
const LEARNING_RATE: f32 = 0.5;
const L2: f32 = 1e-3;
const SEED: u64 = 2026_1212;
const FEATURE_NAMES: [&str; 4] = [
    "log_return_1m",
    "log_return_5m",
    "log_return_15m",
    "realized_vol_15m",
];

struct RoleEval {
    samples: usize,
    brier: f32,
    nll: f32,
    ece: f32,
    accuracy: f32,
}

fn evaluate(distributions: &[Distribution], labels: &[usize]) -> Result<RoleEval, String> {
    let predictions: Vec<usize> = distributions.iter().map(Distribution::argmax).collect();
    Ok(RoleEval {
        samples: distributions.len(),
        brier: brier_multiclass(distributions, labels).map_err(|error| error.to_string())?,
        nll: nll(distributions, labels, CLIP_EPSILON).map_err(|error| error.to_string())?,
        ece: expected_calibration_error(distributions, labels, BINS)
            .map_err(|error| error.to_string())?
            .ece,
        accuracy: accuracy(&predictions, labels).map_err(|error| error.to_string())?,
    })
}

fn role_json(role: &RoleEval) -> String {
    format!(
        "{{\"samples\": {}, \"brier\": {:.6}, \"nll\": {:.6}, \"ece\": {:.6}, \"accuracy\": {:.6}}}",
        role.samples, role.brier, role.nll, role.ece, role.accuracy
    )
}

fn main() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let csv_path = PathBuf::from(args.next().unwrap_or_else(|| DEFAULT_CSV.to_string()));
    let out_dir = PathBuf::from(args.next().unwrap_or_else(|| DEFAULT_OUT.to_string()));

    let bytes = fs::read(&csv_path)
        .map_err(|error| format!("cannot read {}: {error}", csv_path.display()))?;
    let dataset_sha256 = sha256_hex(&bytes);
    let text = std::str::from_utf8(&bytes).map_err(|error| format!("csv is not utf-8: {error}"))?;

    let mut bars: Vec<Bar> = Vec::new();
    let mut data_rows = 0usize;
    let mut dropped_fill = 0usize;
    let mut invalid_rows = 0usize;
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        if data_rows == 0 && line.starts_with("Timestamp") {
            continue;
        }
        data_rows += 1;
        match parse_bar_line(line) {
            Ok(bar) if is_tradable(&bar) => bars.push(bar),
            Ok(_) => dropped_fill += 1,
            Err(_) => invalid_rows += 1,
        }
    }
    drop(bytes);
    if bars.is_empty() {
        return Err("no bars kept".to_string());
    }

    let n = bars.len();
    let next_gap = next_big_gap(&bars, MAX_GAP_SECONDS);
    let splits = calendar_splits(&bars)
        .ok_or_else(|| "dataset does not cover the ADR-0007 year boundaries".to_string())?;

    let mut json = String::new();
    json.push_str("{\n");
    json.push_str(&format!("  \"session\": \"{SESSION}\",\n"));
    json.push_str(&format!("  \"date\": \"{DATE}\",\n"));
    json.push_str("  \"task\": \"phase5-market-baseline-per-horizon\",\n");
    json.push_str(
        "  \"command\": \"cargo run --release -p jeumpa-market --example phase5_baseline\",\n",
    );
    json.push_str("  \"dataset\": {\n");
    json.push_str(&format!("    \"path\": \"{}\",\n", csv_path.display()));
    json.push_str(&format!("    \"sha256\": \"{dataset_sha256}\",\n"));
    json.push_str("    \"license\": \"CC BY-SA 4.0\",\n");
    json.push_str(
        "    \"attribution\": \"Zielak (mczielinski), Bitcoin Historical Data, Kaggle\",\n",
    );
    json.push_str(&format!("    \"rows_data\": {data_rows},\n"));
    json.push_str(&format!("    \"rows_kept\": {n},\n"));
    json.push_str(&format!(
        "    \"rows_dropped_zero_volume_flat\": {dropped_fill},\n"
    ));
    json.push_str(&format!("    \"rows_invalid\": {invalid_rows}\n"));
    json.push_str("  },\n");

    json.push_str("  \"split\": {\n");
    json.push_str(
        "    \"scheme\": \"reused unchanged from runs/015-phase5-split (ADR-0007 §5)\",\n",
    );
    json.push_str("    \"source\": \"runs/015-phase5-split/summary.json\",\n");
    json.push_str(&format!("    \"purge_bars_per_role\": {PURGE_BARS},\n"));
    json.push_str(&format!("    \"gap_rule_seconds\": {MAX_GAP_SECONDS},\n"));
    json.push_str("    \"roles\": [");
    for (index, name) in SPLIT_NAMES.iter().enumerate() {
        let comma = if index + 1 == SPLIT_NAMES.len() {
            ""
        } else {
            ", "
        };
        json.push_str(&format!("\"{name}\"{comma}"));
    }
    json.push_str("],\n");
    json.push_str("    \"boundaries\": [\n");
    for (index, split) in splits.iter().enumerate() {
        let comma = if index + 1 == splits.len() { "" } else { "," };
        json.push_str(&format!(
            "      {{\"name\": \"{}\", \"start\": {}, \"end\": {}, \"rows\": {}, \"start_utc\": \"{}\", \"end_utc\": \"{}\"}}{comma}\n",
            split.name,
            split.start,
            split.end,
            split.len(),
            jeumpa_market::utc_string(bars[split.start].timestamp),
            jeumpa_market::utc_string(bars[split.end - 1].timestamp)
        ));
    }
    json.push_str("    ]\n");
    json.push_str("  },\n");

    json.push_str("  \"method\": {\n");
    json.push_str(&format!("    \"features\": {FEATURE_NAMES:?},\n"));
    json.push_str("    \"normalization\": \"z-score with mean and standard deviation from the fitted train sample only\",\n");
    json.push_str("    \"classes\": \"down if r < q33, flat if q33 <= r <= q67, up if r > q67; q33/q67 from train only\",\n");
    json.push_str(&format!("    \"fit_row_cap\": {FIT_ROW_CAP},\n"));
    json.push_str(&format!("    \"metric_binning\": \"equal-width, {BINS} bins, from jeumpa_decide::expected_calibration_error\",\n"));
    json.push_str(&format!("    \"clip_epsilon\": {CLIP_EPSILON},\n"));
    json.push_str("    \"no_temperature_scaling\": true\n");
    json.push_str("  },\n");

    json.push_str("  \"horizons\": [\n");
    let mut blocks: Vec<String> = Vec::new();
    for horizon in HORIZONS_MINUTES {
        let started = Instant::now();
        let purged = splits.map(|split| purge(split, PURGE_BARS, n));

        // Train pass: raw features and labels, both from purged train rows.
        let mut train_raw: Vec<[f64; 4]> = Vec::new();
        let mut train_labels: Vec<f64> = Vec::new();
        let mut train_skipped = 0usize;
        for t in purged[0].start..purged[0].end {
            if !window_without_big_gap(&next_gap, t, horizon) {
                train_skipped += 1;
                continue;
            }
            let (Some(label), Some(raw)) = (
                log_return_label(&bars, t, horizon),
                log_return_features(&bars, t),
            ) else {
                train_skipped += 1;
                continue;
            };
            train_labels.push(label);
            train_raw.push(raw);
        }
        let (q33, q67) = class_thresholds(&train_labels)
            .ok_or_else(|| format!("cannot compute train quantiles for horizon {horizon}"))?;
        let train_classes: Vec<usize> = train_labels
            .iter()
            .map(|label| classify(*label, q33, q67))
            .collect();
        let mut class_counts = [0usize; 3];
        for &class in &train_classes {
            class_counts[class] += 1;
        }
        let train_rows = train_classes.len();
        let prior_probs: Vec<f32> = class_counts
            .iter()
            .map(|count| *count as f32 / train_rows as f32)
            .collect();
        let prior = Distribution::new(prior_probs.clone())
            .map_err(|error| format!("prior is not a distribution: {error}"))?;

        // Fit sample: every `stride`-th train row, capped at FIT_ROW_CAP.
        let stride = train_rows.div_ceil(FIT_ROW_CAP).max(1);
        let sampled: Vec<usize> = (0..train_rows).step_by(stride).collect();
        let mut mean = [0.0f64; 4];
        for index in &sampled {
            for (slot, value) in mean.iter_mut().zip(train_raw[*index].iter()) {
                *slot += value / sampled.len() as f64;
            }
        }
        let mut std = [0.0f64; 4];
        for (feature, slot) in std.iter_mut().enumerate() {
            let mut total = 0.0f64;
            for index in &sampled {
                let diff = train_raw[*index][feature] - mean[feature];
                total += diff * diff;
            }
            let value = (total / sampled.len() as f64).sqrt();
            *slot = if value.is_finite() && value > 1e-12 {
                value
            } else {
                1.0
            };
        }
        let features: Vec<Vec<f32>> = sampled
            .iter()
            .map(|index| {
                let raw = train_raw[*index];
                (0..4)
                    .map(|feature| ((raw[feature] - mean[feature]) / std[feature]) as f32)
                    .collect()
            })
            .collect();
        let labels: Vec<usize> = sampled.iter().map(|index| train_classes[*index]).collect();

        let mut model =
            SoftmaxRegression::new(4, 3, SEED).with_hyperparameters(LEARNING_RATE, EPOCHS, L2);
        model
            .fit(&features, &labels)
            .map_err(|error| format!("cannot fit horizon {horizon}: {error}"))?;
        let fit_seconds = started.elapsed().as_secs_f64();

        let mut role_blocks: Vec<(String, String, String)> = Vec::new();
        for role in 1..splits.len() {
            let mut labels: Vec<usize> = Vec::new();
            let mut dists_logistic: Vec<Distribution> = Vec::new();
            for t in purged[role].start..purged[role].end {
                if !window_without_big_gap(&next_gap, t, horizon) {
                    continue;
                }
                let (Some(label), Some(raw)) = (
                    log_return_label(&bars, t, horizon),
                    log_return_features(&bars, t),
                ) else {
                    continue;
                };
                let normalised: Vec<f32> = (0..4)
                    .map(|feature| ((raw[feature] - mean[feature]) / std[feature]) as f32)
                    .collect();
                labels.push(classify(label, q33, q67));
                dists_logistic.push(
                    model
                        .predict(&normalised)
                        .map_err(|error| format!("invalid prediction: {error}"))?,
                );
            }
            let dists_prior = vec![prior.clone(); labels.len()];
            let prior_eval = evaluate(&dists_prior, &labels)?;
            let logistic_eval = evaluate(&dists_logistic, &labels)?;
            role_blocks.push((
                SPLIT_NAMES[role].to_string(),
                role_json(&prior_eval),
                role_json(&logistic_eval),
            ));
        }

        let mut block = String::new();
        block.push_str("    {\n");
        block.push_str(&format!("      \"minutes\": {horizon},\n"));
        block.push_str(&format!(
            "      \"thresholds\": {{\"q33\": {q33:.12}, \"q67\": {q67:.12}}},\n"
        ));
        block.push_str(&format!(
            "      \"train_class_counts\": {{\"down\": {}, \"flat\": {}, \"up\": {}}},\n",
            class_counts[0], class_counts[1], class_counts[2]
        ));
        block.push_str(&format!("      \"train_rows\": {train_rows},\n"));
        block.push_str(&format!("      \"train_rows_skipped\": {train_skipped},\n"));
        block.push_str(&format!(
            "      \"fit_sample\": {{\"rows\": {}, \"stride\": {stride}}},\n",
            sampled.len()
        ));
        block.push_str(&format!(
            "      \"normalization\": {{\"mean\": [{:.9}, {:.9}, {:.9}, {:.9}], \"std\": [{:.9}, {:.9}, {:.9}, {:.9}]}},\n",
            mean[0], mean[1], mean[2], mean[3], std[0], std[1], std[2], std[3]
        ));
        block.push_str(&format!(
            "      \"prior\": {{\"params\": 3, \"probabilities\": [{:.6}, {:.6}, {:.6}], \"per_role\": {{\n",
            prior_probs[0], prior_probs[1], prior_probs[2]
        ));
        for (index, (role, prior_json, _)) in role_blocks.iter().enumerate() {
            let comma = if index + 1 == role_blocks.len() {
                ""
            } else {
                ","
            };
            block.push_str(&format!("        \"{role}\": {prior_json}{comma}\n"));
        }
        block.push_str("      }},\n");
        block.push_str(&format!(
            "      \"logistic_regression\": {{\"params\": {}, \"learning_rate\": {LEARNING_RATE}, \"epochs\": {EPOCHS}, \"l2\": {L2}, \"seed\": {SEED}, \"fit_seconds\": {fit_seconds:.3}, \"per_role\": {{\n",
            model.params()
        ));
        for (index, (role, _, logistic_json)) in role_blocks.iter().enumerate() {
            let comma = if index + 1 == role_blocks.len() {
                ""
            } else {
                ","
            };
            block.push_str(&format!("        \"{role}\": {logistic_json}{comma}\n"));
        }
        block.push_str("      }}\n");
        block.push_str("    }");
        blocks.push(block);
    }
    json.push_str(&blocks.join(",\n"));
    json.push_str("\n  ],\n");

    json.push_str("  \"limits\": [\n");
    json.push_str("    \"no temperature scaling, conformal coverage, abstain policy, or backtest cost in this run\",\n");
    json.push_str("    \"features are the four jeumpa-market log-return and volatility values; no other feature set is measured\",\n");
    json.push_str("    \"the fit uses every stride-th train row because the full 2.3M-row train split does not fit the command budget; evaluation uses every labelled row of each role\",\n");
    json.push_str("    \"the split is chronological, so the roles are not class-balanced and the thresholds stay fixed from train\",\n");
    json.push_str("    \"no small MLP comparison and no Kronos comparison in this run\"\n");
    json.push_str("  ]\n");
    json.push_str("}\n");

    fs::create_dir_all(&out_dir).map_err(|error| format!("cannot create out dir: {error}"))?;
    let path = out_dir.join("metrics.json");
    fs::write(&path, json).map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    println!("wrote {}", path.display());
    Ok(())
}
