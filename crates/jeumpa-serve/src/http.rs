//! Endpoint HTTP kecil di atas `Bundle::predict`.
//!
//! Satu permintaan membawa satu baris JSON, satu balasan membawa satu objek
//! JSON. Tidak ada kerangka kerja dan tidak ada dependensi baru: server
//! memakai `std::net`. Hanya `POST /predict` yang dilayani.
//!
//! ```text
//! POST /predict HTTP/1.1
//! Content-Length: 30
//!
//! {"features": [17.99, 10.38, 122.8, ...]}
//! ```
//!
//! Balasan `200` berisi objek yang sama dengan keluaran CLI. Masukan buruk
//! dijawab `400`, badan terlalu besar `413`, metode salah `405`, jalur salah
//! `404`. Server menutup koneksi setelah satu permintaan, melayani setiap
//! koneksi di utasnya sendiri, dan tidak memanggil jaringan keluar maupun LLM.
//!
//! `POST /decision` memakai baris masukan yang sama, tetapi balasannya objek
//! keputusan sesuai `schemas/decision.schema.json` (sama dengan CLI
//! `jeumpa-serve decide`). Kunci `threshold` (0–1) dan `no_abstain` (bool)
//! boleh ada di badan untuk mengubah policy; keduanya opsional.
//! `POST /v1/decide` adalah nama berversi untuk balasan yang sama; envelope
//! `state`/`question` di `docs/api.md` belum diterapkan.
//!
//! Bila server dijalankan dengan kunci API (`--api-key` atau `JEUMPA_API_KEY`),
//! setiap permintaan selain `GET /health` harus membawa
//! `Authorization: Bearer <kunci>` atau `X-API-Key: <kunci>`. Tanpa kunci yang
//! cocok, balasannya `401`. Tanpa kunci API, endpoint tetap terbuka seperti
//! sebelumnya, jadi pemakaian di mesin sendiri tidak berubah.

#![forbid(unsafe_code)]

use crate::compat;
use crate::decide::{decide_line, DecideOptions};
use crate::learn::{Learning, Outcome};
use crate::{escape, predict_line, Bundle};
use jeumpa_onnx::{parse_json, Json};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::time::{Duration, Instant};

/// Batas badan permintaan. Satu baris 30 angka jauh di bawah angka ini,
/// tetapi agen seperti ZeroClaw mengirim system prompt puluhan kilobyte.
pub const MAX_BODY_BYTES: usize = 1024 * 1024;

/// Batas tunggu baca dan tulis per koneksi.
const IO_TIMEOUT: Duration = Duration::from_secs(5);

/// Balasan HTTP yang sudah siap dikirim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    /// Kode status, misalnya `200`.
    pub status: u16,
    /// Alasan status, misalnya `OK`.
    pub reason: &'static str,
    /// Badan balasan.
    pub body: String,
    /// Tipe isi balasan.
    pub content_type: &'static str,
}

impl Response {
    pub(crate) fn json(status: u16, reason: &'static str, body: String) -> Self {
        Self {
            status,
            reason,
            body,
            content_type: "application/json",
        }
    }

    pub(crate) fn error(status: u16, reason: &'static str, message: &str) -> Self {
        Self::json(
            status,
            reason,
            format!("{{\"error\":\"{}\"}}\n", escape(message)),
        )
    }

    /// Balasan bertahap ala OpenAI.
    pub(crate) fn stream(status: u16, reason: &'static str, body: String) -> Self {
        Self {
            status,
            reason,
            body,
            content_type: "text/event-stream",
        }
    }

    /// Balasan bertahap ala Ollama.
    pub(crate) fn ndjson(status: u16, reason: &'static str, body: String) -> Self {
        Self {
            status,
            reason,
            body,
            content_type: "application/x-ndjson",
        }
    }

    /// Balasan lengkap sebagai byte siap kirim.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut head = format!(
            "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n",
            self.status,
            self.reason,
            self.content_type,
            self.body.len()
        );
        if self.status == 405 {
            head.push_str("Allow: POST\r\n");
        }
        if self.status == 401 {
            head.push_str("WWW-Authenticate: Bearer\r\n");
        }
        head.push_str("\r\n");
        head.push_str(&self.body);
        head.into_bytes()
    }
}

/// Menghasilkan balasan untuk satu permintaan mentah, tanpa mencatat.
pub fn handle(bundle: &Bundle, request: &[u8]) -> Response {
    handle_authorized(bundle, request, None, None)
}

