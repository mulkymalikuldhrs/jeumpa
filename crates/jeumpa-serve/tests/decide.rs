//! Tes CLI `jeumpa-serve decide`: keluaran harus memenuhi
//! `schemas/decision.schema.json`.
//!
//! Bundle yang dipakai adalah `runs/002-wdbc-baseline/` yang di-commit, jadi
//! tes tidak membuat berkas sementara. Skema dibaca dari repo, bukan dari
//! salinan, sehingga perubahan kontrak langsung tertangkap.

use jeumpa_decide::schema::{validate, validate_decision_json};
use jeumpa_onnx::{parse_json, Json};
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

fn schema_text() -> String {
    std::fs::read_to_string(repo_root().join("schemas/decision.schema.json")).expect("read schema")
}

/// Baris fitur WDBC pertama, tanpa label.
fn feature_line() -> String {
    let text = std::fs::read_to_string(repo_root().join("data/wdbc/wdbc.csv")).expect("read csv");
    let values: Vec<String> = text
        .lines()
        .nth(1)
        .expect("first data row")
        .split(',')
        .skip(1)
        .map(str::to_string)
        .collect();
    format!("{{\"features\": [{}]}}", values.join(","))
}

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_jeumpa-serve"))
        .args(args)
        .output()
        .expect("run jeumpa-serve")
}

fn bundle_arg() -> String {
    bundle_path().to_str().expect("utf-8 path").to_string()
}

/// Raw features of one parity fixture row: the bundle's own mean/std rebuild
/// them from the standardised values the fixture stores.
fn fixture_row(index: usize) -> String {
    let bundle = jeumpa_serve::Bundle::load(bundle_path()).expect("bundle loads");
    let (mean, std) = bundle.preprocessing();
    let text = std::fs::read_to_string(repo_root().join("runs/003-onnx-parity/fixture.json"))
        .expect("read fixture");
    let fixture = parse_json(&text).expect("fixture json");
    let rows = fixture.get("rows").and_then(Json::as_array).expect("rows");
    let stored = rows[index]
        .get("features")
        .and_then(Json::as_array)
        .expect("features");
    let values: Vec<String> = stored
        .iter()
        .enumerate()
        .map(|(column, value)| {
            let raw = value.as_f64().unwrap() as f32 * std[column] + mean[column];
            raw.to_string()
        })
        .collect();
    format!("{{\"features\": [{}]}}", values.join(","))
}

fn decide(args: &[&str]) -> String {
    let bundle = bundle_arg();
    let mut full = vec!["decide", "--bundle", bundle.as_str()];
    full.extend_from_slice(args);
    let output = run(&full);
    assert!(
        output.status.success(),
        "decide failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).expect("utf-8 stdout");
    assert_eq!(
        stdout.lines().count(),
        1,
        "one decision per input line: {stdout}"
    );
    stdout.trim().to_string()
}

fn field<'a>(json: &'a Json, block: &str, key: &str) -> &'a Json {
    json.get(block)
        .and_then(|value| value.get(key))
        .unwrap_or_else(|| panic!("{block}.{key} is missing in {json:?}"))
}

#[test]
fn answered_decision_matches_the_schema() {
    let line = feature_line();
    let stdout = decide(&["--json", &line]);
    let json = parse_json(&stdout).expect("JSON object");
    validate_decision_json(&stdout).expect("schema");
    validate(&stdout, &schema_text()).expect("schema file on disk");

    assert_eq!(
        field(&json, "prediction", "type").as_str(),
        Some("binary"),
        "the bundle has two classes"
    );
    assert_eq!(
        field(&json, "decision", "choice").as_str(),
        Some("malignant"),
        "the parity fixture row is malignant"
    );
    assert_eq!(
        field(&json, "decision", "reason_code").as_str(),
        Some("policy_satisfied")
    );
    assert_eq!(
        field(&json, "uncertainty", "abstain").as_bool(),
        Some(false)
    );
    assert_eq!(
        field(&json, "uncertainty", "unbound").as_bool(),
        Some(false)
    );
    assert_eq!(
        field(&json, "uncertainty", "calibrated").as_bool(),
        Some(false),
        "no conformal calibrator is fitted for this bundle"
    );
    assert_eq!(field(&json, "uncertainty", "nominal_coverage"), &Json::Null);
    let probabilities = field(&json, "prediction", "probabilities")
        .as_array()
        .expect("probabilities array");
    let total: f64 = probabilities.iter().map(|v| v.as_f64().unwrap()).sum();
    assert!((total - 1.0).abs() < 1e-5, "probabilities sum to {total}");
}

