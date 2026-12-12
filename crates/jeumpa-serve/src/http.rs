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
//! `404`. Server menutup koneksi setelah satu permintaan dan tidak memanggil
//! jaringan keluar maupun LLM.

#![forbid(unsafe_code)]

use crate::compat;
use crate::{escape, predict_line, Bundle};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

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
        head.push_str("\r\n");
        head.push_str(&self.body);
        head.into_bytes()
    }
}

/// Menghasilkan balasan untuk satu permintaan mentah.
///
/// Fungsi ini murni: tidak membuka soket, sehingga bisa dites langsung.
pub fn handle(bundle: &Bundle, request: &[u8]) -> Response {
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

    if path != "/predict" {
        return Response::error(404, "Not Found", "unknown path, use /predict");
    }
    if method != "POST" {
        return Response::error(405, "Method Not Allowed", "use POST");
    }

    let mut content_length: Option<usize> = None;
    for header in head.split("\r\n").skip(1) {
        let Some((name, value)) = header.split_once(':') else {
            continue;
        };
        if name.trim().eq_ignore_ascii_case("content-length") {
            match value.trim().parse::<usize>() {
                Ok(parsed) => content_length = Some(parsed),
                Err(_) => {
                    return Response::error(400, "Bad Request", "Content-Length is not a number")
                }
            }
        }
    }
    let Some(length) = content_length else {
        return Response::error(411, "Length Required", "POST needs Content-Length");
    };
    if length > MAX_BODY_BYTES {
        return Response::error(413, "Payload Too Large", "body is too large");
    }
    let body = &request[head_end..];
    if body.len() < length {
        return Response::error(400, "Bad Request", "body is shorter than Content-Length");
    }
    let body = &body[..length];

    let text = match std::str::from_utf8(body) {
        Ok(text) => text.trim(),
        Err(_) => return Response::error(400, "Bad Request", "request body is not UTF-8"),
    };
    if text.is_empty() {
        return Response::error(400, "Bad Request", "request body needs one JSON line");
    }
    match predict_line(bundle, text) {
        Ok(json) => Response::json(200, "OK", format!("{json}\n")),
        Err(message) => Response::error(400, "Bad Request", &message),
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
    let response = handle(bundle, &request);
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
/// `None` (tanpa batas). Mengembalikan jumlah permintaan yang dilayani.
pub fn serve(
    bundle: &Bundle,
    listener: TcpListener,
    limit: Option<usize>,
) -> std::io::Result<usize> {
    let mut served = 0usize;
    loop {
        if limit.is_some_and(|limit| served >= limit) {
            break;
        }
        let (mut stream, _) = listener.accept()?;
        if let Err(error) = serve_one(bundle, &mut stream) {
            eprintln!("jeumpa-serve: connection error: {error}");
        }
        served += 1;
    }
    Ok(served)
}
