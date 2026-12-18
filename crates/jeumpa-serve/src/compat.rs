//! Lapisan kompatibilitas protokol: OpenAI, vLLM/llama.cpp, Anthropic, Ollama,
//! dan System One (Kev/Jev).
//!
//! Semua rute di sini memberi hasil yang sama dengan `/predict`. Yang berbeda
//! hanya bentuk balasannya, supaya alat yang sudah ada bisa memanggil Jeumpa
//! tanpa perubahan kode:
//!
//! | Rute | Bentuk | Dipakai oleh |
//! |---|---|---|
//! | `POST /v1/chat/completions` | OpenAI chat | OpenAI SDK, vLLM, llama.cpp |
//! | `POST /v1/completions` | OpenAI completions | vLLM, llama.cpp |
//! | `GET /v1/models` | OpenAI model list | OpenAI SDK, vLLM |
//! | `POST /v1/messages` | Anthropic Messages | Anthropic SDK |
//! | `POST /api/chat` | Ollama chat | Ollama clients |
//! | `POST /api/generate` | Ollama generate | Ollama clients |
//! | `GET /api/tags` | Ollama model list | Ollama clients |
//! | `GET /api/version` | Ollama version | Ollama CLI |
//! | `POST /api/show` | Ollama model detail | Ollama CLI |
//! | `HEAD /` | Ollama probe | Ollama CLI |
//! | `POST /v1/systemone` | System One (pertanyaan `choice`) | Kev, Jev |
//! | `GET /health` | status | load balancer |
//!
//! Masukan berupa teks yang memuat satu baris JSON dengan 30 angka:
//! `{"features": [...]}` atau array angka langsung. Teks boleh berupa
//! `prompt` (completions, generate) atau isi pesan (chat, messages).
//!
//! Ini bukan model bahasa. Server tidak menghasilkan teks bebas: jawabannya
//! selalu nama kelas dari bundle, dengan probabilitasnya ikut dikirim.

#![forbid(unsafe_code)]

use crate::http::Response;
use crate::{escape, evaluate_line, Bundle};
use jeumpa_onnx::{parse_json, Json};
use std::time::{SystemTime, UNIX_EPOCH};

/// Jalur yang dikenal lapisan ini.
pub const ROUTES: [&str; 12] = [
    "/",
    "/v1/models",
    "/v1/chat/completions",
    "/v1/completions",
    "/v1/messages",
    "/v1/systemone",
    "/api/chat",
    "/api/generate",
    "/api/tags",
    "/api/version",
    "/api/show",
    "/health",
];

/// Nama model yang dipakai di semua balasan: `<nama model>-<sesi>`.
pub fn model_id(bundle: &Bundle) -> String {
    format!("{}-{}", bundle.name(), bundle.session())
}