/// Seperti [`handle`], tetapi juga mencatat interaksi bila belajar dinyalakan.
///
/// Fungsi ini murni terhadap soket: tidak membuka koneksi, sehingga bisa
/// dites langsung.
pub fn handle_with(bundle: &Bundle, request: &[u8], learning: Option<&Learning>) -> Response {
    handle_authorized(bundle, request, learning, None)
}

/// Seperti [`handle_with`], dengan pemeriksaan kunci API.
///
/// Bila `api_key` bernilai `Some`, setiap permintaan selain `GET /health`
/// harus membawa `Authorization: Bearer <kunci>` atau `X-API-Key: <kunci>`.
/// Kunci yang hilang atau salah dijawab `401` dengan kepala
/// `WWW-Authenticate: Bearer`. `GET /health` tetap terbuka supaya pemeriksa
/// liveness host bisa memanggilnya tanpa kunci.
pub fn handle_authorized(
    bundle: &Bundle,
    request: &[u8],
    learning: Option<&Learning>,
    api_key: Option<&str>,
) -> Response {
    let Some(head_end) = find_head_end(request) else {
        return Response::error(400, "Bad Request", "incomplete request head");
    };
    let head = String::from_utf8_lossy(&request[..head_end]);
    let request_line = head.split("\r\n").next().unwrap_or_default();
    let mut parts = request_line.split(' ');
    let method = parts.next().unwrap_or_default();
    let path_field = parts.next().unwrap_or_default();
    if method.is_empty() || path_field.is_empty() {
        return Response::error(400, "Bad Request", "malformed request line");
    }
    let path = path_field.split('?').next().unwrap_or(path_field);

    if let Some(expected) = api_key {
        if path != "/health" && !key_matches(&head, expected) {
            return Response::error(
                401,
                "Unauthorized",
                "missing or wrong API key; send `Authorization: Bearer <key>` or `X-API-Key: <key>`",
            );
        }
    }

    if let Some(response) = compat::dispatch(bundle, method, path, &request[head_end..]) {
        if !response.body.ends_with('\n') {
            return Response::json(
                response.status,
                response.reason,
                format!("{}\n", response.body),
            );
        }
        return response;
    }

    if let Some(response) = learn_route(bundle, learning, method, path, &request[head_end..]) {
        return response;
    }

    if path == "/decision" || path == "/v1/decide" {
        if method != "POST" {
            return Response::error(405, "Method Not Allowed", "use POST");
        }
        let text = match read_body(&head, &request[head_end..]) {
            Ok(text) => text,
            Err(response) => return response,
        };
        return decision_route(bundle, text);
    }

    if path != "/predict" {
        return Response::error(
            404,
            "Not Found",
            "unknown path, use /predict, /decision or /v1/decide",
        );
    }
    if method != "POST" {
        return Response::error(405, "Method Not Allowed", "use POST");
    }
    let text = match read_body(&head, &request[head_end..]) {
        Ok(text) => text,
        Err(response) => return response,
    };
    let started = Instant::now();
    let outcome = predict_line(bundle, text);
    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    if let Some(learning) = learning {
        if let Ok(ref json) = outcome {
            if let Ok(features) = crate::parse_features(text, bundle.features()) {
                let prediction = parse_json(json).ok().and_then(|parsed| {
                    parsed
                        .get("prediction")
                        .and_then(Json::as_str)
                        .map(str::to_string)
                });
                learning.record(
                    &features,
                    prediction.as_deref(),
                    None,
                    elapsed_ms,
                    "predict",
                );
            }
        }
    }
    match outcome {
        Ok(json) => Response::json(200, "OK", format!("{json}\n")),
        Err(message) => Response::error(400, "Bad Request", &message),
    }
}

/// Kunci yang dikirim klien, dari `Authorization: Bearer` atau `X-API-Key`.
fn presented_key(head: &str) -> Option<&str> {
    let mut found: Option<&str> = None;
    for header in head.split("\r\n").skip(1) {
        let Some((name, value)) = header.split_once(':') else {
            continue;
        };
        let value = value.trim();
        if name.trim().eq_ignore_ascii_case("x-api-key") {
            found = Some(value);
        } else if name.trim().eq_ignore_ascii_case("authorization") {
            let bytes = value.as_bytes();
            if bytes.len() > 7 && bytes[..7].eq_ignore_ascii_case(b"Bearer ") {
                found = Some(value[7..].trim());
            }
        }
    }
    found.filter(|key| !key.is_empty())
}

/// Apakah permintaan membawa kunci yang sama dengan `expected`.
fn key_matches(head: &str, expected: &str) -> bool {
    presented_key(head).is_some_and(|presented| constant_time_eq(presented, expected))
}

