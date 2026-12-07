//! Bukti tahap B ADR-0006: predictor NCM coarse-to-fine dengan early exit,
//! dibandingkan dengan baseline Gate 1 pada split yang sama.
//!
//! Rancangan (bentuk predictor, aturan exit, metrik, syarat berhenti) sudah
//! ditetapkan di `docs/ncm-stage-b.md` sebelum kode ini ditulis. Yang diukur
//! di sini adalah apa yang ada di dokumen itu, bukan definisi baru.
//!
//! Pemakaian:
//!
//! ```text
//! cargo run -p jeumpa-ncm --example ncm_baseline -- [seed] [out_dir] [synthetic|wdbc]
//! ```
//!
//! Keluaran: `<out_dir>/metrics.json` untuk satu seed. Agregat 10 seed
//! ditulis `train/ncm_sweep.py` dari berkas-berkas itu.

use jeumpa_core::{hash::sha256_hex, Rng};
use jeumpa_decide::abstain;
use jeumpa_decide::calibration::{expected_calibration_error, fit_temperature};
use jeumpa_decide::conformal::{ConformalCalibrator, ConformalReport};
use jeumpa_decide::{
    accuracy, brier_multiclass, confusion_matrix, nll, Distribution, EceReport, SoftmaxRegression,
    SplitManifest, SplitRole,
};
use jeumpa_ncm::{NcmConfig, NcmPredictor};
use std::fs;
use std::path::Path;

const BINS: usize = 15;
const CLIP: f32 = 1e-12;
const NOMINAL_COVERAGE: f32 = 0.90;
const ABSTAIN_THRESHOLD: f32 = 0.60;
const SPLIT_RATIOS: [f64; 5] = [0.5, 0.15, 0.15, 0.1, 0.1];

const SYNTHETIC_CLASSES: usize = 3;
const SAMPLES_PER_CLASS: usize = 400;
const CENTRES: [[f32; 4]; SYNTHETIC_CLASSES] = [
    [0.0, 0.0, 0.0, 0.0],
    [1.4, 1.2, 0.0, 0.0],
    [0.0, 1.4, 1.2, 0.0],
];

const WDBC_FEATURES: usize = 30;
const WDBC_PATH: &str = "data/wdbc/wdbc.csv";
const WDBC_CSV_SHA256: &str = "d2b217a64772ce7bedbcc2cc39bbbc5d3ffe728e637cb25971cd945f208f3d1c";

struct Dataset {
    task: &'static str,
    features: Vec<Vec<f32>>,
    labels: Vec<usize>,
    classes: usize,
    dataset_json: String,
}

#[derive(Default)]
struct Suite {
    accuracy: f32,
    brier: f32,
    nll: f32,
    confusion: Vec<Vec<u32>>,
}

impl Suite {
    fn evaluate(distributions: &[Distribution], labels: &[usize], classes: usize) -> Self {
        let predictions: Vec<usize> = distributions.iter().map(Distribution::argmax).collect();
        Self {
            accuracy: accuracy(&predictions, labels).expect("matched lengths"),
            brier: brier_multiclass(distributions, labels).expect("matched lengths"),
            nll: nll(distributions, labels, CLIP).expect("matched lengths"),
            confusion: confusion_matrix(classes, &predictions, labels).expect("valid classes"),
        }
    }

    fn json(&self) -> String {
        let rows: Vec<String> = self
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
            self.accuracy,
            self.brier,
            self.nll,
            rows.join(", ")
        )
    }
}

fn synthetic(seed: u64) -> Dataset {
    let mut rng = Rng::new(seed);
    let mut features = Vec::with_capacity(SYNTHETIC_CLASSES * SAMPLES_PER_CLASS);
    let mut labels = Vec::with_capacity(SYNTHETIC_CLASSES * SAMPLES_PER_CLASS);
    for (label, centre) in CENTRES.iter().enumerate() {
        for _ in 0..SAMPLES_PER_CLASS {
            features.push(
                centre
                    .iter()
                    .map(|offset| offset + rng.next_normal())
                    .collect::<Vec<f32>>(),
            );
            labels.push(label);
        }
    }
    let mut canonical = String::new();
    for (row, label) in features.iter().zip(&labels) {
        for value in row {
            canonical.push_str(&format!("{value:.6},"));
        }
        canonical.push_str(&format!("{label}\n"));
    }
    let digest = sha256_hex(canonical.as_bytes());
    Dataset {
        task: "synthetic-gaussian-blobs-3class",
        features,
        labels,
        classes: SYNTHETIC_CLASSES,
        dataset_json: format!(
            "{{\"name\": \"synthetic-gaussian-blobs-v1\", \"revision\": \"generator-v1\", \"sha256\": \"{digest}\", \"license\": \"CC0-1.0 (generated, no third-party data)\", \"samples\": {}, \"features\": 4, \"classes\": {}}}",
            SYNTHETIC_CLASSES * SAMPLES_PER_CLASS,
            SYNTHETIC_CLASSES
        ),
    }
}