/// Melayani satu rute kompatibilitas. `None` berarti jalur ini bukan
/// milik lapisan kompatibilitas.
pub fn dispatch(bundle: &Bundle, method: &str, path: &str, body: &[u8]) -> Option<Response> {
    if !ROUTES.contains(&path) {
        return None;
    }
    let mut body_json: Option<Json> = None;
    // `/api/show` menerima badan JSON, tetapi tidak wajib: pemanggil lama
    // boleh mengirim badan kosong dan tetap mendapat detail model.
    if method == "POST" && path != "/api/show" {
        let text = match std::str::from_utf8(body) {
            Ok(text) => text,
            Err(_) => return Some(Response::error(400, "Bad Request", "body is not UTF-8")),
        };
        match parse_json(text.trim()) {
            Ok(json) => body_json = Some(json),
            Err(_) => return Some(Response::error(400, "Bad Request", "body is not JSON")),
        }
    }
    if method == "POST" && path == "/api/show" && !body.is_empty() {
        let text = match std::str::from_utf8(body) {
            Ok(text) => text,
            Err(_) => return Some(Response::error(400, "Bad Request", "body is not UTF-8")),
        };
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            match parse_json(trimmed) {
                Ok(json) => body_json = Some(json),
                Err(_) => return Some(Response::error(400, "Bad Request", "body is not JSON")),
            }
        }
    }

    match (method, path) {
        ("HEAD", "/") | ("GET", "/") => Some(Response {
            status: 200,
            reason: "OK",
            body: "Ollama is running\n".to_string(),
            content_type: "text/plain",
        }),
        ("GET", "/health") => Some(Response::json(
            200,
            "OK",
            "{\"status\":\"ok\",\"model\":\"".to_string() + &escape(&model_id(bundle)) + "\"}\n",
        )),
        ("GET", "/v1/models") => Some(openai_models(bundle)),
        ("GET", "/api/tags") => Some(ollama_tags(bundle)),
        ("GET", "/api/version") => Some(Response::json(
            200,
            "OK",
            format!("{{\"version\":\"{}\"}}\n", env!("CARGO_PKG_VERSION")),
        )),
        ("POST", "/api/show") => Some(ollama_show(bundle)),
        ("POST", "/v1/chat/completions") => Some(openai_chat(bundle, body_json.as_ref()?)),
        ("POST", "/v1/completions") => Some(openai_completion(bundle, body_json.as_ref()?)),
        ("POST", "/v1/messages") => Some(anthropic_messages(bundle, body_json.as_ref()?)),
        ("POST", "/v1/systemone") => Some(system_one(bundle, body_json.as_ref()?)),
        ("POST", "/api/chat") => Some(ollama_chat(bundle, body_json.as_ref()?)),
        ("POST", "/api/generate") => Some(ollama_generate(bundle, body_json.as_ref()?)),
        _ => Some(Response::error(
            405,
            "Method Not Allowed",
            "this route is known, but not with this method",
        )),
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

/// Mengambil 30 angka dari teks bebas: seluruh teks, lalu potongan JSON
/// pertama di dalamnya.
fn features_from_text(bundle: &Bundle, text: &str) -> Result<crate::Report, String> {
    let trimmed = text.trim();
    if let Ok(report) = evaluate_line(bundle, trimmed) {
        return Ok(report);
    }
    if let Some(slice) = json_slice(trimmed) {
        return evaluate_line(bundle, slice);
    }
    Err(format!(
        "no features found; send one JSON line with {} numbers, for example {{\"features\": [...]}}",
        bundle.features()
    ))
}

/// Potongan teks dari `{` pertama sampai `}` terakhir, atau `[` sampai `]`.
fn json_slice(text: &str) -> Option<&str> {
    let object = text.find('{').zip(text.rfind('}'));
    let array = text.find('[').zip(text.rfind(']'));
    match (object, array) {
        (Some((start, _)), Some((astart, aend))) if astart < start => Some(&text[astart..=aend]),
        (Some((start, end)), _) => Some(&text[start..=end]),
        (None, Some((start, end))) => Some(&text[start..=end]),
        (None, None) => None,
    }
}

/// Mencari baris fitur di semua pesan, dari pesan terakhir ke pesan pertama.
///
/// Agen seperti ZeroClaw mengirim system prompt panjang dan kadang menambah
/// pesan penutup, jadi pesan terakhir belum tentu yang berisi angka.
fn messages_text(bundle: &Bundle, messages: &[Json]) -> Result<crate::Report, String> {
    let mut last_error =
        String::from("no message content to read; put the JSON line in the user message");
    for message in messages.iter().rev() {
        let Some(content) = message.get("content") else {
            continue;
        };
        let texts: Vec<String> = match content {
            Json::String(text) => vec![text.clone()],
            Json::Array(blocks) => blocks
                .iter()
                .filter_map(|block| block.get("text").and_then(Json::as_str))
                .map(str::to_string)
                .collect(),
            _ => Vec::new(),
        };
        for text in texts {
            match features_from_text(bundle, &text) {
                Ok(report) => return Ok(report),
                Err(message) => last_error = message,
            }
        }
    }
    Err(last_error)
}

fn openai_models(bundle: &Bundle) -> Response {
    let body = format!(
        "{{\"object\":\"list\",\"data\":[{{\"id\":\"{}\",\"object\":\"model\",\"created\":0,\"owned_by\":\"jeumpa\"}}]}}\n",
        escape(&model_id(bundle))
    );
    Response::json(200, "OK", body)
}

fn openai_chat(bundle: &Bundle, body: &Json) -> Response {
    let messages = match body.get("messages").and_then(Json::as_array) {
        Some(messages) => messages,
        None => return Response::error(400, "Bad Request", "messages is required"),
    };
    let report = match messages_text(bundle, messages) {
        Ok(report) => report,
        Err(message) => return Response::error(400, "Bad Request", &message),
    };
    let stream = body.get("stream").and_then(Json::as_bool).unwrap_or(false);
    let id = format!("chatcmpl-{}", now());
    let detail = jeumpa_detail(bundle, &report);
    if stream {
        let chunk = format!(
            "data: {{\"id\":\"{id}\",\"object\":\"chat.completion.chunk\",\"created\":{},\"model\":\"{}\",\"choices\":[{{\"index\":0,\"delta\":{{\"role\":\"assistant\",\"content\":\"{}\"}},\"finish_reason\":null}}]}}\n\ndata: {{\"id\":\"{id}\",\"object\":\"chat.completion.chunk\",\"created\":{},\"model\":\"{}\",\"choices\":[{{\"index\":0,\"delta\":{{}},\"finish_reason\":\"stop\"}}]}}\n\ndata: [DONE]\n\n",
            now(),
            escape(&model_id(bundle)),
            escape(&report.label),
            now(),
            escape(&model_id(bundle))
        );
        return Response::stream(200, "OK", chunk);
    }
    let body = format!(
        "{{\"id\":\"{id}\",\"object\":\"chat.completion\",\"created\":{},\"model\":\"{}\",\"choices\":[{{\"index\":0,\"message\":{{\"role\":\"assistant\",\"content\":\"{}\"}},\"finish_reason\":\"stop\"}}],\"usage\":{{\"prompt_tokens\":{},\"completion_tokens\":1,\"total_tokens\":{}}},\"jeumpa\":{detail}}}\n",
        now(),
        escape(&model_id(bundle)),
        escape(&report.label),
        bundle.features(),
        bundle.features() + 1
    );
    Response::json(200, "OK", body)
}

fn openai_completion(bundle: &Bundle, body: &Json) -> Response {
    let prompt = match body.get("prompt") {
        Some(Json::String(text)) => text.clone(),
        Some(Json::Array(items)) => items
            .first()
            .and_then(Json::as_str)
            .unwrap_or_default()
            .to_string(),
        _ => return Response::error(400, "Bad Request", "prompt is required"),
    };
    let report = match features_from_text(bundle, &prompt) {
        Ok(report) => report,
        Err(message) => return Response::error(400, "Bad Request", &message),
    };
    let body = format!(
        "{{\"id\":\"cmpl-{}\",\"object\":\"text_completion\",\"created\":{},\"model\":\"{}\",\"choices\":[{{\"text\":\"{}\",\"index\":0,\"finish_reason\":\"stop\",\"logprobs\":null}}],\"usage\":{{\"prompt_tokens\":{},\"completion_tokens\":1,\"total_tokens\":{}}},\"jeumpa\":{}}}\n",
        now(),
        now(),
        escape(&model_id(bundle)),
        escape(&report.label),
        bundle.features(),
        bundle.features() + 1,
        jeumpa_detail(bundle, &report)
    );
    Response::json(200, "OK", body)
}

fn anthropic_messages(bundle: &Bundle, body: &Json) -> Response {
    let messages = match body.get("messages").and_then(Json::as_array) {
        Some(messages) => messages,
        None => return Response::error(400, "Bad Request", "messages is required"),
    };
    let report = match messages_text(bundle, messages) {
        Ok(report) => report,
        Err(message) => return Response::error(400, "Bad Request", &message),
    };
    let body = format!(
        "{{\"id\":\"msg_{}\",\"type\":\"message\",\"role\":\"assistant\",\"model\":\"{}\",\"content\":[{{\"type\":\"text\",\"text\":\"{}\"}}],\"stop_reason\":\"end_turn\",\"stop_sequence\":null,\"usage\":{{\"input_tokens\":{},\"output_tokens\":1}},\"jeumpa\":{}}}\n",
        now(),
        escape(&model_id(bundle)),
        escape(&report.label),
        bundle.features(),
        jeumpa_detail(bundle, &report)
    );
    Response::json(200, "OK", body)
}

/// Balasan galat berbetuk System One: `{"detail": "..."}`.
fn bad_request(detail: &str) -> Response {
    Response::json(
        400,
        "Bad Request",
        format!("{{\"detail\":\"{}\"}}\n", escape(detail)),
    )
}

/// `POST /v1/systemone` — bentuk yang dipakai Kev (Apache-2.0) dan Jev.
///
/// Yang dijawab hanya pertanyaan `choice`: pilihan dari `criteria` dipetakan
/// ke kelas bundle, lalu probabilitasnya dinormalkan ulang atas kelas yang
/// disebut. Pertanyaan `noul`, `score`, dan `box` butuh jawaban bebas konteks
/// yang tidak dimiliki model 62 parameter ini, jadi dijawab `400`.
///
/// `state` harus berupa teks yang memuat satu baris JSON berisi angka fitur,
/// sama seperti rute lain di lapisan ini.
fn system_one(bundle: &Bundle, body: &Json) -> Response {
    let state = match body.get("state") {
        Some(Json::String(text)) => text.clone(),
        Some(_) => {
            return bad_request(
                "state must be a string that holds one JSON line of feature numbers",
            )
        }
        None => return bad_request("state is required"),
    };
    let questions = match body.get("questions") {
        Some(Json::Object(map)) if !map.is_empty() => map.clone(),
        _ => return bad_request("questions must be an object with at least one question"),
    };
    let report = match features_from_text(bundle, &state) {
        Ok(report) => report,
        Err(detail) => return bad_request(&detail),
    };
    let mut answers: Vec<String> = Vec::new();
    for (name, question) in &questions {
        let kind = question.get("type").and_then(Json::as_str).unwrap_or("");
        if kind != "choice" {
            return bad_request(&format!(
                "question `{name}` has type `{kind}`; this bundle answers `choice` questions only, over the classes {}",
                class_list(bundle)
            ));
        }
        let choices = match choice_names(question.get("criteria")) {
            Ok(choices) => choices,
            Err(detail) => return bad_request(&format!("question `{name}`: {detail}")),
        };
        match choice_answer(bundle, &report, &choices) {
            Ok(answer) => answers.push(format!("\"{}\":{}", escape(name), answer)),
            Err(detail) => return bad_request(&format!("question `{name}`: {detail}")),
        }
    }
    let body = format!(
        "{{\"model\":\"{}\",\"answers\":{{{}}},\"usage\":{{\"input_tokens\":{},\"output_tokens\":{}}},\"jeumpa\":{}}}\n",
        escape(&model_id(bundle)),
        answers.join(","),
        bundle.features(),
        questions.len(),
        jeumpa_detail(bundle, &report)
    );
    Response::json(200, "OK", body)
}

/// Nama kelas bundle sebagai daftar untuk pesan galat.
fn class_list(bundle: &Bundle) -> String {
    bundle
        .classes()
        .iter()
        .map(|name| format!("`{name}`"))
        .collect::<Vec<String>>()
        .join(", ")
}

/// Pilihan dari `criteria`: array nama, objek `{"choices": [...]}`, atau
/// objek yang kuncinya nama pilihan.
fn choice_names(criteria: Option<&Json>) -> Result<Vec<String>, String> {
    let criteria = match criteria {
        Some(criteria) => criteria,
        None => return Err(String::from("criteria with the choices is required")),
    };
    let names: Vec<String> = match criteria {
        Json::Array(items) => items
            .iter()
            .map(|item| {
                item.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| String::from("every choice must be a string"))
            })
            .collect::<Result<Vec<String>, String>>()?,
        Json::Object(map) => match map.get("choices") {
            Some(choices) => choice_names(Some(choices))?,
            None => map.keys().cloned().collect(),
        },
        _ => return Err(String::from("criteria must be an array or an object")),
    };
    if names.is_empty() {
        return Err(String::from("criteria has no choices"));
    }
    Ok(names)
}