/// Perbandingan yang tidak berhenti di byte pertama yang berbeda.
///
/// Panjang kunci masih terlihat dari waktu jawab; yang dicegah adalah
/// kebocoran isi kunci lewat waktu jawab.
fn constant_time_eq(left: &str, right: &str) -> bool {
    let (left, right) = (left.as_bytes(), right.as_bytes());
    if left.len() != right.len() {
        return false;
    }
    let mut difference = 0u8;
    for (a, b) in left.iter().zip(right) {
        difference |= a ^ b;
    }
    difference == 0
}

/// Badan permintaan sebagai teks, atau balasan galat bila tidak sah.
fn read_body<'a>(head: &str, rest: &'a [u8]) -> Result<&'a str, Response> {
    let mut content_length: Option<usize> = None;
    for header in head.split("\r\n").skip(1) {
        let Some((name, value)) = header.split_once(':') else {
            continue;
        };
        if name.trim().eq_ignore_ascii_case("content-length") {
            match value.trim().parse::<usize>() {
                Ok(parsed) => content_length = Some(parsed),
                Err(_) => {
                    return Err(Response::error(
                        400,
                        "Bad Request",
                        "Content-Length is not a number",
                    ))
                }
            }
        }
    }
    let Some(length) = content_length else {
        return Err(Response::error(
            411,
            "Length Required",
            "POST needs Content-Length",
        ));
    };
    if length > MAX_BODY_BYTES {
        return Err(Response::error(
            413,
            "Payload Too Large",
            "body is too large",
        ));
    }
    if rest.len() < length {
        return Err(Response::error(
            400,
            "Bad Request",
            "body is shorter than Content-Length",
        ));
    }
    let text = match std::str::from_utf8(&rest[..length]) {
        Ok(text) => text.trim(),
        Err(_) => {
            return Err(Response::error(
                400,
                "Bad Request",
                "request body is not UTF-8",
            ))
        }
    };
    if text.is_empty() {
        return Err(Response::error(
            400,
            "Bad Request",
            "request body needs one JSON line",
        ));
    }
    Ok(text)
}

/// Policy dari badan permintaan. Kunci yang tidak ada memakai nilai bawaan.
fn decision_options(text: &str) -> Result<DecideOptions, String> {
    let mut options = DecideOptions::default();
    let Ok(json) = parse_json(text) else {
        // Bukan objek: `decide_line` yang melaporkan masukan tidak sah.
        return Ok(options);
    };
    if let Some(value) = json.get("threshold") {
        let threshold = value.as_f64().ok_or("`threshold` needs a number")? as f32;
        if !threshold.is_finite() || !(0.0..=1.0).contains(&threshold) {
            return Err(String::from(
                "`threshold` needs a finite number between 0 and 1",
            ));
        }
        options.threshold = threshold;
    }
    if let Some(value) = json.get("no_abstain") {
        options.allow_abstain = !value.as_bool().ok_or("`no_abstain` needs true or false")?;
    }
    Ok(options)
}

/// `POST /decision`: objek keputusan yang sudah diperiksa terhadap skema.
fn decision_route(bundle: &Bundle, text: &str) -> Response {
    let options = match decision_options(text) {
        Ok(options) => options,
        Err(message) => return Response::error(400, "Bad Request", &message),
    };
    match decide_line(bundle, text, &options) {
        Ok(json) => Response::json(200, "OK", format!("{json}\n")),
        Err(message) => Response::error(400, "Bad Request", &message),
    }
}

/// Rute belajar: `POST /feedback` dan `GET /learn/status`.
fn learn_route(
    bundle: &Bundle,
    learning: Option<&Learning>,
    method: &str,
    path: &str,
    body: &[u8],
) -> Option<Response> {
    match path {
        "/feedback" => Some(feedback(bundle, learning, method, body)),
        "/learn/status" => Some(learning_status(learning, method)),
        _ => None,
    }
}

