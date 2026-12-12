//! Tests for the Fase 6 CLI and its library.
//!
//! The committed bundle `runs/002-wdbc-baseline/` is used as-is: no fixture
//! is generated here, so a test failure means the CLI or the bundle changed,
//! not that a temporary file drifted.

use jeumpa_onnx::{parse_json, Json};
use jeumpa_serve::Bundle;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repository root")
}

fn bundle_path() -> PathBuf {
    repo_root().join("runs/002-wdbc-baseline")
}

fn read_json(path: &Path) -> Json {
    let text = std::fs::read_to_string(path).expect("read json");
    parse_json(&text).expect("parse json")
}

/// Features of the first WDBC row, labels excluded.
fn first_wdbc_row() -> Vec<f32> {
    let text = std::fs::read_to_string(repo_root().join("data/wdbc/wdbc.csv")).expect("read csv");
    let line = text.lines().nth(1).expect("first data row");
    line.split(',')
        .skip(1)
        .map(|field| field.parse::<f32>().expect("numeric feature"))
        .collect()
}

fn as_numbers(value: &Json) -> Vec<f64> {
    value
        .as_array()
        .expect("array")
        .iter()
        .map(|entry| entry.as_f64().expect("number"))
        .collect()
}

#[test]
fn loads_the_committed_bundle() {
    let bundle = Bundle::load(bundle_path()).expect("bundle loads");
    assert_eq!(bundle.name(), "logistic_regression");
    assert_eq!(bundle.kind(), "softmax_regression");
    assert_eq!(bundle.session(), "002-wdbc-baseline");
    assert_eq!(bundle.features(), 30);
    assert_eq!(bundle.classes(), ["benign", "malignant"]);
    assert!((bundle.temperature() - 0.3993583).abs() < 1e-6);
}

#[test]
fn prediction_is_a_distribution_over_the_declared_classes() {
    let bundle = Bundle::load(bundle_path()).expect("bundle loads");
    let prediction = bundle.predict(&first_wdbc_row()).expect("predict");
    assert_eq!(prediction.probabilities.len(), 2);
    let total: f32 = prediction.probabilities.iter().sum();
    assert!((total - 1.0).abs() < 1e-5, "probabilities sum to {total}");
    assert!(prediction.probabilities.iter().all(|value| *value >= 0.0));
    assert!(prediction.label(bundle.classes()).is_some());
}

#[test]
fn preprocessing_matches_the_python_reference() {
    // The parity fixture stores standardised rows, so a row is turned back
    // into raw features with the bundle's own mean/std. The CLI must then
    // recover the probabilities onnxruntime recorded for that row.
    let bundle = Bundle::load(bundle_path()).expect("bundle loads");
    let (mean, std) = bundle.preprocessing();
    let fixture = read_json(&repo_root().join("runs/003-onnx-parity/fixture.json"));
    let reference = read_json(&repo_root().join("runs/002-wdbc-baseline/python_reference.json"));

    let rows = fixture.get("rows").and_then(Json::as_array).expect("rows");
    let expected = reference
        .get("probabilities")
        .and_then(Json::as_array)
        .expect("probabilities");
    assert_eq!(rows.len(), expected.len());

    // Row 2 is the least saturated row in the fixture (0.736 / 0.264), so a
    // preprocessing mistake shows up instead of being hidden by 1.0.
    let index = 2usize;
    let stored = as_numbers(rows[index].get("features").expect("features"));
    let raw: Vec<f32> = stored
        .iter()
        .enumerate()
        .map(|(column, value)| (*value as f32) * std[column] + mean[column])
        .collect();
    let prediction = bundle.predict(&raw).expect("predict");
    let expected = as_numbers(&expected[index]);
    for (column, want) in expected.iter().enumerate() {
        let got = prediction.probabilities[column];
        assert!(
            (got - *want as f32).abs() < 2e-4,
            "class {column}: got {got}, python reference {want}"
        );
    }
}

#[test]
fn rejects_a_row_with_the_wrong_width() {
    let bundle = Bundle::load(bundle_path()).expect("bundle loads");
    let error = bundle.predict(&[1.0, 2.0, 3.0]).expect_err("wrong width");
    assert!(error.to_string().contains("expected 30 features, got 3"));
}

#[test]
fn rejects_non_finite_features() {
    let bundle = Bundle::load(bundle_path()).expect("bundle loads");
    let mut row = first_wdbc_row();
    row[4] = f32::NAN;
    let error = bundle.predict(&row).expect_err("nan");
    assert!(error.to_string().contains("feature 4"));
}

