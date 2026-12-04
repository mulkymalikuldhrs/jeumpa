//! Gate 1 evidence: probability baselines on a small, fully specified task.
//!
//! Task: 3-class classification of a deterministic synthetic dataset
//! (four features, unit-variance Gaussian noise, documented centres).
//! Synthetic data is used because it needs no download, is exactly
//! reproducible, and makes leakage impossible to hide. It is not evidence
//! about any real domain.
//!
//! Writes `runs/001-probability-baseline/metrics.json`.

use jeumpa_core::hash::sha256_hex;
use jeumpa_core::{Activation, Mlp, Rng};
use jeumpa_decide::abstain;
use jeumpa_decide::calibration::{expected_calibration_error, fit_temperature};
use jeumpa_decide::conformal::{ConformalCalibrator, ConformalReport};
use jeumpa_decide::{
    accuracy, brier_multiclass, confusion_matrix, nll, Distribution, EceReport, MetricError,
    SoftmaxRegression, SplitManifest, SplitRole,
};
use std::fs;
use std::path::Path;

const SEED: u64 = 1337;
const CLASSES: usize = 3;
const CLASS_NAMES: [&str; CLASSES] = ["alpha", "beta", "gamma"];
const SAMPLES_PER_CLASS: usize = 400;
const BINS: usize = 15;
const CLIP: f32 = 1e-12;
const NOMINAL_COVERAGE: f32 = 0.90;
const ABSTAIN_THRESHOLD: f32 = 0.60;

const CENTRES: [[f32; 4]; CLASSES] = [
    [0.0, 0.0, 0.0, 0.0],
    [1.4, 1.2, 0.0, 0.0],
    [0.0, 1.4, 1.2, 0.0],
];

struct Sample {
    features: Vec<f32>,
    label: usize,
}

#[derive(Default)]
struct Suite {
    accuracy: f32,
    brier: f32,
    nll: f32,
    confusion: Vec<Vec<u32>>,
}

fn evaluate(distributions: &[Distribution], labels: &[usize]) -> Result<Suite, MetricError> {
    let predictions: Vec<usize> = distributions.iter().map(Distribution::argmax).collect();
    Ok(Suite {
        accuracy: accuracy(&predictions, labels)?,
        brier: brier_multiclass(distributions, labels)?,
        nll: nll(distributions, labels, CLIP)?,
        confusion: confusion_matrix(CLASSES, &predictions, labels)?,
    })
}

