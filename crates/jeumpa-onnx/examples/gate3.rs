//! Gate 3 harness: replay across processes, CPU latency, peak RAM, offline.
//!
//! `orchestrate` spawns real child processes so the replay evidence comes
//! from two independent runs, not two calls in one process. Each child
//! records the hashes of `model.json`, `model.onnx`, the fixture, and the
//! configuration, plus the bit-exact output digest.
//!
//! The offline check runs the same replay inside `unshare -rn` (a private
//! network namespace with no route) and records that an outbound TCP
//! connection fails there while the output digest matches the online run.
//!
//! Subcommands: `replay <case> <out>`, `verify <a> <b>`, `bench <case> <out>`,
//! `net-probe`, `orchestrate`.

use jeumpa_core::hash::sha256_hex;
use jeumpa_onnx::{parse_json, Json, OnnxModel};
use std::fs;
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::process::{Command, ExitCode};
use std::time::{Duration, Instant};

const OUT_DIR: &str = "runs/006-replay-latency-offline";
const DATE: &str = "2026-12-04";
const FAST_PATH_TARGET_MS: f64 = 500.0;
const PEAK_RAM_TARGET_KB: usize = 1_536 * 1024;
const BENCH_WARMUP: usize = 20;
const BENCH_ITERATIONS: usize = 300;

struct Case {
    name: &'static str,
    bundle_json: &'static str,
    bundle_onnx: &'static str,
    fixture: &'static str,
    reference: &'static str,
}

const LINEAR: Case = Case {
    name: "linear",
    bundle_json: "runs/002-wdbc-baseline/model.json",
    bundle_onnx: "runs/002-wdbc-baseline/model.onnx",
    fixture: "runs/003-onnx-parity/fixture.json",
    reference: "runs/003-onnx-parity/parity.json",
};

const MLP: Case = Case {
    name: "mlp",
    bundle_json: "runs/005-wdbc-mlp/model.json",
    bundle_onnx: "runs/005-wdbc-mlp/model.onnx",
    fixture: "runs/003-onnx-parity/fixture.json",
    reference: "runs/005-wdbc-mlp/parity.json",
};

struct Loaded {
    model: OnnxModel,
    rows: Vec<Vec<f32>>,
    model_json_sha256: String,
    model_onnx_sha256: String,
    config_sha256: String,
    fixture_sha256: String,
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let mode = args.next().unwrap_or_default();
    let result = match mode.as_str() {
        "replay" => {
            let case = args.next().and_then(|name| select_case(&name));
            match (case, args.next()) {
                (Some(case), Some(out)) => replay(case, &out),
                _ => Err("usage: gate3 replay <linear|mlp> <out.json>".to_string()),
            }
        }
        "verify" => match (args.next(), args.next()) {
            (Some(a), Some(b)) => verify(&a, &b),
            _ => Err("usage: gate3 verify <a.json> <b.json>".to_string()),
        },
        "bench" => {
            let case = args.next().and_then(|name| select_case(&name));
            match (case, args.next()) {
                (Some(case), Some(out)) => bench(case, &out),
                _ => Err("usage: gate3 bench <linear|mlp> <out.json>".to_string()),
            }
        }
        "net-probe" => net_probe(),
        "orchestrate" => orchestrate(),
        other => Err(format!(
            "usage: gate3 <replay|verify|bench|net-probe|orchestrate> (got {other:?})"
        )),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("gate3: {error}");
            ExitCode::FAILURE
        }
    }
}

fn select_case(name: &str) -> Option<&'static Case> {
    match name {
        "linear" => Some(&LINEAR),
        "mlp" => Some(&MLP),
        _ => None,
    }
}

fn write(path: &str, contents: &str) -> Result<(), String> {
    fs::create_dir_all(Path::new(path).parent().ok_or("path has no parent")?)
        .map_err(|error| format!("create {path}: {error}"))?;
    fs::write(path, contents).map_err(|error| format!("write {path}: {error}"))
}

