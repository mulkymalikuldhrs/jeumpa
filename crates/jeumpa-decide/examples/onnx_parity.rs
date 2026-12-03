//! Phase 3 parity: Python ONNX Runtime vs the Rust `jeumpa-onnx` executor.
//!
//! Two modes, run in this order by `scripts/parity.sh`:
//!
//! 1. `write-fixture` rebuilds the recorded WDBC split, writes
//!    `runs/003-onnx-parity/fixture.json` with the held-out rows and labels.
//! 2. `check` loads the exported `model.onnx`, executes it with
//!    `jeumpa-onnx`, and compares every probability against the reference
//!    ONNX Runtime wrote in `python_reference.json`.
//!
//! Writes `runs/003-onnx-parity/parity.json` and `metrics.json`. The
//! tolerance is the one ADR-0002 sets for Gate 3: 1e-5.

use jeumpa_core::hash::sha256_hex;
use jeumpa_decide::{SplitManifest, SplitRole};
use jeumpa_onnx::{parse_json, Json, OnnxModel};
use std::fs;
use std::path::Path;
use std::process::ExitCode;

const SEED: u64 = 1337;
const FEATURES: usize = 30;
const DATA_PATH: &str = "data/wdbc/wdbc.csv";
const CSV_SHA256: &str = "d2b217a64772ce7bedbcc2cc39bbbc5d3ffe728e637cb25971cd945f208f3d1c";
const BUNDLE_JSON: &str = "runs/002-wdbc-baseline/model.json";
const BUNDLE_ONNX: &str = "runs/002-wdbc-baseline/model.onnx";
const FIXTURE: &str = "runs/003-onnx-parity/fixture.json";
const REFERENCE: &str = "runs/003-onnx-parity/python_reference.json";
const TOLERANCE: f64 = 1e-5;
const OPSET: i64 = 17;

struct Sample {
    features: Vec<f32>,
    label: usize,
}

fn main() -> ExitCode {
    let mode = std::env::args().nth(1).unwrap_or_default();
    let result = match mode.as_str() {
        "write-fixture" => write_fixture(),
        "check" => check(),
        other => {
            eprintln!("usage: onnx_parity <write-fixture|check> (got {other:?})");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("parity: {error}");
            ExitCode::FAILURE
        }
    }
}

