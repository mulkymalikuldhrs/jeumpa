//! Harness latensi untuk CLI `jeumpa-serve` (Fase 6).
//!
//! Tiga hal diukur, semuanya pada host yang sama dengan run sebelumnya dan
//! dengan bundle yang di-commit:
//!
//! 1. **Muat bundle**: `Bundle::load` berulang kali, termasuk membaca
//!    `model.json`, mem-parse graph, dan menghitung `config_hash`.
//! 2. **Per baris**: `predict_line` dan `decide_line` (yang menambah
//!    pemeriksaan skema) pada 57 baris fixture, diulang beberapa putaran.
//! 3. **Proses penuh**: satu proses `jeumpa-serve` dijalankan sebagai anak
//!    proses, jadi startup + muat + satu prediksi ikut terhitung. Ini angka
//!    yang dirasakan pemakai CLI.
//!
//! Usage: `cli_latency [out_dir]`, default `runs/021-cli-latency`.
//! Menulis `<out_dir>/metrics.json`; angka waktu tidak pernah dikarang.

use jeumpa_serve::decide::{decide_line, DecideOptions};
use jeumpa_serve::{predict_line, Bundle};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

const DEFAULT_OUT: &str = "runs/021-cli-latency";
const LOAD_SAMPLES: usize = 30;
const ROW_PASSES: usize = 20;
const PROCESS_SAMPLES: usize = 20;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repository root")
}

/// Fixture baris mentah: nilai standar dari `fixture.json` dikembalikan ke
/// skala asli dengan mean/std bundle.
fn fixture_lines(bundle: &Bundle) -> Vec<String> {
    let (mean, std) = bundle.preprocessing();
    let text = fs::read_to_string(repo_root().join("runs/003-onnx-parity/fixture.json"))
        .expect("read fixture");
    let json = jeumpa_onnx::parse_json(&text).expect("fixture json");
    let rows = json
        .get("rows")
        .and_then(jeumpa_onnx::Json::as_array)
        .expect("rows");
    rows.iter()
        .map(|row| {
            let stored = row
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
        })
        .collect()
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
            "{{\"samples\": {}, \"mean_ms\": {:.6}, \"min_ms\": {:.6}, \"p50_ms\": {:.6}, \"p95_ms\": {:.6}, \"max_ms\": {:.6}}}",
            self.values.len(),
            self.mean(),
            sorted.first().copied().unwrap_or(0.0),
            self.percentile(0.50),
            self.percentile(0.95),
            sorted.last().copied().unwrap_or(0.0)
        )
    }
}

/// Nama CPU dari `/proc/cpuinfo`. Di sandbox gVisor kolom `model name`
/// berisi `unknown`, jadi vendor/family/model dipakai sebagai gantinya.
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

/// Baris pertama `/proc/version`, dipotong supaya pendek.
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