fn wdbc() -> Dataset {
    let path = Path::new(WDBC_PATH);
    let text = fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
    let mut lines = text.lines();
    let header = lines.next().expect("CSV header");
    assert_eq!(
        header.split(',').count(),
        WDBC_FEATURES + 1,
        "unexpected WDBC column count"
    );
    let mut features = Vec::new();
    let mut labels = Vec::new();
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
        let row: Vec<f32> = fields
            .map(|field| {
                field
                    .parse()
                    .unwrap_or_else(|_| panic!("row {}: unparsable {field:?}", index + 2))
            })
            .collect();
        assert_eq!(row.len(), WDBC_FEATURES, "row {}: wrong width", index + 2);
        features.push(row);
        labels.push(label);
    }
    let mut canonical = String::new();
    for (row, label) in features.iter().zip(&labels) {
        for value in row {
            canonical.push_str(&format!("{value:.6},"));
        }
        canonical.push_str(&format!("{label}\n"));
    }
    let parsed = sha256_hex(canonical.as_bytes());
    let samples = labels.len();
    Dataset {
        task: "wdbc-binary",
        features,
        labels,
        classes: 2,
        dataset_json: format!(
            "{{\"name\": \"breast-cancer-wisconsin-diagnostic\", \"source\": \"UCI ML Repository dataset 17\", \"csv\": \"{WDBC_PATH}\", \"csv_sha256\": \"{WDBC_CSV_SHA256}\", \"parsed_sha256\": \"{parsed}\", \"license\": \"CC BY 4.0\", \"samples\": {samples}, \"features\": {WDBC_FEATURES}, \"classes\": 2}}"
        ),
    }
}

/// Standardisasi z-score dari train split saja, diterapkan ke semua split.
fn standardise(features: &mut [Vec<f32>], train: &[usize], width: usize) {
    let mut mean = vec![0.0f64; width];
    for &index in train {
        for (slot, value) in mean.iter_mut().zip(&features[index]) {
            *slot += f64::from(*value);
        }
    }
    for slot in &mut mean {
        *slot /= train.len() as f64;
    }
    let mut variance = vec![0.0f64; width];
    for &index in train {
        for column in 0..width {
            let diff = f64::from(features[index][column]) - mean[column];
            variance[column] += diff * diff;
        }
    }
    for slot in &mut variance {
        *slot /= train.len() as f64;
    }
    for row in features.iter_mut() {
        for column in 0..width {
            let divisor = variance[column].sqrt().max(1e-6);
            row[column] = ((f64::from(row[column]) - mean[column]) / divisor) as f32;
        }
    }
}

fn rows_of(features: &[Vec<f32>], indices: &[usize]) -> Vec<Vec<f32>> {
    indices
        .iter()
        .map(|&index| features[index].clone())
        .collect()
}

fn labels_of(labels: &[usize], indices: &[usize]) -> Vec<usize> {
    indices.iter().map(|&index| labels[index]).collect()
}

fn calibrated(logits: &[Vec<f32>], temperature: f32) -> Vec<Distribution> {
    logits
        .iter()
        .map(|row| {
            Distribution::from_logits_with_temperature(row, temperature).expect("valid logits")
        })
        .collect()
}

fn prediction_sets(
    calibrator: &ConformalCalibrator,
    distributions: &[Distribution],
) -> Vec<Vec<usize>> {
    distributions
        .iter()
        .map(|distribution| calibrator.prediction_set(distribution, NOMINAL_COVERAGE))
        .collect()
}

struct PathReport {
    suite: Suite,
    ece: EceReport,
    conformal: ConformalReport,
    empty_sets: usize,
    singleton_sets: usize,
    policy: abstain::PolicyReport,
    max_prob_only: abstain::AbstainReport,
}