fn load(case: &Case) -> Result<Loaded, String> {
    let model_json = fs::read(case.bundle_json)
        .map_err(|error| format!("read {}: {error}", case.bundle_json))?;
    let onnx = fs::read(case.bundle_onnx)
        .map_err(|error| format!("read {}: {error}", case.bundle_onnx))?;
    let fixture_bytes =
        fs::read(case.fixture).map_err(|error| format!("read {}: {error}", case.fixture))?;
    let fixture = parse_json(
        std::str::from_utf8(&fixture_bytes).map_err(|_| "fixture is not UTF-8".to_string())?,
    )
    .map_err(|error| format!("fixture JSON: {error}"))?;
    let bundle = parse_json(
        std::str::from_utf8(&model_json).map_err(|_| "bundle is not UTF-8".to_string())?,
    )
    .map_err(|error| format!("bundle JSON: {error}"))?;
    let config_sha256 = bundle
        .get("training")
        .and_then(|training| training.get("config_sha256"))
        .and_then(Json::as_str)
        .ok_or("bundle training.config_sha256 is missing")?
        .to_string();

    let mut rows = Vec::new();
    let raw_rows = fixture
        .get("rows")
        .and_then(Json::as_array)
        .ok_or("fixture rows are missing")?;
    for row in raw_rows {
        let values = row
            .get("features")
            .and_then(Json::as_array)
            .ok_or("fixture row has no features")?;
        let mut features = Vec::with_capacity(values.len());
        for value in values {
            features.push(value.as_f64().ok_or("feature is not a number")? as f32);
        }
        rows.push(features);
    }

    let model = OnnxModel::from_bytes(&onnx).map_err(|error| error.to_string())?;
    Ok(Loaded {
        model,
        rows,
        model_json_sha256: sha256_hex(&model_json),
        model_onnx_sha256: sha256_hex(&onnx),
        config_sha256,
        fixture_sha256: sha256_hex(&fixture_bytes),
    })
}

fn output_digest(outputs: &[Vec<f32>]) -> String {
    let mut canonical = String::new();
    for row in outputs {
        for value in row {
            canonical.push_str(&format!("{:08x}", value.to_bits()));
            canonical.push(',');
        }
        canonical.push('\n');
    }
    sha256_hex(canonical.as_bytes())
}