fn suite_json(suite: &Suite) -> String {
    let rows: Vec<String> = suite
        .confusion
        .iter()
        .map(|row| {
            format!(
                "[{}]",
                row.iter()
                    .map(|value| value.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })
        .collect();
    format!(
        "{{\"accuracy\": {:.6}, \"brier\": {:.6}, \"nll\": {:.6}, \"confusion_actual_rows\": [{}]}}",
        suite.accuracy,
        suite.brier,
        suite.nll,
        rows.join(", ")
    )
}

fn bins_json(report: &EceReport) -> String {
    let bins: Vec<String> = report
        .bins
        .iter()
        .map(|bin| {
            format!(
                "{{\"index\": {}, \"lower\": {:.6}, \"upper\": {:.6}, \"count\": {}, \"mean_confidence\": {:.6}, \"accuracy\": {:.6}}}",
                bin.index, bin.lower, bin.upper, bin.count, bin.mean_confidence, bin.accuracy
            )
        })
        .collect();
    format!("[{}]", bins.join(", "))
}

fn generate(seed: u64) -> Vec<Sample> {
    let mut rng = Rng::new(seed);
    let mut samples = Vec::with_capacity(CLASSES * SAMPLES_PER_CLASS);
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

fn dataset_digest(samples: &[Sample]) -> String {
    let mut canonical = String::new();
    for sample in samples {
        for value in &sample.features {
            canonical.push_str(&format!("{value:.6},"));
        }
        canonical.push_str(&format!("{}\n", sample.label));
    }
    sha256_hex(canonical.as_bytes())
}

fn main() {
    const DEFAULT_DIR: &str = "runs/001-probability-baseline";
    const DEFAULT_SESSION: &str = "001-probability-baseline";
    let mut args = std::env::args().skip(1);
    let seed: u64 = match args.next() {
        Some(value) => value.parse().expect("seed must be a u64"),
        None => SEED,
    };
    let out_dir = args.next().unwrap_or_else(|| DEFAULT_DIR.to_string());
    // Recorded in the metrics so a replay names the directory it came from.
    let session = if out_dir == DEFAULT_DIR {
        DEFAULT_SESSION.to_string()
    } else {
        out_dir.clone()
    };

    let mut samples = generate(seed);
    let n = samples.len();

    let manifest = SplitManifest::from_ratios(n, [0.5, 0.15, 0.15, 0.1, 0.1], seed)
        .expect("split ratios must fit the dataset");
    manifest.validate(n).expect("manifest partitions the data");
    let train = manifest.indices(SplitRole::Train);
    let validation = manifest.indices(SplitRole::Validation);
    let probability_calibration = manifest.indices(SplitRole::ProbabilityCalibration);
    let conformal_calibration = manifest.indices(SplitRole::ConformalCalibration);
    let test = manifest.indices(SplitRole::Test);

    let digest = dataset_digest(&samples);
    normalise_features(&mut samples, &train);

    let train_features: Vec<Vec<f32>> =
        train.iter().map(|&i| samples[i].features.clone()).collect();
    let train_labels: Vec<usize> = train.iter().map(|&i| samples[i].label).collect();

    // Baseline 1: empirical class prior from the train split only.
    let mut prior = vec![0.0f32; CLASSES];
    for &label in &train_labels {
        prior[label] += 1.0;
    }
    for value in &mut prior {
        *value /= train_labels.len() as f32;
    }
    let prior_distribution = Distribution::new(prior.clone()).expect("prior is a distribution");

    // Baseline 2: softmax regression.
    let mut logistic = SoftmaxRegression::new(CENTRES[0].len(), CLASSES, seed);
    logistic
        .fit(&train_features, &train_labels)
        .expect("logistic fit");

    // Baseline 3: small MLP.
    let mut rng = Rng::new(seed);
    let mut mlp = Mlp::new(&[CENTRES[0].len(), 16, CLASSES], Activation::Tanh, &mut rng);
    train_mlp(&mut mlp, &samples, &train, &mut rng);

    // Model selection on validation only, by NLL.
    let validation_dists =
        |model: &Model| -> Vec<Distribution> { model.distributions(&samples, &validation) };
    let logistic_validation = validation_dists(&Model::Logistic(&logistic));
    let mlp_validation = validation_dists(&Model::Mlp(&mlp));
    let logistic_val_nll = evaluate(&logistic_validation, &labels_of(&samples, &validation))
        .expect("validation metrics")
        .nll;
    let mlp_val_nll = evaluate(&mlp_validation, &labels_of(&samples, &validation))
        .expect("validation metrics")
        .nll;
    let use_mlp = mlp_val_nll <= logistic_val_nll;

    // Per-split evaluation of the fixed baselines.
    let prior_test: Vec<Distribution> = test.iter().map(|_| prior_distribution.clone()).collect();
    let logistic_test = Model::Logistic(&logistic).distributions(&samples, &test);
    let mlp_test = Model::Mlp(&mlp).distributions(&samples, &test);
    let test_labels = labels_of(&samples, &test);

    let prior_suite = evaluate(&prior_test, &test_labels).expect("prior metrics");
    let logistic_suite = evaluate(&logistic_test, &test_labels).expect("logistic metrics");
    let mlp_suite = evaluate(&mlp_test, &test_labels).expect("mlp metrics");

    // Calibration applies to the model chosen on validation, not to the
    // other candidate. Fit on its own split, evaluate on final test.
    let mut selected_logits = |indices: &[usize]| -> Vec<Vec<f32>> {
        if use_mlp {
            logits_of(&mut mlp, &samples, indices)
        } else {
            indices
                .iter()
                .map(|&index| logistic.logits(&samples[index].features))
                .collect()
        }
    };

    let calibration_labels = labels_of(&samples, &probability_calibration);
    let calibration_logits = selected_logits(&probability_calibration);
    let temperature =
        fit_temperature(&calibration_logits, &calibration_labels, CLIP).expect("temperature fit");

    let test_logits = selected_logits(&test);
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

    let before_suite = evaluate(&test_before, &test_labels).expect("before metrics");
    let after_suite = evaluate(&test_after, &test_labels).expect("after metrics");
    let before_ece =
        expected_calibration_error(&test_before, &test_labels, BINS).expect("before ece");
    let after_ece = expected_calibration_error(&test_after, &test_labels, BINS).expect("after ece");

    // Conformal: fit on its own split using calibrated probabilities.
    let conformal_logits = selected_logits(&conformal_calibration);
    let conformal_labels = labels_of(&samples, &conformal_calibration);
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

    // Abstain: answer only when the top probability clears the threshold
    // AND the conformal prediction set is non-empty. The max_prob-only
    // result is kept for comparison so the new condition is measured.
    let test_sets = prediction_sets(&calibrator, &test_after, NOMINAL_COVERAGE);
    let (empty_sets, singleton_sets) = set_geometry(&test_sets);
    let abstain_max_prob =
        abstain::evaluate(&test_after, &test_labels, ABSTAIN_THRESHOLD).expect("abstain");
    let abstain_policy = abstain::evaluate_with_prediction_sets(
        &test_after,
        &test_labels,
        ABSTAIN_THRESHOLD,
        &test_sets,
        NOMINAL_COVERAGE,
    )
    .expect("abstain policy");

    let splits_json = format!(
        "{{\"train\": {}, \"validation\": {}, \"probability_calibration\": {}, \"conformal_calibration\": {}, \"test\": {}}}",
        train.len(),
        validation.len(),
        probability_calibration.len(),
        conformal_calibration.len(),
        test.len()
    );

    let config = format!(
        "task=synthetic-3class seed={seed} splits=0.5/0.15/0.15/0.1/0.1 mlp=[4,16,3] temp_fit=pcal conformal=0.90 bins={BINS}"
    );
    let config_hash = sha256_hex(config.as_bytes());
    let selected = if use_mlp {
        "mlp"
    } else {
        "logistic_regression"
    };
    let classes_json = format!(
        "[\"{}\", \"{}\", \"{}\"]",
        CLASS_NAMES[0], CLASS_NAMES[1], CLASS_NAMES[2]
    );

    let json = format!(
        concat!(
            "{{\n",
            "  \"session\": \"{}\",\n",
            "  \"date\": \"2026-12-03\",\n",
            "  \"task\": \"synthetic-gaussian-blobs-3class\",\n",
            "  \"label_definition\": \"class = index of the Gaussian centre that generated the sample; centres from CENTRES, unit-variance noise, 400 samples per class\",\n",
            "  \"config\": \"{}\",\n",
            "  \"config_sha256\": \"{}\",\n",
            "  \"seed\": {},\n",
            "  \"dataset\": {{\"name\": \"synthetic-gaussian-blobs-v1\", \"revision\": \"generator-v1\", \"sha256\": \"{}\", \"license\": \"CC0-1.0 (generated, no third-party data)\", \"samples\": {}, \"features\": 4, \"classes\": {}}},\n",
            "  \"split_ratios\": [0.5, 0.15, 0.15, 0.1, 0.1],\n",
            "  \"split_counts\": {},\n",
            "  \"models\": {{\n",
            "    \"prior\": {{\"params\": {}, \"test\": {}}},\n",
            "    \"logistic_regression\": {{\"params\": {}, \"validation_nll\": {:.6}, \"test\": {}}},\n",
            "    \"mlp\": {{\"params\": {}, \"validation_nll\": {:.6}, \"test\": {}}}\n",
            "  }},\n",
            "  \"model_selection\": {{\"split\": \"validation\", \"criterion\": \"lowest nll\", \"selected\": \"{}\"}},\n",
            "  \"calibration\": {{\"model\": \"{}\", \"method\": \"temperature_scaling\", \"fit_split\": \"probability_calibration\", \"temperature\": {:.6}, \"clip_epsilon\": {:.1e}, \"bins\": {}, \"binning\": \"equal-width over [0,1], confidence = max probability\", \"test_before\": {{ \"ece\": {:.6}, \"metrics\": {} }}, \"test_after\": {{ \"ece\": {:.6}, \"metrics\": {} }} }},\n",
            "  \"reliability\": {{\"split\": \"test\", \"bins\": {}, \"binning\": \"equal-width over [0,1], confidence = max probability\", \"before\": {}, \"after\": {}}},\n",
            "  \"conformal\": {{\"method\": \"split-conformal, score = 1 - p(true)\", \"fit_split\": \"conformal_calibration\", \"nominal_coverage\": {:.2}, \"empirical_coverage\": {:.6}, \"average_set_size\": {:.6}, \"empty_sets\": {}, \"singleton_sets\": {}, \"samples\": {}, \"assumption\": \"exchangeability of calibration and test samples\"}},\n",
            "  \"abstain\": {{\"policy\": \"answer when max_prob >= threshold and the conformal prediction set is non-empty; an empty set takes precedence\", \"threshold\": {:.2}, \"nominal_coverage\": {:.2}, \"abstention_rate\": {:.6}, \"selective_risk\": {:.6}, \"answered_accuracy\": {:.6}, \"answered\": {}, \"abstained\": {}, \"abstained_empty_set\": {}, \"abstained_low_confidence\": {}, \"samples\": {}, \"max_prob_only\": {{\"policy\": \"answer when max_prob >= threshold\", \"abstention_rate\": {:.6}, \"selective_risk\": {:.6}, \"answered_accuracy\": {:.6}, \"answered\": {}}}}},\n",
            "  \"limits\": [\n",
            "    \"Synthetic dataset only; no claim about real domains.\",\n",
            "    \"Single seed; no variance across seeds is reported.\",\n",
            "    \"Conformal coverage assumes exchangeability.\",\n",
            "    \"Latency and peak RAM were not measured in this run.\"\n",
            "  ]\n",
            "}}\n"
        ),
        session,
        config,
        config_hash,
        seed,
        digest,
        n,
                classes_json,
        splits_json,
        CLASSES,
        suite_json(&prior_suite),
        logistic.params(),
        logistic_val_nll,
        suite_json(&logistic_suite),
        mlp.params(),
        mlp_val_nll,
        suite_json(&mlp_suite),
        selected,
        selected,
        temperature,
        CLIP,
        BINS,
        before_ece.ece,
        suite_json(&before_suite),
        after_ece.ece,
        suite_json(&after_suite),
        BINS,
        bins_json(&before_ece),
        bins_json(&after_ece),
        NOMINAL_COVERAGE,
        conformal_report.coverage,
        conformal_report.average_set_size,
        empty_sets,
        singleton_sets,
        conformal_report.samples,
        ABSTAIN_THRESHOLD,
        NOMINAL_COVERAGE,
        abstain_policy.abstention_rate,
        abstain_policy.selective_risk,
        abstain_policy.answered_accuracy,
        abstain_policy.answered,
        abstain_policy.abstained(),
        abstain_policy.abstained_empty_set,
        abstain_policy.abstained_low_confidence,
        abstain_policy.samples,
        abstain_max_prob.abstention_rate,
        abstain_max_prob.selective_risk,
        abstain_max_prob.answered_accuracy,
        abstain_max_prob.answered
    );

    let out_path = format!("{out_dir}/metrics.json");
    let path = Path::new(&out_path);
    fs::create_dir_all(path.parent().expect("path has a parent")).expect("create runs dir");
    fs::write(path, &json).expect("write metrics");

    println!(
        "prior     test acc={:.3} brier={:.4} nll={:.4}",
        prior_suite.accuracy, prior_suite.brier, prior_suite.nll
    );
    println!(
        "logistic  test acc={:.3} brier={:.4} nll={:.4} (val nll {:.4})",
        logistic_suite.accuracy, logistic_suite.brier, logistic_suite.nll, logistic_val_nll
    );
    println!(
        "mlp       test acc={:.3} brier={:.4} nll={:.4} (val nll {:.4})",
        mlp_suite.accuracy, mlp_suite.brier, mlp_suite.nll, mlp_val_nll
    );
    println!("selected  {selected}");
    println!(
        "ece       before={:.4} after={:.4} (T={temperature:.3})",
        before_ece.ece, after_ece.ece
    );
    println!(
        "conformal coverage={:.3} avg_size={:.2}",
        conformal_report.coverage, conformal_report.average_set_size
    );
    println!(
        "abstain   rate={:.3} (empty_set={} low_conf={}) selective_risk={:.3} max_prob_only_rate={:.3}",
        abstain_policy.abstention_rate,
        abstain_policy.abstained_empty_set,
        abstain_policy.abstained_low_confidence,
        abstain_policy.selective_risk,
        abstain_max_prob.abstention_rate
    );
    println!("wrote {}", path.display());
}

enum Model<'a> {
    Logistic(&'a SoftmaxRegression),
    Mlp(&'a Mlp),
}

impl Model<'_> {
    fn distributions(&self, samples: &[Sample], indices: &[usize]) -> Vec<Distribution> {
        match self {
            Model::Logistic(model) => indices
                .iter()
                .map(|&index| {
                    model
                        .predict(&samples[index].features)
                        .expect("valid logits")
                })
                .collect(),
            Model::Mlp(model) => {
                let mut copy = (*model).clone();
                let mut out = Vec::with_capacity(indices.len());
                for &index in indices {
                    let logits = copy.forward(&samples[index].features);
                    out.push(Distribution::from_logits(&logits).expect("valid logits"));
                }
                out
            }
        }
    }
}

fn prediction_sets(
    calibrator: &ConformalCalibrator,
    distributions: &[Distribution],
    nominal_coverage: f32,
) -> Vec<Vec<usize>> {
    distributions
        .iter()
        .map(|distribution| calibrator.prediction_set(distribution, nominal_coverage))
        .collect()
}

fn set_geometry(sets: &[Vec<usize>]) -> (usize, usize) {
    let mut empty = 0usize;
    let mut singleton = 0usize;
    for set in sets {
        if set.is_empty() {
            empty += 1;
        }
        if set.len() == 1 {
            singleton += 1;
        }
    }
    (empty, singleton)
}

fn labels_of(samples: &[Sample], indices: &[usize]) -> Vec<usize> {
    indices.iter().map(|&index| samples[index].label).collect()
}

fn logits_of(model: &mut Mlp, samples: &[Sample], indices: &[usize]) -> Vec<Vec<f32>> {
    indices
        .iter()
        .map(|&index| model.forward(&samples[index].features))
        .collect()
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

/// Standardises features using train-split statistics only.
fn normalise_features(samples: &mut [Sample], train: &[usize]) {
    let width = CENTRES[0].len();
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