/// Satu jawaban `choice`: pilihan dengan probabilitas terbesar di antara
/// pilihan yang disebut, dengan probabilitas yang dinormalkan ulang.
fn choice_answer(
    bundle: &Bundle,
    report: &crate::Report,
    choices: &[String],
) -> Result<String, String> {
    let classes = bundle.classes();
    let mut matched: Vec<(String, f32)> = Vec::new();
    for choice in choices {
        let index = classes
            .iter()
            .position(|class| class.eq_ignore_ascii_case(choice))
            .ok_or_else(|| {
                format!(
                    "choice `{choice}` is not a class of this bundle; classes are {}",
                    class_list(bundle)
                )
            })?;
        matched.push((choice.clone(), report.probabilities[index]));
    }
    let total: f32 = matched.iter().map(|(_, probability)| *probability).sum();
    if total <= 0.0 || !total.is_finite() {
        return Err(format!(
            "the choices name no class with a positive probability; classes are {}",
            class_list(bundle)
        ));
    }
    let mut best = &matched[0];
    for entry in &matched {
        if entry.1 > best.1 {
            best = entry;
        }
    }
    let probabilities: Vec<String> = matched
        .iter()
        .map(|(name, probability)| {
            format!(
                "\"{}\":{}",
                escape(name),
                crate::format_probability(probability / total)
            )
        })
        .collect();
    Ok(format!(
        "{{\"type\":\"choice\",\"choice\":\"{}\",\"confidence\":{},\"probabilities\":{{{}}}}}",
        escape(&best.0),
        crate::format_probability(best.1 / total),
        probabilities.join(",")
    ))
}

