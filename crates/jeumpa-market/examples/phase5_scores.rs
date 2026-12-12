//! Jalur skor bersama untuk model luar pada Fase 5 (ADR-0007).
//!
//! Satu program, dua langkah, supaya setiap model luar dinilai dengan baris,
//! label, dan definisi metrik yang sama seperti baseline di
//! `runs/019-phase5-baseline/`:
//!
//! ```text
//! plan  -> plan.csv    (baris test berlabel + ambang kuantil train)
//! score -> metrics.json (Brier, NLL, ECE, akurasi + cakupan)
//! ```
//!
//! Model luar (Kronos, Kev, Jev, Laya, atau model lain) hanya menulis
//! `predictions.csv` berisi `horizon_minutes,timestamp_unix,p_down,p_flat,p_up`
//! untuk baris yang ada di `plan.csv`. Label dan ambang tetap dihitung di
//! sini, jadi model luar tidak bisa menggeser target.
//!
//! Usage:
//!   phase5_scores plan  [csv] [out_dir] [rows_per_horizon]
//!   phase5_scores baseline [csv] [out_dir] [horizons]
//!   phase5_scores score [csv] <pred_dir> <out_dir>
//!
//! `pred_dir` harus memuat `predictions.csv` dan `model.json` (nama, versi,
//! lisensi, sumber). Tanpa `model.json` skor tidak ditulis, karena angka
//! tanpa asal model bukan bukti.

use jeumpa_core::hash::sha256_hex;
use jeumpa_decide::{
    accuracy, brier_multiclass, expected_calibration_error, nll, Distribution, SoftmaxRegression,
};
use jeumpa_market::{
    calendar_splits, class_thresholds, classify, is_tradable, log_return_features,
    log_return_label, next_big_gap, parse_bar_line, purge, window_without_big_gap, Bar,
    HORIZONS_MINUTES, MAX_GAP_SECONDS, PURGE_BARS, SPLIT_NAMES,
};
use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const DEFAULT_CSV: &str = "data/btcusd-bitstamp-1min/btcusd_1-min_data.csv";
const DEFAULT_OUT: &str = "runs/020-kronos-comparison";
const DEFAULT_ROWS: usize = 500;
const CLIP_EPSILON: f32 = 1e-12;
const BINS: usize = 15;
const TEST_ROLE: usize = 4;
const FIT_ROW_CAP: usize = 300_000;
const EPOCHS: usize = 500;
const LEARNING_RATE: f32 = 0.5;
const L2: f32 = 1e-3;
const SEED: u64 = 2026_1212;

struct Bars {
    rows: Vec<Bar>,
    sha256: String,
    data_rows: usize,
    dropped_fill: usize,
}

fn load_bars(path: &Path) -> Result<Bars, String> {
    let bytes =
        fs::read(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let sha256 = sha256_hex(&bytes);
    let text = std::str::from_utf8(&bytes).map_err(|error| format!("csv is not utf-8: {error}"))?;
    let mut rows: Vec<Bar> = Vec::new();
    let mut data_rows = 0usize;
    let mut dropped_fill = 0usize;
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        if data_rows == 0 && line.starts_with("Timestamp") {
            continue;
        }
        data_rows += 1;
        match parse_bar_line(line) {
            Ok(bar) if is_tradable(&bar) => rows.push(bar),
            Ok(_) => dropped_fill += 1,
            Err(_) => {}
        }
    }
    if rows.is_empty() {
        return Err(String::from("no bars kept"));
    }
    Ok(Bars {
        rows,
        sha256,
        data_rows,
        dropped_fill,
    })
}

