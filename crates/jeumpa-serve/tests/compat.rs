//! Tests for the protocol compatibility layer: OpenAI, vLLM/llama.cpp,
//! Anthropic, and Ollama shapes, all on top of the same prediction.

use jeumpa_onnx::{parse_json, Json};
use jeumpa_serve::compat;
use jeumpa_serve::http::{handle, Response};
use jeumpa_serve::Bundle;
use std::path::{Path, PathBuf};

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

fn array_text(row: &[f32]) -> String {
    let numbers: Vec<String> = row.iter().map(|value| value.to_string()).collect();
    format!("[{}]", numbers.join(","))
}

fn post(path: &str, body: &str) -> Response {
    let raw = format!(
        "POST {path} HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    handle(&bundle(), raw.as_bytes())
}

fn get(path: &str) -> Response {
    handle(
        &bundle(),
        format!("GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n").as_bytes(),
    )
}

fn post_to(bundle: &Bundle, path: &str, body: &str) -> Response {
    let raw = format!(
        "POST {path} HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    handle(bundle, raw.as_bytes())
}

fn json_of(response: &Response) -> Json {
    parse_json(response.body.trim()).expect("JSON body")
}

#[test]
fn model_id_is_name_and_session() {
    assert_eq!(
        compat::model_id(&bundle()),
        "logistic_regression-002-wdbc-baseline"
    );
}

#[test]
fn health_and_model_list_are_served() {
    let health = get("/health");
    assert_eq!(health.status, 200);
    assert_eq!(
        json_of(&health).get("status").and_then(Json::as_str),
        Some("ok")
    );

    let list = get("/v1/models");
    assert_eq!(list.status, 200);
    let models = json_of(&list)
        .get("data")
        .and_then(Json::as_array)
        .expect("data")
        .to_vec();
    assert_eq!(models.len(), 1);
    assert_eq!(
        models[0].get("id").and_then(Json::as_str),
        Some("logistic_regression-002-wdbc-baseline")
    );

    let tags = get("/api/tags");
    assert_eq!(tags.status, 200);
    let names = json_of(&tags)
        .get("models")
        .and_then(Json::as_array)
        .expect("models")
        .to_vec();
    assert_eq!(names.len(), 1);
    assert_eq!(
        names[0].get("name").and_then(Json::as_str),
        Some("logistic_regression-002-wdbc-baseline")
    );
}

#[test]
fn openai_chat_completion_returns_the_class() {
    let row = array_text(&first_wdbc_row());
    let body = format!(
        "{{\"model\":\"jeumpa\",\"messages\":[{{\"role\":\"user\",\"content\":\"{row}\"}}]}}"
    );
    let response = post("/v1/chat/completions", &body);
    assert_eq!(response.status, 200, "{}", response.body);
    let json = json_of(&response);
    assert_eq!(
        json.get("object").and_then(Json::as_str),
        Some("chat.completion")
    );
    let choices = json
        .get("choices")
        .and_then(Json::as_array)
        .expect("choices");
    let content = choices[0]
        .get("message")
        .and_then(|message| message.get("content"))
        .and_then(Json::as_str)
        .expect("content");
    assert_eq!(content, "malignant");
    let probabilities = json
        .get("jeumpa")
        .and_then(|value| value.get("probabilities"))
        .and_then(Json::as_array)
        .expect("jeumpa.probabilities");
    let total: f64 = probabilities
        .iter()
        .map(|value| value.as_f64().unwrap())
        .sum();
    assert!((total - 1.0).abs() < 1e-5);
}

#[test]
fn openai_chat_stream_sends_one_event_and_done() {
    let row = array_text(&first_wdbc_row());
    let body =
        format!("{{\"stream\":true,\"messages\":[{{\"role\":\"user\",\"content\":\"{row}\"}}]}}");
    let response = post("/v1/chat/completions", &body);
    assert_eq!(response.status, 200);
    assert_eq!(response.content_type, "text/event-stream");
    assert!(response.body.trim_end().ends_with("data: [DONE]"));
    let events: Vec<&str> = response
        .body
        .lines()
        .filter_map(|line| line.strip_prefix("data: "))
        .filter(|line| *line != "[DONE]")
        .collect();
    assert_eq!(events.len(), 2, "one delta and one stop event");
    for event in events {
        parse_json(event).expect("every event is JSON");
    }
}

#[test]
fn openai_completion_reads_the_prompt() {
    let body = format!("{{\"prompt\":\"{}\"}}", array_text(&first_wdbc_row()));
    let response = post("/v1/completions", &body);
    assert_eq!(response.status, 200, "{}", response.body);
    let json = json_of(&response);
    let choices = json
        .get("choices")
        .and_then(Json::as_array)
        .expect("choices");
    assert_eq!(
        choices[0].get("text").and_then(Json::as_str),
        Some("malignant")
    );
}

#[test]
fn anthropic_messages_returns_a_text_block() {
    let body = format!(
        "{{\"model\":\"jeumpa\",\"max_tokens\":8,\"messages\":[{{\"role\":\"user\",\"content\":\"{}\"}}]}}",
        array_text(&first_wdbc_row())
    );
    let response = post("/v1/messages", &body);
    assert_eq!(response.status, 200, "{}", response.body);
    let json = json_of(&response);
    assert_eq!(json.get("type").and_then(Json::as_str), Some("message"));
    assert_eq!(
        json.get("stop_reason").and_then(Json::as_str),
        Some("end_turn")
    );
    let blocks = json
        .get("content")
        .and_then(Json::as_array)
        .expect("content");
    assert_eq!(blocks[0].get("type").and_then(Json::as_str), Some("text"));
    assert_eq!(
        blocks[0].get("text").and_then(Json::as_str),
        Some("malignant")
    );
}

#[test]
fn anthropic_messages_reads_content_blocks() {
    let body = format!(
        "{{\"messages\":[{{\"role\":\"user\",\"content\":[{{\"type\":\"text\",\"text\":\"{}\"}}]}}]}}",
        array_text(&first_wdbc_row())
    );
    let response = post("/v1/messages", &body);
    assert_eq!(response.status, 200, "{}", response.body);
}

#[test]
fn ollama_chat_streams_two_ndjson_lines() {
    let body = format!(
        "{{\"model\":\"jeumpa\",\"messages\":[{{\"role\":\"user\",\"content\":\"{}\"}}]}}",
        array_text(&first_wdbc_row())
    );
    let response = post("/api/chat", &body);
    assert_eq!(response.status, 200);
    assert_eq!(response.content_type, "application/x-ndjson");
    let lines: Vec<&str> = response.body.lines().filter(|l| !l.is_empty()).collect();
    assert_eq!(lines.len(), 2, "one message chunk and one done chunk");
    let first = parse_json(lines[0]).expect("first line JSON");
    assert_eq!(
        first
            .get("message")
            .and_then(|m| m.get("content"))
            .and_then(Json::as_str),
        Some("malignant")
    );
    assert_eq!(first.get("done").and_then(Json::as_bool), Some(false));
    let last = parse_json(lines[1]).expect("last line JSON");
    assert_eq!(last.get("done").and_then(Json::as_bool), Some(true));
}

#[test]
fn ollama_chat_can_turn_streaming_off() {
    let body = format!(
        "{{\"stream\":false,\"messages\":[{{\"role\":\"user\",\"content\":\"{}\"}}]}}",
        array_text(&first_wdbc_row())
    );
    let response = post("/api/chat", &body);
    assert_eq!(response.content_type, "application/json");
    let json = json_of(&response);
    assert_eq!(json.get("done").and_then(Json::as_bool), Some(true));
    assert_eq!(
        json.get("message")
            .and_then(|m| m.get("content"))
            .and_then(Json::as_str),
        Some("malignant")
    );
}

#[test]
fn ollama_generate_answers_in_both_modes() {
    let text = array_text(&first_wdbc_row());
    let stream = post("/api/generate", &format!("{{\"prompt\":\"{text}\"}}"));
    assert_eq!(stream.status, 200);
    let lines: Vec<&str> = stream.body.lines().filter(|l| !l.is_empty()).collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(
        parse_json(lines[0])
            .expect("json")
            .get("response")
            .and_then(Json::as_str),
        Some("malignant")
    );

    let once = post(
        "/api/generate",
        &format!("{{\"stream\":false,\"prompt\":\"{text}\"}}"),
    );
    let json = json_of(&once);
    assert_eq!(
        json.get("response").and_then(Json::as_str),
        Some("malignant")
    );
    assert_eq!(json.get("done").and_then(Json::as_bool), Some(true));
}

#[test]
fn finds_the_features_behind_a_long_system_prompt() {
    // ZeroClaw sends a system prompt of tens of kilobytes and may add a
    // closing message after the user turn. The numbers must still be found.
    let system = "x".repeat(70_000);
    let body = format!(
        "{{\"messages\":[{{\"role\":\"system\",\"content\":\"{system}\"}},{{\"role\":\"user\",\"content\":\"{}\"}},{{\"role\":\"user\",\"content\":\"thanks\"}}]}}",
        array_text(&first_wdbc_row())
    );
    let response = post("/v1/chat/completions", &body);
    assert_eq!(response.status, 200, "{}", response.body);
    let json = json_of(&response);
    assert_eq!(
        json.get("choices")
            .and_then(|c| c.as_array())
            .and_then(|c| c[0].get("message"))
            .and_then(|m| m.get("content"))
            .and_then(Json::as_str),
        Some("malignant")
    );
}

#[test]
fn system_one_answers_a_choice_question() {
    // Kev and Jev send a state and named questions in TypeSafe's System One
    // shape. Jeumpa answers the `choice` type over the bundle's classes.
    let body = format!(
        "{{\"model\":\"jev-latest\",\"state\":\"{}\",\"questions\":{{\"diagnosis\":{{\"type\":\"choice\",\"instructions\":\"Which class is this row?\",\"criteria\":{{\"choices\":[\"benign\",\"malignant\"]}}}}}}}}",
        array_text(&first_wdbc_row())
    );
    let response = post("/v1/systemone", &body);
    assert_eq!(response.status, 200, "{}", response.body);
    let json = json_of(&response);
    assert_eq!(
        json.get("model").and_then(Json::as_str),
        Some("logistic_regression-002-wdbc-baseline")
    );
    let answer = json
        .get("answers")
        .and_then(|answers| answers.get("diagnosis"))
        .expect("answer named after the question");
    assert_eq!(answer.get("type").and_then(Json::as_str), Some("choice"));
    assert_eq!(
        answer.get("choice").and_then(Json::as_str),
        Some("malignant")
    );
    let confidence = answer.get("confidence").and_then(Json::as_f64).unwrap();
    let benign = answer
        .get("probabilities")
        .and_then(|value| value.get("benign"))
        .and_then(Json::as_f64)
        .expect("benign probability");
    let malignant = answer
        .get("probabilities")
        .and_then(|value| value.get("malignant"))
        .and_then(Json::as_f64)
        .expect("malignant probability");
    assert!((benign + malignant - 1.0).abs() < 1e-5);
    assert!((confidence - malignant).abs() < 1e-6);
    let usage = json.get("usage").expect("usage");
    assert_eq!(usage.get("input_tokens").and_then(Json::as_f64), Some(30.0));
}

#[test]
fn system_one_accepts_choice_lists_and_object_keys() {
    let row = array_text(&first_wdbc_row());
    let as_array = format!(
        "{{\"state\":\"{row}\",\"questions\":{{\"label\":{{\"type\":\"choice\",\"criteria\":[\"malignant\",\"benign\"]}}}}}}"
    );
    let response = post("/v1/systemone", &as_array);
    assert_eq!(response.status, 200, "{}", response.body);
    let answer = json_of(&response)
        .get("answers")
        .and_then(|answers| answers.get("label"))
        .cloned()
        .expect("answer");
    assert_eq!(
        answer.get("choice").and_then(Json::as_str),
        Some("malignant")
    );

    let as_object = format!(
        "{{\"state\":\"{row}\",\"questions\":{{\"label\":{{\"type\":\"choice\",\"criteria\":{{\"benign\":\"not cancer\",\"malignant\":\"cancer\"}}}}}}}}"
    );
    let response = post("/v1/systemone", &as_object);
    assert_eq!(response.status, 200, "{}", response.body);
}

#[test]
fn system_one_rejects_what_the_bundle_cannot_answer() {
    let row = array_text(&first_wdbc_row());
    let noul = format!(
        "{{\"state\":\"{row}\",\"questions\":{{\"spam\":{{\"type\":\"noul\",\"instructions\":\"Is this spam?\"}}}}}}"
    );
    let response = post("/v1/systemone", &noul);
    assert_eq!(response.status, 400);
    assert!(
        response.body.contains("answers `choice` questions only"),
        "{}",
        response.body
    );
    assert!(response.body.contains("\"detail\""), "{}", response.body);

    let unknown = format!(
        "{{\"state\":\"{row}\",\"questions\":{{\"label\":{{\"type\":\"choice\",\"criteria\":{{\"choices\":[\"cat\",\"dog\"]}}}}}}}}"
    );
    let response = post("/v1/systemone", &unknown);
    assert_eq!(response.status, 400);
    assert!(response.body.contains("not a class"), "{}", response.body);

    let no_state = post("/v1/systemone", "{\"questions\":{}}");
    assert_eq!(no_state.status, 400);
}

#[test]
fn bad_requests_are_rejected() {
    let missing = post("/v1/chat/completions", "{}");
    assert_eq!(missing.status, 400);
    let garbage = post("/v1/completions", "{\"prompt\":\"hello\"}");
    assert_eq!(garbage.status, 400);
    assert!(
        garbage.body.contains("no features found"),
        "{}",
        garbage.body
    );
    let not_json = post("/v1/messages", "not json");
    assert_eq!(not_json.status, 400);
    let wrong_method = get("/v1/chat/completions");
    assert_eq!(wrong_method.status, 405);
}

#[test]
fn every_shape_gives_the_reference_decision_on_all_fixture_rows() {
    // The parity fixture stores standardised rows. Rebuild raw features with
    // the bundle's own mean/std, then check that every protocol shape picks
    // the same class as onnxruntime did for that row in
    // runs/002-wdbc-baseline/python_reference.json.
    let bundle = bundle();
    let (mean, std) = bundle.preprocessing();
    let fixture_text =
        std::fs::read_to_string(repo_root().join("runs/003-onnx-parity/fixture.json"))
            .expect("fixture");
    let reference_text =
        std::fs::read_to_string(repo_root().join("runs/002-wdbc-baseline/python_reference.json"))
            .expect("reference");
    let fixture = parse_json(&fixture_text).expect("fixture json");
    let reference = parse_json(&reference_text).expect("reference json");
    let rows = fixture.get("rows").and_then(Json::as_array).expect("rows");
    let expected = reference
        .get("probabilities")
        .and_then(Json::as_array)
        .expect("probabilities");
    assert_eq!(rows.len(), expected.len());
    assert!(rows.len() >= 57, "fixture rows: {}", rows.len());

    for (index, row) in rows.iter().enumerate() {
        let stored = row
            .get("features")
            .and_then(Json::as_array)
            .expect("features");
        let raw: Vec<f32> = stored
            .iter()
            .enumerate()
            .map(|(column, value)| value.as_f64().unwrap() as f32 * std[column] + mean[column])
            .collect();
        let text = array_text(&raw);
        let scores = expected[index].as_array().expect("scores");
        let mut best = 0usize;
        for (candidate, score) in scores.iter().enumerate() {
            if score.as_f64().unwrap() > scores[best].as_f64().unwrap() {
                best = candidate;
            }
        }
        let want = &bundle.classes()[best];

        let chat_body = format!("{{\"messages\":[{{\"role\":\"user\",\"content\":\"{text}\"}}]}}");
        let generate_body = format!("{{\"stream\":false,\"prompt\":\"{text}\"}}");
        let prediction = post_to(&bundle, "/predict", &text);
        let chat = post_to(&bundle, "/v1/chat/completions", &chat_body);
        let messages = post_to(&bundle, "/v1/messages", &chat_body);
        let generate = post_to(&bundle, "/api/generate", &generate_body);

        let from_predict = json_of(&prediction);
        assert_eq!(
            from_predict.get("prediction").and_then(Json::as_str),
            Some(want.as_str()),
            "row {index}: /predict"
        );
        let chat_json = json_of(&chat);
        assert_eq!(
            chat_json
                .get("choices")
                .and_then(|c| c.as_array())
                .and_then(|c| c[0].get("message"))
                .and_then(|m| m.get("content"))
                .and_then(Json::as_str),
            Some(want.as_str()),
            "row {index}: /v1/chat/completions"
        );
        let messages_json = json_of(&messages);
        assert_eq!(
            messages_json
                .get("content")
                .and_then(Json::as_array)
                .and_then(|c| c[0].get("text"))
                .and_then(Json::as_str),
            Some(want.as_str()),
            "row {index}: /v1/messages"
        );
        let generate_json = json_of(&generate);
        assert_eq!(
            generate_json.get("response").and_then(Json::as_str),
            Some(want.as_str()),
            "row {index}: /api/generate"
        );
    }
}

fn head(path: &str) -> Response {
    handle(
        &bundle(),
        format!("HEAD {path} HTTP/1.1\r\nHost: localhost\r\n\r\n").as_bytes(),
    )
}

#[test]
fn ollama_root_accepts_head() {
    let response = head("/");
    assert_eq!(response.status, 200, "{}", response.body);
    assert!(
        response.body.contains("Ollama is running"),
        "{}",
        response.body
    );
}

#[test]
fn ollama_version_returns_a_version() {
    let response = get("/api/version");
    assert_eq!(response.status, 200, "{}", response.body);
    let json = json_of(&response);
    assert!(
        json.get("version").and_then(Json::as_str).is_some(),
        "{}",
        response.body
    );
}

#[test]
fn ollama_show_returns_model_details() {
    let response = post("/api/show", r#"{"model":"jeumpa"}"#);
    assert_eq!(response.status, 200, "{}", response.body);
    let json = json_of(&response);
    assert!(json.get("details").is_some(), "{}", response.body);
    let capabilities = json
        .get("capabilities")
        .and_then(Json::as_array)
        .expect("capabilities");
    assert!(
        capabilities
            .iter()
            .any(|value| value.as_str() == Some("completion")),
        "{}",
        response.body
    );
}

#[test]
fn ollama_show_accepts_an_empty_body() {
    let response = post("/api/show", "");
    assert_eq!(response.status, 200, "{}", response.body);
}
