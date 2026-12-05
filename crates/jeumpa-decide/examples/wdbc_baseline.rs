//! Gate 1 on real data: probability baselines on WDBC.
//!
//! Dataset: Breast Cancer Wisconsin (Diagnostic), UCI ID 17, CC BY 4.0.
//! Provenance, licence, label definition and checksums: `data/wdbc/PROVENANCE.md`.
//!
//! Label: `M` (malignant) -> class 1, `B` (benign) -> class 0.
//! Features: 30 published measurements; standardisation is fitted on the
//! train split only. Splits are five-way, seeded, and recorded here.
//!
//! OOD is measured against WDBC Prognostic (UCI ID 16, CC BY 4.0), a real
//! external cohort with the same 30 nucleus features.
//!
//! Writes `runs/002-wdbc-baseline/metrics.json`.

use jeumpa_core::hash::sha256_hex;
use jeumpa_core::{Activation, Mlp, Rng};
use jeumpa_decide::abstain;
use jeumpa_decide::calibration::{expected_calibration_error, fit_temperature};
use jeumpa_decide::conformal::{ConformalCalibrator, ConformalReport};
use jeumpa_decide::ood;
use jeumpa_decide::{
    accuracy, brier_multiclass, confusion_matrix, nll, Distribution, EceReport, MetricError,
    SoftmaxRegression, SplitManifest, SplitRole,
};
use std::fs;
use std::path::Path;

const SEED: u64 = 1337;
const CLASSES: usize = 2;
const FEATURES: usize = 30;
const BINS: usize = 15;
const CLIP: f32 = 1e-12;
const NOMINAL_COVERAGE: f32 = 0.90;
const ABSTAIN_THRESHOLD: f32 = 0.60;
const DATA_PATH: &str = "data/wdbc/wdbc.csv";
const DATASET_CSV_SHA256: &str = "d2b217a64772ce7bedbcc2cc39bbbc5d3ffe728e637cb25971cd945f208f3d1c";
const OOD_DATA_PATH: &str = "data/wdbc-prognostic/wdbc-prognostic.csv";
const OOD_CSV_SHA256: &str = "a9e6c6bf13098de502914bfeb59aa20ef03bf0579a6dcc0d373acdd1baf28e01";
const OOD_ARCHIVE_SHA256: &str = "730c9fa3030704c25f0acb936154595197c34334b816e7d706f342ff7710f09a";
const MLP_SESSION: &str = "005-wdbc-mlp";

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