fn ollama_tags(bundle: &Bundle) -> Response {
    let body = format!(
        "{{\"models\":[{{\"name\":\"{}\",\"model\":\"{}\",\"modified_at\":\"1970-01-01T00:00:00Z\",\"size\":0,\"digest\":\"jeumpa-bundle-v1\",\"details\":{{\"format\":\"onnx\",\"family\":\"jeumpa\",\"families\":[\"jeumpa\"],\"parameter_size\":\"0\",\"quantization_level\":\"none\"}}}}]}}\n",
        escape(&model_id(bundle)),
        escape(&model_id(bundle))
    );
    Response::json(200, "OK", body)
}

fn ollama_show(bundle: &Bundle) -> Response {
    let temperature = bundle.temperature();
    let body = format!(
        "{{\"modelfile\":\"# Modelfile generated by jeumpa\\nFROM {}\\n\",\"parameters\":\"temperature {}\",\"template\":\"{{{{ .Prompt }}}}\",\"details\":{{\"parent_model\":\"\",\"format\":\"onnx\",\"family\":\"{}\",\"families\":[\"{}\"],\"parameter_size\":\"{}\",\"quantization_level\":\"none\"}},\"model_info\":{{\"jeumpa.model\":\"{}\",\"jeumpa.session\":\"{}\",\"jeumpa.features\":{},\"jeumpa.classes\":{}}},\"capabilities\":[\"completion\"],\"modified_at\":\"{}\"}}\n",
        escape(&model_id(bundle)),
        temperature,
        escape(bundle.name()),
        escape(bundle.name()),
        bundle.features(),
        escape(bundle.name()),
        escape(bundle.session()),
        bundle.features(),
        bundle.classes().len(),
        iso_now()
    );
    Response::json(200, "OK", body)
}