#[test]
fn rejects_a_bundle_with_a_foreign_format() {
    let directory = std::env::temp_dir().join("jeumpa-serve-foreign-bundle");
    std::fs::create_dir_all(&directory).expect("temp dir");
    let path = directory.join("model.json");
    std::fs::write(
        &path,
        "{\"format\":\"something-else\",\"format_version\":1}",
    )
    .expect("write temp bundle");
    let error = match Bundle::load(&path) {
        Ok(_) => panic!("a bundle with a foreign format must not load"),
        Err(error) => error,
    };
    assert!(error.to_string().contains("unsupported format"));
    std::fs::remove_file(&path).ok();
}

#[test]
fn cli_prints_one_json_line_for_one_input_line() {
    let row = first_wdbc_row();
    let features: Vec<String> = row.iter().map(|value| value.to_string()).collect();
    let input = format!("{{\"features\":[{}]}}", features.join(","));
    let output = Command::new(env!("CARGO_BIN_EXE_jeumpa-serve"))
        .args(["predict", "--bundle"])
        .arg(bundle_path())
        .args(["--json", &input])
        .output()
        .expect("run cli");
    assert!(
        output.status.success(),
        "cli failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).expect("utf-8 stdout");
    assert_eq!(stdout.lines().count(), 1, "one line of output expected");
    let json = parse_json(stdout.trim()).expect("valid JSON output");
    let probabilities = as_numbers(json.get("probabilities").expect("probabilities"));
    assert_eq!(probabilities.len(), 2);
    let total: f64 = probabilities.iter().sum();
    assert!((total - 1.0).abs() < 1e-5);
    let prediction = json
        .get("prediction")
        .and_then(Json::as_str)
        .expect("prediction");
    assert!(prediction == "benign" || prediction == "malignant");
    let mut best = 0usize;
    for (index, value) in probabilities.iter().enumerate() {
        if *value > probabilities[best] {
            best = index;
        }
    }
    assert_eq!(
        json.get("prediction_index").and_then(Json::as_f64),
        Some(best as f64)
    );
}

#[test]
fn cli_reads_a_line_from_standard_input() {
    use std::io::Write;
    use std::process::Stdio;

    let row = first_wdbc_row();
    let features: Vec<String> = row.iter().map(|value| value.to_string()).collect();
    let input = format!("{{\"features\":[{}]}}\n", features.join(","));
    let mut child = Command::new(env!("CARGO_BIN_EXE_jeumpa-serve"))
        .args(["predict", "--bundle"])
        .arg(bundle_path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn cli");
    child
        .stdin
        .as_mut()
        .expect("stdin")
        .write_all(input.as_bytes())
        .expect("write stdin");
    let output = child.wait_with_output().expect("wait");
    assert!(
        output.status.success(),
        "cli failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json = parse_json(String::from_utf8(output.stdout).expect("utf-8").trim())
        .expect("valid JSON output");
    assert!(json.get("probabilities").is_some());
}

#[test]
fn cli_rejects_bad_input_with_exit_code_two() {
    let output = Command::new(env!("CARGO_BIN_EXE_jeumpa-serve"))
        .args(["predict", "--bundle"])
        .arg(bundle_path())
        .args(["--json", "{\"features\":[1,2,3]}"])
        .output()
        .expect("run cli");
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("expected 30 features, got 3"), "{stderr}");
}

#[test]
fn cli_serves_predictions_over_http() {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::time::Duration;

    // Take a free port from the kernel, then let the CLI bind it.
    let address = TcpListener::bind("127.0.0.1:0")
        .expect("probe port")
        .local_addr()
        .expect("probe address");
    let mut child = Command::new(env!("CARGO_BIN_EXE_jeumpa-serve"))
        .args(["serve", "--bundle"])
        .arg(bundle_path())
        .args(["--addr", &address.to_string()])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("spawn serve");

    let row: Vec<String> = first_wdbc_row().iter().map(|v| v.to_string()).collect();
    let body = format!("{{\"features\":[{}]}}", row.join(","));
    let request = format!(
        "POST /predict HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );

    let mut response = String::new();
    for _ in 0..50 {
        if let Ok(mut stream) = TcpStream::connect(address) {
            stream
                .set_read_timeout(Some(Duration::from_secs(10)))
                .expect("timeout");
            stream.write_all(request.as_bytes()).expect("write");
            stream.read_to_string(&mut response).expect("read");
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = child.kill();
    let _ = child.wait();

    assert!(!response.is_empty(), "server never answered");
    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    assert!(
        response.contains("\"prediction\":\"malignant\""),
        "{response}"
    );
}

#[test]
fn cli_help_mentions_the_predict_command() {
    let output = Command::new(env!("CARGO_BIN_EXE_jeumpa-serve"))
        .arg("--help")
        .output()
        .expect("run cli");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("predict"));
    assert!(stdout.contains("serve"));
    assert!(stdout.contains("--bundle"));
    assert!(stdout.contains("--addr"));
}
