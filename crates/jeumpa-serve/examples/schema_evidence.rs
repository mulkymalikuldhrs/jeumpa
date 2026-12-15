//! Bukti bahwa keluaran `jeumpa-serve` memenuhi `schemas/decision.schema.json`.
//!
//! Setiap keluaran diperiksa dengan skema yang **dibaca dari berkas** di repo,
//! bukan hanya salinan yang ditanam di binary, supaya perubahan kontrak
//! langsung terlihat. Yang diperiksa:
//!
//! 1. CLI `jeumpa-serve decide` dan `predict --decision`.
//! 2. `POST /decision` lewat HTTP sungguhan: jawaban dan abstain.
//! 3. Seluruh 57 baris fixture lewat `decide_line`.
//! 4. Dua kontrol negatif: bentuk pendek `predict` dan objek tanpa
//!    `uncertainty`/`decision`/`metadata` harus **ditolak** skema. Tanpa ini,
//!    "lulus" tidak membuktikan apa pun.
//!
//! Usage: `schema_evidence [out_dir]`, default `runs/025-decision-schema`.
//! Menulis `<out_dir>/metrics.json` plus dua contoh keluaran. Jalankan lewat
//! `./scripts/decision-schema.sh` supaya binary release sudah ada.

use jeumpa_core::hash::sha256_hex;
use jeumpa_decide::schema::{validate, DECISION_SCHEMA};
use jeumpa_serve::decide::{decide_line, DecideOptions};
use jeumpa_serve::http;
use jeumpa_serve::{predict_line, Bundle};
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;

const DEFAULT_OUT: &str = "runs/025-decision-schema";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repository root")
}

/// Baris fixture dalam skala asli: nilai standar dikembalikan dengan mean/std
/// bundle, sama seperti harness `cli_latency`.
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

/// Satu hasil pemeriksaan. `ok` tidak pernah dikarang: hanya diisi dari hasil
/// validator atau dari kode balasan yang benar-benar diterima.
struct Check {
    name: &'static str,
    target: &'static str,
    ok: bool,
    detail: String,
}

impl Check {
    fn json(&self) -> String {
        format!(
            "    {{\"name\": \"{}\", \"target\": \"{}\", \"status\": \"{}\", \"detail\": \"{}\"}}",
            self.name,
            self.target,
            if self.ok { "passed" } else { "failed" },
            escape(&self.detail)
        )
    }
}

fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out
}

/// Satu permintaan HTTP mentah ke server yang sedang berjalan.
fn post(addr: &str, path: &str, body: &str) -> Result<(u16, String), String> {
    let mut stream =
        TcpStream::connect(addr).map_err(|error| format!("cannot connect to {addr}: {error}"))?;
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream
        .write_all(request.as_bytes())
        .map_err(|error| format!("cannot send request: {error}"))?;
    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .map_err(|error| format!("cannot read response: {error}"))?;
    let (head, body) = response
        .split_once("\r\n\r\n")
        .ok_or_else(|| String::from("response has no header end"))?;
    let status: u16 = head
        .split(' ')
        .nth(1)
        .and_then(|value| value.parse().ok())
        .ok_or_else(|| format!("cannot read status from `{head}`"))?;
    Ok((status, body.trim().to_string()))
}