fn report_path(
    distributions: &[Distribution],
    labels: &[usize],
    classes: usize,
    calibrator: &ConformalCalibrator,
) -> PathReport {
    let suite = Suite::evaluate(distributions, labels, classes);
    let ece = expected_calibration_error(distributions, labels, BINS).expect("ece");
    let conformal = ConformalReport::evaluate(calibrator, distributions, labels, NOMINAL_COVERAGE)
        .expect("conformal");
    let sets = prediction_sets(calibrator, distributions);
    let empty_sets = sets.iter().filter(|set| set.is_empty()).count();
    let singleton_sets = sets.iter().filter(|set| set.len() == 1).count();
    let policy = abstain::evaluate_with_prediction_sets(
        distributions,
        labels,
        ABSTAIN_THRESHOLD,
        &sets,
        NOMINAL_COVERAGE,
    )
    .expect("policy");
    let max_prob_only =
        abstain::evaluate(distributions, labels, ABSTAIN_THRESHOLD).expect("max prob");
    PathReport {
        suite,
        ece,
        conformal,
        empty_sets,
        singleton_sets,
        policy,
        max_prob_only,
    }
}

fn path_json(report: &PathReport) -> String {
    format!(
        concat!(
            "{{",
            "\"metrics\": {}, ",
            "\"ece\": {:.6}, ",
            "\"conformal\": {{\"nominal_coverage\": {:.2}, \"empirical_coverage\": {:.6}, \"average_set_size\": {:.6}, \"empty_sets\": {}, \"singleton_sets\": {}, \"samples\": {}}}, ",
            "\"abstain\": {{\"threshold\": {:.2}, \"abstention_rate\": {:.6}, \"selective_risk\": {:.6}, \"answered_accuracy\": {:.6}, \"answered\": {}, \"abstained_empty_set\": {}, \"abstained_low_confidence\": {}, \"samples\": {}, \"max_prob_only\": {{\"abstention_rate\": {:.6}, \"selective_risk\": {:.6}, \"answered_accuracy\": {:.6}, \"answered\": {}}}}}",
            "}}"
        ),
        report.suite.json(),
        report.ece.ece,
        report.conformal.nominal_coverage,
        report.conformal.coverage,
        report.conformal.average_set_size,
        report.empty_sets,
        report.singleton_sets,
        report.conformal.samples,
        report.policy.threshold,
        report.policy.abstention_rate,
        report.policy.selective_risk,
        report.policy.answered_accuracy,
        report.policy.answered,
        report.policy.abstained_empty_set,
        report.policy.abstained_low_confidence,
        report.policy.samples,
        report.max_prob_only.abstention_rate,
        report.max_prob_only.selective_risk,
        report.max_prob_only.answered_accuracy,
        report.max_prob_only.answered
    )
}

const LATENCY_REPEATS: usize = 50;

/// `(mean, p50, p95)` dari sampel yang sudah dikumpulkan.
fn summary(samples: &mut [f64]) -> (f64, f64, f64) {
    samples.sort_by(|a, b| a.partial_cmp(b).expect("finite"));
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    let pick = |fraction: f64| {
        let rank = ((samples.len() as f64 * fraction).ceil() as usize).clamp(1, samples.len());
        samples[rank - 1]
    };
    (mean, pick(0.50), pick(0.95))
}

/// Waktu per baris saat seluruh test split dipanggil berulang kali.
fn per_row_latency<F: FnMut(&[f32]) -> f32>(features: &[Vec<f32>], mut call: F) -> (f64, f64, f64) {
    for row in features {
        std::hint::black_box(call(row));
    }
    let mut samples = Vec::with_capacity(LATENCY_REPEATS);
    for _ in 0..LATENCY_REPEATS {
        let start = std::time::Instant::now();
        for row in features {
            std::hint::black_box(call(row));
        }
        samples.push(start.elapsed().as_secs_f64() * 1e6 / features.len() as f64);
    }
    summary(&mut samples)
}

/// Waktu satu panggilan batch penuh, dalam mikrodetik.
fn batch_latency<F: FnMut(&[Vec<f32>]) -> f32>(
    features: &[Vec<f32>],
    mut call: F,
) -> (f64, f64, f64) {
    std::hint::black_box(call(features));
    let mut samples = Vec::with_capacity(LATENCY_REPEATS);
    for _ in 0..LATENCY_REPEATS {
        let start = std::time::Instant::now();
        std::hint::black_box(call(features));
        samples.push(start.elapsed().as_secs_f64() * 1e6);
    }
    summary(&mut samples)
}

