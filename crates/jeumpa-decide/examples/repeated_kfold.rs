//! Repeated k-fold variance for the Gate 1 baselines.
//!
//! The 10-seed sweep in `runs/004-seed-sweep` varies the split *and*, on the
//! synthetic task, the generated dataset. Its bootstrap interval therefore
//! only describes the ten splits that were run. This harness fixes the data
//! and repeats a stratified-by-construction k-fold partition, so the
//! fold-to-fold variance of the whole procedure (fit, model selection,
//! temperature, conformal, test evaluation) is measured directly.
//!
//! Everything is the same five-role pipeline as `probability_baseline` and
//! `wdbc_baseline`: a held-out fold is the final test, and the remaining
//! samples are split into train / validation / probability-calibration /
//! conformal-calibration at the same 0.5 / 0.15 / 0.15 / 0.1 proportions
//! (renormalised over the 0.9 that is not test). Features are standardised
//! with train-fold statistics only; the model is selected on validation by
//! NLL; temperature and conformal are fitted on their own folds.
//!
//! Usage: `repeated_kfold <synthetic|wdbc> <out_dir> [repeats] [folds]`.
//! Writes `<out_dir>/<task>/repeat-<r>/fold-<f>/metrics.json`.

use jeumpa_core::{Activation, Mlp, Rng};
use jeumpa_decide::calibration::{expected_calibration_error, fit_temperature};
use jeumpa_decide::conformal::{ConformalCalibrator, ConformalReport};
use jeumpa_decide::{accuracy, nll, Distribution, MetricError, SoftmaxRegression};
use std::fs;
use std::path::Path;

const BASE_SEED: u64 = 1337;
const DEFAULT_REPEATS: usize = 5;
const DEFAULT_FOLDS: usize = 5;
const BINS: usize = 15;
const CLIP: f32 = 1e-12;
const NOMINAL_COVERAGE: f32 = 0.90;

const SYNTHETIC_CLASSES: usize = 3;
const SYNTHETIC_FEATURES: usize = 4;
const SAMPLES_PER_CLASS: usize = 400;
const CENTRES: [[f32; SYNTHETIC_FEATURES]; SYNTHETIC_CLASSES] = [
    [0.0, 0.0, 0.0, 0.0],
    [1.4, 1.2, 0.0, 0.0],
    [0.0, 1.4, 1.2, 0.0],
];

const WDBC_CLASSES: usize = 2;
const WDBC_FEATURES: usize = 30;
const WDBC_SAMPLES: usize = 569;
const WDBC_PATH: &str = "data/wdbc/wdbc.csv";

#[derive(Clone)]
struct Sample {
    features: Vec<f32>,
    label: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Task {
    Synthetic,
    Wdbc,
}

impl Task {
    fn name(self) -> &'static str {
        match self {
            Task::Synthetic => "synthetic",
            Task::Wdbc => "wdbc",
        }
    }

    fn classes(self) -> usize {
        match self {
            Task::Synthetic => SYNTHETIC_CLASSES,
            Task::Wdbc => WDBC_CLASSES,
        }
    }

    fn features(self) -> usize {
        match self {
            Task::Synthetic => SYNTHETIC_FEATURES,
            Task::Wdbc => WDBC_FEATURES,
        }
    }

    fn samples(self) -> Vec<Sample> {
        match self {
            Task::Synthetic => generate_synthetic(BASE_SEED),
            Task::Wdbc => load_wdbc(Path::new(WDBC_PATH)),
        }
    }
}

fn generate_synthetic(seed: u64) -> Vec<Sample> {
    let mut rng = Rng::new(seed);
    let mut samples = Vec::with_capacity(SYNTHETIC_CLASSES * SAMPLES_PER_CLASS);
    for (label, centre) in CENTRES.iter().enumerate() {
        for _ in 0..SAMPLES_PER_CLASS {
            let features = centre
                .iter()
                .map(|offset| offset + rng.next_normal())
                .collect();
            samples.push(Sample { features, label });
        }
    }
    samples
}

fn load_wdbc(path: &Path) -> Vec<Sample> {
    let text = fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
    let mut lines = text.lines();
    let header = lines.next().expect("CSV header");
    assert_eq!(header.split(',').count(), WDBC_FEATURES + 1);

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
        let features: Vec<f32> = fields
            .map(|field| {
                let value: f32 = field
                    .parse()
                    .unwrap_or_else(|_| panic!("row {}: unparsable value {field:?}", index + 2));
                assert!(value.is_finite(), "row {}: non-finite value", index + 2);
                value
            })
            .collect();
        assert_eq!(features.len(), WDBC_FEATURES);
        samples.push(Sample { features, label });
    }
    assert_eq!(samples.len(), WDBC_SAMPLES);
    samples
}

