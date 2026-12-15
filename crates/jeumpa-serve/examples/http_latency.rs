//! Harness latensi HTTP `jeumpa-serve`.
//!
//! Server release dijalankan sebagai proses anak pada `127.0.0.1:0` (port
//! dipilih sistem), lalu harness mengirim permintaan HTTP sungguhan lewat
//! `std::net::TcpStream`:
//!
//! 1. **Satu permintaan**: satu permintaan selesai sebelum yang berikutnya.
//! 2. **Dua permintaan bersamaan**: dua utas klien menunggu di barrier yang
//!    sama, lalu masing-masing mengirim satu permintaan. Latensi per
//!    permintaan dan waktu dinding pasangan dicatat.
//!
//! Usage: `http_latency [out_dir]`, default `runs/029-http-latency`.
//! Menulis `<out_dir>/metrics.json`; angka waktu tidak pernah dikarang.

use jeumpa_serve::Bundle;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Barrier;
use std::time::{Duration, Instant};

const DEFAULT_OUT: &str = "runs/029-http-latency";
const SINGLE_SAMPLES: usize = 200;
const PAIR_SAMPLES: usize = 100;
const WARMUP: usize = 20;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repository root")
}

fn git_sha(root: &Path) -> String {
    let git = root.join(".git");
    let head = fs::read_to_string(git.join("HEAD")).unwrap_or_default();
    let head = head.trim();
    if let Some(name) = head.strip_prefix("ref: ") {
        if let Ok(sha) = fs::read_to_string(git.join(name)) {
            return sha.trim().to_string();
        }
        if let Ok(packed) = fs::read_to_string(git.join("packed-refs")) {
            for line in packed.lines() {
                if let Some((sha, reference)) = line.split_once(' ') {
                    if reference == name {
                        return sha.to_string();
                    }
                }
            }
        }
    }
    head.to_string()
}

/// Satu baris fixture: nilai standar dikembalikan ke skala asli.
fn fixture_line(bundle: &Bundle) -> String {
    let (mean, std) = bundle.preprocessing();
    let text = fs::read_to_string(repo_root().join("runs/003-onnx-parity/fixture.json"))
        .expect("read fixture");
    let json = jeumpa_onnx::parse_json(&text).expect("fixture json");
    let rows = json
        .get("rows")
        .and_then(jeumpa_onnx::Json::as_array)
        .expect("rows");
    let stored = rows[0]
        .get("features")
        .and_then(jeumpa_onnx::Json::as_array)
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

struct Samples {
    values: Vec<f64>,
}

impl Samples {
    fn new() -> Self {
        Self { values: Vec::new() }
    }

    fn push(&mut self, value: f64) {
        self.values.push(value);
    }

    fn sorted(&self) -> Vec<f64> {
        let mut sorted = self.values.clone();
        sorted.sort_by(f64::total_cmp);
        sorted
    }

    fn mean(&self) -> f64 {
        if self.values.is_empty() {
            return 0.0;
        }
        self.values.iter().sum::<f64>() / self.values.len() as f64
    }

    fn percentile(&self, fraction: f64) -> f64 {
        let sorted = self.sorted();
        if sorted.is_empty() {
            return 0.0;
        }
        let index = ((fraction * sorted.len() as f64).ceil() as usize)
            .saturating_sub(1)
            .min(sorted.len() - 1);
        sorted[index]
    }

    fn json(&self) -> String {
        let sorted = self.sorted();
        format!(
            "{{\"samples\": {}, \"mean_ms\": {:.6}, \"min_ms\": {:.6}, \"p50_ms\": {:.6}, \"p95_ms\": {:.6}, \"p99_ms\": {:.6}, \"max_ms\": {:.6}}}",
            self.values.len(),
            self.mean(),
            sorted.first().copied().unwrap_or(0.0),
            self.percentile(0.50),
            self.percentile(0.95),
            self.percentile(0.99),
            sorted.last().copied().unwrap_or(0.0)
        )
    }
}

fn cpu_model() -> String {
    let text = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let field = |name: &str| -> Option<String> {
        text.lines()
            .find(|line| line.starts_with(name))
            .and_then(|line| line.split(':').nth(1))
            .map(str::trim)
            .map(str::to_string)
    };
    match field("model name") {
        Some(name) if name != "unknown" && !name.is_empty() => name,
        _ => format!(
            "{} family {} model {}",
            field("vendor_id").unwrap_or_else(|| String::from("?")),
            field("cpu family").unwrap_or_else(|| String::from("?")),
            field("model").unwrap_or_else(|| String::from("?"))
        ),
    }
}

fn kernel() -> String {
    fs::read_to_string("/proc/version")
        .ok()
        .and_then(|text| text.lines().next().map(str::to_string))
        .map(|line| line.chars().take(80).collect())
        .unwrap_or_else(|| String::from("unknown"))
}

fn mem_total_kb() -> u64 {
    fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|text| {
            text.lines()
                .find(|line| line.starts_with("MemTotal:"))
                .and_then(|line| line.split_whitespace().nth(1))
                .and_then(|value| value.parse::<u64>().ok())
        })
        .unwrap_or(0)
}