fn main() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    let mode = args.first().map(String::as_str).unwrap_or("plan");
    let csv_path = PathBuf::from(
        args.get(1)
            .cloned()
            .unwrap_or_else(|| DEFAULT_CSV.to_string()),
    );
    let bars = load_bars(&csv_path)?;
    match mode {
        "plan" => {
            let out_dir = PathBuf::from(
                args.get(2)
                    .cloned()
                    .unwrap_or_else(|| DEFAULT_OUT.to_string()),
            );
            let rows_per_horizon = match args.get(3) {
                Some(value) => value
                    .parse::<usize>()
                    .map_err(|_| format!("rows_per_horizon `{value}` is not a number"))?,
                None => DEFAULT_ROWS,
            };
            plan(&bars, &csv_path, &out_dir, rows_per_horizon)
        }
        "baseline" => {
            let out_dir = PathBuf::from(
                args.get(2)
                    .cloned()
                    .unwrap_or_else(|| String::from("runs/020-kronos-comparison/baseline")),
            );
            let horizons: Vec<usize> = match args.get(3) {
                Some(value) => value
                    .split(',')
                    .map(|item| item.trim().parse::<usize>())
                    .collect::<Result<Vec<usize>, _>>()
                    .map_err(|_| format!("horizons `{value}` is not a list of numbers"))?,
                None => vec![5],
            };
            baseline(&bars, csv_path.as_path(), &out_dir, &horizons)
        }
        "score" => {
            let pred_dir = args
                .get(2)
                .map(PathBuf::from)
                .ok_or_else(|| String::from("score needs <pred_dir>"))?;
            let out_dir = PathBuf::from(
                args.get(3)
                    .cloned()
                    .unwrap_or_else(|| pred_dir.to_string_lossy().to_string()),
            );
            score(&bars, &csv_path, &pred_dir, &out_dir)
        }
        other => Err(format!("unknown mode `{other}`; use plan or score")),
    }
}

fn plan(
    bars: &Bars,
    csv_path: &Path,
    out_dir: &Path,
    rows_per_horizon: usize,
) -> Result<(), String> {
    let rows = &bars.rows;
    let n = rows.len();
    let next_gap = next_big_gap(rows, MAX_GAP_SECONDS);
    let splits = calendar_splits(rows)
        .ok_or_else(|| String::from("dataset does not cover the ADR-0007 year boundaries"))?;

    let mut csv = String::from("horizon_minutes,timestamp_unix,bar_index,q33,q67,label\n");
    let mut summary: Vec<String> = Vec::new();
    let mut totals: Vec<usize> = Vec::new();
    for horizon in HORIZONS_MINUTES {
        let purged = splits.map(|split| purge(split, PURGE_BARS, n));
        // Thresholds: train role only, exactly as the baseline computes them.
        let mut train_labels: Vec<f64> = Vec::new();
        for t in purged[0].start..purged[0].end {
            if !window_without_big_gap(&next_gap, t, horizon) {
                continue;
            }
            if let Some(label) = log_return_label(rows, t, horizon) {
                train_labels.push(label);
            }
        }
        let (low, high) = class_thresholds(&train_labels)
            .ok_or_else(|| format!("cannot compute train quantiles for horizon {horizon}"))?;

        // Eligible test rows: same purge, gap rule, and label availability.
        let mut eligible: Vec<usize> = Vec::new();
        for t in purged[TEST_ROLE].start..purged[TEST_ROLE].end {
            if !window_without_big_gap(&next_gap, t, horizon) {
                continue;
            }
            if log_return_label(rows, t, horizon).is_some() {
                eligible.push(t);
            }
        }
        let step = eligible.len().div_ceil(rows_per_horizon.max(1)).max(1);
        let mut chosen = 0usize;
        for index in (0..eligible.len()).step_by(step) {
            let t = eligible[index];
            let label = log_return_label(rows, t, horizon)
                .ok_or_else(|| format!("label disappeared at index {t}"))?;
            csv.push_str(&format!(
                "{horizon},{},{t},{low:.12},{high:.12},{}\n",
                rows[t].timestamp,
                classify(label, low, high)
            ));
            chosen += 1;
            if chosen >= rows_per_horizon {
                break;
            }
        }
        totals.push(chosen);
        summary.push(format!(
            "    {{\"minutes\": {horizon}, \"eligible_test_rows\": {}, \"planned_rows\": {chosen}, \"stride\": {step}, \"q33\": {low:.12}, \"q67\": {high:.12}}}",
            eligible.len()
        ));
    }

    fs::create_dir_all(out_dir).map_err(|error| format!("cannot create out dir: {error}"))?;
    let plan_path = out_dir.join("plan.csv");
    fs::write(&plan_path, csv).map_err(|error| format!("cannot write plan: {error}"))?;

    let json = format!(
        "{{\n  \"session\": \"020-phase5-scores-plan\",\n  \"date\": \"2026-12-12\",\n  \"command\": \"cargo run --release -p jeumpa-market --example phase5_scores -- plan\",\n  \"dataset\": {{\"path\": \"{}\", \"sha256\": \"{}\", \"rows_data\": {}, \"rows_kept\": {}, \"rows_dropped_zero_volume_flat\": {}, \"license\": \"CC BY-SA 4.0\"}},\n  \"split\": {{\"source\": \"runs/015-phase5-split/summary.json\", \"roles\": {:?}, \"purge_bars\": {}, \"gap_rule_seconds\": {MAX_GAP_SECONDS}, \"eval_role\": \"{}\"}},\n  \"label\": \"ln(close(t+H)/close(t)); kelas down/flat/up dari kuantil 33/67 train\",\n  \"plan_file\": \"{}\",\n  \"total_planned_rows\": {},\n  \"horizons\": [\n{}\n  ]\n}}\n",
        csv_path.display(),
        bars.sha256,
        bars.data_rows,
        n,
        bars.dropped_fill,
        SPLIT_NAMES,
        PURGE_BARS,
        SPLIT_NAMES[TEST_ROLE],
        plan_path.display(),
        totals.iter().sum::<usize>(),
        summary.join(",\n")
    );
    fs::write(out_dir.join("plan.json"), json)
        .map_err(|error| format!("cannot write plan.json: {error}"))?;
    println!("wrote {}", plan_path.display());
    println!("planned rows per horizon: {:?}", totals);
    Ok(())
}