/// One k-fold partition of the fixed dataset for one repeat.
///
/// The fold assignment comes from a single shuffle per repeat; the
/// non-test samples are then shuffled once per fold before being split
/// into the four fitting roles.
fn partition(samples: usize, repeats: usize, folds: usize) -> Vec<Vec<Vec<Vec<usize>>>> {
    let mut plan = Vec::with_capacity(repeats);
    for repeat in 0..repeats {
        let mut order: Vec<usize> = (0..samples).collect();
        let mut rng = Rng::new(BASE_SEED + 10_000 * repeat as u64);
        rng.shuffle(&mut order);
        let mut fold_of = vec![0usize; samples];
        for (position, &index) in order.iter().enumerate() {
            fold_of[index] = position % folds;
        }

        let mut fold_plan = Vec::with_capacity(folds);
        for fold in 0..folds {
            let test: Vec<usize> = (0..samples).filter(|&i| fold_of[i] == fold).collect();
            let mut remaining: Vec<usize> = (0..samples).filter(|&i| fold_of[i] != fold).collect();
            let mut rng = Rng::new(BASE_SEED + 10_000 * repeat as u64 + 100 + fold as u64);
            rng.shuffle(&mut remaining);

            // 0.5 / 0.15 / 0.15 / 0.1 renormalised over the 0.9 non-test share.
            let ratios = [0.5 / 0.9, 0.15 / 0.9, 0.15 / 0.9, 0.1 / 0.9];
            let mut roles: [Vec<usize>; 4] = Default::default();
            let mut cursor = 0usize;
            let mut cumulative = 0.0f64;
            for (position, ratio) in ratios.iter().enumerate() {
                cumulative += ratio;
                let boundary = if position == 3 {
                    remaining.len()
                } else {
                    ((cumulative * remaining.len() as f64).round() as usize).min(remaining.len())
                };
                roles[position].extend_from_slice(&remaining[cursor..boundary]);
                cursor = boundary;
            }
            let mut all: Vec<Vec<usize>> = vec![test];
            all.extend(roles);
            fold_plan.push(all);
        }
        plan.push(fold_plan);
    }
    plan
}

/// Standardises with train-fold statistics only.
fn normalise(samples: &mut [Sample], train: &[usize], width: usize) {
    let mut mean = vec![0.0f64; width];
    for &index in train {
        for (slot, value) in mean.iter_mut().zip(samples[index].features.iter()) {
            *slot += f64::from(*value);
        }
    }
    for slot in &mut mean {
        *slot /= train.len() as f64;
    }
    let mut variance = vec![0.0f64; width];
    for &index in train {
        for column in 0..width {
            let diff = f64::from(samples[index].features[column]) - mean[column];
            variance[column] += diff * diff;
        }
    }
    for slot in &mut variance {
        *slot /= train.len() as f64;
    }
    for sample in samples.iter_mut() {
        for column in 0..width {
            let scale = variance[column].sqrt().max(1e-6);
            sample.features[column] =
                ((f64::from(sample.features[column]) - mean[column]) / scale) as f32;
        }
    }
}

fn train_mlp(model: &mut Mlp, samples: &[Sample], train: &[usize], rng: &mut Rng) {
    const EPOCHS: usize = 120;
    const BATCH: usize = 32;
    const LEARNING_RATE: f32 = 0.05;

    let mut order = train.to_vec();
    for _ in 0..EPOCHS {
        rng.shuffle(&mut order);
        for batch in order.chunks(BATCH) {
            model.zero_grad();
            for &index in batch {
                let logits = model.forward(&samples[index].features);
                let probs = jeumpa_decide::dist::softmax(&logits);
                let mut grad = probs;
                grad[samples[index].label] -= 1.0;
                model.backward(&grad);
            }
            model.step(LEARNING_RATE);
        }
    }
}

fn labels_of(samples: &[Sample], indices: &[usize]) -> Vec<usize> {
    indices.iter().map(|&index| samples[index].label).collect()
}