fn rss_kb() -> Option<u64> {
    let text = fs::read_to_string("/proc/self/status").ok()?;
    for field in ["VmHWM:", "VmRSS:"] {
        if let Some(line) = text.lines().find(|line| line.starts_with(field)) {
            return line.split_whitespace().nth(1).and_then(|v| v.parse().ok());
        }
    }
    None
}

fn process_rss_kb(pid: u32) -> Option<u64> {
    rss_kb_of(&format!("/proc/{pid}/status"))
}

fn rss_kb_of(path: &str) -> Option<u64> {
    let text = fs::read_to_string(path).ok()?;
    for field in ["VmHWM:", "VmRSS:"] {
        if let Some(line) = text.lines().find(|line| line.starts_with(field)) {
            return line.split_whitespace().nth(1).and_then(|v| v.parse().ok());
        }
    }
    None
}

/// Permintaan HTTP mentah untuk satu jalur.
fn request_bytes(method: &str, path: &str, body: &str) -> Vec<u8> {
    if method == "GET" {
        return format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
            .into_bytes();
    }
    format!(
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

/// Mengirim satu permintaan dan membaca balasan penuh. Mengembalikan
/// `(latensi_ms, status, panjang_badan)`.
fn send(addr: &str, request: &[u8]) -> Result<(f64, u16, usize), String> {
    let started = Instant::now();
    let mut stream =
        TcpStream::connect(addr).map_err(|error| format!("cannot connect to {addr}: {error}"))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .map_err(|error| format!("cannot set read timeout: {error}"))?;
    stream
        .set_write_timeout(Some(Duration::from_secs(10)))
        .map_err(|error| format!("cannot set write timeout: {error}"))?;
    stream
        .write_all(request)
        .map_err(|error| format!("cannot write request: {error}"))?;
    stream.flush().map_err(|error| error.to_string())?;
    let mut response = Vec::new();
    stream
        .read_to_end(&mut response)
        .map_err(|error| format!("cannot read response: {error}"))?;
    let elapsed = started.elapsed().as_secs_f64() * 1000.0;
    let text = String::from_utf8_lossy(&response);
    let (head, body) = text
        .split_once("\r\n\r\n")
        .ok_or_else(|| String::from("response has no header terminator"))?;
    let status_line = head.lines().next().unwrap_or_default();
    let status = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|value| value.parse::<u16>().ok())
        .ok_or_else(|| format!("cannot parse status line: {status_line}"))?;
    if status != 200 {
        return Err(format!("unexpected status {status}: {body}"));
    }
    Ok((elapsed, status, body.len()))
}

/// Menjalankan server release dan menunggu baris alamat siap.
fn start_server(binary: &Path, root: &Path) -> Result<(Child, String), String> {
    let mut child = Command::new(binary)
        .current_dir(root)
        .arg("serve")
        .arg("--bundle")
        .arg("runs/002-wdbc-baseline")
        .arg("--addr")
        .arg("127.0.0.1:0")
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("cannot start {}: {error}", binary.display()))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| String::from("server stderr is missing"))?;
    let mut reader = BufReader::new(stderr);
    let mut line = String::new();
    loop {
        line.clear();
        let read = reader
            .read_line(&mut line)
            .map_err(|error| format!("cannot read server stderr: {error}"))?;
        if read == 0 {
            let _ = child.kill();
            let _ = child.wait();
            return Err(String::from("server stopped before it was ready"));
        }
        if let Some(rest) = line.split("on http://").nth(1) {
            let addr = rest
                .split('/')
                .next()
                .ok_or_else(|| format!("cannot parse address from: {}", line.trim()))?;
            return Ok((child, addr.to_string()));
        }
    }
}