fn run_cli(binary: &Path, arguments: &[&str]) -> Result<String, String> {
    let output = Command::new(binary)
        .args(arguments)
        .output()
        .map_err(|error| format!("cannot run {}: {error}", binary.display()))?;
    if !output.status.success() {
        return Err(format!(
            "{} exited with {:?}: {}",
            arguments.join(" "),
            output.status.code(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8(output.stdout)
        .map_err(|error| format!("stdout is not UTF-8: {error}"))?
        .trim()
        .to_string())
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
    let schema_path = root.join("schemas/decision.schema.json");
    let schema_text = fs::read_to_string(&schema_path)
        .map_err(|error| format!("cannot read {}: {error}", schema_path.display()))?;
    let schema_sha = sha256_hex(schema_text.as_bytes());
    let binary = root.join("target/release/jeumpa-serve");
    if !binary.is_file() {
        return Err(String::from(
            "the release binary is missing; run ./scripts/decision-schema.sh",
        ));
    }
    let bundle_arg = bundle_dir
        .to_str()
        .ok_or("bundle path is not UTF-8")?
        .to_string();
    let lines = fixture_lines(&bundle);
    if lines.len() != 57 {
        return Err(format!("expected 57 fixture rows, got {}", lines.len()));
    }

    let mut checks: Vec<Check> = Vec::new();

    // 0. Skema yang dipakai binary sama dengan berkas di repo.
    checks.push(Check {
        name: "embedded_schema_matches_file",
        target: "schemas/decision.schema.json",
        ok: DECISION_SCHEMA == schema_text,
        detail: format!(
            "include_str! copy is {} bytes, file is {} bytes",
            DECISION_SCHEMA.len(),
            schema_text.len()
        ),
    });

    // 1. CLI `decide` dan `predict --decision`.
    let decide_json = run_cli(
        &binary,
        &["decide", "--bundle", &bundle_arg, "--json", &lines[0]],
    )?;
    let cli_result = validate(&decide_json, &schema_text);
    checks.push(Check {
        name: "cli_decide",
        target: "jeumpa-serve decide --json <row 0>",
        ok: cli_result.is_ok(),
        detail: match &cli_result {
            Ok(()) => String::from("stdout passes the schema read from disk"),
            Err(error) => error.clone(),
        },
    });

    let predict_decision = run_cli(
        &binary,
        &[
            "predict",
            "--bundle",
            &bundle_arg,
            "--json",
            &lines[0],
            "--decision",
        ],
    )?;
    let predict_result = validate(&predict_decision, &schema_text);
    checks.push(Check {
        name: "cli_predict_decision",
        target: "jeumpa-serve predict --decision --json <row 0>",
        ok: predict_result.is_ok(),
        detail: match &predict_result {
            Ok(()) => String::from("stdout passes the schema read from disk"),
            Err(error) => error.clone(),
        },
    });

    // 2. HTTP sungguhan. Tiga koneksi dilayani, lalu server berhenti.
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|error| error.to_string())?;
    let addr = listener
        .local_addr()
        .map_err(|error| error.to_string())?
        .to_string();
    // Baris fixture berakhir dengan `}`; sisipkan `threshold` sebelum penutup.
    let abstain_body = format!("{},\"threshold\":0.9}}", &lines[2][..lines[2].len() - 1]);
    let mut answered = String::new();
    let mut abstained = String::new();
    std::thread::scope(|scope| -> Result<(), String> {
        let bundle_ref = &bundle;
        let server = scope.spawn(move || http::serve(bundle_ref, listener, Some(4)));
        let (status, body) = post(&addr, "/decision", &lines[0])?;
        if status != 200 {
            return Err(format!("POST /decision returned {status}: {body}"));
        }
        let result = validate(&body, &schema_text);
        checks.push(Check {
            name: "http_decision_answered",
            target: "POST /decision with row 0",
            ok: result.is_ok(),
            detail: match &result {
                Ok(()) => format!("{status} and the body passes the schema"),
                Err(error) => error.clone(),
            },
        });
        answered = body;

        let (status, body) = post(&addr, "/decision", &abstain_body)?;
        if status != 200 {
            return Err(format!(
                "POST /decision (abstain) returned {status}: {body}"
            ));
        }
        let result = validate(&body, &schema_text);
        checks.push(Check {
            name: "http_decision_abstain",
            target: "POST /decision with row 2 and threshold above its top probability",
            ok: result.is_ok(),
            detail: match &result {
                Ok(()) => format!("{status} and the body passes the schema"),
                Err(error) => error.clone(),
            },
        });
        abstained = body;

        // Nama berversi harus memberi objek yang sama, juga lolos skema.
        let (status, body) = post(&addr, "/v1/decide", &lines[0])?;
        let result = validate(&body, &schema_text);
        let same = body == answered;
        checks.push(Check {
            name: "http_v1_decide",
            target: "POST /v1/decide with row 0",
            ok: status == 200 && result.is_ok() && same,
            detail: match &result {
                Ok(()) => {
                    format!("{status}, body passes the schema, identical to /decision: {same}")
                }
                Err(error) => error.clone(),
            },
        });

        // Error envelope bukan objek keputusan: kode 400, bukan abstain.
        let (status, body) = post(&addr, "/decision", "[1,2,3]")?;
        let decision = validate(&body, &schema_text);
        checks.push(Check {
            name: "http_bad_input_is_400_not_a_decision",
            target: "POST /decision with three features",
            ok: status == 400 && !body.is_empty() && decision.is_err(),
            detail: format!(
                "status {status}; decision schema {}",
                if decision.is_ok() {
                    "accepted"
                } else {
                    "rejected"
                }
            ),
        });

        match server.join() {
            Ok(Ok(4)) => Ok(()),
            Ok(Ok(served)) => Err(format!("server served {served} connections, expected 4")),
            Ok(Err(error)) => Err(format!("server failed: {error}")),
            Err(_) => Err(String::from("server thread panicked")),
        }
    })?;

    // 3. Semua 57 baris fixture lewat jalur yang sama dengan CLI `decide`.
    let options = DecideOptions::default();
    let mut failures: Vec<String> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        match decide_line(&bundle, line, &options) {
            Ok(json) => {
                if let Err(error) = validate(&json, &schema_text) {
                    failures.push(format!("row {index}: {error}"));
                }
            }
            Err(error) => failures.push(format!("row {index}: {error}")),
        }
    }
    checks.push(Check {
        name: "all_fixture_rows",
        target: "decide_line over runs/003-onnx-parity/fixture.json",
        ok: failures.is_empty(),
        detail: format!("{} rows, {} failures", lines.len(), failures.len()),
    });

    // 4. Kontrol negatif: validator harus punya gigi.
    let compact = predict_line(&bundle, &lines[0])?;
    let compact_result = validate(&compact, &schema_text);
    checks.push(Check {
        name: "negative_compact_predict_rejected",
        target: "predict_line output",
        ok: compact_result.is_err(),
        detail: match &compact_result {
            Ok(()) => String::from("the compact shape was accepted; the check is meaningless"),
            Err(error) => format!("rejected as expected: {error}"),
        },
    });

    let short = String::from(
        "{\"prediction\":{\"type\":\"binary\",\"classes\":[\"a\",\"b\"],\"probabilities\":[0.1,0.9]}}",
    );
    let short_result = validate(&short, &schema_text);
    checks.push(Check {
        name: "negative_missing_blocks_rejected",
        target: "object without uncertainty, decision, and metadata",
        ok: short_result.is_err(),
        detail: match &short_result {
            Ok(()) => String::from("the short object was accepted; the check is meaningless"),
            Err(error) => format!("rejected as expected: {error}"),
        },
    });

    fs::create_dir_all(&out_dir).map_err(|error| format!("cannot create out dir: {error}"))?;
    let answered_path = out_dir.join("decision.json");
    fs::write(&answered_path, format!("{answered}\n"))
        .map_err(|error| format!("cannot write {}: {error}", answered_path.display()))?;
    let abstained_path = out_dir.join("abstain.json");
    fs::write(&abstained_path, format!("{abstained}\n"))
        .map_err(|error| format!("cannot write {}: {error}", abstained_path.display()))?;

    let passed = checks.iter().filter(|check| check.ok).count();
    let failed = checks.len() - passed;
    let checks_json: Vec<String> = checks.iter().map(Check::json).collect();
    let mut json = String::new();
    json.push_str("{\n");
    json.push_str("  \"session\": \"025-decision-schema\",\n");
    json.push_str("  \"date\": \"2026-12-14\",\n");
    json.push_str(
        "  \"command\": \"cargo run --release -p jeumpa-serve --example schema_evidence\",\n",
    );
    json.push_str(&format!(
        "  \"schema\": {{\"path\": \"schemas/decision.schema.json\", \"sha256\": \"{schema_sha}\", \"bytes\": {}, \"embedded_copy_matches_file\": {}}},\n",
        schema_text.len(),
        DECISION_SCHEMA == schema_text
    ));
    json.push_str(&format!(
        "  \"bundle\": {{\"path\": \"runs/002-wdbc-baseline\", \"name\": \"{}\", \"session\": \"{}\", \"config_hash\": \"{}\", \"parameters_note\": \"62-parameter softmax regression\"}},\n",
        bundle.name(),
        bundle.session(),
        bundle.config_hash()
    ));
    json.push_str("  \"method\": {\n");
    json.push_str("    \"validator\": \"jeumpa_decide::schema::validate with the schema text read from schemas/decision.schema.json at run time\",\n");
    json.push_str("    \"cli\": \"the release binary is spawned for `decide` and `predict --decision`; stdout is validated\",\n");
    json.push_str("    \"http\": \"a real server on 127.0.0.1:<ephemeral> serves three connections; each response body is validated\",\n");
    json.push_str("    \"fixture\": \"57 rows from runs/003-onnx-parity/fixture.json are rebuilt to raw scale and passed to decide_line\",\n");
    json.push_str("    \"negative_controls\": \"the compact predict shape and an object without uncertainty/decision/metadata must be rejected; otherwise a pass proves nothing\"\n");
    json.push_str("  },\n");
    json.push_str(&format!(
        "  \"results\": {{\"checks\": {}, \"passed\": {passed}, \"failed\": {failed}, \"validator_available\": true}},\n",
        checks.len()
    ));
    json.push_str(&format!(
        "  \"outputs\": {{\"decision.json\": \"{}\", \"abstain.json\": \"{}\"}},\n",
        sha256_hex(answered.as_bytes()),
        sha256_hex(abstained.as_bytes())
    ));
    json.push_str("  \"checks\": [\n");
    json.push_str(&checks_json.join(",\n"));
    json.push_str("\n  ],\n");
    json.push_str("  \"limits\": [\n");
    json.push_str("    \"one bundle (62 parameters) and one schema version; this is not a claim for other model families\",\n");
    json.push_str(
        "    \"the HTTP check is one host and loopback only, without TLS or an API key\",\n",
    );
    json.push_str("    \"the decision objects are validated, but request bodies are still not checked against a request schema\"\n");
    json.push_str("  ]\n");
    json.push_str("}\n");
    let metrics_path = out_dir.join("metrics.json");
    fs::write(&metrics_path, json)
        .map_err(|error| format!("cannot write {}: {error}", metrics_path.display()))?;
    println!("wrote {}", metrics_path.display());
    println!("checks: {passed} passed, {failed} failed");
    if failed > 0 {
        for check in checks.iter().filter(|check| !check.ok) {
            eprintln!("failed: {} — {}", check.name, check.detail);
        }
        return Err(String::from("some checks failed"));
    }
    Ok(())
}