fn feedback(bundle: &Bundle, learning: Option<&Learning>, method: &str, body: &[u8]) -> Response {
    if method != "POST" {
        return Response::error(405, "Method Not Allowed", "use POST");
    }
    let Some(learning) = learning else {
        return Response::error(
            503,
            "Service Unavailable",
            "learning is off; start the server with --data <dir>",
        );
    };
    if body.len() > MAX_BODY_BYTES {
        return Response::error(413, "Payload Too Large", "body is too large");
    }
    let text = match std::str::from_utf8(body) {
        Ok(text) => text.trim(),
        Err(_) => return Response::error(400, "Bad Request", "request body is not UTF-8"),
    };
    if text.is_empty() {
        return Response::error(400, "Bad Request", "request body needs one JSON line");
    }
    let features = match crate::parse_features(text, bundle.features()) {
        Ok(features) => features,
        Err(message) => return Response::error(400, "Bad Request", &message),
    };
    let json = match parse_json(text) {
        Ok(json) => json,
        Err(_) => return Response::error(400, "Bad Request", "input is not valid JSON"),
    };
    let Some(label) = json.get("label").and_then(Json::as_str) else {
        return Response::error(400, "Bad Request", "feedback needs a `label` string");
    };
    let prediction = json
        .get("prediction")
        .and_then(Json::as_str)
        .map(str::to_string);
    let outcome = learning.record(
        &features,
        prediction.as_deref(),
        Some(label),
        0.0,
        "feedback",
    );
    let (status, reason, detail) = match &outcome {
        Outcome::Rejected(message) => (400, "Bad Request", message.clone()),
        Outcome::Full(limit) => (
            429,
            "Too Many Requests",
            format!("dataset is full at {limit} records"),
        ),
        other => (200, "OK", other.as_str().to_string()),
    };
    let counts = learning.counts();
    let body = format!(
        "{{\"status\":\"{}\",\"detail\":\"{}\",\"records\":{},\"labelled\":{},\"duplicates\":{},\"conflicts\":{}}}\n",
        escape(outcome.as_str()),
        escape(&detail),
        counts.records,
        counts.labelled,
        counts.duplicates,
        counts.conflicts
    );
    Response::json(status, reason, body)
}

fn learning_status(learning: Option<&Learning>, method: &str) -> Response {
    if method != "GET" {
        return Response::error(405, "Method Not Allowed", "use GET");
    }
    match learning {
        Some(learning) => Response::json(200, "OK", format!("{}\n", learning.status_json())),
        None => Response::error(
            503,
            "Service Unavailable",
            "learning is off; start the server with --data <dir>",
        ),
    }
}

/// Indeks awal badan, atau `None` bila kepala permintaan belum lengkap.
fn find_head_end(request: &[u8]) -> Option<usize> {
    let windows = request.windows(4).position(|window| window == b"\r\n\r\n");
    if let Some(index) = windows {
        return Some(index + 4);
    }
    request
        .windows(2)
        .position(|window| window == b"\n\n")
        .map(|index| index + 2)
}

/// Melayani satu koneksi, lalu menutupnya.
pub fn serve_one(bundle: &Bundle, stream: &mut TcpStream) -> std::io::Result<()> {
    serve_one_authorized(bundle, stream, None, None)
}

/// Melayani satu koneksi dengan pencatatan bila belajar dinyalakan.
pub fn serve_one_with(
    bundle: &Bundle,
    stream: &mut TcpStream,
    learning: Option<&Learning>,
) -> std::io::Result<()> {
    serve_one_authorized(bundle, stream, learning, None)
}

/// Melayani satu koneksi, dengan kunci API bila `api_key` bernilai `Some`.
pub fn serve_one_authorized(
    bundle: &Bundle,
    stream: &mut TcpStream,
    learning: Option<&Learning>,
    api_key: Option<&str>,
) -> std::io::Result<()> {
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))?;
    let mut request = Vec::new();
    let mut buffer = [0u8; 4096];
    while request.len() <= MAX_BODY_BYTES + 8192 {
        if !request.is_empty() && body_complete(&request) {
            break;
        }
        let read = stream.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        request.extend_from_slice(&buffer[..read]);
    }
    let started = Instant::now();
    let response = handle_authorized(bundle, &request, learning, api_key);
    if let Some(learning) = learning {
        let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
        learning.observe(elapsed_ms, response.status < 500);
    }
    stream.write_all(&response.to_bytes())?;
    stream.flush()
}

fn body_complete(request: &[u8]) -> bool {
    let Some(head_end) = find_head_end(request) else {
        return false;
    };
    let head = String::from_utf8_lossy(&request[..head_end]);
    let mut length = None;
    for header in head.split("\r\n") {
        if let Some((name, value)) = header.split_once(':') {
            if name.trim().eq_ignore_ascii_case("content-length") {
                length = value.trim().parse::<usize>().ok();
            }
        }
    }
    match length {
        Some(length) => request.len().saturating_sub(head_end) >= length,
        None => true,
    }
}

