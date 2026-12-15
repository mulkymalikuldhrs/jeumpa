//! Self-training otonom (offline) untuk bundle v1 Jeumpa.
//!
//! Tiga langkah terpisah, semuanya offline dan bisa direplay:
//!
//! 1. `simulate` — membangun direktori replay `jeumpa-serve` (format
//!    `observations.jsonl`) dari split WDBC yang sama dengan
//!    `runs/002-wdbc-baseline`: baris `train` dikirim sebagai label asli,
//!    baris validasi/kalibrasi/conformal dikirim tanpa label, dan baris
//!    `test` disimpan terpisah di `eval.jsonl` (tidak pernah masuk replay).
//! 2. `fit` — membaca replay, memisahkan baris berlabel (80 % latih, 20 %
//!    kalibrasi suhu, urut kedatangan), memberi label semu pada baris tanpa
//!    label hanya bila probabilitas teratas model sekarang ≥ ambang, lalu
//!    melatih softmax regression baru dan menulis `model.json` kandidat.
//! 3. `judge` — menilai bundle lama dan kandidat pada `eval.jsonl` (label
//!    asli) dan memutuskan promosi: hanya bila Brier dan NLL kandidat lebih
//!    rendah dan ECE kandidat di bawah target 0,15. `model.onnx` kandidat
//!    dibuat oleh `train/export_onnx.py` sebelum langkah ini.
//!
//! Batas: label semu berasal dari prediksi model sendiri, jadi hanya dipakai
//! offline dan hanya boleh menggantikan model lama lewat keputusan `judge`
//! pada data berlabel asli. Tidak ada perubahan bobot saat inference.

use jeumpa_core::hash::sha256_hex;
use jeumpa_decide::calibration::{expected_calibration_error, fit_temperature};
use jeumpa_decide::{
    accuracy, brier_multiclass, nll, Distribution, SoftmaxRegression, SplitManifest, SplitRole,
};
use jeumpa_onnx::parse_json;
use jeumpa_serve::learn::{Learning, LearningOptions};
use jeumpa_serve::Bundle;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const FEATURES: usize = 30;
const CLASSES: usize = 2;
const BINS: usize = 15;
const CLIP: f32 = 1e-12;
const SEED: u64 = 1337;
const RATIOS: [f64; 5] = [0.5, 0.15, 0.15, 0.1, 0.1];
const DEFAULT_CSV: &str = "data/wdbc/wdbc.csv";
const ECE_TARGET: f32 = 0.15;

const USAGE: &str = "\
self_train — offline self-training with a held-out promotion check

Usage:
  self_train simulate --bundle <dir> --data <dir> --eval <file>
                      [--csv data/wdbc/wdbc.csv] [--seed 1337]
  self_train fit      --base <dir> --data <dir> --out <dir>
                      [--min-confidence 0.90] [--max-pseudo-ratio 1.0]
                      [--fit-fraction 0.8] [--seed 1337] [--date YYYY-MM-DD]
  self_train judge    --base <dir> --candidate <dir> --eval <file> --out <dir>
                      [--date YYYY-MM-DD]

simulate: replay rows go to <data>/observations.jsonl through jeumpa-serve's
Learning module. Rows of the train split carry real labels; validation,
probability-calibration, and conformal rows carry no label. The test split is
written to <file> and never enters the replay directory.

fit: labels the unlabelled rows with the current bundle's prediction only
when the top probability is at or above --min-confidence, capped at
--max-pseudo-ratio times the labelled rows. Writes <out>/model.json and
<out>/fit.json.

judge: evaluates both bundles on the labelled <file> and promotes only when
the candidate has a lower Brier score, a lower NLL, and an ECE below 0.15.
Writes <out>/metrics.json.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("--help" | "-h") | None => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Some("simulate") => run_simulate(&args[1..]),
        Some("fit") => run_fit(&args[1..]),
        Some("judge") => run_judge(&args[1..]),
        Some(other) => Err(format!("unknown command `{other}`\n\n{USAGE}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("self_train: {message}");
            ExitCode::from(2)
        }
    }
}

fn option(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|arg| arg == name)
        .and_then(|index| args.get(index + 1))
        .cloned()
}