fn main() -> Result<(), String> {
    let out_dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| DEFAULT_OUT.to_string()),
    );
    let bundle_dir = repo_root().join("runs/002-wdbc-baseline");
    let binary = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/release/jeumpa-serve")
        .canonicalize()
        .map_err(|error| format!("cannot find the release binary: {error}"))?;

    // 1. Muat bundle.
    let mut load = Samples::new();
    for _ in 0..LOAD_SAMPLES {
        let started = Instant::now();
        let bundle = Bundle::load(&bundle_dir).map_err(|error| error.to_string())?;
        load.push(started.elapsed().as_secs_f64() * 1000.0);
        drop(bundle);
    }
    let load_first = load.values.first().copied().unwrap_or(0.0);
    let bundle = Bundle::load(&bundle_dir).map_err(|error| error.to_string())?;
    let config_hash = bundle.config_hash().to_string();

    // 2. Per baris, lewat jalur yang sama dengan CLI.
    let lines = fixture_lines(&bundle);
    let mut predict = Samples::new();
    let mut decide = Samples::new();
    let options = DecideOptions::default();
    for _ in 0..10 {
        predict_line(&bundle, &lines[0])?;
        decide_line(&bundle, &lines[0], &options)?;
    }
    for pass in 0..ROW_PASSES {
        for (index, line) in lines.iter().enumerate() {
            // Selang-seling supaya urutan pemanasan tidak menguntungkan
            // salah satu jalur.
            if (pass + index) % 2 == 0 {
                let started = Instant::now();
                predict_line(&bundle, line)?;
                predict.push(started.elapsed().as_secs_f64() * 1000.0);
                let started = Instant::now();
                decide_line(&bundle, line, &options)?;
                decide.push(started.elapsed().as_secs_f64() * 1000.0);
            } else {
                let started = Instant::now();
                decide_line(&bundle, line, &options)?;
                decide.push(started.elapsed().as_secs_f64() * 1000.0);
                let started = Instant::now();
                predict_line(&bundle, line)?;
                predict.push(started.elapsed().as_secs_f64() * 1000.0);
            }
        }
    }
    let peak_rss = rss_kb();

    // 3. Proses penuh: startup + muat + satu prediksi.
    let mut predict_process = Samples::new();
    let mut decide_process = Samples::new();
    let line = &lines[0];
    for _ in 0..PROCESS_SAMPLES {
        for (argument, samples) in [
            ("predict", &mut predict_process),
            ("decide", &mut decide_process),
        ] {
            let started = Instant::now();
            let output = Command::new(&binary)
                .arg(argument)
                .arg("--bundle")
                .arg(&bundle_dir)
                .arg("--json")
                .arg(line)
                .output()
                .map_err(|error| format!("cannot run {}: {error}", binary.display()))?;
            let elapsed = started.elapsed().as_secs_f64() * 1000.0;
            if !output.status.success() {
                return Err(format!(
                    "{} failed: {}",
                    argument,
                    String::from_utf8_lossy(&output.stderr)
                ));
            }
            samples.push(elapsed);
        }
    }

    let rows = lines.len();
    let name = bundle.name();
    let session = bundle.session();
    let cpu = cpu_model();
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(0);
    let mem_total = mem_total_kb();
    let rss = peak_rss.unwrap_or(0);
    let kernel_line = kernel();
    let samples = rows * ROW_PASSES;
    let load_json = load.json();
    let predict_json = predict.json();
    let decide_json = decide.json();
    let predict_process_json = predict_process.json();
    let decide_process_json = decide_process.json();
    let mut json = String::new();
    json.push_str("{\n");
    json.push_str("  \"session\": \"021-cli-latency\",\n");
    json.push_str("  \"date\": \"2026-12-12\",\n");
    json.push_str(
        "  \"command\": \"cargo run --release -p jeumpa-serve --example cli_latency\",\n",
    );
    json.push_str(&format!(
        "  \"bundle\": {{\"path\": \"runs/002-wdbc-baseline\", \"name\": \"{name}\", \"session\": \"{session}\", \"config_hash\": \"{config_hash}\"}},\n"
    ));
    json.push_str(&format!(
        "  \"host\": {{\"cpu\": \"{cpu}\", \"cores\": {cores}, \"mem_total_kb\": {mem_total}, \"peak_rss_kb\": {rss}, \"kernel\": \"{kernel_line}\"}},\n"
    ));
    json.push_str("  \"method\": {\n");
    json.push_str(&format!(
        "    \"load\": \"Bundle::load repeated {LOAD_SAMPLES} times in one process, including JSON parse, graph load, and config_hash\",\n"
    ));
    json.push_str(&format!(
        "    \"per_row\": \"{rows} rows x {ROW_PASSES} passes = {samples} samples per path, alternating order; predict_line parses the JSON line, decide_line adds the decision head and the schema check\",\n"
    ));
    json.push_str(&format!(
        "    \"process\": \"the release binary is spawned {PROCESS_SAMPLES} times per command with one row; numbers include process start, bundle load, prediction, and exit\",\n"
    ));
    json.push_str("    \"percentile\": \"nearest-rank: sorted[ceil(p*n)-1]\"\n");
    json.push_str("  },\n");
    json.push_str(&format!("  \"load_first_ms\": {load_first:.6},\n"));
    json.push_str(&format!("  \"load_ms\": {load_json},\n"));
    json.push_str(&format!(
        "  \"per_row_ms\": {{\"predict_line\": {predict_json}, \"decide_line\": {decide_json}}},\n"
    ));
    json.push_str(&format!(
        "  \"process_ms\": {{\"predict\": {predict_process_json}, \"decide\": {decide_process_json}}},\n"
    ));
    json.push_str("  \"limits\": [\n");
    json.push_str("    \"this is a different machine from runs/006-replay-latency-offline: that run had 2 cores and 4 GiB; compare shapes, not absolute numbers\",\n");
    json.push_str("    \"one host, one bundle (62 parameters), one model family; not a claim for MLP or larger graphs\",\n");
    json.push_str(
        "    \"wall-clock measurements on a shared machine; another process can move the tail\",\n",
    );
    json.push_str("    \"no HTTP, no concurrent requests, no TLS\",\n");
    json.push_str("    \"the process number includes the exec of the release binary but not a shell wrapper\"\n");
    json.push_str("  ]\n");
    json.push_str("}\n");
    fs::create_dir_all(&out_dir).map_err(|error| format!("cannot create out dir: {error}"))?;
    let path = out_dir.join("metrics.json");
    fs::write(&path, json).map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    println!("wrote {}", path.display());
    println!(
        "load p50 {:.3} ms, predict p50 {:.4} ms, decide p50 {:.4} ms, process predict p50 {:.1} ms",
        load.percentile(0.5),
        predict.percentile(0.5),
        decide.percentile(0.5),
        predict_process.percentile(0.5)
    );
    Ok(())
}
