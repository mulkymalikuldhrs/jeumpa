//! Tests for the HTTP endpoint. The `handle` tests do not open a socket;
//! the last test binds a real listener on 127.0.0.1 and talks HTTP to it.

use jeumpa_onnx::{parse_json, Json};
use jeumpa_serve::http::{handle, serve, MAX_BODY_BYTES};
use jeumpa_serve::{predict_line, Bundle};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repository root")
}

fn bundle() -> Bundle {
    Bundle::load(repo_root().join("runs/002-wdbc-baseline")).expect("bundle loads")
}

fn first_wdbc_row() -> Vec<f32> {
    let text = std::fs::read_to_string(repo_root().join("data/wdbc/wdbc.csv")).expect("read csv");
    text.lines()
        .nth(1)
        .expect("first data row")
        .split(',')
        .skip(1)
        .map(|field| field.parse::<f32>().expect("numeric feature"))
        .collect()
}

fn object_body() -> String {
    let features: Vec<String> = first_wdbc_row().iter().map(|v| v.to_string()).collect();
    format!("{{\"features\":[{}]}}\n", features.join(","))
}

fn request(method: &str, path: &str, body: &str) -> Vec<u8> {
    format!(
        "{method} {path} HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

fn body_of(response: &jeumpa_serve::http::Response) -> Json {
    parse_json(response.body.trim()).expect("response body is JSON")
}

#[test]
fn post_predict_returns_one_json_object() {
    let bundle = bundle();
    let response = handle(&bundle, &request("POST", "/predict", &object_body()));
    assert_eq!(response.status, 200, "body: {}", response.body);
    let json = body_of(&response);
    let probabilities = json
        .get("probabilities")
        .and_then(Json::as_array)
        .expect("probabilities");
    assert_eq!(probabilities.len(), 2);
    let total: f64 = probabilities
        .iter()
        .map(|value| value.as_f64().unwrap())
        .sum();
    assert!((total - 1.0).abs() < 1e-5, "probabilities sum to {total}");
    let prediction = json
        .get("prediction")
        .and_then(Json::as_str)
        .expect("prediction");
    assert_eq!(prediction, "malignant");
    assert!(response.body.ends_with('\n'));
}

#[test]
fn http_and_cli_give_the_same_object() {
    let bundle = bundle();
    let line = object_body();
    let from_function = predict_line(&bundle, line.trim()).expect("predict");
    let response = handle(&bundle, &request("POST", "/predict", &line));
    assert_eq!(response.body, format!("{from_function}\n"));
}

#[test]
fn accepts_a_bare_array_and_a_query_string() {
    let bundle = bundle();
    let features: Vec<String> = first_wdbc_row().iter().map(|v| v.to_string()).collect();
    let body = format!("[{}]\n", features.join(","));
    let response = handle(&bundle, &request("POST", "/predict?pretty=0", &body));
    assert_eq!(response.status, 200, "body: {}", response.body);
    assert!(body_of(&response).get("probabilities").is_some());
}

#[test]
fn rejects_bad_json_with_400() {
    let bundle = bundle();
    let response = handle(&bundle, &request("POST", "/predict", "not json\n"));
    assert_eq!(response.status, 400);
    assert!(
        response.body.contains("not valid JSON"),
        "{}",
        response.body
    );
}

#[test]
fn rejects_the_wrong_feature_count_with_400() {
    let bundle = bundle();
    let response = handle(
        &bundle,
        &request("POST", "/predict", "{\"features\":[1,2,3]}"),
    );
    assert_eq!(response.status, 400);
    assert!(
        response.body.contains("expected 30 features, got 3"),
        "{}",
        response.body
    );
}

#[test]
fn rejects_a_get_with_405_and_allow_header() {
    let bundle = bundle();
    let response = handle(&bundle, &request("GET", "/predict", ""));
    assert_eq!(response.status, 405);
    let head = String::from_utf8(response.to_bytes()).expect("utf-8 response");
    assert!(head.contains("HTTP/1.1 405 Method Not Allowed"));
    assert!(head.contains("Allow: POST"));

    // The method is checked before Content-Length, so a bare GET is 405 and
    // not 411.
    let bare = handle(&bundle, b"GET /predict HTTP/1.1\r\nHost: x\r\n\r\n");
    assert_eq!(bare.status, 405);
}

#[test]
fn rejects_an_unknown_path_with_404() {
    let bundle = bundle();
    let response = handle(&bundle, &request("POST", "/health", ""));
    assert_eq!(response.status, 404);
    assert!(response.body.contains("/predict"), "{}", response.body);
}

#[test]
fn rejects_a_body_larger_than_the_limit() {
    let bundle = bundle();
    let body = "x".repeat(MAX_BODY_BYTES + 1);
    let response = handle(&bundle, &request("POST", "/predict", &body));
    assert_eq!(response.status, 413);
}

#[test]
fn requires_a_content_length() {
    let bundle = bundle();
    let raw = b"POST /predict HTTP/1.1\r\nHost: localhost\r\n\r\n[]";
    let response = handle(&bundle, raw);
    assert_eq!(response.status, 411);
}

#[test]
fn serves_one_request_over_a_real_socket() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let address = listener.local_addr().expect("address");
    let path = repo_root().join("runs/002-wdbc-baseline");
    let server = std::thread::spawn(move || {
        let bundle = Bundle::load(path).expect("bundle loads");
        serve(&bundle, listener, Some(1)).expect("serve one request")
    });

    let mut stream = TcpStream::connect(address).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .expect("timeout");
    stream
        .write_all(&request("POST", "/predict", &object_body()))
        .expect("write request");
    let mut response = String::new();
    stream.read_to_string(&mut response).expect("read response");

    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    let body = response.split("\r\n\r\n").nth(1).expect("body");
    let json = parse_json(body.trim()).expect("JSON body");
    assert!(json.get("probabilities").is_some());
    assert_eq!(server.join().expect("server thread"), 1);
}