fn ollama_chat(bundle: &Bundle, body: &Json) -> Response {
    let messages = match body.get("messages").and_then(Json::as_array) {
        Some(messages) => messages,
        None => return Response::error(400, "Bad Request", "messages is required"),
    };
    let report = match messages_text(bundle, messages) {
        Ok(report) => report,
        Err(message) => return Response::error(400, "Bad Request", &message),
    };
    let stream = body.get("stream").and_then(Json::as_bool).unwrap_or(true);
    let head = format!(
        "{{\"model\":\"{}\",\"created_at\":\"{}\",\"message\":{{\"role\":\"assistant\",\"content\":\"{}\"}},\"done\":{}",
        escape(&model_id(bundle)),
        iso_now(),
        escape(&report.label),
        if stream { "false" } else { "true" }
    );
    if stream {
        let tail = format!(
            ",\"done_reason\":\"stop\",\"prompt_eval_count\":{},\"eval_count\":1,\"jeumpa\":{}",
            bundle.features(),
            jeumpa_detail(bundle, &report)
        );
        let final_line = format!(
            "{{\"model\":\"{}\",\"created_at\":\"{}\",\"message\":{{\"role\":\"assistant\",\"content\":\"\"}},\"done\":true{tail}}}\n",
            escape(&model_id(bundle)),
            iso_now()
        );
        return Response::ndjson(200, "OK", format!("{head}}}\n{final_line}"));
    }
    let body = format!(
        "{head},\"done_reason\":\"stop\",\"prompt_eval_count\":{},\"eval_count\":1,\"jeumpa\":{}}}\n",
        bundle.features(),
        jeumpa_detail(bundle, &report)
    );
    Response::json(200, "OK", body)
}

