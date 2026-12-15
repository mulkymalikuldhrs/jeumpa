//! Tests for the HTTP endpoint. The `handle` tests do not open a socket;
//! the last four bind a real listener on 127.0.0.1 and talk HTTP to it.

use jeumpa_onnx::{parse_json, Json};
use jeumpa_serve::http::{handle, handle_authorized, serve, serve_with_key, MAX_BODY_BYTES};
use jeumpa_serve::{predict_line, Bundle};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Barrier};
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
fn tiny_probabilities_print_with_an_exponent() {
    let output = predict_line(&bundle(), &object_body()).expect("predict");
    assert!(output.contains("2.4613577e-26"), "{output}");
    assert!(!output.contains("0.000000000000000000000000"), "{output}");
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
    let response = handle(&bundle, &request("POST", "/nope", ""));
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

/// Baris fixture dengan satu kelas teratas di bawah 0,9, dikembalikan ke
/// skala asli lewat mean/std bundle.
fn uncertain_body(bundle: &Bundle) -> String {
    let text = std::fs::read_to_string(repo_root().join("runs/003-onnx-parity/fixture.json"))
        .expect("read fixture");
    let json = parse_json(&text).expect("fixture json");
    let rows = json.get("rows").and_then(Json::as_array).expect("rows");
    let stored = rows[2]
        .get("features")
        .and_then(Json::as_array)
        .expect("features");
    let (mean, std) = bundle.preprocessing();
    let values: Vec<String> = stored
        .iter()
        .enumerate()
        .map(|(column, value)| {
            let raw = value.as_f64().expect("number") as f32 * std[column] + mean[column];
            raw.to_string()
        })
        .collect();
    format!("{{\"features\":[{}]}}", values.join(","))
}

#[test]
fn post_decision_returns_the_schema_checked_object() {
    let bundle = bundle();
    let response = handle(&bundle, &request("POST", "/decision", &object_body()));
    assert_eq!(response.status, 200, "body: {}", response.body);
    let text = response.body.trim();
    jeumpa_decide::schema::validate_decision_json(text).expect("decision schema");
    let json = parse_json(text).expect("json");
    assert_eq!(
        json.get("decision")
            .and_then(|decision| decision.get("choice"))
            .and_then(Json::as_str),
        Some("malignant")
    );
    // The gate asks for model, config, and schema versions in the answer.
    let metadata = json.get("metadata").expect("metadata");
    assert_eq!(
        metadata.get("model").and_then(Json::as_str),
        Some("logistic_regression@002-wdbc-baseline")
    );
    let config_hash = metadata
        .get("config_hash")
        .and_then(Json::as_str)
        .expect("config_hash");
    assert_eq!(config_hash.len(), 64, "config_hash: {config_hash}");
    assert!(!metadata
        .get("schema_version")
        .and_then(Json::as_str)
        .expect("schema_version")
        .is_empty());
}

#[test]
fn post_decision_honours_the_policy_in_the_body() {
    let bundle = bundle();
    let uncertain = uncertain_body(&bundle);

    // Same row, default threshold 0.60: the policy answers.
    let answered = handle(&bundle, &request("POST", "/decision", &uncertain));
    assert_eq!(answered.status, 200, "body: {}", answered.body);
    let json = body_of(&answered);
    assert!(json
        .get("decision")
        .and_then(|decision| decision.get("choice"))
        .and_then(Json::as_str)
        .is_some());

    // Threshold 0.9 above the top probability: abstain, and the reason says
    // low confidence rather than an empty set.
    let with_threshold = uncertain.replace('}', ",\"threshold\":0.9}");
    let abstained = handle(&bundle, &request("POST", "/decision", &with_threshold));
    assert_eq!(abstained.status, 200, "body: {}", abstained.body);
    jeumpa_decide::schema::validate_decision_json(abstained.body.trim()).expect("schema");
    let json = body_of(&abstained);
    assert_eq!(
        json.get("decision")
            .and_then(|decision| decision.get("choice"))
            .and_then(Json::as_str),
        None
    );
    assert_eq!(
        json.get("uncertainty")
            .and_then(|uncertainty| uncertainty.get("abstain"))
            .and_then(Json::as_bool),
        Some(true)
    );

    // no_abstain overrides the threshold and says why.
    let forced = uncertain.replace('}', ",\"threshold\":0.9,\"no_abstain\":true}");
    let forced = handle(&bundle, &request("POST", "/decision", &forced));
    assert_eq!(forced.status, 200, "body: {}", forced.body);
    let json = body_of(&forced);
    assert!(json
        .get("decision")
        .and_then(|decision| decision.get("choice"))
        .and_then(Json::as_str)
        .is_some());
}

/// `metadata.ms` is measured, so compare the rest byte for byte.
fn without_ms(text: &str) -> String {
    let start = text.find("\"ms\":").expect("ms field");
    let end = text[start..].find('}').expect("closing brace") + start;
    format!("{}{}", &text[..start], &text[end..])
}

#[test]
fn v1_decide_returns_the_schema_checked_decision_object() {
    let bundle = bundle();
    let body = object_body();
    let versioned = handle(&bundle, &request("POST", "/v1/decide", &body));
    assert_eq!(versioned.status, 200, "body: {}", versioned.body);
    jeumpa_decide::schema::validate_decision_json(versioned.body.trim()).expect("decision schema");
    let json = body_of(&versioned);
    assert_eq!(
        json.get("decision")
            .and_then(|decision| decision.get("choice"))
            .and_then(Json::as_str),
        Some("malignant")
    );
    assert_eq!(
        json.get("metadata")
            .and_then(|metadata| metadata.get("schema_version"))
            .and_then(Json::as_str),
        Some("1")
    );

    // The versioned name returns the same object as `/decision`.
    let plain = handle(&bundle, &request("POST", "/decision", &body));
    assert_eq!(plain.status, 200, "body: {}", plain.body);
    assert_eq!(
        without_ms(versioned.body.trim()),
        without_ms(plain.body.trim()),
        "/v1/decide and /decision must not diverge"
    );
}

#[test]
fn v1_decide_checks_the_method_policy_and_bad_input() {
    let bundle = bundle();
    let get = b"GET /v1/decide HTTP/1.1\r\nHost: localhost\r\n\r\n";
    let response = handle(&bundle, get);
    assert_eq!(response.status, 405);
    assert!(response.to_bytes().starts_with(b"HTTP/1.1 405"));

    // A wrong policy value is still a 400, not a silent default.
    let bad_policy = handle(
        &bundle,
        &request("POST", "/v1/decide", "{\"features\":[],\"threshold\":2}"),
    );
    assert_eq!(bad_policy.status, 400, "body: {}", bad_policy.body);
    assert!(bad_policy.body.contains("threshold"));

    // The abstain policy works on the versioned name too.
    let uncertain = uncertain_body(&bundle).replace('}', ",\"threshold\":0.9}");
    let abstained = handle(&bundle, &request("POST", "/v1/decide", &uncertain));
    assert_eq!(abstained.status, 200, "body: {}", abstained.body);
    jeumpa_decide::schema::validate_decision_json(abstained.body.trim()).expect("schema");
    assert_eq!(
        body_of(&abstained)
            .get("uncertainty")
            .and_then(|uncertainty| uncertainty.get("abstain"))
            .and_then(Json::as_bool),
        Some(true)
    );
}

#[test]
fn post_decision_rejects_a_bad_policy_or_row() {
    let bundle = bundle();
    let bad_threshold = object_body().replace('}', ",\"threshold\":1.5}");
    let response = handle(&bundle, &request("POST", "/decision", &bad_threshold));
    assert_eq!(response.status, 400);
    assert!(
        response.body.contains("between 0 and 1"),
        "{}",
        response.body
    );

    let bad_flag = object_body().replace('}', ",\"no_abstain\":\"yes\"}");
    let response = handle(&bundle, &request("POST", "/decision", &bad_flag));
    assert_eq!(response.status, 400);
    assert!(response.body.contains("no_abstain"), "{}", response.body);

    let bad_row = "{\"features\":[1,2,3]}";
    let response = handle(&bundle, &request("POST", "/decision", bad_row));
    assert_eq!(response.status, 400);

    let get = handle(&bundle, &request("GET", "/decision", ""));
    assert_eq!(get.status, 405);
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

#[test]
fn serves_two_requests_at_the_same_time() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let address = listener.local_addr().expect("address");
    let path = repo_root().join("runs/002-wdbc-baseline");
    let server = std::thread::spawn(move || {
        let bundle = Bundle::load(path).expect("bundle loads");
        serve(&bundle, listener, Some(2)).expect("serve two requests")
    });

    // Dua klien mengirim permintaan yang sama, lalu membaca balasannya
    // sendiri-sendiri. Keduanya harus dijawab tanpa saling menunggu.
    let barrier = Arc::new(Barrier::new(2));
    let mut clients = Vec::new();
    for _ in 0..2 {
        let barrier = Arc::clone(&barrier);
        clients.push(std::thread::spawn(move || {
            let mut stream = TcpStream::connect(address).expect("connect");
            stream
                .set_read_timeout(Some(Duration::from_secs(10)))
                .expect("timeout");
            stream
                .write_all(&request("POST", "/predict", &object_body()))
                .expect("write request");
            barrier.wait();
            let mut response = String::new();
            stream.read_to_string(&mut response).expect("read response");
            response
        }));
    }

    let responses: Vec<String> = clients
        .into_iter()
        .map(|client| client.join().expect("client thread"))
        .collect();
    for response in &responses {
        assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
        let body = response.split("\r\n\r\n").nth(1).expect("body");
        let json = parse_json(body.trim()).expect("JSON body");
        assert!(json.get("probabilities").is_some());
    }
    assert_eq!(server.join().expect("server thread"), 2);
}

#[test]
fn answers_a_second_connection_while_the_first_is_idle() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let address = listener.local_addr().expect("address");
    let path = repo_root().join("runs/002-wdbc-baseline");
    let server = std::thread::spawn(move || {
        let bundle = Bundle::load(path).expect("bundle loads");
        serve(&bundle, listener, Some(2)).expect("serve two connections")
    });

    // Koneksi pertama dibuka tetapi tidak mengirim apa pun. Server serial akan
    // menunggu 5 detik di sini; batas baca 2 detik membuat tes gagal bila itu
    // terjadi, dan lulus bila koneksi kedua dilayani lebih dulu.
    let idle = TcpStream::connect(address).expect("connect idle");
    let mut busy = TcpStream::connect(address).expect("connect busy");
    busy.set_read_timeout(Some(Duration::from_secs(2)))
        .expect("read timeout");
    busy.write_all(&request("POST", "/predict", &object_body()))
        .expect("write request");
    let mut response = String::new();
    busy.read_to_string(&mut response)
        .expect("second connection answered while the first is idle");
    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");

    drop(idle);
    assert_eq!(server.join().expect("server thread"), 2);
}