/// Waktu satu baris dipanggil sendirian, diulang untuk setiap baris.
fn single_row_latency<F: FnMut(&[f32]) -> f32>(
    features: &[Vec<f32>],
    mut call: F,
) -> (f64, f64, f64) {
    for row in features {
        std::hint::black_box(call(row));
    }
    let mut samples = Vec::with_capacity(features.len() * LATENCY_REPEATS);
    for row in features {
        for _ in 0..LATENCY_REPEATS {
            let start = std::time::Instant::now();
            std::hint::black_box(call(row));
            samples.push(start.elapsed().as_secs_f64() * 1e6);
        }
    }
    summary(&mut samples)
}

fn f32_digest(values: impl Iterator<Item = f32>) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for value in values {
        for byte in value.to_bits().to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash ^= 0xff;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("fnv1a64:0x{hash:016x}")
}

fn main() {
    let replay = std::env::args().any(|arg| arg == "--replay");
    let mut args = std::env::args().skip(1).filter(|arg| arg != "--replay");
    let seed: u64 = args
        .next()
        .map(|value| value.parse().expect("seed must be a u64"))
        .unwrap_or(1337);
    let out_dir = args
        .next()
        .unwrap_or_else(|| "runs/009-ncm-baseline/synthetic/seed-1337".to_string());
    let task = args.next().unwrap_or_else(|| "synthetic".to_string());
    // Directory names the evidence; `runs/<session>/<task>/seed-<n>`.
    let session = Path::new(&out_dir)
        .components()
        .collect::<Vec<_>>()
        .windows(2)
        .find(|pair| pair[0].as_os_str() == std::ffi::OsStr::new("runs"))
        .map(|pair| pair[1].as_os_str().to_string_lossy().into_owned())
        .unwrap_or_else(|| "009-ncm-baseline".to_string());
    // Hari run dicatat di berkas bukti; konfigurasi tidak memasukkannya ke
    // hash, jadi override lewat environment tidak mengubah hasil replay.
    let date = std::env::var("NCM_RUN_DATE").unwrap_or_else(|_| "2026-12-06".to_string());

    let mut dataset = match task.as_str() {
        "synthetic" => synthetic(seed),
        "wdbc" => wdbc(),
        other => panic!("unknown task {other:?}; use synthetic or wdbc"),
    };
    let width = dataset.features[0].len();
    let n = dataset.features.len();
    let classes = dataset.classes;

    let manifest = SplitManifest::from_ratios(n, SPLIT_RATIOS, seed)
        .expect("split ratios must fit the dataset");
    manifest.validate(n).expect("manifest partitions");
    let train = manifest.indices(SplitRole::Train);
    let validation = manifest.indices(SplitRole::Validation);
    let probability_calibration = manifest.indices(SplitRole::ProbabilityCalibration);
    let conformal_calibration = manifest.indices(SplitRole::ConformalCalibration);
    let test = manifest.indices(SplitRole::Test);

    standardise(&mut dataset.features, &train, width);

    let train_features = rows_of(&dataset.features, &train);
    let train_labels = labels_of(&dataset.labels, &train);
    let validation_features = rows_of(&dataset.features, &validation);
    let validation_labels = labels_of(&dataset.labels, &validation);

    // Baseline Gate 1 (logistic pada fitur mentah) dilatih pada train yang
    // sama, hanya untuk memberi ambang risiko pada validation bagi aturan
    // exit. Angka test-nya tidak diklaim; pembanding memakai `runs/001`,
    // `runs/002`, dan sweep 10 seed yang sudah tercatat.
    let mut baseline = SoftmaxRegression::new(width, classes, seed);
    baseline
        .fit(&train_features, &train_labels)
        .expect("baseline fit");
    let baseline_validation_predictions: Vec<usize> = validation_features
        .iter()
        .map(|row| {
            let logits = baseline.logits(row);
            logits
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.partial_cmp(b.1).expect("finite"))
                .map(|(index, _)| index)
                .expect("classes are not empty")
        })
        .collect();
    let baseline_validation_accuracy =
        accuracy(&baseline_validation_predictions, &validation_labels).expect("accuracy");
    let baseline_validation_risk = 1.0 - baseline_validation_accuracy;

    let config = NcmConfig::default();
    let mut ncm = NcmPredictor::fit(&train_features, &train_labels, config).expect("ncm fit");
    let validation_exit_rate = ncm
        .select_exit(
            &validation_features,
            &validation_labels,
            baseline_validation_risk,
        )
        .expect("exit policy exists");
    let (exit_threshold, exit_margin) = ncm.exit_rule();

    // Temperatur per path, difit pada probability-calibration split.
    let path_logits = |features: &[Vec<f32>]| -> (Vec<Vec<f32>>, Vec<Vec<f32>>) {
        let coarse = features
            .iter()
            .map(|row| ncm.coarse_logits(row).expect("coarse logits"))
            .collect();
        let fine = features
            .iter()
            .map(|row| ncm.fine_logits(row).expect("fine logits"))
            .collect();
        (coarse, fine)
    };
    let calibration_features = rows_of(&dataset.features, &probability_calibration);
    let calibration_labels = labels_of(&dataset.labels, &probability_calibration);
    let (calibration_coarse, calibration_fine) = path_logits(&calibration_features);
    let coarse_temperature = fit_temperature(&calibration_coarse, &calibration_labels, CLIP)
        .expect("coarse temperature");
    let fine_temperature =
        fit_temperature(&calibration_fine, &calibration_labels, CLIP).expect("fine temperature");

    // Conformal per path, difit pada conformal-calibration split.
    let conformal_features = rows_of(&dataset.features, &conformal_calibration);
    let conformal_labels = labels_of(&dataset.labels, &conformal_calibration);
    let (conformal_coarse, conformal_fine) = path_logits(&conformal_features);
    let coarse_calibrator = ConformalCalibrator::fit(
        &calibrated(&conformal_coarse, coarse_temperature),
        &conformal_labels,
    )
    .expect("coarse conformal");
    let fine_calibrator = ConformalCalibrator::fit(
        &calibrated(&conformal_fine, fine_temperature),
        &conformal_labels,
    )
    .expect("fine conformal");

    // Evaluasi test: kedua path dihitung untuk semua sampel, lalu digabung
    // menurut aturan exit. Path yang tidak dipakai tetap dilaporkan utuh.
    let test_features = rows_of(&dataset.features, &test);
    let test_labels = labels_of(&dataset.labels, &test);
    let (test_coarse_logits, test_fine_logits) = path_logits(&test_features);
    let coarse_distributions = calibrated(&test_coarse_logits, coarse_temperature);
    let fine_distributions = calibrated(&test_fine_logits, fine_temperature);

    let mut combined = Vec::with_capacity(test_features.len());
    let mut exited_at_coarse = 0usize;
    for (index, row) in test_features.iter().enumerate() {
        let logits = ncm.coarse_logits(row).expect("coarse logits");
        if ncm.exits_at_coarse(&logits) {
            exited_at_coarse += 1;
            combined.push(coarse_distributions[index].clone());
        } else {
            combined.push(fine_distributions[index].clone());
        }
    }
    let test_exit_rate = exited_at_coarse as f32 / test_features.len() as f32;

    let coarse_report = report_path(
        &coarse_distributions,
        &test_labels,
        classes,
        &coarse_calibrator,
    );
    let fine_report = report_path(&fine_distributions, &test_labels, classes, &fine_calibrator);
    // Gabungan memakai set dari path yang benar-benar dipilih per sampel;
    // union dua kalibrator akan mencampur dua definisi skor.
    let combined_sets: Vec<Vec<usize>> = combined
        .iter()
        .enumerate()
        .map(|(index, distribution)| {
            let logits = ncm
                .coarse_logits(&test_features[index])
                .expect("coarse logits");
            if ncm.exits_at_coarse(&logits) {
                coarse_calibrator.prediction_set(distribution, NOMINAL_COVERAGE)
            } else {
                fine_calibrator.prediction_set(distribution, NOMINAL_COVERAGE)
            }
        })
        .collect();
    let combined_report = PathReport {
        suite: Suite::evaluate(&combined, &test_labels, classes),
        ece: expected_calibration_error(&combined, &test_labels, BINS).expect("ece"),
        conformal: ConformalReport::evaluate(
            &coarse_calibrator,
            &coarse_distributions,
            &test_labels,
            NOMINAL_COVERAGE,
        )
        .expect("placeholder"),
        empty_sets: combined_sets.iter().filter(|set| set.is_empty()).count(),
        singleton_sets: combined_sets.iter().filter(|set| set.len() == 1).count(),
        policy: abstain::evaluate_with_prediction_sets(
            &combined,
            &test_labels,
            ABSTAIN_THRESHOLD,
            &combined_sets,
            NOMINAL_COVERAGE,
        )
        .expect("combined policy"),
        max_prob_only: abstain::evaluate(&combined, &test_labels, ABSTAIN_THRESHOLD)
            .expect("combined max prob"),
    };
    let combined_coverage = combined_sets
        .iter()
        .zip(&test_labels)
        .filter(|(set, &label)| set.contains(&label))
        .count() as f32
        / combined_sets.len() as f32;
    let combined_set_size =
        combined_sets.iter().map(Vec::len).sum::<usize>() as f32 / combined_sets.len() as f32;
    let combined_conformal = format!(
        "{{\"nominal_coverage\": {:.2}, \"empirical_coverage\": {:.6}, \"average_set_size\": {:.6}, \"empty_sets\": {}, \"singleton_sets\": {}, \"samples\": {}, \"note\": \"set per sample comes from the calibrator of the path that produced its distribution\"}}",
        NOMINAL_COVERAGE,
        combined_coverage,
        combined_set_size,
        combined_report.empty_sets,
        combined_report.singleton_sets,
        combined.len()
    );

    // Latensi diukur dengan bentuk harness Gate 3: p50/p95 untuk batch penuh
    // dan satu baris, plus biaya per baris. Baseline Gate 1 (logistic pada
    // fitur mentah, model yang juga memilih ambang exit di atas) diukur di
    // harness yang sama supaya perbandingan biaya setara; angka ONNX
    // `runs/006` tetap dirujuk terpisah karena itu eksekutor lain.
    let coarse_call = |row: &[f32]| -> f32 {
        let logits = ncm.coarse_logits(row).expect("logits");
        let exits = ncm.exits_at_coarse(&logits);
        logits[0] + if exits { 1.0 } else { 0.0 }
    };
    let fine_call = |row: &[f32]| -> f32 { ncm.fine_logits(row).expect("logits")[0] };
    let routed_call = |row: &[f32]| -> f32 {
        let logits = ncm.coarse_logits(row).expect("logits");
        if ncm.exits_at_coarse(&logits) {
            logits[0]
        } else {
            ncm.fine_logits(row).expect("logits")[0]
        }
    };
    let baseline_call = |row: &[f32]| -> f32 { baseline.logits(row)[0] };

    let coarse_row = per_row_latency(&test_features, coarse_call);
    let fine_row = per_row_latency(&test_features, fine_call);
    let routed_row = per_row_latency(&test_features, routed_call);
    let baseline_row = per_row_latency(&test_features, baseline_call);
    let routed_batch = batch_latency(&test_features, |rows| {
        rows.iter().map(|row| routed_call(row)).sum::<f32>()
    });
    let baseline_batch = batch_latency(&test_features, |rows| {
        rows.iter().map(|row| baseline_call(row)).sum::<f32>()
    });
    let routed_single = single_row_latency(&test_features, routed_call);
    let baseline_single = single_row_latency(&test_features, baseline_call);

    let latency_json = format!(
        concat!(
            "{{\"host\": \"cloud VM, release build, this run only\", ",
            "\"method\": \"{} repetitions after one warm-up; batch = one call over the whole test split, single_row = one call per row\", ",
            "\"rows\": {}, ",
            "\"coarse\": {{\"mean_us_per_row\": {:.3}, \"p50_us_per_row\": {:.3}, \"p95_us_per_row\": {:.3}}}, ",
            "\"fine\": {{\"mean_us_per_row\": {:.3}, \"p50_us_per_row\": {:.3}, \"p95_us_per_row\": {:.3}}}, ",
            "\"routed\": {{\"mean_us_per_row\": {:.3}, \"p50_us_per_row\": {:.3}, \"p95_us_per_row\": {:.3}}}, ",
            "\"baseline_logistic\": {{\"mean_us_per_row\": {:.3}, \"p50_us_per_row\": {:.3}, \"p95_us_per_row\": {:.3}}}, ",
            "\"routed_batch_total_us\": {{\"mean\": {:.3}, \"p50\": {:.3}, \"p95\": {:.3}}}, ",
            "\"baseline_batch_total_us\": {{\"mean\": {:.3}, \"p50\": {:.3}, \"p95\": {:.3}}}, ",
            "\"routed_single_row_us\": {{\"mean\": {:.3}, \"p50\": {:.3}, \"p95\": {:.3}}}, ",
            "\"baseline_single_row_us\": {{\"mean\": {:.3}, \"p50\": {:.3}, \"p95\": {:.3}}}}}"
        ),
        LATENCY_REPEATS,
        test_features.len(),
        coarse_row.0,
        coarse_row.1,
        coarse_row.2,
        fine_row.0,
        fine_row.1,
        fine_row.2,
        routed_row.0,
        routed_row.1,
        routed_row.2,
        baseline_row.0,
        baseline_row.1,
        baseline_row.2,
        routed_batch.0,
        routed_batch.1,
        routed_batch.2,
        baseline_batch.0,
        baseline_batch.1,
        baseline_batch.2,
        routed_single.0,
        routed_single.1,
        routed_single.2,
        baseline_single.0,
        baseline_single.1,
        baseline_single.2
    );

    if replay {
        // Mode replay dua proses (pola Gate 3): satu baris digest atas kode
        // dan probabilitas test, sehingga dua proses terpisah bisa
        // dibandingkan tanpa bergantung pada latensi yang memang berubah.
        let codes_digest = {
            let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
            for row in &test_features {
                for code in ncm.codes(row).expect("codes") {
                    for byte in code.to_le_bytes() {
                        hash ^= u64::from(byte);
                        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
                    }
                }
            }
            format!("fnv1a64:0x{hash:016x}")
        };
        let probabilities = f32_digest(
            combined
                .iter()
                .flat_map(|distribution| distribution.probs().iter().copied()),
        );
        let coarse_digest = f32_digest(
            coarse_distributions
                .iter()
                .flat_map(|distribution| distribution.probs().iter().copied()),
        );
        println!(
            "task={} seed={seed} tau={exit_threshold:.2} margin={exit_margin:.2} exit={test_exit_rate:.6} params={} codes={codes_digest} probs={probabilities} coarse={coarse_digest}",
            dataset.task,
            ncm.params()
        );
        return;
    }

    let parameters = ncm.params();
    let config_hash = sha256_hex(
        format!(
            "task={} seed={seed} levels={} entries={} hidden={} kmeans_iterations={} coarse_epochs={} fine_epochs={} temp_fit=pcal conformal=0.90 bins={BINS} tau={exit_threshold:.2} margin={exit_margin:.2}",
            dataset.task,
            config.levels,
            config.entries,
            config.hidden,
            config.kmeans_iterations,
            config.coarse_epochs,
            config.fine_epochs
        )
        .as_bytes(),
    );

    let split_json = format!(
        "{{\"train\": {}, \"validation\": {}, \"probability_calibration\": {}, \"conformal_calibration\": {}, \"test\": {}}}",
        train.len(),
        validation.len(),
        probability_calibration.len(),
        conformal_calibration.len(),
        test.len()
    );

    let json = format!(
        concat!(
            "{{\n",
            "  \"session\": \"{}\",\n",
            "  \"stage\": \"ADR-0006 tahap B (NCM-2 coarse-to-fine)\",\n",
            "  \"date\": \"{}\",\n",
            "  \"task\": \"{}\",\n",
            "  \"seed\": {},\n",
            "  \"dataset\": {},\n",
            "  \"split_ratios\": [0.5, 0.15, 0.15, 0.1, 0.1],\n",
            "  \"split_counts\": {},\n",
            "  \"preprocessing\": \"z-score standardisation; mean and standard deviation computed on the train split only\",\n",
            "  \"config\": \"ncm levels={} entries={} hidden={} kmeans_iterations={} coarse_epochs={} fine_epochs={} l2={}\",\n",
            "  \"config_sha256\": \"{}\",\n",
            "  \"exit_rule\": {{\"selected_on\": \"validation\", \"criterion\": \"highest exit rate with coarse selective risk <= baseline validation risk\", \"tau\": {:.6}, \"margin\": {:.6}, \"baseline_validation_risk\": {:.6}, \"validation_exit_rate\": {:.6}, \"test_exit_rate\": {:.6}}},\n",
            "  \"parameters\": {{\"codebook\": {}, \"coarse_head\": {}, \"fine_head\": {}, \"temperatures\": 2, \"total\": {}}},\n",
            "  \"temperature\": {{\"coarse\": {:.6}, \"fine\": {:.6}, \"fit_split\": \"probability_calibration\"}},\n",
            "  \"paths\": {{\n",
            "    \"coarse\": {},\n",
            "    \"fine\": {},\n",
            "    \"combined\": {{\"metrics\": {}, \"ece\": {:.6}, \"conformal\": {}, \"abstain\": {{\"threshold\": {:.2}, \"abstention_rate\": {:.6}, \"selective_risk\": {:.6}, \"answered_accuracy\": {:.6}, \"answered\": {}, \"abstained_empty_set\": {}, \"abstained_low_confidence\": {}, \"samples\": {}, \"max_prob_only\": {{\"abstention_rate\": {:.6}, \"selective_risk\": {:.6}, \"answered_accuracy\": {:.6}, \"answered\": {}}}}}}}\n",
            "  }},\n",
            "  \"latency\": {},\n",
            "  \"limits\": [\n",
            "    \"Synthetic and WDBC only; no claim about real deployment domains.\",\n",
            "    \"One seed per file; aggregate variance lives in runs/{}/summary.json.\",\n",
            "    \"Conformal coverage assumes exchangeability of calibration and test samples.\",\n",
            "    \"Latency is measured on this host only and is not a Gate 3 replay claim.\"\n",
            "  ]\n",
            "}}\n"
        ),
        session,
        date,
        dataset.task,
        seed,
        dataset.dataset_json,
        split_json,
        config.levels,
        config.entries,
        config.hidden,
        config.kmeans_iterations,
        config.coarse_epochs,
        config.fine_epochs,
        config.l2,
        config_hash,
        exit_threshold,
        exit_margin,
        baseline_validation_risk,
        validation_exit_rate,
        test_exit_rate,
        ncm.entries_per_level().iter().sum::<usize>() * width,
        // Coarse head: input is the level-1 embedding (width), so the head
        // is width x classes + classes; recorded so the total is auditable.
        width * classes + classes,
        // Fine head: 4d x hidden + hidden + hidden x classes + classes.
        (width * (config.levels + 1)) * config.hidden
            + config.hidden
            + config.hidden * classes
            + classes,
        parameters,
        coarse_temperature,
        fine_temperature,
        path_json(&coarse_report),
        path_json(&fine_report),
        combined_report.suite.json(),
        combined_report.ece.ece,
        combined_conformal,
        ABSTAIN_THRESHOLD,
        combined_report.policy.abstention_rate,
        combined_report.policy.selective_risk,
        combined_report.policy.answered_accuracy,
        combined_report.policy.answered,
        combined_report.policy.abstained_empty_set,
        combined_report.policy.abstained_low_confidence,
        combined_report.policy.samples,
        combined_report.max_prob_only.abstention_rate,
        combined_report.max_prob_only.selective_risk,
        combined_report.max_prob_only.answered_accuracy,
        combined_report.max_prob_only.answered,
        latency_json,
        session
    );

    let out_path = format!("{out_dir}/metrics.json");
    let path = Path::new(&out_path);
    fs::create_dir_all(path.parent().expect("path has a parent")).expect("create run dir");
    fs::write(path, &json).expect("write metrics");

    println!(
        "{} seed {seed}: tau={exit_threshold:.2} m={exit_margin:.2} exit={test_exit_rate:.3} params={parameters}",
        dataset.task
    );
    println!(
        "coarse     acc={:.3} brier={:.4} nll={:.4} ece={:.4} cov={:.3}",
        coarse_report.suite.accuracy,
        coarse_report.suite.brier,
        coarse_report.suite.nll,
        coarse_report.ece.ece,
        coarse_report.conformal.coverage
    );
    println!(
        "fine       acc={:.3} brier={:.4} nll={:.4} ece={:.4} cov={:.3}",
        fine_report.suite.accuracy,
        fine_report.suite.brier,
        fine_report.suite.nll,
        fine_report.ece.ece,
        fine_report.conformal.coverage
    );
    println!(
        "combined   acc={:.3} brier={:.4} nll={:.4} ece={:.4} cov={:.3} abstain={:.3}",
        combined_report.suite.accuracy,
        combined_report.suite.brier,
        combined_report.suite.nll,
        combined_report.ece.ece,
        combined_coverage,
        combined_report.policy.abstention_rate
    );
}