fn number<T: std::str::FromStr>(args: &[String], name: &str, default: T) -> Result<T, String> {
    match option(args, name) {
        Some(raw) => raw
            .parse()
            .map_err(|_| format!("{name} needs a number, got `{raw}`")),
        None => Ok(default),
    }
}

fn today() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0);
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let days = (seconds / 86_400) as i64;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    format!("{year:04}-{month:02}-{day:02}")
}

fn f32_list(values: &[f32]) -> String {
    values
        .iter()
        .map(|value| format!("{value}"))
        .collect::<Vec<_>>()
        .join(", ")
}

struct Sample {
    features: Vec<f32>,
    label: usize,
}

fn load_csv(path: &Path) -> Result<Vec<Sample>, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let mut lines = text.lines();
    let header = lines.next().ok_or("CSV header missing")?;
    let columns = header.split(',').count();
    if columns != FEATURES + 1 {
        return Err(format!(
            "{}: expected a label plus {FEATURES} features, found {columns} columns",
            path.display()
        ));
    }
    let mut samples = Vec::new();
    for (index, line) in lines.enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let mut fields = line.split(',');
        let label = match fields.next().unwrap_or("") {
            "M" => 1usize,
            "B" => 0usize,
            other => return Err(format!("row {}: unknown diagnosis {other:?}", index + 2)),
        };
        let mut features = Vec::with_capacity(FEATURES);
        for field in fields {
            let value: f32 = field
                .parse()
                .map_err(|_| format!("row {}: unparsable value {field:?}", index + 2))?;
            if !value.is_finite() {
                return Err(format!("row {}: non-finite value", index + 2));
            }
            features.push(value);
        }
        if features.len() != FEATURES {
            return Err(format!("row {}: wrong width", index + 2));
        }
        samples.push(Sample { features, label });
    }
    Ok(samples)
}

fn run_simulate(args: &[String]) -> Result<(), String> {
    let bundle_path = option(args, "--bundle").ok_or("--bundle is required")?;
    let data = option(args, "--data").ok_or("--data is required")?;
    let eval_path = option(args, "--eval").ok_or("--eval is required")?;
    let csv = option(args, "--csv").unwrap_or_else(|| DEFAULT_CSV.to_string());
    let seed: u64 = number(args, "--seed", SEED)?;

    let bundle = Bundle::load(&bundle_path).map_err(|error| error.to_string())?;
    if bundle.features() != FEATURES {
        return Err(format!(
            "bundle expects {} features, the simulation has {FEATURES}",
            bundle.features()
        ));
    }
    let samples = load_csv(Path::new(&csv))?;
    let manifest = SplitManifest::from_ratios(samples.len(), RATIOS, seed)
        .map_err(|error| error.to_string())?;
    let train = manifest.indices(SplitRole::Train);
    let test = manifest.indices(SplitRole::Test);
    let mut pool: Vec<usize> = manifest.indices(SplitRole::Validation);
    pool.extend(manifest.indices(SplitRole::ProbabilityCalibration));
    pool.extend(manifest.indices(SplitRole::ConformalCalibration));
    pool.sort_unstable();
    let counts = manifest.counts();

    let options = LearningOptions {
        checkpoint_every: 0,
        ..LearningOptions::default()
    };
    let learning = Learning::open_with(&data, &bundle_path, options)?;
    let classes = bundle.classes().to_vec();

    let started = std::time::Instant::now();
    let mut appended = 0usize;
    let mut labelled = 0usize;
    for &index in &pool {
        let sample = &samples[index];
        let row_started = std::time::Instant::now();
        let prediction = bundle
            .predict(&sample.features)
            .map_err(|error| error.to_string())?;
        let predicted = prediction
            .label(&classes)
            .ok_or("prediction index outside the class list")?
            .to_string();
        let outcome = learning.record(
            &sample.features,
            Some(&predicted),
            None,
            row_started.elapsed().as_secs_f64() * 1000.0,
            "self-train-sim",
        );
        if outcome.as_str() != "appended" {
            return Err(format!(
                "pool row {index}: expected appended, got {}",
                outcome.as_str()
            ));
        }
        appended += 1;
    }
    for &index in &train {
        let sample = &samples[index];
        let row_started = std::time::Instant::now();
        let prediction = bundle
            .predict(&sample.features)
            .map_err(|error| error.to_string())?;
        let predicted = prediction
            .label(&classes)
            .ok_or("prediction index outside the class list")?
            .to_string();
        let outcome = learning.record(
            &sample.features,
            Some(&predicted),
            Some(&classes[sample.label]),
            row_started.elapsed().as_secs_f64() * 1000.0,
            "self-train-sim",
        );
        if outcome.as_str() != "labelled" {
            return Err(format!(
                "train row {index}: expected labelled, got {}",
                outcome.as_str()
            ));
        }
        labelled += 1;
    }

    let mut eval = String::new();
    for &index in &test {
        let sample = &samples[index];
        eval.push_str(&format!(
            "{{\"features\":[{}],\"label\":\"{}\"}}\n",
            f32_list(&sample.features),
            classes[sample.label]
        ));
    }
    if let Some(parent) = Path::new(&eval_path).parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create evaluator dir: {error}"))?;
    }
    fs::write(&eval_path, eval.as_bytes())
        .map_err(|error| format!("cannot write {eval_path}: {error}"))?;

    let counts_now = learning.counts();
    println!(
        "{{\"status\":\"simulated\",\"records\":{},\"labelled\":{},\"unlabelled\":{},\"eval_rows\":{},\"split_counts\":[{},{},{},{},{}],\"seconds\":{:.3}}}",
        counts_now.records,
        labelled,
        appended,
        test.len(),
        counts[0],
        counts[1],
        counts[2],
        counts[3],
        counts[4],
        started.elapsed().as_secs_f64()
    );
    Ok(())
}