fn load_csv(bytes: &[u8]) -> Result<Vec<Sample>, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "CSV is not UTF-8".to_string())?;
    let mut lines = text.lines();
    let header = lines.next().ok_or("CSV is empty")?;
    let columns = header.split(',').count();
    if columns != FEATURES + 1 {
        return Err(format!(
            "expected a label plus {FEATURES} features, found {columns} columns"
        ));
    }
    let mut samples = Vec::new();
    for (index, line) in lines.enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let mut fields = line.split(',');
        let label = match fields.next() {
            Some("M") => 1usize,
            Some("B") => 0usize,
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

/// Train-split mean and population standard deviation, matching
/// `wdbc_baseline.rs`. Recomputed rather than read from the bundle so the
/// fixture cannot inherit a bundle bug.
fn train_statistics(samples: &[Sample], train: &[usize]) -> (Vec<f64>, Vec<f64>) {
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
        for (column, slot) in variance.iter_mut().enumerate() {
            let diff = f64::from(samples[index].features[column]) - mean[column];
            *slot += diff * diff;
        }
    }
    for slot in &mut variance {
        *slot /= train.len() as f64;
    }
    let scale = variance
        .iter()
        .map(|value| value.sqrt().max(1e-6))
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

fn write(path: &str, contents: &str) -> Result<(), String> {
    fs::create_dir_all(Path::new(path).parent().ok_or("path has no parent")?)
        .map_err(|error| format!("create {path}: {error}"))?;
    fs::write(path, contents).map_err(|error| format!("write {path}: {error}"))
}

fn write_fixture() -> Result<(), String> {
    let bytes = fs::read(DATA_PATH).map_err(|error| format!("read {DATA_PATH}: {error}"))?;
    let digest = sha256_hex(&bytes);
    if digest != CSV_SHA256 {
        return Err(format!(
            "{DATA_PATH} sha256 {digest} does not match the recorded hash"
        ));
    }
    let mut samples = load_csv(&bytes)?;
    if samples.len() != 569 {
        return Err(format!("expected 569 samples, found {}", samples.len()));
    }

    let manifest = SplitManifest::from_ratios(samples.len(), [0.5, 0.15, 0.15, 0.1, 0.1], SEED)
        .map_err(|error| format!("split: {error:?}"))?;
    manifest
        .validate(samples.len())
        .map_err(|error| format!("split: {error:?}"))?;
    let train = manifest.indices(SplitRole::Train);
    let test = manifest.indices(SplitRole::Test);
    if test.len() != 57 {
        return Err(format!("expected 57 test rows, found {}", test.len()));
    }

    let (mean, scale) = train_statistics(&samples, &train);
    for sample in samples.iter_mut() {
        for (column, value) in sample.features.iter_mut().enumerate() {
            *value = ((f64::from(*value) - mean[column]) / scale[column]) as f32;
        }
    }

    let rows: Vec<String> = test
        .iter()
        .map(|&index| {
            format!(
                "    {{\"label\": {}, \"features\": [{}]}}",
                samples[index].label,
                f32_list(&samples[index].features)
            )
        })
        .collect();
    let fixture = format!(
        concat!(
            "{{\n",
            "  \"format\": \"jeumpa-parity-fixture\",\n",
            "  \"format_version\": 1,\n",
            "  \"task\": \"wdbc-binary-classification\",\n",
            "  \"dataset\": {{\"csv\": \"{}\", \"csv_sha256\": \"{}\", \"split\": \"test\", \"split_seed\": {}, \"split_ratios\": [0.5, 0.15, 0.15, 0.1, 0.1]}},\n",
            "  \"features\": {},\n",
            "  \"classes\": [\"benign\", \"malignant\"],\n",
            "  \"samples\": {},\n",
            "  \"rows\": [\n{}\n  ]\n",
            "}}\n"
        ),
        DATA_PATH,
        CSV_SHA256,
        SEED,
        FEATURES,
        rows.len(),
        rows.join(",\n")
    );
    write(FIXTURE, &fixture)?;
    println!(
        "wrote {FIXTURE}: {} rows, {} features, sha256 {}",
        test.len(),
        FEATURES,
        sha256_hex(fixture.as_bytes())
    );
    Ok(())
}

fn required<'a>(json: &'a Json, key: &str) -> Result<&'a Json, String> {
    json.get(key)
        .ok_or_else(|| format!("missing required key {key:?}"))
}

fn required_str<'a>(json: &'a Json, key: &str) -> Result<&'a str, String> {
    required(json, key)?
        .as_str()
        .ok_or_else(|| format!("{key:?} must be a string"))
}

fn required_array<'a>(json: &'a Json, key: &str) -> Result<&'a [Json], String> {
    required(json, key)?
        .as_array()
        .ok_or_else(|| format!("{key:?} must be an array"))
}