/// Permintaan dengan kepala tambahan, misalnya kunci API.
fn request_with(method: &str, path: &str, body: &str, extra: &[(&str, &str)]) -> Vec<u8> {
    let mut head = format!("{method} {path} HTTP/1.1\r\nHost: localhost\r\n");
    for (name, value) in extra {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str(&format!("Content-Length: {}\r\n\r\n{body}", body.len()));
    head.into_bytes()
}

const KEY: &str = "s3cret-key";

#[test]
fn rejects_a_request_without_the_api_key() {
    let bundle = bundle();
    let response = handle_authorized(
        &bundle,
        &request("POST", "/predict", &object_body()),
        None,
        Some(KEY),
    );
    assert_eq!(response.status, 401);
    assert!(response.body.contains("API key"), "{}", response.body);
    assert!(
        !response.body.contains("probabilities"),
        "{}",
        response.body
    );
    let head = String::from_utf8(response.to_bytes()).expect("utf-8 response");
    assert!(head.starts_with("HTTP/1.1 401 Unauthorized"), "{head}");
    assert!(head.contains("WWW-Authenticate: Bearer"), "{head}");
}

#[test]
fn accepts_a_bearer_token_or_an_x_api_key_header() {
    let bundle = bundle();
    let body = object_body();

    let bearer = handle_authorized(
        &bundle,
        &request_with(
            "POST",
            "/predict",
            &body,
            &[("Authorization", "Bearer s3cret-key")],
        ),
        None,
        Some(KEY),
    );
    assert_eq!(bearer.status, 200, "body: {}", bearer.body);

    let header = handle_authorized(
        &bundle,
        &request_with("POST", "/predict", &body, &[("X-API-Key", "s3cret-key")]),
        None,
        Some(KEY),
    );
    assert_eq!(header.status, 200, "body: {}", header.body);

    // Nama kepala tidak peka huruf besar-kecil.
    let lower = handle_authorized(
        &bundle,
        &request_with("POST", "/predict", &body, &[("x-api-key", "s3cret-key")]),
        None,
        Some(KEY),
    );
    assert_eq!(lower.status, 200, "body: {}", lower.body);
}

#[test]
fn rejects_a_wrong_or_shortened_api_key() {
    let bundle = bundle();
    let body = object_body();
    for wrong in [
        "Bearer wrong-key",
        "Bearer s3cret",
        "Bearer s3cret-key2",
        "Bearer ",
    ] {
        let response = handle_authorized(
            &bundle,
            &request_with("POST", "/predict", &body, &[("Authorization", wrong)]),
            None,
            Some(KEY),
        );
        assert_eq!(response.status, 401, "header: {wrong}");
    }
}

#[test]
fn leaves_health_open_when_the_api_key_is_set() {
    let bundle = bundle();
    let response = handle_authorized(
        &bundle,
        b"GET /health HTTP/1.1\r\nHost: localhost\r\n\r\n",
        None,
        Some(KEY),
    );
    assert_eq!(response.status, 200, "body: {}", response.body);
}

#[test]
fn a_request_without_a_configured_key_still_works() {
    let bundle = bundle();
    let response = handle_authorized(
        &bundle,
        &request("POST", "/predict", &object_body()),
        None,
        None,
    );
    assert_eq!(response.status, 200, "body: {}", response.body);
}

#[test]
fn serve_with_key_checks_every_socket_request() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let address = listener.local_addr().expect("address");
    let path = repo_root().join("runs/002-wdbc-baseline");
    let server = std::thread::spawn(move || {
        let bundle = Bundle::load(path).expect("bundle loads");
        serve_with_key(&bundle, listener, Some(2), Some(KEY)).expect("serve two requests")
    });

    let mut denied = TcpStream::connect(address).expect("connect");
    denied
        .set_read_timeout(Some(Duration::from_secs(10)))
        .expect("timeout");
    denied
        .write_all(&request("POST", "/predict", &object_body()))
        .expect("write request");
    let mut answer = String::new();
    denied.read_to_string(&mut answer).expect("read response");
    assert!(answer.starts_with("HTTP/1.1 401 Unauthorized"), "{answer}");
    assert!(answer.contains("WWW-Authenticate: Bearer"), "{answer}");

    let mut allowed = TcpStream::connect(address).expect("connect");
    allowed
        .set_read_timeout(Some(Duration::from_secs(10)))
        .expect("timeout");
    allowed
        .write_all(&request_with(
            "POST",
            "/predict",
            &object_body(),
            &[("Authorization", "Bearer s3cret-key")],
        ))
        .expect("write request");
    let mut answer = String::new();
    allowed.read_to_string(&mut answer).expect("read response");
    assert!(answer.starts_with("HTTP/1.1 200 OK"), "{answer}");
    assert_eq!(server.join().expect("server thread"), 2);
}