struct ReplayRow {
    features: Vec<f32>,
    label: Option<String>,
}

fn read_replay(path: &Path) -> Result<Vec<ReplayRow>, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let mut rows = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let json = parse_json(line)
            .map_err(|error| format!("{}:{}: not JSON: {error:?}", path.display(), index + 1))?;
        let entries = json
            .get("features")
            .and_then(|value| value.as_array())
            .ok_or_else(|| format!("{}:{}: no features array", path.display(), index + 1))?;
        if entries.len() != FEATURES {
            return Err(format!(
                "{}:{}: expected {FEATURES} features, got {}",
                path.display(),
                index + 1,
                entries.len()
            ));
        }
        let mut features = Vec::with_capacity(FEATURES);
        for (column, entry) in entries.iter().enumerate() {
            let value = entry.as_f64().ok_or_else(|| {
                format!(
                    "{}:{}: feature {column} is not a number",
                    path.display(),
                    index + 1
                )
            })? as f32;
            if !value.is_finite() {
                return Err(format!(
                    "{}:{}: feature {column} is not finite",
                    path.display(),
                    index + 1
                ));
            }
            features.push(value);
        }
        let label = match json.get("label") {
            None | Some(jeumpa_onnx::Json::Null) => None,
            Some(value) => Some(
                value
                    .as_str()
                    .ok_or_else(|| {
                        format!("{}:{}: label is not a string", path.display(), index + 1)
                    })?
                    .to_string(),
            ),
        };
        rows.push(ReplayRow { features, label });
    }
    Ok(rows)
}