fn check() -> Result<(), String> {
    let fixture_bytes = fs::read(FIXTURE)
        .map_err(|error| format!("read {FIXTURE}: {error} (run write-fixture)"))?;
    let fixture_hash = sha256_hex(&fixture_bytes);
    let fixture = parse_json(
        std::str::from_utf8(&fixture_bytes).map_err(|_| "fixture is not UTF-8".to_string())?,
    )
    .map_err(|error| format!("fixture JSON: {error}"))?;
    if required_str(&fixture, "format")? != "jeumpa-parity-fixture" {
        return Err("fixture format is not jeumpa-parity-fixture".to_string());
    }

    let reference_bytes = fs::read(REFERENCE)
        .map_err(|error| format!("read {REFERENCE}: {error} (run train/export_onnx.py)"))?;
    let reference = parse_json(
        std::str::from_utf8(&reference_bytes).map_err(|_| "reference is not UTF-8".to_string())?,
    )
    .map_err(|error| format!("reference JSON: {error}"))?;
    if required_str(&reference, "fixture_sha256")? != fixture_hash {
        return Err("python reference was produced from a different fixture".to_string());
    }

    let onnx_bytes =
        fs::read(BUNDLE_ONNX).map_err(|error| format!("read {BUNDLE_ONNX}: {error}"))?;
    let onnx_hash = sha256_hex(&onnx_bytes);
    if required_str(&reference, "model_onnx_sha256")? != onnx_hash {
        return Err(format!(
            "python reference describes a different model.onnx (expected {onnx_hash})"
        ));
    }

    let bundle_bytes =
        fs::read(BUNDLE_JSON).map_err(|error| format!("read {BUNDLE_JSON}: {error}"))?;
    let bundle = parse_json(
        std::str::from_utf8(&bundle_bytes).map_err(|_| "bundle is not UTF-8".to_string())?,
    )
    .map_err(|error| format!("bundle JSON: {error}"))?;
    let bundle_hash = sha256_hex(&bundle_bytes);
    if required_str(&reference, "model_json_sha256")? != bundle_hash {
        return Err(format!(
            "model bundle changed after export (expected {bundle_hash})"
        ));
    }
    let learned_params = required(&bundle, "model")?
        .get("params")
        .and_then(Json::as_f64)
        .ok_or("bundle model.params is missing")? as usize;

    let model = OnnxModel::from_bytes(&onnx_bytes).map_err(|error| error.to_string())?;
    if model.opset() != OPSET {
        return Err(format!("expected opset {OPSET}, found {}", model.opset()));
    }
    let declared_ops: Vec<String> = required(&reference, "onnx")?
        .get("nodes")
        .and_then(Json::as_array)
        .ok_or("reference onnx.nodes is missing")?
        .iter()
        .map(|node| node.as_str().unwrap_or_default().to_string())
        .collect();
    let actual_ops: Vec<String> = model.ops().iter().map(|op| op.to_string()).collect();
    if declared_ops != actual_ops {
        return Err(format!(
            "declared ops {declared_ops:?} do not match graph ops {actual_ops:?}"
        ));
    }

    let weights = model
        .initializer("weights")
        .ok_or("graph has no 'weights' initializer")?;
    let bias = model
        .initializer("bias")
        .ok_or("graph has no 'bias' initializer")?;
    if weights.dims != vec![FEATURES, 2] {
        return Err(format!(
            "weights dims {:?} are not [{FEATURES}, 2]",
            weights.dims
        ));
    }
    if bias.dims != vec![2] {
        return Err(format!("bias dims {:?} are not [2]", bias.dims));
    }
    if weights.element_count() + bias.element_count() != learned_params {
        return Err(format!(
            "graph holds {} learned elements, bundle declares {learned_params}",
            weights.element_count() + bias.element_count()
        ));
    }

    let rows = required_array(&fixture, "rows")?;
    let mut inputs = Vec::with_capacity(rows.len());
    let mut labels = Vec::with_capacity(rows.len());
    for (index, row) in rows.iter().enumerate() {
        let features = required_array(row, "features")?;
        if features.len() != FEATURES {
            return Err(format!(
                "fixture row {index} has {} features",
                features.len()
            ));
        }
        let mut values = Vec::with_capacity(FEATURES);
        for value in features {
            values.push(value.as_f64().ok_or("feature is not a number")? as f32);
        }
        inputs.push(values);
        labels.push(
            required(row, "label")?
                .as_f64()
                .ok_or("label is not a number")? as usize,
        );
    }

    let expected_rows = required_array(&reference, "probabilities")?;
    if expected_rows.len() != inputs.len() {
        return Err(format!(
            "reference has {} rows, fixture has {}",
            expected_rows.len(),
            inputs.len()
        ));
    }

    let outputs = model.run(&inputs).map_err(|error| error.to_string())?;
    let outputs_again = model.run(&inputs).map_err(|error| error.to_string())?;
    let deterministic = outputs == outputs_again;

    let mut max_diff = 0.0f64;
    let mut total_diff = 0.0f64;
    let mut values_compared = 0usize;
    let mut argmax_matches = 0usize;
    let mut correct = 0usize;
    for ((output, expected), &label) in outputs.iter().zip(expected_rows).zip(labels.iter()) {
        let expected_row = expected
            .as_array()
            .ok_or("reference probability row is not an array")?;
        if output.len() != expected_row.len() {
            return Err("reference row has a different class count".to_string());
        }
        let mut best_rust = 0usize;
        let mut best_python = 0usize;
        for (class, (rust, python)) in output.iter().zip(expected_row).enumerate() {
            let python = python.as_f64().ok_or("reference value is not a number")?;
            let diff = (f64::from(*rust) - python).abs();
            max_diff = max_diff.max(diff);
            total_diff += diff;
            values_compared += 1;
            if *rust > output[best_rust] {
                best_rust = class;
            }
            if python
                > expected_row[best_python]
                    .as_f64()
                    .unwrap_or(f64::NEG_INFINITY)
            {
                best_python = class;
            }
        }
        if best_rust == best_python {
            argmax_matches += 1;
        }
        if best_rust == label {
            correct += 1;
        }
    }
    let mean_diff = if values_compared == 0 {
        0.0
    } else {
        total_diff / values_compared as f64
    };
    let accuracy = correct as f64 / inputs.len() as f64;
    let argmax_rate = argmax_matches as f64 / inputs.len() as f64;
    let passed = max_diff <= TOLERANCE && argmax_matches == inputs.len() && deterministic;

    let runtime = required(&reference, "onnx")?
        .get("runtime")
        .and_then(Json::as_str)
        .unwrap_or("onnxruntime (version not recorded)");

    let parity = format!(
        concat!(
            "{{\n",
            "  \"check\": \"onnxruntime-python-vs-jeumpa-onnx-rust\",\n",
            "  \"date\": \"2026-12-03\",\n",
            "  \"passed\": {},\n",
            "  \"tolerance\": {},\n",
            "  \"samples\": {},\n",
            "  \"probability_values\": {},\n",
            "  \"max_abs_diff\": {:.9},\n",
            "  \"mean_abs_diff\": {:.9},\n",
            "  \"argmax_agreement\": {},\n",
            "  \"argmax_agreement_rate\": {:.6},\n",
            "  \"test_accuracy_from_onnx\": {:.6},\n",
            "  \"deterministic_rerun\": {},\n",
            "  \"model\": {{\"bundle\": \"{}\", \"bundle_sha256\": \"{}\", \"onnx\": \"{}\", \"onnx_sha256\": \"{}\", \"opset\": {}, \"nodes\": [{}], \"learned_params\": {}, \"initializer_elements\": {}, \"below_parameter_ceiling\": {}}},\n",
            "  \"fixture\": {{\"path\": \"{}\", \"sha256\": \"{}\", \"samples\": {}, \"features\": {}}},\n",
            "  \"runtime\": {{\"python\": \"{}\", \"rust\": \"jeumpa-onnx restricted interpreter\"}},\n",
            "  \"not_measured\": [\"latency\", \"peak ram\", \"replay across a process restart\", \"offline network isolation\"]\n",
            "}}\n"
        ),
        passed,
        TOLERANCE,
        inputs.len(),
        values_compared,
        max_diff,
        mean_diff,
        argmax_matches,
        argmax_rate,
        accuracy,
        deterministic,
        BUNDLE_JSON,
        bundle_hash,
        BUNDLE_ONNX,
        onnx_hash,
        model.opset(),
        actual_ops
            .iter()
            .map(|op| format!("\"{op}\""))
            .collect::<Vec<_>>()
            .join(", "),
        learned_params,
        model.parameter_count(),
        model.parameter_count() <= jeumpa_core::MAX_NEURAL_PARAMS,
        FIXTURE,
        fixture_hash,
        inputs.len(),
        FEATURES,
        runtime
    );
    write("runs/003-onnx-parity/parity.json", &parity)?;

    let metrics = format!(
        concat!(
            "{{\n",
            "  \"session\": \"003-onnx-parity\",\n",
            "  \"date\": \"2026-12-03\",\n",
            "  \"phase\": 3,\n",
            "  \"task\": \"model-artifact-contract-onnx-export-python-rust-parity\",\n",
            "  \"status\": \"partial\",\n",
            "  \"gate3\": {{\"artifact_contract\": \"passed\", \"onnx_export\": \"passed\", \"onnx_load_in_rust\": \"passed\", \"python_rust_parity\": \"{}\", \"replay_same_runtime\": \"{}\", \"replay_across_process\": \"not_measured\", \"latency\": \"not_measured\", \"peak_ram\": \"not_measured\", \"offline_isolation\": \"not_measured\"}},\n",
            "  \"parity\": {{\"passed\": {}, \"tolerance\": {}, \"samples\": {}, \"probability_values\": {}, \"max_abs_diff\": {:.9}, \"mean_abs_diff\": {:.9}, \"argmax_agreement\": {}, \"test_accuracy_from_onnx\": {:.6}}},\n",
            "  \"model\": {{\"bundle\": \"{}\", \"bundle_sha256\": \"{}\", \"onnx\": \"{}\", \"onnx_sha256\": \"{}\", \"opset\": {}, \"nodes\": [{}], \"learned_params\": {}, \"below_parameter_ceiling\": {}}},\n",
            "  \"fixture\": {{\"path\": \"{}\", \"sha256\": \"{}\"}},\n",
            "  \"limits\": [\n",
            "    \"One model family (softmax regression) on one public dataset; the MLP is not exported.\",\n",
            "    \"The Rust side is a restricted interpreter for MatMul/Add/Div/Softmax, not a general ONNX runtime.\",\n",
            "    \"Latency, peak RAM, cross-process replay, and network isolation are not measured yet.\"\n",
            "  ]\n",
            "}}\n"
        ),
        if passed { "passed" } else { "failed" },
        if deterministic { "passed" } else { "failed" },
        passed,
        TOLERANCE,
        inputs.len(),
        values_compared,
        max_diff,
        mean_diff,
        argmax_matches,
        accuracy,
        BUNDLE_JSON,
        bundle_hash,
        BUNDLE_ONNX,
        onnx_hash,
        model.opset(),
        actual_ops
            .iter()
            .map(|op| format!("\"{op}\""))
            .collect::<Vec<_>>()
            .join(", "),
        learned_params,
        model.parameter_count() <= jeumpa_core::MAX_NEURAL_PARAMS,
        FIXTURE,
        fixture_hash
    );
    write("runs/003-onnx-parity/metrics.json", &metrics)?;

    println!(
        "parity    {} rows, {} values, max_abs_diff {max_diff:.3e}, argmax {}/{}",
        inputs.len(),
        values_compared,
        argmax_matches,
        inputs.len()
    );
    println!(
        "onnx      opset {} ops {:?}, {} learned params",
        model.opset(),
        actual_ops,
        learned_params
    );
    println!("python    {runtime}; rust jeumpa-onnx");
    println!("result    {}", if passed { "PASSED" } else { "FAILED" });
    println!("wrote runs/003-onnx-parity/parity.json and metrics.json");
    if passed {
        Ok(())
    } else {
        Err(format!(
            "parity failed: max_abs_diff {max_diff:.3e} > {TOLERANCE:.0e}"
        ))
    }
}