fn logits_for(
    use_mlp: bool,
    logistic: &SoftmaxRegression,
    mlp: &mut Mlp,
    samples: &[Sample],
    indices: &[usize],
) -> Vec<Vec<f32>> {
    if use_mlp {
        indices
            .iter()
            .map(|&index| mlp.forward(&samples[index].features))
            .collect()
    } else {
        indices
            .iter()
            .map(|&index| logistic.logits(&samples[index].features))
            .collect()
    }
}

fn test_nll(distributions: &[Distribution], labels: &[usize]) -> f32 {
    nll(distributions, labels, CLIP).expect("nll")
}

struct FoldResult {
    accuracy: f32,
    nll_calibrated: f32,
    nll_uncalibrated: f32,
    ece_calibrated: f32,
    ece_uncalibrated: f32,
    coverage: f32,
    average_set_size: f32,
    empty_sets: usize,
    temperature: f32,
    selected: &'static str,
    test_samples: usize,
    train_samples: usize,
}

fn run_fold(
    task: Task,
    samples_raw: &[Sample],
    plan: &[Vec<usize>],
    seed: u64,
) -> Result<FoldResult, MetricError> {
    let test = &plan[0];
    let train = &plan[1];
    let validation = &plan[2];
    let probability_calibration = &plan[3];
    let conformal_calibration = &plan[4];

    let mut samples = samples_raw.to_vec();
    normalise(&mut samples, train, task.features());

    let train_features: Vec<Vec<f32>> = train
        .iter()
        .map(|&index| samples[index].features.clone())
        .collect();
    let train_labels = labels_of(&samples, train);

    let mut logistic = SoftmaxRegression::new(task.features(), task.classes(), seed);
    logistic
        .fit(&train_features, &train_labels)
        .expect("logistic fit");

    let mut rng = Rng::new(seed);
    let mut mlp = Mlp::new(
        &[task.features(), 16, task.classes()],
        Activation::Tanh,
        &mut rng,
    );
    train_mlp(&mut mlp, &samples, train, &mut rng);

    let logistic_validation = logits_for(false, &logistic, &mut mlp, &samples, validation)
        .iter()
        .map(|row| Distribution::from_logits(row).expect("valid logits"))
        .collect::<Vec<_>>();
    let mlp_validation = logits_for(true, &logistic, &mut mlp, &samples, validation)
        .iter()
        .map(|row| Distribution::from_logits(row).expect("valid logits"))
        .collect::<Vec<_>>();
    let validation_labels = labels_of(&samples, validation);
    let logistic_val_nll = test_nll(&logistic_validation, &validation_labels);
    let mlp_val_nll = test_nll(&mlp_validation, &validation_labels);
    let use_mlp = mlp_val_nll <= logistic_val_nll;

    let calibration_logits = logits_for(
        use_mlp,
        &logistic,
        &mut mlp,
        &samples,
        probability_calibration,
    );
    let temperature = fit_temperature(
        &calibration_logits,
        &labels_of(&samples, probability_calibration),
        CLIP,
    )
    .expect("temperature fit");

    let test_logits = logits_for(use_mlp, &logistic, &mut mlp, &samples, test);
    let test_labels = labels_of(&samples, test);
    let test_before: Vec<Distribution> = test_logits
        .iter()
        .map(|row| Distribution::from_logits(row).expect("valid logits"))
        .collect();
    let test_after: Vec<Distribution> = test_logits
        .iter()
        .map(|row| {
            Distribution::from_logits_with_temperature(row, temperature).expect("valid temperature")
        })
        .collect();

    let predictions: Vec<usize> = test_before.iter().map(Distribution::argmax).collect();
    let accuracy = accuracy(&predictions, &test_labels)?;
    let ece_before = expected_calibration_error(&test_before, &test_labels, BINS)?.ece;
    let ece_after = expected_calibration_error(&test_after, &test_labels, BINS)?.ece;

    let conformal_logits = logits_for(
        use_mlp,
        &logistic,
        &mut mlp,
        &samples,
        conformal_calibration,
    );
    let conformal_labels = labels_of(&samples, conformal_calibration);
    let conformal_dists: Vec<Distribution> = conformal_logits
        .iter()
        .map(|row| {
            Distribution::from_logits_with_temperature(row, temperature)
                .expect("calibrated distribution")
        })
        .collect();
    let calibrator =
        ConformalCalibrator::fit(&conformal_dists, &conformal_labels).expect("conformal fit");
    let conformal_report =
        ConformalReport::evaluate(&calibrator, &test_after, &test_labels, NOMINAL_COVERAGE)
            .expect("conformal evaluation");
    let empty_sets = test_after
        .iter()
        .filter(|distribution| {
            calibrator
                .prediction_set(distribution, NOMINAL_COVERAGE)
                .is_empty()
        })
        .count();

    Ok(FoldResult {
        accuracy,
        nll_calibrated: test_nll(&test_after, &test_labels),
        nll_uncalibrated: test_nll(&test_before, &test_labels),
        ece_calibrated: ece_after,
        ece_uncalibrated: ece_before,
        coverage: conformal_report.coverage,
        average_set_size: conformal_report.average_set_size,
        empty_sets,
        temperature,
        selected: if use_mlp {
            "mlp"
        } else {
            "logistic_regression"
        },
        test_samples: test.len(),
        train_samples: train.len(),
    })
}