fn run_fit(args: &[String]) -> Result<(), String> {
    let base_path = option(args, "--base").ok_or("--base is required")?;
    let data = option(args, "--data").ok_or("--data is required")?;
    let out = PathBuf::from(option(args, "--out").ok_or("--out is required")?);
    let min_confidence: f32 = number(args, "--min-confidence", 0.90)?;
    let max_pseudo_ratio: f32 = number(args, "--max-pseudo-ratio", 1.0)?;
    let fit_fraction: f32 = number(args, "--fit-fraction", 0.8)?;
    let seed: u64 = number(args, "--seed", SEED)?;
    let date = option(args, "--date").unwrap_or_else(today);
    if !(0.0..=1.0).contains(&min_confidence) {
        return Err("--min-confidence must be between 0 and 1".to_string());
    }
    if max_pseudo_ratio < 0.0 || !(0.1..1.0).contains(&fit_fraction) {
        return Err("--max-pseudo-ratio must be >= 0 and --fit-fraction in [0.1, 1.0)".to_string());
    }

    let base = Bundle::load(&base_path).map_err(|error| error.to_string())?;
    let classes = base.classes().to_vec();
    if classes.len() != CLASSES || base.features() != FEATURES {
        return Err(format!(
            "base bundle must have {FEATURES} features and {CLASSES} classes"
        ));
    }
    let observations = Path::new(&data).join("observations.jsonl");
    let rows = read_replay(&observations)?;
    let replay_bytes = fs::read(&observations)
        .map_err(|error| format!("cannot read {}: {error}", observations.display()))?;
    let replay_sha = sha256_hex(&replay_bytes);

    let mut labelled: Vec<(Vec<f32>, usize)> = Vec::new();
    let mut unlabelled: Vec<Vec<f32>> = Vec::new();
    for row in rows {
        match row.label {
            Some(label) => {
                let index = classes
                    .iter()
                    .position(|class| class == &label)
                    .ok_or_else(|| format!("label `{label}` is not one of the model classes"))?;
                labelled.push((row.features, index));
            }
            None => unlabelled.push(row.features),
        }
    }
    if labelled.len() < 20 {
        return Err(format!(
            "need at least 20 labelled rows for a fit and a calibration split, got {}",
            labelled.len()
        ));
    }
    let fit_rows = ((labelled.len() as f32) * fit_fraction).floor() as usize;
    let fit_rows = fit_rows.clamp(10, labelled.len() - 5);
    let (fit_part, calibration_part) = labelled.split_at(fit_rows);

    // z-score statistics from the labelled fit rows only.
    let mut mean = vec![0.0f32; FEATURES];
    for (features, _) in fit_part {
        for (slot, value) in mean.iter_mut().zip(features.iter()) {
            *slot += *value;
        }
    }
    for slot in &mut mean {
        *slot /= fit_part.len() as f32;
    }
    let mut variance = [0.0f32; FEATURES];
    for (features, _) in fit_part {
        for (column, value) in features.iter().enumerate() {
            let diff = *value - mean[column];
            variance[column] += diff * diff;
        }
    }
    let std: Vec<f32> = variance
        .iter()
        .map(|value| (value / fit_part.len() as f32).sqrt())
        .collect();
    for (column, value) in std.iter().enumerate() {
        if !value.is_finite() || *value <= 0.0 {
            return Err(format!(
                "feature {column} has zero variance on the fit rows"
            ));
        }
    }
    let scale = |features: &[f32]| -> Vec<f32> {
        features
            .iter()
            .enumerate()
            .map(|(column, value)| (value - mean[column]) / std[column])
            .collect()
    };

    // Pseudo-labels: only confident predictions of the current bundle, capped.
    let cap = (max_pseudo_ratio * labelled.len() as f32).floor() as usize;
    let mut fit_features: Vec<Vec<f32>> = fit_part.iter().map(|(f, _)| scale(f)).collect();
    let mut fit_labels: Vec<usize> = fit_part.iter().map(|(_, label)| *label).collect();
    let mut pseudo_used = 0usize;
    let mut below_confidence = 0usize;
    let mut over_cap = 0usize;
    for features in &unlabelled {
        let prediction = base.predict(features).map_err(|error| error.to_string())?;
        let confidence = prediction
            .probabilities
            .iter()
            .copied()
            .fold(f32::NEG_INFINITY, f32::max);
        if confidence < min_confidence {
            below_confidence += 1;
            continue;
        }
        if pseudo_used >= cap {
            over_cap += 1;
            continue;
        }
        fit_features.push(scale(features));
        fit_labels.push(prediction.index);
        pseudo_used += 1;
    }
    if fit_labels.iter().all(|label| *label == fit_labels[0]) {
        return Err("the fit rows contain only one class".to_string());
    }

    let mut model = SoftmaxRegression::new(FEATURES, CLASSES, seed);
    model
        .fit(&fit_features, &fit_labels)
        .map_err(|error| error.to_string())?;

    let calibration_logits: Vec<Vec<f32>> = calibration_part
        .iter()
        .map(|(features, _)| model.logits(&scale(features)))
        .collect();
    let calibration_labels: Vec<usize> = calibration_part.iter().map(|(_, label)| *label).collect();
    let temperature = fit_temperature(&calibration_logits, &calibration_labels, CLIP)
        .map_err(|error| error.to_string())?;

    fs::create_dir_all(&out)
        .map_err(|error| format!("cannot create {}: {error}", out.display()))?;
    let config = format!(
        "self_train:v1;features={FEATURES};classes={CLASSES};seed={seed};min_confidence={min_confidence};max_pseudo_ratio={max_pseudo_ratio};fit_fraction={fit_fraction};epochs=600;learning_rate=0.5;l2=0.001"
    );
    let config_hash = sha256_hex(config.as_bytes());
    let bundle_json = bundle_json(
        &model,
        &mean,
        &std,
        temperature,
        &config_hash,
        &replay_sha,
        &date,
    );
    fs::write(out.join("model.json"), bundle_json.as_bytes())
        .map_err(|error| format!("cannot write model.json: {error}"))?;
    let fit_json = format!(
        "{{\n  \"config_sha256\": \"{config_hash}\",\n  \"replay_sha256\": \"{replay_sha}\",\n  \"labelled_rows\": {},\n  \"unlabelled_rows\": {},\n  \"fit_rows\": {},\n  \"calibration_rows\": {},\n  \"pseudo_used\": {pseudo_used},\n  \"pseudo_below_confidence\": {below_confidence},\n  \"pseudo_over_cap\": {over_cap},\n  \"min_confidence\": {min_confidence},\n  \"max_pseudo_ratio\": {max_pseudo_ratio},\n  \"temperature\": {temperature},\n  \"params\": {}\n}}\n",
        labelled.len(),
        unlabelled.len(),
        fit_rows,
        calibration_part.len(),
        model.params()
    );
    fs::write(out.join("fit.json"), fit_json.as_bytes())
        .map_err(|error| format!("cannot write fit.json: {error}"))?;
    println!(
        "{{\"status\":\"fitted\",\"labelled_rows\":{},\"unlabelled_rows\":{},\"fit_rows\":{},\"calibration_rows\":{},\"pseudo_used\":{pseudo_used},\"pseudo_below_confidence\":{below_confidence},\"pseudo_over_cap\":{over_cap},\"temperature\":{temperature},\"model_json\":\"{}\"}}",
        labelled.len(),
        unlabelled.len(),
        fit_rows,
        calibration_part.len(),
        out.join("model.json").display()
    );
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn bundle_json(
    model: &SoftmaxRegression,
    mean: &[f32],
    std: &[f32],
    temperature: f32,
    config_hash: &str,
    replay_sha: &str,
    date: &str,
) -> String {
    let weight_rows: Vec<String> = model
        .weights()
        .iter()
        .map(|row| format!("[{}]", f32_list(row)))
        .collect();
    format!(
        concat!(
            "{{\n",
            "  \"format\": \"jeumpa-model-bundle\",\n",
            "  \"format_version\": 1,\n",
            "  \"created\": \"{}\",\n",
            "  \"session\": \"028-self-training\",\n",
            "  \"task\": \"wdbc-binary-classification\",\n",
            "  \"label_definition\": \"WDBC diagnosis (M=malignant, B=benign). Real labels come from feedback; unlabelled interaction rows get a pseudo-label only when the current model's top probability is at or above the confidence threshold.\",\n",
            "  \"model\": {{\"name\": \"logistic_regression\", \"kind\": \"softmax_regression\", \"params\": {}, \"features\": {}, \"classes\": [\"benign\", \"malignant\"], \"selected_on\": \"validation\", \"selection_criterion\": \"held-out Brier, NLL and ECE gate\"}},\n",
            "  \"training\": {{\"seed\": {}, \"config_sha256\": \"{}\", \"dataset\": {{\"name\": \"jeumpa-interaction-replay\", \"csv\": \"observations.jsonl\", \"csv_sha256\": \"{}\", \"license\": \"CC BY 4.0 (WDBC rows, data/wdbc/PROVENANCE.md)\"}}}},\n",
            "  \"preprocessing\": {{\"type\": \"z-score\", \"fit_split\": \"train\", \"mean\": [{}], \"std\": [{}]}},\n",
            "  \"calibration\": {{\"method\": \"temperature_scaling\", \"temperature\": {:?}, \"fit_split\": \"probability_calibration\"}},\n",
            "  \"weights\": {{\"layout\": \"classes x features\", \"values\": [{}], \"bias\": [{}]}},\n",
            "  \"onnx\": {{\"path\": \"model.onnx\", \"opset\": 17, \"ir_version\": 8, \"input\": {{\"name\": \"features\", \"shape\": [\"batch\", {}]}}, \"output\": {{\"name\": \"probabilities\", \"shape\": [\"batch\", {}]}}, \"nodes\": [\"MatMul\", \"Add\", \"Div\", \"Softmax\"]}},\n",
            "  \"limits\": [\n",
            "    \"Candidate bundle from offline self-training; it replaces the served bundle only after the held-out check passes.\",\n",
            "    \"Pseudo-labels come from the previous model's own predictions above the confidence threshold.\",\n",
            "    \"Evaluation uses the 57 WDBC test rows; one split, one seed, one dataset.\"\n",
            "  ]\n",
            "}}\n"
        ),
        date,
        model.params(),
        model.n_features(),
        SEED,
        config_hash,
        replay_sha,
        f32_list(mean),
        f32_list(std),
        temperature,
        weight_rows.join(", "),
        f32_list(model.bias()),
        FEATURES,
        CLASSES
    )
}

struct Scores {
    accuracy: f32,
    brier: f32,
    nll: f32,
    ece: f32,
}

fn score(bundle: &Bundle, rows: &[(Vec<f32>, usize)]) -> Result<Scores, String> {
    let mut distributions = Vec::with_capacity(rows.len());
    let mut labels = Vec::with_capacity(rows.len());
    let mut predictions = Vec::with_capacity(rows.len());
    for (features, label) in rows {
        let prediction = bundle
            .predict(features)
            .map_err(|error| error.to_string())?;
        let distribution = Distribution::new(prediction.probabilities)
            .map_err(|error| format!("invalid distribution: {error:?}"))?;
        predictions.push(distribution.argmax());
        distributions.push(distribution);
        labels.push(*label);
    }
    let report = expected_calibration_error(&distributions, &labels, BINS)
        .map_err(|error| error.to_string())?;
    Ok(Scores {
        accuracy: accuracy(&predictions, &labels).map_err(|error| error.to_string())?,
        brier: brier_multiclass(&distributions, &labels).map_err(|error| error.to_string())?,
        nll: nll(&distributions, &labels, CLIP).map_err(|error| error.to_string())?,
        ece: report.ece,
    })
}

fn read_eval(path: &Path, classes: &[String]) -> Result<Vec<(Vec<f32>, usize)>, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let mut rows = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let json = parse_json(line)
            .map_err(|error| format!("{}:{}: not JSON: {error:?}", path.display(), index + 1))?;
        let entries = json
            .get("features")
            .and_then(|value| value.as_array())
            .ok_or_else(|| format!("{}:{}: no features array", path.display(), index + 1))?;
        if entries.len() != FEATURES {
            return Err(format!(
                "{}:{}: wrong feature width",
                path.display(),
                index + 1
            ));
        }
        let features: Vec<f32> = entries
            .iter()
            .map(|entry| entry.as_f64().map(|value| value as f32))
            .collect::<Option<Vec<f32>>>()
            .ok_or_else(|| format!("{}:{}: feature is not a number", path.display(), index + 1))?;
        let label = json
            .get("label")
            .and_then(|value| value.as_str())
            .ok_or_else(|| format!("{}:{}: label is missing", path.display(), index + 1))?;
        let label_index = classes
            .iter()
            .position(|class| class == label)
            .ok_or_else(|| format!("{}:{}: unknown label `{label}`", path.display(), index + 1))?;
        rows.push((features, label_index));
    }
    if rows.is_empty() {
        return Err(format!("{}: no evaluation rows", path.display()));
    }
    Ok(rows)
}