fn probabilities_json(outputs: &[Vec<f32>]) -> String {
    let rows: Vec<String> = outputs
        .iter()
        .map(|row| {
            format!(
                "[{}]",
                row.iter()
                    .map(|value| format!("{value:?}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })
        .collect();
    format!("[{}]", rows.join(", "))
}

/// Resident size of this process, with the field it came from.
///
/// `VmHWM` is the high-water mark and is preferred. Some kernels and
/// container runtimes expose only `VmRSS`, so fall back to it instead of
/// reporting a missing measurement as zero kilobytes.
fn peak_rss_kb() -> Result<(usize, &'static str), String> {
    let status = fs::read_to_string("/proc/self/status")
        .map_err(|error| format!("read /proc/self/status: {error}"))?;
    for field in ["VmHWM:", "VmRSS:"] {
        let value = status
            .lines()
            .find(|line| line.starts_with(field))
            .and_then(|line| line.split_whitespace().nth(1))
            .and_then(|kb| kb.parse::<usize>().ok());
        if let Some(kb) = value {
            let source = if field == "VmHWM:" { "VmHWM" } else { "VmRSS" };
            return Ok((kb, source));
        }
    }
    Err("neither VmHWM nor VmRSS is present in /proc/self/status".to_string())
}

fn replay(case: &Case, out: &str) -> Result<(), String> {
    let loaded = load(case)?;
    let outputs = loaded
        .model
        .run(&loaded.rows)
        .map_err(|error| error.to_string())?;
    let digest = output_digest(&outputs);
    let (rss, rss_source) = peak_rss_kb().unwrap_or((0, "unavailable"));
    let report = format!(
        concat!(
            "{{\n",
            "  \"format\": \"jeumpa-gate3-replay\",\n",
            "  \"format_version\": 1,\n",
            "  \"case\": \"{}\",\n",
            "  \"pid\": {},\n",
            "  \"model\": {{\"bundle_sha256\": \"{}\", \"onnx_sha256\": \"{}\", \"config_sha256\": \"{}\"}},\n",
            "  \"input\": {{\"fixture_sha256\": \"{}\", \"samples\": {}, \"features\": {}}},\n",
            "  \"output\": {{\"samples\": {}, \"output_sha256\": \"{}\", \"peak_rss_kb\": {}, \"peak_rss_source\": \"{}\", \"probabilities\": {}}}\n",
            "}}\n"
        ),
        case.name,
        std::process::id(),
        loaded.model_json_sha256,
        loaded.model_onnx_sha256,
        loaded.config_sha256,
        loaded.fixture_sha256,
        loaded.rows.len(),
        loaded.rows.first().map_or(0, Vec::len),
        outputs.len(),
        digest,
        rss,
        rss_source,
        probabilities_json(&outputs)
    );
    write(out, &report)?;
    println!(
        "replay [{}] pid {} rows {} output_sha256 {}",
        case.name,
        std::process::id(),
        outputs.len(),
        digest
    );
    Ok(())
}

fn read_json(path: &str) -> Result<Json, String> {
    let bytes = fs::read(path).map_err(|error| format!("read {path}: {error}"))?;
    parse_json(std::str::from_utf8(&bytes).map_err(|_| format!("{path} is not UTF-8"))?)
        .map_err(|error| format!("{path}: {error}"))
}

fn json_str<'a>(json: &'a Json, path: &[&str]) -> Result<&'a str, String> {
    let mut node = json;
    for key in path {
        node = node.get(key).ok_or_else(|| format!("missing {key:?}"))?;
    }
    node.as_str()
        .ok_or_else(|| format!("{path:?} is not a string"))
}

fn verify(a: &str, b: &str) -> Result<(), String> {
    let left = read_json(a)?;
    let right = read_json(b)?;
    let mut mismatches = Vec::new();
    for path in [
        ["model", "bundle_sha256"],
        ["model", "onnx_sha256"],
        ["model", "config_sha256"],
        ["input", "fixture_sha256"],
        ["output", "output_sha256"],
    ] {
        let left_value = json_str(&left, &path)?;
        let right_value = json_str(&right, &path)?;
        if left_value != right_value {
            mismatches.push(format!("{}: {left_value} != {right_value}", path.join(".")));
        }
    }
    let left_probs = left
        .get("output")
        .and_then(|output| output.get("probabilities"))
        .and_then(Json::as_array)
        .ok_or("left replay has no probabilities")?;
    let right_probs = right
        .get("output")
        .and_then(|output| output.get("probabilities"))
        .and_then(Json::as_array)
        .ok_or("right replay has no probabilities")?;
    if left_probs != right_probs {
        mismatches.push("probability rows differ".to_string());
    }
    let left_pid = left.get("pid").and_then(Json::as_f64).unwrap_or(0.0) as u64;
    let right_pid = right.get("pid").and_then(Json::as_f64).unwrap_or(0.0) as u64;
    if left_pid == right_pid {
        mismatches.push(format!("both replays ran in pid {left_pid}"));
    }
    if !mismatches.is_empty() {
        return Err(format!("replay mismatch: {}", mismatches.join("; ")));
    }
    println!(
        "verify  pids {left_pid} vs {right_pid}: model, config, input and output hashes identical"
    );
    Ok(())
}

fn bench(case: &Case, out: &str) -> Result<(), String> {
    let loaded = load(case)?;
    let rows = &loaded.rows;
    let width = rows.first().map_or(0, Vec::len);
    let mut middle = vec![0.0f32; width];
    for (slot, value) in middle.iter_mut().enumerate() {
        let total: f32 = rows.iter().map(|row| row[slot]).sum();
        *value = total / rows.len() as f32;
    }

    for _ in 0..BENCH_WARMUP {
        loaded.model.run(rows).map_err(|error| error.to_string())?;
        loaded
            .model
            .run(std::slice::from_ref(&middle))
            .map_err(|error| error.to_string())?;
    }

    let mut batch = Vec::with_capacity(BENCH_ITERATIONS);
    for _ in 0..BENCH_ITERATIONS {
        let start = Instant::now();
        loaded.model.run(rows).map_err(|error| error.to_string())?;
        batch.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    let mut single = Vec::with_capacity(BENCH_ITERATIONS);
    for _ in 0..BENCH_ITERATIONS {
        let start = Instant::now();
        loaded
            .model
            .run(std::slice::from_ref(&middle))
            .map_err(|error| error.to_string())?;
        single.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    batch.sort_by(|a, b| a.total_cmp(b));
    single.sort_by(|a, b| a.total_cmp(b));

    let (peak, peak_source) = peak_rss_kb().unwrap_or((0, "unavailable"));
    let environment = environment_json();
    let report = format!(
        concat!(
            "{{\n",
            "  \"format\": \"jeumpa-gate3-bench\",\n",
            "  \"format_version\": 1,\n",
            "  \"case\": \"{}\",\n",
            "  \"pid\": {},\n",
            "  \"environment\": {},\n",
            "  \"iterations\": {},\n",
            "  \"warmup\": {},\n",
            "  \"rows_per_batch\": {},\n",
            "  \"batch\": {{\"min_ms\": {:.6}, \"p50_ms\": {:.6}, \"p95_ms\": {:.6}, \"max_ms\": {:.6}}},\n",
            "  \"single_row\": {{\"min_ms\": {:.6}, \"p50_ms\": {:.6}, \"p95_ms\": {:.6}, \"max_ms\": {:.6}}},\n",
            "  \"peak_rss_kb\": {},\n",
            "  \"peak_rss_source\": \"{}\",\n",
            "  \"targets\": {{\"fast_path_ms\": {}, \"peak_ram_kb\": {}}}\n",
            "}}\n"
        ),
        case.name,
        std::process::id(),
        environment,
        BENCH_ITERATIONS,
        BENCH_WARMUP,
        rows.len(),
        batch[0],
        batch[batch.len() / 2],
        batch[batch.len() * 95 / 100],
        batch[batch.len() - 1],
        single[0],
        single[single.len() / 2],
        single[single.len() * 95 / 100],
        single[single.len() - 1],
        peak,
        peak_source,
        FAST_PATH_TARGET_MS,
        PEAK_RAM_TARGET_KB
    );
    write(out, &report)?;
    println!(
        "bench   [{}] batch p50 {:.3} ms p95 {:.3} ms, single-row p50 {:.4} ms, peak RSS {} kB ({})",
        case.name,
        batch[batch.len() / 2],
        batch[batch.len() * 95 / 100],
        single[single.len() / 2],
        peak,
        peak_source
    );
    Ok(())
}

fn environment_json() -> String {
    let cpu = fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|text| {
            text.lines()
                .find(|line| line.starts_with("model name"))
                .and_then(|line| line.split_once(':'))
                .map(|(_, value)| value.trim().to_string())
        })
        .unwrap_or_else(|| "unknown".to_string());
    let cores = std::thread::available_parallelism().map_or(0, |value| value.get());
    let mem_total_kb = fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|text| {
            text.lines()
                .find(|line| line.starts_with("MemTotal:"))
                .and_then(|line| {
                    line.split_whitespace()
                        .nth(1)
                        .and_then(|kb| kb.parse().ok())
                })
        })
        .unwrap_or(0);
    format!(
        "{{\"cpu\": \"{}\", \"cores\": {}, \"mem_total_kb\": {}, \"kernel\": \"{}\"}}",
        cpu,
        cores,
        mem_total_kb,
        std::env::consts::OS
    )
}

/// Exit 0 when an outbound connection fails (the namespace has no route),
/// exit 3 when the network is still reachable.
fn net_probe() -> Result<(), String> {
    let target: SocketAddr = "1.1.1.1:80".parse().expect("static address");
    match TcpStream::connect_timeout(&target, Duration::from_millis(500)) {
        Ok(_) => {
            println!("net-probe reachable: an outbound TCP connection succeeded");
            std::process::exit(3);
        }
        Err(error) => {
            println!("net-probe isolated: outbound TCP to {target} failed ({error})");
            Ok(())
        }
    }
}

fn command_output(program: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|error| format!("run {program}: {error}"))?;
    match (output.status.success(), String::from_utf8(output.stdout)) {
        (true, Ok(stdout)) => Ok(stdout),
        (false, _) => Err(format!(
            "{program} {} exited with {:?}: {}",
            args.join(" "),
            output.status.code(),
            String::from_utf8_lossy(&output.stderr).trim()
        )),
        (true, Err(_)) => Err(format!("{program} produced non-UTF-8 output")),
    }
}

fn orchestrate() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|error| format!("current_exe: {error}"))?;
    let exe = exe.to_string_lossy().to_string();
    fs::create_dir_all(OUT_DIR).map_err(|error| format!("create {OUT_DIR}: {error}"))?;

    let cases = [&LINEAR, &MLP];
    let mut checks: Vec<String> = Vec::new();
    let mut failures: Vec<String> = Vec::new();
    let mut replay_identical = true;

    for case in cases {
        let first = format!("{OUT_DIR}/{}-replay-a.json", case.name);
        let second = format!("{OUT_DIR}/{}-replay-b.json", case.name);
        command_output(&exe, &["replay", case.name, &first])?;
        command_output(&exe, &["replay", case.name, &second])?;
        match command_output(&exe, &["verify", &first, &second]) {
            Ok(message) => checks.push(message.trim().to_string()),
            Err(error) => {
                replay_identical = false;
                failures.push(error);
            }
        }
    }

    for case in cases {
        let out = format!("{OUT_DIR}/{}-bench.json", case.name);
        command_output(&exe, &["bench", case.name, &out])?;
    }

    // Offline: a private network namespace with no route. `unshare -rn` uses
    // a user namespace so it works without root on this host.
    let unshare_available = command_output("unshare", &["-rn", "true"]).is_ok();
    let mut offline_identical = true;
    let mut offline_note = String::new();
    if !unshare_available {
        failures.push("unshare -rn is not available, offline test not run".to_string());
        offline_identical = false;
        offline_note = "unshare unavailable".to_string();
    } else {
        match command_output("unshare", &["-rn", &exe, "net-probe"]) {
            Ok(message) => {
                checks.push(message.trim().to_string());
                offline_note = message.trim().to_string();
            }
            Err(error) => {
                failures.push(format!("network reachable inside unshare: {error}"));
                offline_identical = false;
            }
        }
        for case in cases {
            let offline = format!("{OUT_DIR}/{}-replay-offline.json", case.name);
            let online = format!("{OUT_DIR}/{}-replay-a.json", case.name);
            command_output("unshare", &["-rn", &exe, "replay", case.name, &offline])?;
            match command_output(&exe, &["verify", &online, &offline]) {
                Ok(message) => checks.push(format!("offline {}", message.trim())),
                Err(error) => {
                    offline_identical = false;
                    failures.push(format!("offline {error}"));
                }
            }
        }
    }

    let offline_json = format!(
        "{{\n  \"format\": \"jeumpa-gate3-offline\",\n  \"format_version\": 1,\n  \"method\": \"run the same replay inside `unshare -rn` (private network namespace, no route), after confirming an outbound TCP connection fails there\",\n  \"namespace\": \"unshare -rn (user + network namespace)\",\n  \"unshare_available\": {},\n  \"probe\": \"{}\",\n  \"outputs_identical\": {},\n  \"note\": \"the inference path never opens a socket; this records that it still produces byte-identical probabilities with no network route\"\n}}\n",
        unshare_available, offline_note, offline_identical
    );
    write(&format!("{OUT_DIR}/offline.json"), &offline_json)?;

    let mut latency_passed = true;
    let mut ram_passed = true;
    let mut latency_json = Vec::new();
    let mut ram_json = Vec::new();
    let mut peak_source_json = Vec::new();
    let mut peak_sources: Vec<String> = Vec::new();
    for case in cases {
        let out = format!("{OUT_DIR}/{}-bench.json", case.name);
        let bench = read_json(&out)?;
        let p95 = bench
            .get("batch")
            .and_then(|batch| batch.get("p95_ms"))
            .and_then(Json::as_f64)
            .ok_or("bench batch.p95_ms is missing")?;
        let single_p95 = bench
            .get("single_row")
            .and_then(|single| single.get("p95_ms"))
            .and_then(Json::as_f64)
            .ok_or("bench single_row.p95_ms is missing")?;
        let peak = bench
            .get("peak_rss_kb")
            .and_then(Json::as_f64)
            .ok_or("bench peak_rss_kb is missing")? as usize;
        let peak_source = bench
            .get("peak_rss_source")
            .and_then(Json::as_str)
            .unwrap_or("unavailable")
            .to_string();
        if p95 > FAST_PATH_TARGET_MS || single_p95 > FAST_PATH_TARGET_MS {
            latency_passed = false;
            failures.push(format!("{} latency above target", case.name));
        }
        // A zero or missing reading is an unmeasured gate, never a pass.
        if peak == 0 {
            ram_passed = false;
            failures.push(format!(
                "{} peak RAM unmeasured (peak_rss_source: {peak_source})",
                case.name
            ));
        } else if peak > PEAK_RAM_TARGET_KB {
            ram_passed = false;
            failures.push(format!("{} peak RAM above target", case.name));
        }
        latency_json.push(format!(
            "\"{}\": {{\"batch_p50_ms\": {:.6}, \"batch_p95_ms\": {:.6}, \"single_row_p50_ms\": {:.6}, \"single_row_p95_ms\": {:.6}}}",
            case.name,
            bench.get("batch").and_then(|batch| batch.get("p50_ms")).and_then(Json::as_f64).unwrap_or(0.0),
            p95,
            bench.get("single_row").and_then(|single| single.get("p50_ms")).and_then(Json::as_f64).unwrap_or(0.0),
            single_p95,
        ));
        ram_json.push(format!("\"{}\": {peak}", case.name));
        peak_source_json.push(format!("\"{}\": \"{peak_source}\"", case.name));
        if !peak_sources.contains(&peak_source) {
            peak_sources.push(peak_source);
        }
    }

    let mut parity_json = Vec::new();
    for case in cases {
        let parity = read_json(case.reference)?;
        let passed = parity
            .get("passed")
            .and_then(Json::as_bool)
            .unwrap_or(false);
        if !passed {
            failures.push(format!("{} parity is not passing", case.name));
        }
        parity_json.push(format!(
            "\"{}\": {{\"file\": \"{}\", \"passed\": {passed}}}",
            case.name, case.reference
        ));
    }

    let environment = environment_json();
    let replay_json: Vec<String> = cases
        .iter()
        .map(|case| {
            let online = read_json(&format!("{OUT_DIR}/{}-replay-a.json", case.name)).ok();
            match online {
                Some(replay) => format!(
                    "\"{}\": {{\"model_json_sha256\": \"{}\", \"model_onnx_sha256\": \"{}\", \"config_sha256\": \"{}\", \"fixture_sha256\": \"{}\", \"output_sha256\": \"{}\", \"processes\": 2, \"identical\": {}}}",
                    case.name,
                    json_str(&replay, &["model", "bundle_sha256"]).unwrap_or("?"),
                    json_str(&replay, &["model", "onnx_sha256"]).unwrap_or("?"),
                    json_str(&replay, &["model", "config_sha256"]).unwrap_or("?"),
                    json_str(&replay, &["input", "fixture_sha256"]).unwrap_or("?"),
                    json_str(&replay, &["output", "output_sha256"]).unwrap_or("?"),
                    replay_identical,
                ),
                None => format!("\"{}\": null", case.name),
            }
        })
        .collect();

    let cores = std::thread::available_parallelism().map_or(0, |value| value.get());
    let mem_total_kb = fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|text| {
            text.lines()
                .find(|line| line.starts_with("MemTotal:"))
                .and_then(|line| {
                    line.split_whitespace()
                        .nth(1)
                        .and_then(|kb| kb.parse::<usize>().ok())
                })
        })
        .unwrap_or(0);
    let mut limits = vec![
        format!(
            "Latency and RSS are measured on this host only; the target names a CPU/8 GB reference device and this host has {cores} cores and {mem_total_kb} kB RAM."
        ),
        "Peak RAM is the resident size of the whole measurement process, not just the graph's allocations."
            .to_string(),
        "Replay compares two processes on the same binary and machine; it does not cover other architectures."
            .to_string(),
        "Offline isolation is shown for the inference path only, via a private network namespace; no general network policy is claimed."
            .to_string(),
    ];
    if peak_sources.iter().any(|source| source == "VmRSS") {
        limits.push(
            "This kernel exposes no VmHWM in /proc/self/status, so peak RAM falls back to VmRSS: a resident size sampled when the benchmark ends, not a true high-water mark."
                .to_string(),
        );
    }
    let limits_json = limits
        .iter()
        .map(|limit| format!("{limit:?}"))
        .collect::<Vec<_>>()
        .join(",\n    ");

    let passed = failures.is_empty();
    let metrics = format!(
        concat!(
            "{{\n",
            "  \"session\": \"006-replay-latency-offline\",\n",
            "  \"date\": \"{}\",\n",
            "  \"phase\": 3,\n",
            "  \"task\": \"gate3-replay-latency-ram-offline\",\n",
            "  \"status\": \"{}\",\n",
            "  \"environment\": {},\n",
            "  \"gate3\": {{\"artifact_contract\": \"passed\", \"onnx_export\": \"passed\", \"onnx_load_in_rust\": \"passed\", \"python_rust_parity\": \"passed\", \"replay_across_process\": \"{}\", \"latency\": \"{}\", \"peak_ram\": \"{}\", \"offline_isolation\": \"{}\"}},\n",
            "  \"targets\": {{\"fast_path_ms\": {}, \"peak_ram_kb\": {}}},\n",
            "  \"replay\": {{{}}},\n",
            "  \"parity\": {{{}}},\n",
            "  \"latency\": {{{}}},\n",
            "  \"peak_rss_kb\": {{{}}},\n",
            "  \"peak_rss_source\": {{{}}},\n",
            "  \"offline\": {{\"unshare_available\": {}, \"outputs_identical\": {}, \"file\": \"runs/006-replay-latency-offline/offline.json\"}},\n",
            "  \"checks\": [{}],\n",
            "  \"failures\": [{}],\n",
            "  \"limits\": [\n    {}\n  ]\n",
            "}}\n"
        ),
        DATE,
        if passed { "passed" } else { "failed" },
        environment,
        if replay_identical { "passed" } else { "failed" },
        if latency_passed { "passed" } else { "failed" },
        if ram_passed { "passed" } else { "failed" },
        if offline_identical { "passed" } else { "failed" },
        FAST_PATH_TARGET_MS,
        PEAK_RAM_TARGET_KB,
        replay_json.join(", "),
        parity_json.join(", "),
        latency_json.join(", "),
        ram_json.join(", "),
        peak_source_json.join(", "),
        unshare_available,
        offline_identical,
        checks
            .iter()
            .map(|check| format!("{:?}", check))
            .collect::<Vec<_>>()
            .join(", "),
        failures
            .iter()
            .map(|failure| format!("{:?}", failure))
            .collect::<Vec<_>>()
            .join(", "),
        limits_json,
    );
    write(&format!("{OUT_DIR}/metrics.json"), &metrics)?;

    println!(
        "\ngate3   replay {}, latency {}, peak RAM {}, offline {}",
        if failures.is_empty() {
            "passed"
        } else {
            "check failures"
        },
        if latency_passed { "passed" } else { "failed" },
        if ram_passed { "passed" } else { "failed" },
        if offline_identical {
            "passed"
        } else {
            "failed"
        }
    );
    println!("wrote {OUT_DIR}/metrics.json and the per-check files");
    if passed {
        Ok(())
    } else {
        Err(format!("gate3 checks failed: {}", failures.join("; ")))
    }
}