fn main() {
    let mut args = std::env::args().skip(1);
    let task = match args.next().as_deref() {
        Some("synthetic") => Task::Synthetic,
        Some("wdbc") => Task::Wdbc,
        other => panic!("expected synthetic or wdbc, got {other:?}"),
    };
    let out_dir = args
        .next()
        .unwrap_or_else(|| format!("runs/014-repeated-kfold/{}", task.name()));
    let repeats: usize = args
        .next()
        .map(|value| value.parse().expect("repeats must be a usize"))
        .unwrap_or(DEFAULT_REPEATS);
    let folds: usize = args
        .next()
        .map(|value| value.parse().expect("folds must be a usize"))
        .unwrap_or(DEFAULT_FOLDS);

    let samples = task.samples();
    let n = samples.len();
    let plan = partition(n, repeats, folds);

    let mut values = Vec::new();
    for (repeat, fold_plan) in plan.iter().enumerate() {
        for (fold, roles) in fold_plan.iter().enumerate() {
            let seed = BASE_SEED + 10_000 * repeat as u64 + fold as u64;
            let result = run_fold(task, &samples, roles, seed).expect("fold metrics");
            let dir = format!(
                "{out_dir}/{}/repeat-{}/fold-{}",
                task.name(),
                repeat + 1,
                fold + 1
            );
            fs::create_dir_all(&dir).expect("create fold dir");
            let json = format!(
                concat!(
                    "{{\n",
                    "  \"task\": \"{}\",\n",
                    "  \"repeat\": {},\n",
                    "  \"fold\": {},\n",
                    "  \"seed\": {},\n",
                    "  \"pipeline\": \"five-role split, ratios 0.5/0.15/0.15/0.1/0.1 renormalised over the non-test share\",\n",
                    "  \"train_samples\": {},\n",
                    "  \"test_samples\": {},\n",
                    "  \"selected_model\": \"{}\",\n",
                    "  \"accuracy\": {:.6},\n",
                    "  \"nll_calibrated\": {:.6},\n",
                    "  \"nll_uncalibrated\": {:.6},\n",
                    "  \"ece_calibrated\": {:.6},\n",
                    "  \"ece_uncalibrated\": {:.6},\n",
                    "  \"temperature\": {:.6},\n",
                    "  \"conformal_nominal_coverage\": {:.2},\n",
                    "  \"conformal_coverage\": {:.6},\n",
                    "  \"conformal_average_set_size\": {:.6},\n",
                    "  \"conformal_empty_sets\": {}\n",
                    "}}\n"
                ),
                task.name(),
                repeat + 1,
                fold + 1,
                seed,
                result.train_samples,
                result.test_samples,
                result.selected,
                result.accuracy,
                result.nll_calibrated,
                result.nll_uncalibrated,
                result.ece_calibrated,
                result.ece_uncalibrated,
                result.temperature,
                NOMINAL_COVERAGE,
                result.coverage,
                result.average_set_size,
                result.empty_sets
            );
            fs::write(format!("{dir}/metrics.json"), json).expect("write metrics");
            println!(
                "repeat {} fold {} acc={:.3} nll={:.4} ece={:.4} coverage={:.3} [{}]",
                repeat + 1,
                fold + 1,
                result.accuracy,
                result.nll_calibrated,
                result.ece_calibrated,
                result.coverage,
                result.selected
            );
            values.push(result.accuracy);
        }
    }

    let mean = values.iter().sum::<f32>() / values.len() as f32;
    println!(
        "{task} {} folds x {} repeats, mean accuracy {:.4}, wrote {out_dir}",
        folds,
        repeats,
        mean,
        task = task.name()
    );
}