/// `baseline`: melatih softmax regression yang sama seperti
/// `phase5_baseline` (train 2012–2018, normalisasi train-only), lalu menulis
/// prediksi hanya untuk baris `plan.csv`. Dengan begitu baseline dan model
/// luar dinilai pada baris yang identik oleh langkah `score`.
fn baseline(
    bars: &Bars,
    csv_path: &Path,
    out_dir: &Path,
    horizons: &[usize],
) -> Result<(), String> {
    let plan_path = [out_dir.join("plan.csv"), out_dir.with_file_name("plan.csv")]
        .into_iter()
        .find(|path| path.exists())
        .ok_or_else(|| String::from("plan.csv not found; run `plan` first"))?;
    let plan_text =
        fs::read_to_string(&plan_path).map_err(|error| format!("cannot read plan: {error}"))?;
    let rows = &bars.rows;
    let n = rows.len();
    let next_gap = next_big_gap(rows, MAX_GAP_SECONDS);
    let splits = calendar_splits(rows)
        .ok_or_else(|| String::from("dataset does not cover the ADR-0007 year boundaries"))?;

    let mut csv = String::from("horizon_minutes,timestamp_unix,p_down,p_flat,p_up\n");
    let mut fitted: Vec<String> = Vec::new();
    for horizon in horizons {
        let purged = splits.map(|split| purge(split, PURGE_BARS, n));
        let mut train_raw: Vec<[f64; 4]> = Vec::new();
        let mut train_labels: Vec<f64> = Vec::new();
        for t in purged[0].start..purged[0].end {
            if !window_without_big_gap(&next_gap, t, *horizon) {
                continue;
            }
            let (Some(label), Some(raw)) = (
                log_return_label(rows, t, *horizon),
                log_return_features(rows, t),
            ) else {
                continue;
            };
            train_labels.push(label);
            train_raw.push(raw);
        }
        let (low, high) = class_thresholds(&train_labels)
            .ok_or_else(|| format!("cannot compute train quantiles for horizon {horizon}"))?;
        let train_classes: Vec<usize> = train_labels
            .iter()
            .map(|label| classify(*label, low, high))
            .collect();
        let stride = train_classes.len().div_ceil(FIT_ROW_CAP).max(1);
        let sampled: Vec<usize> = (0..train_classes.len()).step_by(stride).collect();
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
        let feature_rows: Vec<Vec<f32>> = sampled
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
            .fit(&feature_rows, &labels)
            .map_err(|error| format!("cannot fit horizon {horizon}: {error}"))?;

        let mut written = 0usize;
        for line in plan_text.lines().skip(1) {
            let fields: Vec<&str> = line.split(',').collect();
            if fields.len() != 6 || fields[0].parse::<usize>().ok() != Some(*horizon) {
                continue;
            }
            let timestamp: i64 = fields[1].parse().map_err(|_| "bad timestamp in plan")?;
            let index: usize = fields[2].parse().map_err(|_| "bad index in plan")?;
            let raw = log_return_features(rows, index)
                .ok_or_else(|| format!("no features at bar {index}"))?;
            let normalised: Vec<f32> = (0..4)
                .map(|feature| ((raw[feature] - mean[feature]) / std[feature]) as f32)
                .collect();
            let distribution = model
                .predict(&normalised)
                .map_err(|error| format!("invalid prediction: {error}"))?;
            let probabilities = distribution.probs();
            csv.push_str(&format!(
                "{horizon},{timestamp},{},{},{}\n",
                probabilities[0], probabilities[1], probabilities[2]
            ));
            written += 1;
        }
        fitted.push(format!(
            "    {{\"minutes\": {horizon}, \"params\": {}, \"train_rows\": {}, \"fit_rows\": {}, \"stride\": {stride}, \"predicted_rows\": {written}}}",
            model.params(),
            train_classes.len(),
            sampled.len()
        ));
    }

    fs::create_dir_all(out_dir).map_err(|error| format!("cannot create out dir: {error}"))?;
    fs::write(out_dir.join("predictions.csv"), csv)
        .map_err(|error| format!("cannot write predictions: {error}"))?;
    let model_meta = format!(
        "{{\n  \"name\": \"softmax_regression (jeumpa-decide)\",\n  \"version\": \"phase5 baseline, {LEARNING_RATE} learning rate, {EPOCHS} epochs, l2 {L2}, seed {SEED}\",\n  \"license\": \"Apache-2.0\",\n  \"source\": \"crates/jeumpa-market/examples/phase5_scores.rs baseline mode\",\n  \"parameters\": \"15 per horizon (4 features + bias, 3 classes)\",\n  \"method\": \"softmax regression on the four jeumpa-market features, z-score from train only, thresholds from train only\",\n  \"dataset\": \"{}\",\n  \"horizons\": [\n{}\n  ]\n}}\n",
        csv_path.display(),
        fitted.join(",\n")
    );
    fs::write(out_dir.join("model.json"), model_meta)
        .map_err(|error| format!("cannot write model.json: {error}"))?;
    println!("wrote {}", out_dir.join("predictions.csv").display());
    Ok(())
}