#[test]
fn predict_with_decision_passes_the_schema() {
    // The compact `predict` shape is a different contract; this flag makes
    // `predict` emit the decision object, so one command covers both.
    let bundle = bundle_arg();
    let line = feature_line();
    let output = run(&[
        "predict",
        "--bundle",
        bundle.as_str(),
        "--json",
        line.as_str(),
        "--decision",
    ]);
    assert!(
        output.status.success(),
        "predict --decision failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).expect("utf-8 stdout");
    let stdout = stdout.trim();
    validate_decision_json(stdout).expect("schema");
    validate(stdout, &schema_text()).expect("schema file on disk");
    let json = parse_json(stdout).expect("JSON object");
    assert_eq!(
        field(&json, "decision", "choice").as_str(),
        Some("malignant")
    );
    // Same numbers as `decide`: only `metadata.ms` may differ.
    let strip = |text: &str| {
        let start = text.find("\"ms\":").expect("ms field");
        let end = text[start..].find('}').expect("closing brace") + start;
        format!("{}{}", &text[..start], &text[end..])
    };
    assert_eq!(strip(stdout), strip(&decide(&["--json", &line])));
}

#[test]
fn the_compact_predict_shape_is_not_the_decision_contract() {
    // Why the flag exists: the short shape fails the schema on purpose.
    let bundle = bundle_arg();
    let line = feature_line();
    let output = run(&[
        "predict",
        "--bundle",
        bundle.as_str(),
        "--json",
        line.as_str(),
    ]);
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("utf-8 stdout");
    let json = parse_json(stdout.trim()).expect("JSON object");
    assert_eq!(
        json.get("prediction").and_then(Json::as_str),
        Some("malignant")
    );
    assert!(
        validate_decision_json(stdout.trim()).is_err(),
        "the compact shape must not silently pass the decision schema"
    );
    // Policy flags belong to the decision shape and are rejected here.
    let wrong_flag = run(&[
        "predict",
        "--bundle",
        bundle.as_str(),
        "--json",
        line.as_str(),
        "--threshold",
        "0.9",
    ]);
    assert_eq!(wrong_flag.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&wrong_flag.stderr).contains("apply only with --decision"));
}

#[test]
fn metadata_names_the_artefact_and_a_measured_latency() {
    let line = feature_line();
    let stdout = decide(&["--json", &line]);
    let json = parse_json(&stdout).expect("JSON object");
    let model = field(&json, "metadata", "model").as_str().expect("model");
    assert!(
        model.contains("002-wdbc-baseline"),
        "model should name the session: {model}"
    );
    let hash = field(&json, "metadata", "config_hash")
        .as_str()
        .expect("config_hash");
    assert_eq!(hash.len(), 64, "SHA-256 hex is 64 characters");
    assert!(hash.chars().all(|c| c.is_ascii_hexdigit()));
    assert_eq!(
        field(&json, "metadata", "schema_version").as_str(),
        Some("1")
    );
    let ms = field(&json, "metadata", "ms").as_f64().expect("ms");
    assert!(ms >= 0.0 && ms.fract() == 0.0, "ms is an integer");
    assert!(
        !stdout.contains("levels_used"),
        "a single-pass model has no levels"
    );
}

#[test]
fn a_threshold_above_the_top_probability_abstains() {
    // Fixture row 2 has a top probability of 0.736, so 0.90 abstains.
    let line = fixture_row(2);
    let stdout = decide(&["--json", &line, "--threshold", "0.9"]);
    let json = parse_json(&stdout).expect("JSON object");
    validate_decision_json(&stdout).expect("schema");
    assert_eq!(field(&json, "uncertainty", "abstain").as_bool(), Some(true));
    assert_eq!(field(&json, "decision", "choice"), &Json::Null);
    assert_eq!(
        field(&json, "decision", "reason_code").as_str(),
        Some("low_confidence")
    );
    // The distribution is still reported, so the abstention is inspectable.
    assert!(field(&json, "prediction", "selected").as_str().is_some());
}

#[test]
fn no_abstain_answers_and_says_why() {
    let line = fixture_row(2);
    let stdout = decide(&["--json", &line, "--threshold", "0.9", "--no-abstain"]);
    let json = parse_json(&stdout).expect("JSON object");
    validate_decision_json(&stdout).expect("schema");
    assert_eq!(
        field(&json, "uncertainty", "abstain").as_bool(),
        Some(false)
    );
    assert_eq!(
        field(&json, "decision", "reason_code").as_str(),
        Some("abstain_disabled")
    );
    assert!(field(&json, "decision", "choice").as_str().is_some());
}

#[test]
fn the_same_line_gives_the_same_bytes() {
    let line = feature_line();
    let first = decide(&["--json", &line, "--threshold", "0.0"]);
    let second = decide(&["--json", &line, "--threshold", "0.0"]);
    // `metadata.ms` is measured, so compare everything else.
    let strip = |text: &str| {
        let start = text.find("\"ms\":").expect("ms field");
        let end = text[start..].find('}').expect("closing brace") + start;
        format!("{}{}", &text[..start], &text[end..])
    };
    assert_eq!(strip(&first), strip(&second));
}

#[test]
fn bad_input_and_bad_options_exit_with_code_two() {
    let bundle: String = bundle_arg();
    let short = run(&["decide", "--bundle", bundle.as_str(), "--json", "[1,2,3]"]);
    assert_eq!(short.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&short.stderr).contains("expected 30 features"));

    let bad_threshold = run(&[
        "decide",
        "--bundle",
        bundle.as_str(),
        "--json",
        "[]",
        "--threshold",
        "2",
    ]);
    assert_eq!(bad_threshold.status.code(), Some(2));

    let missing_bundle = run(&["decide", "--json", "[]"]);
    assert_eq!(missing_bundle.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&missing_bundle.stderr).contains("--bundle is required"));

    let absent = repo_root().join("runs/does-not-exist");
    let missing_bundle_dir = run(&[
        "decide",
        "--bundle",
        absent.to_str().expect("utf-8 path"),
        "--json",
        "{}",
    ]);
    assert_eq!(missing_bundle_dir.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&missing_bundle_dir.stderr).contains("cannot read"),
        "{}",
        String::from_utf8_lossy(&missing_bundle_dir.stderr)
    );
}