fn main() -> Result<(), String> {
    let out_dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| DEFAULT_OUT.to_string()),
    );
    let root = repo_root();
    let bundle_dir = root.join("runs/002-wdbc-baseline");
    let bundle = Bundle::load(&bundle_dir).map_err(|error| error.to_string())?;
    let binary = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/release/jeumpa-serve")
        .canonicalize()
        .map_err(|error| format!("cannot find the release binary: {error}"))?;
    let (mut child, addr) = start_server(&binary, &root)?;
    let result = measure(&bundle, &addr);
    let server_rss = process_rss_kb(child.id()).unwrap_or(0);
    let _ = child.kill();
    let _ = child.wait();
    let (
        single_predict,
        single_decide,
        single_health,
        pair_predict,
        pair_decide,
        wall_predict,
        wall_decide,
    ) = result?;
    let harness_rss = rss_kb().unwrap_or(0);

    let rows_json = |samples: &Samples| samples.json();
    let mut json = String::new();
    json.push_str("{\n");
    json.push_str("  \"session\": \"029-http-latency\",\n");
    json.push_str("  \"date\": \"2026-12-15\",\n");
    json.push_str(
        "  \"command\": \"cargo run --release -p jeumpa-serve --example http_latency\",\n",
    );
    json.push_str(&format!("  \"git_sha\": \"{}\",\n", git_sha(&root)));
    json.push_str(&format!(
        "  \"bundle\": {{\"path\": \"runs/002-wdbc-baseline\", \"name\": \"{}\", \"session\": \"{}\", \"config_hash\": \"{}\"}},\n",
        bundle.name(),
        bundle.session(),
        bundle.config_hash()
    ));
    json.push_str(&format!(
        "  \"host\": {{\"cpu\": \"{}\", \"cores\": {}, \"mem_total_kb\": {}, \"harness_peak_rss_kb\": {}, \"server_peak_rss_kb\": {}, \"kernel\": \"{}\"}},\n",
        cpu_model(),
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(0),
        mem_total_kb(),
        harness_rss,
        server_rss,
        kernel()
    ));
    json.push_str("  \"method\": {\n");
    json.push_str(
        "    \"server\": \"the release binary serves runs/002-wdbc-baseline on 127.0.0.1:0 (port picked by the system); every request opens a new TCP connection and reads the full response\",\n",
    );
    json.push_str(&format!(
        "    \"single\": \"{WARMUP} warmup requests, then {SINGLE_SAMPLES} sequential samples per path; latency starts before connect and ends after the full response is read\",\n",
    ));
    json.push_str(&format!(
        "    \"concurrent_pair\": \"two client threads wait on one barrier, then each sends one request at the same time; {PAIR_SAMPLES} pairs per path, so the per-request sample count is 2 x {PAIR_SAMPLES}; wall time is measured from just after the barrier to both responses read\",\n",
    ));
    json.push_str("    \"percentile\": \"nearest-rank: sorted[ceil(p*n)-1]\"\n");
    json.push_str("  },\n");
    json.push_str(&format!(
        "  \"single_ms\": {{\"predict\": {}, \"decide\": {}, \"health\": {}}},\n",
        rows_json(&single_predict),
        rows_json(&single_decide),
        rows_json(&single_health)
    ));
    json.push_str(&format!(
        "  \"concurrent_per_request_ms\": {{\"predict\": {}, \"decide\": {}}},\n",
        rows_json(&pair_predict),
        rows_json(&pair_decide)
    ));
    json.push_str(&format!(
        "  \"concurrent_pair_wall_ms\": {{\"predict\": {}, \"decide\": {}}},\n",
        rows_json(&wall_predict),
        rows_json(&wall_decide)
    ));
    json.push_str("  \"errors\": 0,\n");
    json.push_str("  \"limits\": [\n");
    json.push_str("    \"one host (gVisor sandbox), one bundle (62 parameters), one model family; not a claim for MLP or larger graphs\",\n");
    json.push_str(
        "    \"wall-clock measurements on a shared machine; another process can move the tail\",\n",
    );
    json.push_str("    \"no TLS, no keep-alive: each request pays for a new TCP connection and the server closes it after one request\",\n");
    json.push_str(
        "    \"concurrency tested with exactly two simultaneous requests, not a load test\",\n",
    );
    json.push_str("    \"the client and the server share the same 4 visible cores\"\n");
    json.push_str("  ]\n");
    json.push_str("}\n");
    fs::create_dir_all(&out_dir).map_err(|error| format!("cannot create out dir: {error}"))?;
    let path = out_dir.join("metrics.json");
    fs::write(&path, json).map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    println!("wrote {}", path.display());
    println!(
        "single predict p50 {:.3} ms, single decide p50 {:.3} ms, pair predict per-request p50 {:.3} ms, pair decide per-request p50 {:.3} ms",
        single_predict.percentile(0.5),
        single_decide.percentile(0.5),
        pair_predict.percentile(0.5),
        pair_decide.percentile(0.5)
    );
    Ok(())
}

