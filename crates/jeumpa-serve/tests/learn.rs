//! Tests for the self-learning loop: dataset integrity, checkpoints, restore,
//! health, and the two HTTP routes that feed it.
//!
//! Every test works in a fresh directory under the system temp folder. The
//! model bundle is copied from the committed `runs/002-wdbc-baseline/` so a
//! test can damage a model file without touching the repository.

use jeumpa_onnx::{parse_json, Json};
use jeumpa_serve::http::{handle_with, Response};
use jeumpa_serve::learn::{
    Learning, LearningOptions, Outcome, CONFLICT_FILE, DATASET_FILE, MANIFEST_FILE, REJECTED_FILE,
};
use jeumpa_serve::Bundle;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repository root")
}

fn bundle_dir() -> PathBuf {
    repo_root().join("runs/002-wdbc-baseline")
}

fn temp_dir(tag: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir =
        std::env::temp_dir().join(format!("jeumpa-learn-{}-{tag}-{stamp}", std::process::id()));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

/// Copies the model files so a test can overwrite them.
fn copied_bundle(tag: &str) -> PathBuf {
    let target = temp_dir(tag).join("bundle");
    fs::create_dir_all(&target).expect("bundle dir");
    for name in ["model.json", "model.onnx"] {
        fs::copy(bundle_dir().join(name), target.join(name)).expect("copy model file");
    }
    target
}

fn first_row() -> Vec<f32> {
    let text = fs::read_to_string(repo_root().join("data/wdbc/wdbc.csv")).expect("read csv");
    text.lines()
        .nth(1)
        .expect("first data row")
        .split(',')
        .skip(1)
        .map(|field| field.parse::<f32>().expect("numeric feature"))
        .collect()
}

fn lines(path: &Path) -> Vec<String> {
    fs::read_to_string(path)
        .map(|text| {
            text.lines()
                .filter(|line| !line.trim().is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn records_once_and_recognises_a_repeat() {
    let dir = temp_dir("dedupe");
    let learning = Learning::open(dir.join("data"), bundle_dir()).expect("open");
    let features = first_row();
    assert_eq!(
        learning.record(&features, Some("malignant"), None, 0.5, "predict"),
        Outcome::Appended
    );
    assert_eq!(
        learning.record(&features, Some("malignant"), None, 0.5, "predict"),
        Outcome::Duplicate
    );
    let counts = learning.counts();
    assert_eq!(counts.records, 1);
    assert_eq!(counts.duplicates, 1);
    assert_eq!(
        lines(&dir.join("data").join(DATASET_FILE)).len(),
        1,
        "a repeat must not add a row"
    );
}

#[test]
fn state_survives_a_restart() {
    let dir = temp_dir("restart");
    let features = first_row();
    {
        let learning = Learning::open(dir.join("data"), bundle_dir()).expect("open");
        learning.record(&features, Some("malignant"), None, 0.1, "predict");
        learning.record(
            &features,
            Some("malignant"),
            Some("malignant"),
            0.1,
            "feedback",
        );
    }
    let reopened = Learning::open(dir.join("data"), bundle_dir()).expect("reopen");
    let counts = reopened.counts();
    assert_eq!(counts.records, 2);
    assert_eq!(counts.labelled, 1);
    assert_eq!(
        reopened.record(&features, None, Some("benign"), 0.0, "feedback"),
        Outcome::Conflict
    );
}

#[test]
fn feedback_labels_an_unlabelled_row() {
    let dir = temp_dir("feedback");
    let learning = Learning::open(dir.join("data"), bundle_dir()).expect("open");
    let features = first_row();
    assert_eq!(
        learning.record(&features, Some("malignant"), None, 0.2, "predict"),
        Outcome::Appended
    );
    assert_eq!(
        learning.record(&features, None, Some("malignant"), 0.0, "feedback"),
        Outcome::Labelled
    );
    assert_eq!(learning.counts().labelled, 1);
    let out = dir.join("train.jsonl");
    assert_eq!(learning.export(&out).expect("export"), 1);
    let row = lines(&out).remove(0);
    let json = parse_json(&row).expect("export row is JSON");
    assert_eq!(json.get("label").and_then(Json::as_str), Some("malignant"));
}

#[test]
fn a_second_label_is_a_conflict_not_an_overwrite() {
    let dir = temp_dir("conflict");
    let learning = Learning::open(dir.join("data"), bundle_dir()).expect("open");
    let features = first_row();
    learning.record(&features, None, Some("benign"), 0.0, "feedback");
    assert_eq!(
        learning.record(&features, None, Some("malignant"), 0.0, "feedback"),
        Outcome::Conflict
    );
    let counts = learning.counts();
    assert_eq!(counts.records, 1);
    assert_eq!(counts.conflicts, 1);
    assert_eq!(lines(&dir.join("data").join(DATASET_FILE)).len(), 1);
    assert_eq!(lines(&dir.join("data").join(CONFLICT_FILE)).len(), 1);
    // The first label still wins.
    let out = dir.join("train.jsonl");
    learning.export(&out).expect("export");
    let json = parse_json(&lines(&out).remove(0)).expect("JSON");
    assert_eq!(json.get("label").and_then(Json::as_str), Some("benign"));
}

#[test]
fn bad_input_never_reaches_the_dataset() {
    let dir = temp_dir("reject");
    let learning = Learning::open(dir.join("data"), bundle_dir()).expect("open");
    let mut nan = first_row();
    nan[3] = f32::NAN;
    assert!(matches!(
        learning.record(&nan, None, None, 0.0, "predict"),
        Outcome::Rejected(_)
    ));
    let short = vec![1.0, 2.0, 3.0];
    assert!(matches!(
        learning.record(&short, None, None, 0.0, "predict"),
        Outcome::Rejected(_)
    ));
    assert!(matches!(
        learning.record(&first_row(), None, Some("maybe"), 0.0, "feedback"),
        Outcome::Rejected(_)
    ));
    assert_eq!(learning.counts().records, 0);
    assert!(lines(&dir.join("data").join(DATASET_FILE)).is_empty());
}

#[test]
fn a_torn_last_line_is_quarantined_on_open() {
    let dir = temp_dir("torn");
    let features = first_row();
    {
        let learning = Learning::open(dir.join("data"), bundle_dir()).expect("open");
        learning.record(&features, Some("malignant"), None, 0.1, "predict");
    }
    let dataset = dir.join("data").join(DATASET_FILE);
    let mut text = fs::read_to_string(&dataset).expect("read dataset");
    text.push_str("{\"features\":[17.99,10.38\n");
    fs::write(&dataset, text).expect("write torn line");

    let learning = Learning::open(dir.join("data"), bundle_dir()).expect("reopen");
    assert_eq!(learning.counts().records, 1, "the good row survives");
    assert_eq!(lines(&dataset).len(), 1, "the torn line is removed");
    let rejected = dir.join("data").join(REJECTED_FILE);
    assert_eq!(lines(&rejected).len(), 1, "the torn line is kept aside");
}

#[test]
fn checkpoint_copies_the_model_and_restore_brings_it_back() {
    let dir = temp_dir("checkpoint");
    let bundle = copied_bundle("checkpoint");
    let learning = Learning::open(dir.join("data"), &bundle).expect("open");
    learning.record(&first_row(), Some("malignant"), None, 0.1, "predict");
    let checkpoint = learning.checkpoint(None).expect("checkpoint");
    assert!(checkpoint.join(MANIFEST_FILE).is_file());
    assert!(checkpoint.join("model.onnx").is_file());

    let before = fs::read(bundle.join("model.json")).expect("model");
    fs::write(bundle.join("model.json"), b"{\"broken\":true}\n").expect("damage model");
    assert_ne!(fs::read(bundle.join("model.json")).expect("model"), before);

    let report = learning
        .restore(None)
        .expect("restore")
        .expect("one checkpoint");
    assert_eq!(report.checkpoint, learning.checkpoints()[0].name);
    assert!(report.skipped.is_empty());
    assert_eq!(fs::read(bundle.join("model.json")).expect("model"), before);
    assert_eq!(
        counts_checkpoints(&dir),
        1,
        "one checkpoint was written, not more"
    );
}

fn counts_checkpoints(dir: &Path) -> usize {
    fs::read_dir(dir.join("data").join("checkpoints"))
        .map(|entries| entries.flatten().count())
        .unwrap_or(0)
}

#[test]
fn restore_skips_a_checkpoint_with_a_bad_checksum() {
    let dir = temp_dir("skip");
    let bundle = copied_bundle("skip");
    let learning = Learning::open(dir.join("data"), &bundle).expect("open");
    learning.record(&first_row(), Some("malignant"), None, 0.1, "predict");
    let older = learning.checkpoint(None).expect("first");
    let newer = learning.checkpoint(None).expect("second");
    assert_ne!(older, newer);

    // Damage the newest checkpoint only.
    fs::write(newer.join("model.json"), b"{}\n").expect("damage checkpoint");

    let report = learning
        .restore(None)
        .expect("restore")
        .expect("the older checkpoint");
    assert_eq!(
        report.checkpoint,
        older.file_name().unwrap().to_str().unwrap()
    );
    assert_eq!(
        report.skipped,
        vec![newer.file_name().unwrap().to_str().unwrap().to_string()]
    );
    // The bundle still loads after the restore.
    Bundle::load(&bundle).expect("bundle loads");
}

#[test]
fn health_flags_slow_and_failing_requests() {
    let dir = temp_dir("health");
    let learning = Learning::open(dir.join("data"), bundle_dir()).expect("open");
    for _ in 0..25 {
        learning.observe(1.0, true);
    }
    assert!(learning.needs_restore().is_none(), "healthy window");
    for _ in 0..25 {
        learning.observe(900.0, true);
    }
    let reason = learning.needs_restore().expect("slow window");
    assert!(reason.contains("latency"), "{reason}");
    learning.reset_health();
    for _ in 0..25 {
        learning.observe(1.0, false);
    }
    let reason = learning.needs_restore().expect("failing window");
    assert!(reason.contains("error rate"), "{reason}");
}

#[test]
fn automatic_checkpoints_follow_the_row_count() {
    let dir = temp_dir("automatic");
    let bundle = copied_bundle("automatic");
    let options = LearningOptions {
        checkpoint_every: 2,
        ..LearningOptions::default()
    };
    let learning = Learning::open_with(dir.join("data"), &bundle, options).expect("open");
    assert!(learning.maybe_checkpoint().expect("none").is_none());
    learning.record(&first_row(), Some("malignant"), None, 0.1, "predict");
    assert!(learning.maybe_checkpoint().expect("none").is_none());
    learning.record(&[1.5f32; 30], Some("benign"), None, 0.1, "predict");
    assert!(
        learning.maybe_checkpoint().expect("one").is_some(),
        "two new rows make a checkpoint"
    );
    assert!(learning.maybe_checkpoint().expect("none").is_none());
}

fn request(method: &str, path: &str, body: &str) -> Vec<u8> {
    format!(
        "{method} {path} HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

fn body_of(response: &Response) -> Json {
    parse_json(response.body.trim()).expect("JSON body")
}

fn features_line() -> String {
    let values: Vec<String> = first_row().iter().map(|value| value.to_string()).collect();
    format!("{{\"features\":[{}]}}", values.join(","))
}

#[test]
fn predict_records_and_status_reports_it() {
    let dir = temp_dir("http-predict");
    let bundle = Bundle::load(bundle_dir()).expect("bundle");
    let learning = Learning::open(dir.join("data"), bundle_dir()).expect("open");
    let response = handle_with(
        &bundle,
        &request("POST", "/predict", &features_line()),
        Some(&learning),
    );
    assert_eq!(response.status, 200, "{}", response.body);

    let status = handle_with(
        &bundle,
        &request("GET", "/learn/status", ""),
        Some(&learning),
    );
    assert_eq!(status.status, 200, "{}", status.body);
    let json = body_of(&status);
    assert_eq!(json.get("records").and_then(Json::as_f64), Some(1.0));
    assert_eq!(json.get("labelled").and_then(Json::as_f64), Some(0.0));
}

#[test]
fn feedback_labels_a_record_over_http() {
    let dir = temp_dir("http-feedback");
    let bundle = Bundle::load(bundle_dir()).expect("bundle");
    let learning = Learning::open(dir.join("data"), bundle_dir()).expect("open");
    handle_with(
        &bundle,
        &request("POST", "/predict", &features_line()),
        Some(&learning),
    );
    let body = features_line().replace(
        '}',
        ",\"label\":\"malignant\",\"prediction\":\"malignant\"}",
    );
    let response = handle_with(
        &bundle,
        &request("POST", "/feedback", &body),
        Some(&learning),
    );
    assert_eq!(response.status, 200, "{}", response.body);
    let json = body_of(&response);
    assert_eq!(json.get("status").and_then(Json::as_str), Some("labelled"));
    assert_eq!(json.get("labelled").and_then(Json::as_f64), Some(1.0));

    let conflict = handle_with(
        &bundle,
        &request(
            "POST",
            "/feedback",
            &features_line().replace('}', ",\"label\":\"benign\"}"),
        ),
        Some(&learning),
    );
    assert_eq!(conflict.status, 200, "{}", conflict.body);
    assert_eq!(
        body_of(&conflict).get("status").and_then(Json::as_str),
        Some("conflict")
    );
}

#[test]
fn learning_routes_are_off_without_the_data_flag() {
    let bundle = Bundle::load(bundle_dir()).expect("bundle");
    let response = handle_with(
        &bundle,
        &request("POST", "/feedback", &features_line()),
        None,
    );
    assert_eq!(response.status, 503);
    assert!(response.body.contains("--data"), "{}", response.body);
    let status = handle_with(&bundle, &request("GET", "/learn/status", ""), None);
    assert_eq!(status.status, 503);
}