fn ollama_generate(bundle: &Bundle, body: &Json) -> Response {
    let prompt = match body.get("prompt").and_then(Json::as_str) {
        Some(text) => text.to_string(),
        None => return Response::error(400, "Bad Request", "prompt is required"),
    };
    let report = match features_from_text(bundle, &prompt) {
        Ok(report) => report,
        Err(message) => return Response::error(400, "Bad Request", &message),
    };
    let stream = body.get("stream").and_then(Json::as_bool).unwrap_or(true);
    let head = format!(
        "{{\"model\":\"{}\",\"created_at\":\"{}\",\"response\":\"{}\",\"done\":{}",
        escape(&model_id(bundle)),
        iso_now(),
        escape(&report.label),
        if stream { "false" } else { "true" }
    );
    let tail = format!(
        ",\"done_reason\":\"stop\",\"prompt_eval_count\":{},\"eval_count\":1,\"jeumpa\":{}}}",
        bundle.features(),
        jeumpa_detail(bundle, &report)
    );
    if stream {
        let final_line = format!(
            "{{\"model\":\"{}\",\"created_at\":\"{}\",\"response\":\"\",\"done\":true}}\n",
            escape(&model_id(bundle)),
            iso_now()
        );
        return Response::ndjson(200, "OK", format!("{head}{tail}\n{final_line}"));
    }
    Response::json(200, "OK", format!("{head}{tail}\n"))
}

/// Bagian tambahan yang sama di semua bentuk balasan.
fn jeumpa_detail(bundle: &Bundle, report: &crate::Report) -> String {
    let probabilities: Vec<String> = report
        .probabilities
        .iter()
        .map(|value| crate::format_probability(*value))
        .collect();
    let classes: Vec<String> = bundle
        .classes()
        .iter()
        .map(|name| format!("\"{}\"", escape(name)))
        .collect();
    format!(
        "{{\"model\":\"{}\",\"session\":\"{}\",\"kind\":\"{}\",\"classes\":[{}],\"probabilities\":[{}],\"prediction\":\"{}\",\"prediction_index\":{},\"temperature\":{}}}",
        escape(bundle.name()),
        escape(bundle.session()),
        escape(bundle.kind()),
        classes.join(","),
        probabilities.join(","),
        escape(&report.label),
        report.index,
        bundle.temperature()
    )
}

fn iso_now() -> String {
    // Cukup untuk klien yang hanya menampilkan waktu; bukan kalender lengkap.
    let seconds = now();
    let days = seconds / 86_400;
    let time = seconds % 86_400;
    format!(
        "{}T{:02}:{:02}:{:02}Z",
        civil_from_days(days as i64),
        time / 3600,
        (time % 3600) / 60,
        time % 60
    )
}

/// Tanggal UTC dari jumlah hari sejak 1970-01-01 (algoritma Howard Hinnant).
fn civil_from_days(days: i64) -> String {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    format!("{year:04}-{month:02}-{day:02}")
}