type Stats = (
    Samples,
    Samples,
    Samples,
    Samples,
    Samples,
    Samples,
    Samples,
);

fn measure(bundle: &Bundle, addr: &str) -> Result<Stats, String> {
    let line = fixture_line(bundle);
    let predict = request_bytes("POST", "/predict", &line);
    let decide = request_bytes("POST", "/decision", &line);
    let health = request_bytes("GET", "/health", "");

    for _ in 0..WARMUP {
        send(addr, &predict)?;
        send(addr, &decide)?;
        send(addr, &health)?;
    }

    let mut single_predict = Samples::new();
    let mut single_decide = Samples::new();
    let mut single_health = Samples::new();
    for index in 0..SINGLE_SAMPLES {
        if index % 2 == 0 {
            single_predict.push(send(addr, &predict)?.0);
            single_decide.push(send(addr, &decide)?.0);
            single_health.push(send(addr, &health)?.0);
        } else {
            single_health.push(send(addr, &health)?.0);
            single_decide.push(send(addr, &decide)?.0);
            single_predict.push(send(addr, &predict)?.0);
        }
    }

    let (pair_predict, wall_predict) = concurrent_pairs(addr, &predict)?;
    let (pair_decide, wall_decide) = concurrent_pairs(addr, &decide)?;
    Ok((
        single_predict,
        single_decide,
        single_health,
        pair_predict,
        pair_decide,
        wall_predict,
        wall_decide,
    ))
}

/// Mengirim dua permintaan yang mulai pada saat yang sama.
fn concurrent_pairs(addr: &str, request: &[u8]) -> Result<(Samples, Samples), String> {
    let mut per_request = Samples::new();
    let mut wall = Samples::new();
    for _ in 0..PAIR_SAMPLES {
        // Tiga pihak: dua utas klien dan utas utama. Semua dilepas pada
        // saat yang sama; utas utama hanya mencatat waktu dinding.
        let barrier = Barrier::new(3);
        let (first, second, pair_wall) = std::thread::scope(|scope| {
            let barrier = &barrier;
            let one = scope.spawn(move || {
                barrier.wait();
                send(addr, request)
            });
            let two = scope.spawn(move || {
                barrier.wait();
                send(addr, request)
            });
            barrier.wait();
            let pair_started = Instant::now();
            let first = one.join().expect("first client thread");
            let second = two.join().expect("second client thread");
            let pair_wall = pair_started.elapsed().as_secs_f64() * 1000.0;
            (first, second, pair_wall)
        });
        let first = first?;
        let second = second?;
        per_request.push(first.0);
        per_request.push(second.0);
        wall.push(pair_wall);
    }
    Ok((per_request, wall))
}