/// Melayani koneksi sampai `limit` permintaan selesai atau `limit` bernilai
/// `None` (tanpa batas). Mengembalikan jumlah koneksi yang dilayani.
///
/// Setiap koneksi berjalan di utasnya sendiri, jadi koneksi yang lambat atau
/// diam tidak menahan koneksi lain. `Bundle` hanya dibaca saat melayani, jadi
/// aman dipakai bersama tanpa kunci. Jumlah utas tidak dibatasi; server ini
/// untuk satu host kecil, bukan penjaga gerbang.
pub fn serve(
    bundle: &Bundle,
    listener: TcpListener,
    limit: Option<usize>,
) -> std::io::Result<usize> {
    serve_with_key(bundle, listener, limit, None)
}

/// Seperti [`serve`], dengan kunci API untuk setiap koneksi.
pub fn serve_with_key(
    bundle: &Bundle,
    listener: TcpListener,
    limit: Option<usize>,
    api_key: Option<&str>,
) -> std::io::Result<usize> {
    let mut served = 0usize;
    let mut failure: Option<std::io::Error> = None;
    std::thread::scope(|scope| {
        let mut workers = Vec::new();
        loop {
            if limit.is_some_and(|limit| served >= limit) {
                break;
            }
            let (mut stream, _) = match listener.accept() {
                Ok(pair) => pair,
                Err(error) => {
                    failure = Some(error);
                    break;
                }
            };
            served += 1;
            workers.push(scope.spawn(move || {
                if let Err(error) = serve_one_authorized(bundle, &mut stream, None, api_key) {
                    eprintln!("jeumpa-serve: connection error: {error}");
                }
            }));
            // Buang utas yang sudah selesai supaya daftar tidak tumbuh terus.
            let mut index = 0;
            while index < workers.len() {
                if workers[index].is_finished() {
                    let worker = workers.swap_remove(index);
                    if worker.join().is_err() {
                        eprintln!("jeumpa-serve: connection thread panicked");
                    }
                } else {
                    index += 1;
                }
            }
        }
        for worker in workers {
            if worker.join().is_err() {
                eprintln!("jeumpa-serve: connection thread panicked");
            }
        }
    });
    match failure {
        Some(error) => Err(error),
        None => Ok(served),
    }
}

/// Melayani koneksi sambil mencatat, membuat checkpoint berkala, dan
/// memulihkan model bila latency atau galat melewati ambang.
///
/// Jalur ini tetap serial: ia mengubah `bundle` dan menulis checkpoint, jadi
/// satu koneksi diselesaikan sebelum yang berikutnya diterima.
///
/// Pemulihan menulis ulang `model.json`/`model.onnx` dari checkpoint terbaru
/// yang checksum-nya cocok, lalu memuat ulang bundle. Ini rollback ke model
/// yang pernah divalidasi, bukan perubahan bobot saat inference.
pub fn serve_learning(
    bundle: &mut Bundle,
    bundle_dir: &Path,
    listener: TcpListener,
    learning: &Learning,
    limit: Option<usize>,
) -> std::io::Result<usize> {
    serve_learning_with_key(bundle, bundle_dir, listener, learning, limit, None)
}

/// Seperti [`serve_learning`], dengan kunci API untuk setiap koneksi.
pub fn serve_learning_with_key(
    bundle: &mut Bundle,
    bundle_dir: &Path,
    listener: TcpListener,
    learning: &Learning,
    limit: Option<usize>,
    api_key: Option<&str>,
) -> std::io::Result<usize> {
    let mut served = 0usize;
    loop {
        if limit.is_some_and(|limit| served >= limit) {
            break;
        }
        let (mut stream, _) = listener.accept()?;
        if let Err(error) = serve_one_authorized(bundle, &mut stream, Some(learning), api_key) {
            eprintln!("jeumpa-serve: connection error: {error}");
        }
        served += 1;
        match learning.maybe_checkpoint() {
            Ok(Some(path)) => eprintln!("jeumpa-serve: checkpoint {}", path.display()),
            Ok(None) => {}
            Err(error) => eprintln!("jeumpa-serve: checkpoint failed: {error}"),
        }
        let Some(reason) = learning.needs_restore() else {
            continue;
        };
        eprintln!("jeumpa-serve: restore needed: {reason}");
        match learning.restore(None) {
            Ok(Some(report)) => match Bundle::load(bundle_dir) {
                Ok(fresh) => {
                    *bundle = fresh;
                    learning.reset_health();
                    eprintln!("jeumpa-serve: restored {}", report.checkpoint);
                }
                Err(error) => eprintln!(
                    "jeumpa-serve: restored the files, but the bundle did not load: {error}"
                ),
            },
            Ok(None) => eprintln!("jeumpa-serve: no intact checkpoint to restore"),
            Err(error) => eprintln!("jeumpa-serve: restore failed: {error}"),
        }
    }
    Ok(served)
}