fn score(bars: &Bars, csv_path: &Path, pred_dir: &Path, out_dir: &Path) -> Result<(), String> {
    // `plan.csv` usually sits one level above the model directory, so a score
    // can live beside the predictions it scores.
    let candidates = [
        out_dir.join("plan.csv"),
        pred_dir.join("plan.csv"),
        pred_dir
            .parent()
            .map(|parent| parent.join("plan.csv"))
            .unwrap_or_else(|| PathBuf::from("plan.csv")),
    ];
    let plan_path = candidates
        .into_iter()
        .find(|path| path.exists())
        .ok_or_else(|| {
            format!(
                "no plan.csv beside {} ; run `plan` first",
                pred_dir.display()
            )
        })?;
    let plan_text =
        fs::read_to_string(&plan_path).map_err(|error| format!("cannot read plan: {error}"))?;
    let mut planned: HashMap<(usize, i64), usize> = HashMap::new();
    let mut per_horizon: HashMap<usize, Vec<usize>> = HashMap::new();
    for line in plan_text.lines().skip(1) {
        let fields: Vec<&str> = line.split(',').collect();
        if fields.len() != 6 {
            return Err(format!("bad plan row: {line}"));
        }
        let horizon: usize = fields[0].parse().map_err(|_| "bad horizon in plan")?;
        let timestamp: i64 = fields[1].parse().map_err(|_| "bad timestamp in plan")?;
        let label: usize = fields[5].parse().map_err(|_| "bad label in plan")?;
        planned.insert((horizon, timestamp), label);
        per_horizon.entry(horizon).or_default().push(label);
    }

    let pred_path = pred_dir.join("predictions.csv");
    let pred_text = fs::read_to_string(&pred_path)
        .map_err(|error| format!("cannot read {}: {error}", pred_path.display()))?;
    let mut predictions: HashMap<(usize, i64), [f32; 3]> = HashMap::new();
    let mut duplicate_rows = 0usize;
    let mut unknown_rows = 0usize;
    let mut bad_rows = 0usize;
    for (number, line) in pred_text.lines().enumerate() {
        if number == 0 && line.starts_with("horizon_minutes") {
            continue;
        }
        if line.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split(',').collect();
        if fields.len() != 5 {
            bad_rows += 1;
            continue;
        }
        let parse = |value: &str| value.trim().parse::<f64>().ok();
        let (Some(horizon), Some(timestamp), Some(down), Some(flat), Some(up)) = (
            fields[0].trim().parse::<usize>().ok(),
            fields[1].trim().parse::<i64>().ok(),
            parse(fields[2]),
            parse(fields[3]),
            parse(fields[4]),
        ) else {
            bad_rows += 1;
            continue;
        };
        let key = (horizon, timestamp);
        if !planned.contains_key(&key) {
            unknown_rows += 1;
            continue;
        }
        if predictions
            .insert(key, [down as f32, flat as f32, up as f32])
            .is_some()
        {
            duplicate_rows += 1;
        }
    }

    let model_meta = fs::read_to_string(pred_dir.join("model.json")).map_err(|error| {
        format!(
            "{} is missing ({error}); a score needs the model name, version, license, and source",
            pred_dir.join("model.json").display()
        )
    })?;
    for field in ["\"name\"", "\"version\"", "\"license\"", "\"source\""] {
        if !model_meta.contains(field) {
            return Err(format!("model.json has no {field}"));
        }
    }

    let mut horizon_blocks: Vec<String> = Vec::new();
    for horizon in HORIZONS_MINUTES {
        let expected = per_horizon.get(&horizon).map(Vec::as_slice).unwrap_or(&[]);
        let mut labels: Vec<usize> = Vec::new();
        let mut distributions: Vec<Distribution> = Vec::new();
        let mut non_finite = 0usize;
        for line in plan_text.lines().skip(1) {
            let fields: Vec<&str> = line.split(',').collect();
            if fields.len() != 6 || fields[0].parse::<usize>().ok() != Some(horizon) {
                continue;
            }
            let timestamp: i64 = fields[1].parse().map_err(|_| "bad timestamp in plan")?;
            let label: usize = fields[5].parse().map_err(|_| "bad label in plan")?;
            let Some(probabilities) = predictions.get(&(horizon, timestamp)) else {
                continue;
            };
            if probabilities.iter().any(|value| !value.is_finite()) {
                non_finite += 1;
                continue;
            }
            match Distribution::new(probabilities.to_vec()) {
                Ok(distribution) => {
                    distributions.push(distribution);
                    labels.push(label);
                }
                Err(_) => return Err(format!("row {timestamp} is not a distribution")),
            }
        }
        if distributions.is_empty() {
            horizon_blocks.push(format!(
                "    {{\"minutes\": {horizon}, \"planned_rows\": {}, \"scored_rows\": 0, \"status\": \"no predictions for this horizon\"}}",
                expected.len()
            ));
            continue;
        }
        let predicted: Vec<usize> = distributions.iter().map(Distribution::argmax).collect();
        let brier =
            brier_multiclass(&distributions, &labels).map_err(|error| format!("brier: {error}"))?;
        let log_loss = nll(&distributions, &labels, CLIP_EPSILON).map_err(|e| e.to_string())?;
        let calibration = expected_calibration_error(&distributions, &labels, BINS)
            .map_err(|e| e.to_string())?
            .ece;
        let acc = accuracy(&predicted, &labels).map_err(|e| e.to_string())?;
        let mut class_counts = [0usize; 3];
        for &label in &labels {
            class_counts[label] += 1;
        }
        let coverage = distributions.len() as f64 / expected.len().max(1) as f64;
        horizon_blocks.push(format!(
            "    {{\"minutes\": {horizon}, \"planned_rows\": {}, \"scored_rows\": {}, \"missing_rows\": {}, \"non_finite_rows\": {non_finite}, \"coverage\": {coverage:.6}, \"class_counts\": {{\"down\": {}, \"flat\": {}, \"up\": {}}}, \"model\": {{\"brier\": {brier:.6}, \"nll\": {log_loss:.6}, \"ece\": {calibration:.6}, \"accuracy\": {acc:.6}}}}}",
            expected.len(),
            distributions.len(),
            expected.len().saturating_sub(distributions.len()),
            class_counts[0],
            class_counts[1],
            class_counts[2]
        ));
    }

    fs::create_dir_all(out_dir).map_err(|error| format!("cannot create out dir: {error}"))?;
    let json = format!(
        "{{\n  \"session\": \"020-phase5-scores\",\n  \"date\": \"2026-12-12\",\n  \"command\": \"cargo run --release -p jeumpa-market --example phase5_scores -- score\",\n  \"dataset\": {{\"path\": \"{}\", \"sha256\": \"{}\", \"rows_kept\": {}, \"license\": \"CC BY-SA 4.0\"}},\n  \"split\": {{\"source\": \"runs/015-phase5-split/summary.json\", \"eval_role\": \"{}\", \"purge_bars\": {}, \"gap_rule_seconds\": {MAX_GAP_SECONDS}}},\n  \"metric_definitions\": {{\"brier\": \"multiclass, jeumpa_decide::brier_multiclass\", \"nll\": \"jeumpa_decide::nll, epsilon {CLIP_EPSILON}\", \"ece\": \"equal-width, {BINS} bin\", \"accuracy\": \"argmax equals label\"}},\n  \"plan_file\": \"{}\",\n  \"predictions_file\": \"{}\",\n  \"prediction_rows\": {{\"unknown\": {unknown_rows}, \"duplicate\": {duplicate_rows}, \"bad\": {bad_rows}}},\n  \"model\": {},\n  \"horizons\": [\n{}\n  ],\n  \"limits\": [\n    \"only the rows in plan.csv are scored; coverage is reported per horizon\",\n    \"no spread, fee, slippage, or latency in this score\",\n    \"a point forecast must be turned into probabilities by its own harness; how that is done is part of model.json notes\",\n    \"the split is chronological, so an external model that saw later data in pre-training is not comparable to a model trained here\"\n  ]\n}}\n",
        csv_path.display(),
        bars.sha256,
        bars.rows.len(),
        SPLIT_NAMES[TEST_ROLE],
        PURGE_BARS,
        plan_path.display(),
        pred_path.display(),
        model_meta.trim(),
        horizon_blocks.join(",\n")
    );
    let out_path = out_dir.join("metrics.json");
    fs::write(&out_path, json).map_err(|error| format!("cannot write metrics: {error}"))?;
    println!("wrote {}", out_path.display());
    Ok(())
}