/// Reads the published CSV. Order is the file order; nothing is shuffled
/// here, the splitter owns randomisation.
fn load(path: &Path) -> Vec<Sample> {
    let text = fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
    let mut lines = text.lines();
    let header = lines.next().expect("CSV header");
    let columns = header.split(',').count();
    assert_eq!(
        columns,
        FEATURES + 1,
        "expected a label plus {FEATURES} features, found {columns} columns"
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

/// Reads the external OOD cohort: 30 published nucleus features, no label.
fn load_external_rows(path: &Path) -> Vec<Vec<f32>> {
    let text = fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
    let mut lines = text.lines();
    let header = lines.next().expect("CSV header");
    assert_eq!(
        header.split(',').count(),
        FEATURES,
        "external OOD file must have {FEATURES} feature columns"
    );
    let mut rows = Vec::new();
    for (index, line) in lines.enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split(',').collect();
        assert_eq!(
            fields.len(),
            FEATURES,
            "external row {}: wrong width",
            index + 2
        );
        let mut features = Vec::with_capacity(FEATURES);
        for field in fields {
            let value: f32 = field.parse().unwrap_or_else(|_| {
                panic!("external row {}: unparsable value {field:?}", index + 2)
            });
            assert!(value.is_finite(), "external row {}: non-finite", index + 2);
            features.push(value);
        }
        rows.push(features);
    }
    rows
}

/// Drops external rows whose 30-feature vector already appears in WDBC.
///
/// The diagnostic and prognostic sets were extracted from the same image
/// database, so most prognostic rows are the same measurements. Keeping them
/// would measure the detectors on in-distribution inputs and report a
/// meaningless false-negative rate, so the match is explicit and counted.
fn exclude_rows_seen_in(external: &[Vec<f32>], samples: &[Sample]) -> (Vec<Vec<f32>>, usize) {
    let mut kept = Vec::new();
    let mut excluded = 0usize;
    for row in external {
        if samples.iter().any(|sample| sample.features == *row) {
            excluded += 1;
        } else {
            kept.push(row.clone());
        }
    }
    (kept, excluded)
}

fn dataset_digest(samples: &[Sample]) -> String {
    let mut canonical = String::new();
    for sample in samples {
        for value in &sample.features {
            canonical.push_str(&format!("{value},"));
        }
        canonical.push_str(&format!("{}\n", sample.label));
    }
    sha256_hex(canonical.as_bytes())
}

fn main() {
    const DEFAULT_DIR: &str = "runs/002-wdbc-baseline";
    const DEFAULT_SESSION: &str = "002-wdbc-baseline";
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

    let mut samples = load(Path::new(DATA_PATH));
    let n = samples.len();
    assert_eq!(n, 569, "WDBC has 569 samples");

    let mut class_counts = [0usize; CLASSES];
    for sample in &samples {
        class_counts[sample.label] += 1;
    }
    assert_eq!(class_counts, [357, 212], "published class distribution");

    let manifest = SplitManifest::from_ratios(n, [0.5, 0.15, 0.15, 0.1, 0.1], seed)
        .expect("split ratios must fit the dataset");
    manifest.validate(n).expect("manifest partitions the data");
    let train = manifest.indices(SplitRole::Train);
    let validation = manifest.indices(SplitRole::Validation);
    let probability_calibration = manifest.indices(SplitRole::ProbabilityCalibration);
    let conformal_calibration = manifest.indices(SplitRole::ConformalCalibration);
    let test = manifest.indices(SplitRole::Test);

    let digest_before_scaling = dataset_digest(&samples);

    // External OOD cohort, read before standardisation so the duplicate check
    // compares published values. Standardisation happens below with the
    // train-split statistics only, exactly like any held-out input.
    let ood_published = load_external_rows(Path::new(OOD_DATA_PATH));
    let (ood_raw, ood_excluded) = exclude_rows_seen_in(&ood_published, &samples);

    let (feature_mean, feature_scale) = normalise_features(&mut samples, &train);

    // Same z-score as the training rows, using the statistics recorded in the
    // model bundle so an outside cohort is scored the way inference would.
    let ood_rows: Vec<Vec<f32>> = ood_raw
        .iter()
        .map(|row| {
            row.iter()
                .enumerate()
                .map(|(column, value)| {
                    ((f64::from(*value) - f64::from(feature_mean[column]))
                        / f64::from(feature_scale[column])) as f32
                })
                .collect()
        })
        .collect();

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

    // Baseline 2: softmax regression, same defaults as the synthetic run.
    let mut logistic = SoftmaxRegression::new(FEATURES, CLASSES, seed);
    logistic
        .fit(&train_features, &train_labels)
        .expect("logistic fit");

    // Baseline 3: small MLP, same architecture rule as the synthetic run.
    let mut rng = Rng::new(seed);
    let mut mlp = Mlp::new(&[FEATURES, 16, CLASSES], Activation::Tanh, &mut rng);
    train_mlp(&mut mlp, &samples, &train, &mut rng);

    // Model selection on validation only, by NLL.
    let logistic_validation = Model::Logistic(&logistic).distributions(&samples, &validation);
    let mlp_validation = Model::Mlp(&mlp).distributions(&samples, &validation);
    let logistic_val_nll = evaluate(&logistic_validation, &labels_of(&samples, &validation))
        .expect("validation metrics")
        .nll;
    let mlp_val_nll = evaluate(&mlp_validation, &labels_of(&samples, &validation))
        .expect("validation metrics")
        .nll;
    let use_mlp = mlp_val_nll <= logistic_val_nll;

    let prior_test: Vec<Distribution> = test.iter().map(|_| prior_distribution.clone()).collect();
    let logistic_test = Model::Logistic(&logistic).distributions(&samples, &test);
    let mlp_test = Model::Mlp(&mlp).distributions(&samples, &test);
    let test_labels = labels_of(&samples, &test);

    let prior_suite = evaluate(&prior_test, &test_labels).expect("prior metrics");
    let logistic_suite = evaluate(&logistic_test, &test_labels).expect("logistic metrics");
    let mlp_suite = evaluate(&mlp_test, &test_labels).expect("mlp metrics");

    // Temperature scaling applies to the validation-selected model only,
    // fitted on the probability-calibration split.
    let calibration_labels = labels_of(&samples, &probability_calibration);
    let calibration_logits = logits_for(
        use_mlp,
        &logistic,
        &mut mlp,
        &rows_of(&samples, &probability_calibration),
    );
    let temperature =
        fit_temperature(&calibration_logits, &calibration_labels, CLIP).expect("temperature fit");

    // The MLP bundle is exported for the Gate 3 artifact contract, so its
    // temperature is fitted on its own logits and its own calibration split.
    // Reusing the selected model's temperature would calibrate the wrong
    // network and silently change the artifact semantics.
    let mlp_calibration_logits: Vec<Vec<f32>> = rows_of(&samples, &probability_calibration)
        .iter()
        .map(|row| mlp.forward(row))
        .collect();
    let mlp_temperature = fit_temperature(&mlp_calibration_logits, &calibration_labels, CLIP)
        .expect("mlp temperature fit");

    let test_rows = rows_of(&samples, &test);
    let test_logits = logits_for(use_mlp, &logistic, &mut mlp, &test_rows);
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

    // Conformal: fitted on its own split using calibrated probabilities.
    let conformal_logits = logits_for(
        use_mlp,
        &logistic,
        &mut mlp,
        &rows_of(&samples, &conformal_calibration),
    );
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

    // Set geometry matters: an empty set is a valid split-conformal output
    // but means no label reached the threshold, so it is counted, not hidden.
    let test_sets = prediction_sets(&calibrator, &test_after, NOMINAL_COVERAGE);
    let (empty_sets, singleton_sets) = set_geometry(&test_sets);

    // Gate 2 policy: answer only when the top probability clears the
    // threshold AND the conformal prediction set is non-empty. The
    // max_prob-only result is kept beside it so the effect of the extra
    // condition is measured rather than implied.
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

    // Sensitivity: the same conformal procedure on uncalibrated
    // probabilities, so the effect of the fitted temperature on set
    // geometry is measured rather than assumed.
    let conformal_dists_uncalibrated: Vec<Distribution> = conformal_logits
        .iter()
        .map(|row| Distribution::from_logits(row).expect("valid logits"))
        .collect();
    let calibrator_uncalibrated =
        ConformalCalibrator::fit(&conformal_dists_uncalibrated, &conformal_labels)
            .expect("conformal fit without calibration");
    let conformal_uncalibrated = ConformalReport::evaluate(
        &calibrator_uncalibrated,
        &test_before,
        &test_labels,
        NOMINAL_COVERAGE,
    )
    .expect("conformal evaluation without calibration");
    let uncalibrated_sets =
        prediction_sets(&calibrator_uncalibrated, &test_before, NOMINAL_COVERAGE);
    let (empty_uncalibrated, singleton_uncalibrated) = set_geometry(&uncalibrated_sets);

    // OOD / unbound baselines (Gate 2). Thresholds are fixed on validation
    // at a stated false-positive budget, then measured on the test split
    // (false positives) and on a real external cohort with the same 30
    // features (false negatives).
    const OOD_TARGET_FPR: f32 = 0.05;

    let validation_rows = rows_of(&samples, &validation);
    let validation_logits = logits_for(use_mlp, &logistic, &mut mlp, &validation_rows);
    let validation_calibrated: Vec<Distribution> = validation_logits
        .iter()
        .map(|row| {
            Distribution::from_logits_with_temperature(row, temperature)
                .expect("calibrated distribution")
        })
        .collect();

    let validation_unconfidence: Vec<f32> = validation_calibrated
        .iter()
        .map(ood::unconfidence)
        .collect();
    let confidence_threshold =
        ood::threshold_for_false_positive_rate(&validation_unconfidence, OOD_TARGET_FPR)
            .expect("confidence threshold");
    let validation_rms: Vec<f32> = validation_rows
        .iter()
        .map(|row| ood::standardized_feature_rms(row))
        .collect();
    let rms_threshold = ood::threshold_for_false_positive_rate(&validation_rms, OOD_TARGET_FPR)
        .expect("feature threshold");
    let validation_confidence_flagged = validation_unconfidence
        .iter()
        .filter(|score| **score >= confidence_threshold)
        .count();
    let validation_rms_flagged = validation_rms
        .iter()
        .filter(|score| **score >= rms_threshold)
        .count();

    let test_confidence_flags: Vec<bool> = test_after
        .iter()
        .map(|distribution| ood::unconfidence(distribution) >= confidence_threshold)
        .collect();
    let test_rms_flags: Vec<bool> = test_rows
        .iter()
        .map(|row| ood::standardized_feature_rms(row) >= rms_threshold)
        .collect();

    let ood_logits = logits_for(use_mlp, &logistic, &mut mlp, &ood_rows);
    let ood_calibrated: Vec<Distribution> = ood_logits
        .iter()
        .map(|row| {
            Distribution::from_logits_with_temperature(row, temperature)
                .expect("calibrated distribution")
        })
        .collect();
    let ood_confidence_flags: Vec<bool> = ood_calibrated
        .iter()
        .map(|distribution| ood::unconfidence(distribution) >= confidence_threshold)
        .collect();
    let ood_rms_flags: Vec<bool> = ood_rows
        .iter()
        .map(|row| ood::standardized_feature_rms(row) >= rms_threshold)
        .collect();
    let ood_confidence_report =
        ood::DetectionReport::evaluate(&test_confidence_flags, &ood_confidence_flags)
            .expect("detection report");
    let ood_rms_report =
        ood::DetectionReport::evaluate(&test_rms_flags, &ood_rms_flags).expect("detection report");
    let ood_sets_json = format!(
        "{{\"name\": \"wdbc-prognostic-unseen\", \"kind\": \"external_dataset\", \"description\": \"WDBC Prognostic (UCI ID 16) cases whose 30-feature vector does not appear in WDBC; same nucleus features, different cohort and endpoint\", \"source\": \"UCI ML Repository dataset 16\", \"license\": \"CC BY 4.0\", \"citation\": \"Wolberg, Street & Mangasarian 1995, doi:10.24432/C5GK50\", \"csv\": \"{}\", \"csv_sha256\": \"{}\", \"archive_sha256\": \"{}\", \"samples_published\": {}, \"samples_excluded_seen_in_wdbc\": {}, \"samples\": {}, \"max_probability\": {{\"true_positive\": {}, \"false_negative\": {}, \"detection_rate\": {:.6}, \"false_negative_rate\": {:.6}}}, \"standardized_feature_rms\": {{\"true_positive\": {}, \"false_negative\": {}, \"detection_rate\": {:.6}, \"false_negative_rate\": {:.6}}}}}",
        OOD_DATA_PATH,
        OOD_CSV_SHA256,
        OOD_ARCHIVE_SHA256,
        ood_published.len(),
        ood_excluded,
        ood_rows.len(),
        ood_confidence_report.true_positive,
        ood_confidence_report.false_negative,
        ood_confidence_report.detection_rate(),
        ood_confidence_report.false_negative_rate(),
        ood_rms_report.true_positive,
        ood_rms_report.false_negative,
        ood_rms_report.detection_rate(),
        ood_rms_report.false_negative_rate()
    );

    let test_confidence_flagged = test_confidence_flags.iter().filter(|flag| **flag).count();
    let test_rms_flagged = test_rms_flags.iter().filter(|flag| **flag).count();

    let ood_json = format!(
        "{{\"calibration_split\": \"validation\", \"target_false_positive_rate\": {OOD_TARGET_FPR:.2}, \"validation_samples\": {}, \"detectors\": {{\"max_probability\": {{\"score\": \"1 - max_prob\", \"rule\": \"unbound when score >= threshold\", \"threshold\": {confidence_threshold:.6}, \"validation_flagged\": {validation_confidence_flagged}}}, \"standardized_feature_rms\": {{\"score\": \"rms of standardized features\", \"rule\": \"unbound when score >= threshold\", \"threshold\": {rms_threshold:.6}, \"validation_flagged\": {validation_rms_flagged}}}}}, \"in_distribution\": {{\"split\": \"test\", \"samples\": {}, \"max_probability\": {{\"flagged\": {test_confidence_flagged}, \"false_positive_rate\": {:.6}}}, \"standardized_feature_rms\": {{\"flagged\": {test_rms_flagged}, \"false_positive_rate\": {:.6}}}}}, \"unbound_sets\": [{ood_sets_json}]}}",
        validation.len(),
        test.len(),
        test_confidence_flagged as f32 / test.len() as f32,
        test_rms_flagged as f32 / test.len() as f32
    );

    let splits_json = format!(
        "{{\"train\": {}, \"validation\": {}, \"probability_calibration\": {}, \"conformal_calibration\": {}, \"test\": {}}}",
        train.len(),
        validation.len(),
        probability_calibration.len(),
        conformal_calibration.len(),
        test.len()
    );

    let config = format!(
        "task=wdbc-binary seed={seed} splits=0.5/0.15/0.15/0.1/0.1 logistic=lr0.5/epochs600/l2_1e-3 mlp=[{FEATURES},16,2]/tanh/lr0.05/epochs120/batch32 temp_fit=pcal conformal=0.90 bins={BINS} standardise=train_split_only"
    );
    let config_hash = sha256_hex(config.as_bytes());
    let selected = if use_mlp {
        "mlp"
    } else {
        "logistic_regression"
    };

    let json = format!(
        concat!(
            "{{\n",
            "  \"session\": \"{}\",\n",
            "  \"date\": \"2026-12-03\",\n",
            "  \"task\": \"wdbc-binary-classification\",\n",
            "  \"label_definition\": \"diagnosis column: M (malignant) -> class 1, B (benign) -> class 0; published clinical label, no relabelling\",\n",
            "  \"config\": \"{}\",\n",
            "  \"config_sha256\": \"{}\",\n",
            "  \"seed\": {},\n",
            "  \"dataset\": {{\"name\": \"breast-cancer-wisconsin-diagnostic\", \"source\": \"UCI ML Repository dataset 17\", \"url\": \"https://archive.ics.uci.edu/dataset/17/breast+cancer+wisconsin+diagnostic\", \"revision\": \"wdbc.data as published 1995, archive retrieved 2026-12-03\", \"archive_sha256\": \"bc154869ef13f753f9e2b5a17e248cfe1ba4b6721db7c4da9f4880e40b05d3af\", \"csv\": \"data/wdbc/wdbc.csv\", \"csv_sha256\": \"{}\", \"parsed_sha256\": \"{}\", \"license\": \"CC BY 4.0\", \"citation\": \"Street, Wolberg & Mangasarian, IS&T/SPIE 1993, vol. 1905, pp. 861-870\", \"samples\": {}, \"features\": {}, \"classes\": {}, \"class_counts\": [{}, {}], \"missing_values\": 0, \"exact_duplicate_rows\": 0}},\n",
            "  \"split_ratios\": [0.5, 0.15, 0.15, 0.1, 0.1],\n",
            "  \"split_method\": \"deterministic shuffle by seed, then contiguous allocation in SplitRole order\",\n",
            "  \"split_counts\": {},\n",
            "  \"preprocessing\": \"z-score standardisation; mean and standard deviation computed on the train split only, then applied to every split\",\n",
            "  \"models\": {{\n",
            "    \"prior\": {{\"params\": {}, \"test\": {}}},\n",
            "    \"logistic_regression\": {{\"params\": {}, \"validation_nll\": {:.6}, \"test\": {}}},\n",
            "    \"mlp\": {{\"params\": {}, \"validation_nll\": {:.6}, \"test\": {}}}\n",
            "  }},\n",
            "  \"model_selection\": {{\"split\": \"validation\", \"criterion\": \"lowest nll\", \"selected\": \"{}\"}},\n",
            "  \"mlp_export\": {{\"bundle\": \"runs/{}/model.json\", \"temperature\": {:.6}, \"selected_for_gate2\": {}, \"note\": \"MLP bundle exported for the Gate 3 ONNX contract; temperature fitted on its own logits\"}},\n",
            "  \"calibration\": {{\"model\": \"{}\", \"method\": \"temperature_scaling\", \"fit_split\": \"probability_calibration\", \"temperature\": {:.6}, \"clip_epsilon\": {:.1e}, \"bins\": {}, \"binning\": \"equal-width over [0,1], confidence = max probability\", \"test_before\": {{ \"ece\": {:.6}, \"metrics\": {} }}, \"test_after\": {{ \"ece\": {:.6}, \"metrics\": {} }} }},\n",
            "  \"reliability\": {{\"split\": \"test\", \"bins\": {}, \"binning\": \"equal-width over [0,1], confidence = max probability\", \"before\": {}, \"after\": {}}},\n",
            "  \"conformal\": {{\"method\": \"split-conformal, score = 1 - p(true)\", \"fit_split\": \"conformal_calibration\", \"nominal_coverage\": {:.2}, \"empirical_coverage\": {:.6}, \"average_set_size\": {:.6}, \"empty_sets\": {}, \"singleton_sets\": {}, \"samples\": {}, \"assumption\": \"exchangeability of calibration and test samples\"}},\n",
            "  \"conformal_uncalibrated\": {{\"note\": \"same conformal procedure on uncalibrated probabilities; sensitivity check, not a second model\", \"nominal_coverage\": {:.2}, \"empirical_coverage\": {:.6}, \"average_set_size\": {:.6}, \"empty_sets\": {}, \"singleton_sets\": {}, \"samples\": {}}},\n",
            "  \"abstain\": {{\"policy\": \"answer when max_prob >= threshold and the conformal prediction set is non-empty; an empty set takes precedence\", \"threshold\": {:.2}, \"nominal_coverage\": {:.2}, \"abstention_rate\": {:.6}, \"selective_risk\": {:.6}, \"answered_accuracy\": {:.6}, \"answered\": {}, \"abstained\": {}, \"abstained_empty_set\": {}, \"abstained_low_confidence\": {}, \"samples\": {}, \"max_prob_only\": {{\"policy\": \"answer when max_prob >= threshold\", \"abstention_rate\": {:.6}, \"selective_risk\": {:.6}, \"answered_accuracy\": {:.6}, \"answered\": {}}}}},\n",
            "  \"ood\": {},\n",
            "  \"limits\": [\n",
            "    \"Public WDBC is small (569 samples) and its test split holds only {} samples.\",\n",
            "    \"Single seed and single split; no variance across seeds is reported.\",\n",
            "    \"Conformal coverage assumes exchangeability of calibration and test samples.\",\n",
            "    \"The dataset is a published diagnostic benchmark, not a clinical deployment target.\",\n",
            "    \"The external OOD set has {} cases after removing {} rows that repeat a WDBC feature vector; its false-negative rate has 2.4-point granularity and is not a population estimate.\",\n",
            "    \"The external OOD set shares the 30-feature schema, so it measures feature-space shift, not a new modality.\",\n",
            "    \"Latency and peak RAM were not measured in this run.\"\n",
            "  ]\n",
            "}}\n"
        ),
        session,
        config,
        config_hash,
        seed,
        DATASET_CSV_SHA256,
        digest_before_scaling,
        n,
        FEATURES,
        CLASSES,
        class_counts[0],
        class_counts[1],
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
        MLP_SESSION,
        mlp_temperature,
        use_mlp,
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
        NOMINAL_COVERAGE,
        conformal_uncalibrated.coverage,
        conformal_uncalibrated.average_set_size,
        empty_uncalibrated,
        singleton_uncalibrated,
        conformal_uncalibrated.samples,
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
        abstain_max_prob.answered,
        ood_json,
        ood_rows.len(),
        ood_excluded,
        test.len()
    );

    let out_path = format!("{out_dir}/metrics.json");
    let path = Path::new(&out_path);
    fs::create_dir_all(path.parent().expect("path has a parent")).expect("create runs dir");
    fs::write(path, &json).expect("write metrics");

    // Model artifact contract v1 (docs/model-artifact.md): the selected
    // predictor is exported as a bundle, then `train/export_onnx.py` turns
    // it into ONNX.
    if use_mlp {
        println!("selected model is MLP; softmax-regression bundle not written");
    } else {
        let bundle = model_bundle_json(
            &session,
            seed,
            &logistic,
            &feature_mean,
            &feature_scale,
            temperature,
            &config_hash,
        );
        let bundle_out = format!("{out_dir}/model.json");
        let bundle_path = Path::new(&bundle_out);
        fs::write(bundle_path, &bundle).expect("write model bundle");
        println!("wrote {}", bundle_path.display());
    }

    // The MLP is always exported so the ONNX contract is exercised on a
    // model with a hidden layer and a non-linear activation, not only on the
    // linear family. `selected_for_gate2` records whether it won validation.
    let mlp_bundle = model_bundle_mlp_json(
        MLP_SESSION,
        seed,
        &mlp,
        (&feature_mean, &feature_scale),
        mlp_temperature,
        &config_hash,
        use_mlp,
    );
    let mlp_out = format!("runs/{MLP_SESSION}/model.json");
    let mlp_path = Path::new(&mlp_out);
    fs::create_dir_all(mlp_path.parent().expect("path has a parent"))
        .expect("create mlp bundle dir");
    fs::write(mlp_path, &mlp_bundle).expect("write mlp model bundle");
    println!("wrote {}", mlp_path.display());

    println!("dataset   {n} samples, classes {class_counts:?}");
    println!(
        "splits    train={} val={} pcal={} ccal={} test={}",
        train.len(),
        validation.len(),
        probability_calibration.len(),
        conformal_calibration.len(),
        test.len()
    );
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
        "conformal coverage={:.3} avg_size={:.2} empty={empty_sets} singleton={singleton_sets}",
        conformal_report.coverage, conformal_report.average_set_size
    );
    println!(
        "conformal (uncalibrated) coverage={:.3} avg_size={:.2} empty={empty_uncalibrated}",
        conformal_uncalibrated.coverage, conformal_uncalibrated.average_set_size
    );
    println!(
        "ood       external={} (published {}, excluded {}) fp_max_prob={} fp_rms={} fn_max_prob={} fn_rms={}",
        ood_rows.len(),
        ood_published.len(),
        ood_excluded,
        test_confidence_flagged,
        test_rms_flagged,
        ood_confidence_report.false_negative,
        ood_rms_report.false_negative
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

fn labels_of(samples: &[Sample], indices: &[usize]) -> Vec<usize> {
    indices.iter().map(|&index| samples[index].label).collect()
}

fn rows_of(samples: &[Sample], indices: &[usize]) -> Vec<Vec<f32>> {
    indices
        .iter()
        .map(|&index| samples[index].features.clone())
        .collect()
}

fn logits_for(
    use_mlp: bool,
    logistic: &SoftmaxRegression,
    mlp: &mut Mlp,
    rows: &[Vec<f32>],
) -> Vec<Vec<f32>> {
    if use_mlp {
        rows.iter().map(|row| mlp.forward(row)).collect()
    } else {
        rows.iter().map(|row| logistic.logits(row)).collect()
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

/// Standardises features using train-split statistics only.
///
/// Returns the per-column mean and population standard deviation that the
/// model bundle has to record, so an artifact can be scored without the
/// training data.
fn normalise_features(samples: &mut [Sample], train: &[usize]) -> (Vec<f32>, Vec<f32>) {
    let mut mean = vec![0.0f64; FEATURES];
    for &index in train {
        for (slot, value) in mean.iter_mut().zip(samples[index].features.iter()) {
            *slot += f64::from(*value);
        }
    }
    for slot in &mut mean {
        *slot /= train.len() as f64;
    }
    let mut variance = vec![0.0f64; FEATURES];
    for &index in train {
        for column in 0..FEATURES {
            let diff = f64::from(samples[index].features[column]) - mean[column];
            variance[column] += diff * diff;
        }
    }
    for slot in &mut variance {
        *slot /= train.len() as f64;
    }
    // Standardisation keeps the f64 divisor; only the recorded metadata is
    // narrowed to f32, so this refactor cannot move any Gate 1 number.
    for sample in samples.iter_mut() {
        for column in 0..FEATURES {
            let divisor = variance[column].sqrt().max(1e-6);
            sample.features[column] =
                ((f64::from(sample.features[column]) - mean[column]) / divisor) as f32;
        }
    }
    let mean = mean.iter().map(|value| *value as f32).collect();
    let scale = variance
        .iter()
        .map(|value| value.sqrt().max(1e-6) as f32)
        .collect();
    (mean, scale)
}

fn f32_list(values: &[f32]) -> String {
    values
        .iter()
        .map(|value| format!("{value:?}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Serialises the MLP bundle: one weight matrix and bias per dense layer,
/// the hidden activation, and the same graph family as the linear bundle
/// with one `MatMul`/`Add`/activation block per hidden layer.
fn model_bundle_mlp_json(
    session: &str,
    seed: u64,
    model: &Mlp,
    preprocessing: (&[f32], &[f32]),
    temperature: f32,
    config_hash: &str,
    selected_for_gate2: bool,
) -> String {
    let layers: Vec<String> = model
        .layers()
        .iter()
        .map(|layer| {
            let rows: Vec<String> = layer
                .weights()
                .chunks(layer.in_features())
                .map(|row| format!("[{}]", f32_list(row)))
                .collect();
            format!(
                "{{\"values\": [{}], \"bias\": [{}]}}",
                rows.join(", "),
                f32_list(layer.bias())
            )
        })
        .collect();
    let activation = match model.activation() {
        Activation::Relu => "relu",
        Activation::Tanh => "tanh",
        Activation::Identity => "identity",
    };
    let mut nodes = Vec::new();
    for _ in 0..model.layers().len() - 1 {
        nodes.push("MatMul");
        nodes.push("Add");
        nodes.push(if activation == "relu" { "Relu" } else { "Tanh" });
    }
    nodes.extend(["MatMul", "Add", "Div", "Softmax"]);
    let nodes_json: Vec<String> = nodes.iter().map(|node| format!("\"{node}\"")).collect();
    let (mean, scale) = preprocessing;
    format!(
        concat!(
            "{{\n",
            "  \"format\": \"jeumpa-model-bundle\",\n",
            "  \"format_version\": 1,\n",
            "  \"created\": \"2026-12-04\",\n",
            "  \"session\": \"{}\",\n",
            "  \"task\": \"wdbc-binary-classification\",\n",
            "  \"label_definition\": \"diagnosis column: M (malignant) -> class 1, B (benign) -> class 0; published clinical label, no relabelling\",\n",
            "  \"model\": {{\"name\": \"mlp_{}-{}_{}\", \"kind\": \"mlp\", \"hidden_activation\": \"{}\", \"selected_for_gate2\": {}, \"params\": {}, \"features\": {}, \"classes\": [\"benign\", \"malignant\"], \"selected_on\": \"validation\", \"selection_criterion\": \"lowest nll\"}},\n",
            "  \"training\": {{\"seed\": {}, \"config_sha256\": \"{}\", \"dataset\": {{\"name\": \"breast-cancer-wisconsin-diagnostic\", \"csv\": \"data/wdbc/wdbc.csv\", \"csv_sha256\": \"{}\", \"license\": \"CC BY 4.0\"}}}},\n",
            "  \"preprocessing\": {{\"type\": \"z-score\", \"fit_split\": \"train\", \"mean\": [{}], \"std\": [{}]}},\n",
            "  \"calibration\": {{\"method\": \"temperature_scaling\", \"temperature\": {:?}, \"fit_split\": \"probability_calibration\"}},\n",
            "  \"weights\": {{\"layout\": \"layers\", \"layers\": [{}]}},\n",
            "  \"onnx\": {{\"path\": \"model.onnx\", \"opset\": 17, \"ir_version\": 8, \"input\": {{\"name\": \"features\", \"shape\": [\"batch\", {}]}}, \"output\": {{\"name\": \"probabilities\", \"shape\": [\"batch\", {}]}}, \"nodes\": [{}]}},\n",
            "  \"limits\": [\n",
            "    \"One seed, one split, public WDBC only.\",\n",
            "    \"This bundle exists so the ONNX contract covers a non-linear model; it is not a claim that the MLP beats the linear baseline.\",\n",
            "    \"Latency, peak RAM, and replay have not been measured for this artifact.\"\n",
            "  ]\n",
            "}}\n"
        ),
        session,
        model.layers()[0].in_features(),
        model.layers()[0].out_features(),
        model.layers().len(),
        activation,
        selected_for_gate2,
        model.params(),
        model.layers()[0].in_features(),
        seed,
        config_hash,
        DATASET_CSV_SHA256,
        f32_list(mean),
        f32_list(scale),
        temperature,
        layers.join(", "),
        FEATURES,
        model.layers().last().expect("output layer").out_features(),
        nodes_json.join(", ")
    )
}

/// Serialises the model bundle that `train/export_onnx.py` consumes.
///
/// The layout follows `docs/model-artifact.md` and is checked against
/// `schemas/model-bundle.schema.json`. Float values use Rust's shortest
/// round-tripping representation, so the exported graph sees exactly the
/// weights that were trained.
fn model_bundle_json(
    session: &str,
    seed: u64,
    model: &SoftmaxRegression,
    mean: &[f32],
    scale: &[f32],
    temperature: f32,
    config_hash: &str,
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
            "  \"created\": \"2026-12-03\",\n",
            "  \"session\": \"{}\",\n",
            "  \"task\": \"wdbc-binary-classification\",\n",
            "  \"label_definition\": \"diagnosis column: M (malignant) -> class 1, B (benign) -> class 0; published clinical label, no relabelling\",\n",
            "  \"model\": {{\"name\": \"logistic_regression\", \"kind\": \"softmax_regression\", \"params\": {}, \"features\": {}, \"classes\": [\"benign\", \"malignant\"], \"selected_on\": \"validation\", \"selection_criterion\": \"lowest nll\"}},\n",
            "  \"training\": {{\"seed\": {}, \"config_sha256\": \"{}\", \"dataset\": {{\"name\": \"breast-cancer-wisconsin-diagnostic\", \"csv\": \"data/wdbc/wdbc.csv\", \"csv_sha256\": \"{}\", \"license\": \"CC BY 4.0\"}}}},\n",
            "  \"preprocessing\": {{\"type\": \"z-score\", \"fit_split\": \"train\", \"mean\": [{}], \"std\": [{}]}},\n",
            "  \"calibration\": {{\"method\": \"temperature_scaling\", \"temperature\": {:?}, \"fit_split\": \"probability_calibration\"}},\n",
            "  \"weights\": {{\"layout\": \"classes x features\", \"values\": [{}], \"bias\": [{}]}},\n",
            "  \"onnx\": {{\"path\": \"model.onnx\", \"opset\": 17, \"ir_version\": 8, \"input\": {{\"name\": \"features\", \"shape\": [\"batch\", {}]}}, \"output\": {{\"name\": \"probabilities\", \"shape\": [\"batch\", {}]}}, \"nodes\": [\"MatMul\", \"Add\", \"Div\", \"Softmax\"]}},\n",
            "  \"limits\": [\n",
            "    \"One seed, one split, public WDBC only.\",\n",
            "    \"Contract v1 covers softmax regression; the small MLP is not exported.\",\n",
            "    \"Latency, peak RAM, and replay have not been measured for this artifact.\"\n",
            "  ]\n",
            "}}\n"
        ),
        session,
        model.params(),
        model.n_features(),
        seed,
        config_hash,
        DATASET_CSV_SHA256,
        f32_list(mean),
        f32_list(scale),
        temperature,
        weight_rows.join(", "),
        f32_list(model.bias()),
        FEATURES,
        model.n_classes()
    )
}