fn run_judge(args: &[String]) -> Result<(), String> {
    let base_path = option(args, "--base").ok_or("--base is required")?;
    let candidate_path = option(args, "--candidate").ok_or("--candidate is required")?;
    let eval_path = option(args, "--eval").ok_or("--eval is required")?;
    let out = PathBuf::from(option(args, "--out").ok_or("--out is required")?);
    let date = option(args, "--date").unwrap_or_else(today);

    let base = Bundle::load(&base_path).map_err(|error| error.to_string())?;
    let candidate = Bundle::load(&candidate_path).map_err(|error| error.to_string())?;
    if base.features() != candidate.features() || base.classes() != candidate.classes() {
        return Err("base and candidate bundles do not share features and classes".to_string());
    }
    let rows = read_eval(Path::new(&eval_path), base.classes())?;
    let base_scores = score(&base, &rows)?;
    let candidate_scores = score(&candidate, &rows)?;

    let brier_ok = candidate_scores.brier < base_scores.brier;
    let nll_ok = candidate_scores.nll < base_scores.nll;
    let ece_ok = candidate_scores.ece < ECE_TARGET;
    let promote = brier_ok && nll_ok && ece_ok;
    let reasons =
        format!("brier_lower={brier_ok};nll_lower={nll_ok};ece_below_{ECE_TARGET}={ece_ok}");

    fs::create_dir_all(&out)
        .map_err(|error| format!("cannot create {}: {error}", out.display()))?;
    let metrics = format!(
        "{{\n  \"session\": \"028-self-training\",\n  \"date\": \"{date}\",\n  \"command\": \"./scripts/self-train.sh\",\n  \"method\": {{\n    \"protocol\": \"offline self-training; real labels from feedback, pseudo-labels only from the previous bundle's predictions at or above the confidence threshold\",\n    \"split\": \"WDBC five-way split (seed 1337, ratios [0.5,0.15,0.15,0.1,0.1]): train rows are labelled replay rows, validation+calibration+conformal rows are unlabelled replay rows, test rows are the held-out evaluation set\",\n    \"fit\": \"labelled replay rows split 80/20 by arrival order into fit and temperature-calibration; fit rows are standardised with their own mean and std\",\n    \"promotion\": \"promote only when candidate Brier < base Brier, candidate NLL < base NLL, and candidate ECE < 0.15 on the held-out labelled rows\"\n  }},\n  \"evaluation\": {{\"rows\": {},\"bins\": {BINS},\"clip_epsilon\": {CLIP},\"ece_target\": {ECE_TARGET}}},\n  \"base\": {{\"session\": \"{}\",\"config_hash\": \"{}\",\"accuracy\": {:.6},\"brier\": {:.6},\"nll\": {:.6},\"ece\": {:.6}}},\n  \"candidate\": {{\"session\": \"{}\",\"config_hash\": \"{}\",\"accuracy\": {:.6},\"brier\": {:.6},\"nll\": {:.6},\"ece\": {:.6}}},\n  \"decision\": {{\"promote\": {promote},\"reasons\": \"{reasons}\"}},\n  \"limits\": [\n    \"the held-out set is the 57 WDBC test rows; one dataset, one split, one seed\",\n    \"pseudo-labels are the previous model's own predictions; a candidate is promoted only by the held-out check on real labels\",\n    \"retraining is offline; the server never changes weights during inference\",\n    \"the candidate differs from the base in weights, temperature, and preprocessing statistics fitted on replay rows\"\n  ]\n}}\n",
        rows.len(),
        base.session(),
        base.config_hash(),
        base_scores.accuracy,
        base_scores.brier,
        base_scores.nll,
        base_scores.ece,
        candidate.session(),
        candidate.config_hash(),
        candidate_scores.accuracy,
        candidate_scores.brier,
        candidate_scores.nll,
        candidate_scores.ece,
    );
    fs::write(out.join("metrics.json"), metrics.as_bytes())
        .map_err(|error| format!("cannot write metrics.json: {error}"))?;
    println!(
        "{{\"status\":\"judged\",\"promote\":{promote},\"reasons\":\"{reasons}\",\"base\":{{\"brier\":{:.6},\"nll\":{:.6},\"ece\":{:.6},\"accuracy\":{:.6}}},\"candidate\":{{\"brier\":{:.6},\"nll\":{:.6},\"ece\":{:.6},\"accuracy\":{:.6}}}}}",
        base_scores.brier,
        base_scores.nll,
        base_scores.ece,
        base_scores.accuracy,
        candidate_scores.brier,
        candidate_scores.nll,
        candidate_scores.ece,
        candidate_scores.accuracy,
    );
    Ok(())
}
