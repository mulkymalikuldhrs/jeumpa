//! jeumpa-serve — CLI kecil untuk Fase 6.
//!
//! Memuat satu bundle model v1 dan memberi satu prediksi dari satu baris
//! JSON, baik dari baris perintah maupun lewat endpoint HTTP. Jalur ini
//! offline: tidak ada LLM, dan graph dijalankan oleh `jeumpa-onnx`, bukan
//! runtime ONNX umum.
//!
//! ```text
//! jeumpa-serve predict --bundle runs/002-wdbc-baseline \
//!   --json '{"features": [17.99, 10.38, 122.8, ...]}'
//! jeumpa-serve decide --bundle runs/002-wdbc-baseline \
//!   --json '{"features": [17.99, 10.38, 122.8, ...]}'
//! echo '{"features": [...]}' | jeumpa-serve predict --bundle runs/002-wdbc-baseline
//! jeumpa-serve serve --bundle runs/002-wdbc-baseline --addr 127.0.0.1:8080
//! ```
//!
//! Keluaran CLI: satu objek JSON per baris masukan, dengan `probabilities`,
//! `prediction`, dan `prediction_index`. Kesalahan ditulis ke stderr dan
//! keluar dengan kode 2.

use jeumpa_serve::decide::{decide_line, DecideOptions, DEFAULT_THRESHOLD};
use jeumpa_serve::learn::{Learning, LearningOptions};
use jeumpa_serve::{http, predict_line, Bundle};
use std::io::Read;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
jeumpa-serve — structured prediction from a model bundle

Usage:
  jeumpa-serve predict --bundle <dir|model.json> [--json <line>]
                       [--decision] [--threshold 0.60] [--no-abstain]
  jeumpa-serve decide  --bundle <dir|model.json> [--json <line>]
                       [--threshold 0.60] [--no-abstain]
  jeumpa-serve serve   --bundle <dir|model.json> [--addr 127.0.0.1:8080]
                       [--data <dir>] [--api-key <key>]
                       [--max-latency-ms 500]
                       [--max-error-rate 0.05] [--checkpoint-every 200]
  jeumpa-serve learn   <status|export|checkpoint|restore|list>
                       --bundle <dir> --data <dir> [--out <file>]
                       [--checkpoint <name>]
  jeumpa-serve --version
  jeumpa-serve --help

predict: the input line is one JSON object with a `features` array, or a
bare array of numbers. Without --json, one line is read from standard
input. Output is one JSON object: probabilities, prediction,
prediction_index. With --decision the same row is printed as the decision
object of schemas/decision.schema.json instead (the same output as
`decide`), checked against the schema before it is written.

decide: the same input line, but the output is one JSON object shaped by
schemas/decision.schema.json: prediction, uncertainty, decision, metadata.
`prediction_set` holds the top class; there is no conformal calibrator for
this bundle, so `calibrated` is false and `nominal_coverage` is null. With
the default threshold 0.60 a top probability below it abstains
(decision.choice is null). --no-abstain always answers and reports
`abstain_disabled`. The output is checked against the schema before it is
printed.

serve: POST /predict with the same JSON line in the body returns the same
JSON object. POST /decision takes the same body and returns the decision
object of schemas/decision.schema.json, checked against the schema; the
optional body keys `threshold` (0-1) and `no_abstain` (bool) set the policy.
POST /v1/decide is the versioned name for the same response; the
`state`/`question` envelope of docs/api.md is not implemented yet.
Errors return 400 with an `error` field. The server needs no network access
beyond its own listener.

serve --api-key (or the JEUMPA_API_KEY environment variable): every request
except GET /health must send `Authorization: Bearer <key>` or
`X-API-Key: <key>`. A missing or wrong key returns 401. Set this before you
put the server on a host that other machines can reach.

serve --data: every prediction is appended to a dataset in that directory.
POST /feedback with {\"features\": [...], \"label\": \"...\"} adds the true
label. Rows are deduplicated by feature hash, a second different label goes
to conflicts.jsonl, and broken rows go to rejected.jsonl. A checkpoint of
the dataset and model is written every --checkpoint-every new rows. When p95
latency passes --max-latency-ms or the error rate passes --max-error-rate,
the server restores the newest intact checkpoint and reloads the model.

learn: status (counts and health), export (labelled rows for training),
checkpoint (write one now), restore (roll the model back), list (points).

Other protocols read the same JSON line from a prompt or a message:
  POST /v1/chat/completions   OpenAI chat (also vLLM, llama.cpp)
  POST /v1/completions        OpenAI completions (also vLLM, llama.cpp)
  GET  /v1/models             OpenAI model list
  POST /v1/messages           Anthropic Messages
  POST /api/chat              Ollama chat
  POST /api/generate          Ollama generate
  GET  /api/tags              Ollama model list
  GET  /health                liveness check
  POST /decision              decision object, checked against the schema
  POST /v1/decide             the same decision object, versioned name

Exit codes: 0 success, 2 usage or input error.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--help" | "-h") | None => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Some("--version" | "-V") => {
            println!("jeumpa-serve {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some("predict") => match run_predict(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(message) => {
                eprintln!("jeumpa-serve: {message}");
                ExitCode::from(2)
            }
        },
        Some("decide") => match run_decide(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(message) => {
                eprintln!("jeumpa-serve: {message}");
                ExitCode::from(2)
            }
        },
        Some("serve") => match run_serve(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(message) => {
                eprintln!("jeumpa-serve: {message}");
                ExitCode::from(2)
            }
        },
        Some("learn") => match run_learn(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(message) => {
                eprintln!("jeumpa-serve: {message}");
                ExitCode::from(2)
            }
        },
        Some(other) => {
            eprintln!("jeumpa-serve: unknown command `{other}`\n\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn run_predict(args: &[String]) -> Result<(), String> {
    let mut bundle_path: Option<String> = None;
    let mut json_line: Option<String> = None;
    let mut decision = false;
    let mut threshold = DEFAULT_THRESHOLD;
    let mut allow_abstain = true;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--bundle" | "--model" => {
                bundle_path = Some(args.get(index + 1).ok_or("--bundle needs a path")?.clone());
                index += 2;
            }
            "--json" | "--input" => {
                json_line = Some(args.get(index + 1).ok_or("--json needs a value")?.clone());
                index += 2;
            }
            "--decision" => {
                decision = true;
                index += 1;
            }
            "--threshold" => {
                let raw = args.get(index + 1).ok_or("--threshold needs a number")?;
                threshold = parse_threshold(raw)?;
                index += 2;
            }
            "--no-abstain" => {
                allow_abstain = false;
                index += 1;
            }
            "--help" | "-h" => {
                println!("{USAGE}");
                return Ok(());
            }
            other => return Err(format!("unknown option `{other}`")),
        }
    }
    let bundle_path = bundle_path.ok_or("--bundle is required")?;
    let line = match json_line {
        Some(line) => line,
        None => read_one_line()?,
    };

    let bundle = Bundle::load(&bundle_path).map_err(|error| error.to_string())?;
    let output = if decision {
        decide_line(
            &bundle,
            &line,
            &DecideOptions {
                threshold,
                allow_abstain,
            },
        )?
    } else {
        if threshold != DEFAULT_THRESHOLD || !allow_abstain {
            return Err(String::from(
                "--threshold and --no-abstain apply only with --decision",
            ));
        }
        predict_line(&bundle, &line)?
    };
    println!("{output}");
    Ok(())
}

/// Membaca ambang policy: bilangan finite antara 0 dan 1.
fn parse_threshold(raw: &str) -> Result<f32, String> {
    let value = raw
        .parse::<f32>()
        .map_err(|_| format!("--threshold needs a number, got `{raw}`"))?;
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(String::from(
            "--threshold needs a finite number between 0 and 1",
        ));
    }
    Ok(value)
}

fn run_decide(args: &[String]) -> Result<(), String> {
    let mut bundle_path: Option<String> = None;
    let mut json_line: Option<String> = None;
    let mut threshold = DEFAULT_THRESHOLD;
    let mut allow_abstain = true;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--bundle" | "--model" => {
                bundle_path = Some(args.get(index + 1).ok_or("--bundle needs a path")?.clone());
                index += 2;
            }
            "--json" | "--input" => {
                json_line = Some(args.get(index + 1).ok_or("--json needs a value")?.clone());
                index += 2;
            }
            "--threshold" => {
                let raw = args.get(index + 1).ok_or("--threshold needs a number")?;
                threshold = parse_threshold(raw)?;
                index += 2;
            }
            "--no-abstain" => {
                allow_abstain = false;
                index += 1;
            }
            "--help" | "-h" => {
                println!("{USAGE}");
                return Ok(());
            }
            other => return Err(format!("unknown option `{other}`")),
        }
    }
    let bundle_path = bundle_path.ok_or("--bundle is required")?;
    let line = match json_line {
        Some(line) => line,
        None => read_one_line()?,
    };
    let bundle = Bundle::load(&bundle_path).map_err(|error| error.to_string())?;
    let options = DecideOptions {
        threshold,
        allow_abstain,
    };
    let output = decide_line(&bundle, &line, &options)?;
    println!("{output}");
    Ok(())
}

fn run_serve(args: &[String]) -> Result<(), String> {
    let mut bundle_path: Option<String> = None;
    let mut addr = "127.0.0.1:8080".to_string();
    let mut data: Option<String> = None;
    let mut api_key: Option<String> = std::env::var("JEUMPA_API_KEY").ok();
    let mut options = LearningOptions::default();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--bundle" | "--model" => {
                bundle_path = Some(args.get(index + 1).ok_or("--bundle needs a path")?.clone());
                index += 2;
            }
            "--addr" => {
                addr = args.get(index + 1).ok_or("--addr needs host:port")?.clone();
                index += 2;
            }
            "--data" => {
                data = Some(args.get(index + 1).ok_or("--data needs a path")?.clone());
                index += 2;
            }
            "--api-key" => {
                let key = args.get(index + 1).ok_or("--api-key needs a value")?;
                if key.is_empty() {
                    return Err(String::from("--api-key needs a value that is not empty"));
                }
                api_key = Some(key.clone());
                index += 2;
            }
            "--max-latency-ms" => {
                options.max_latency_ms = parse_number(args, index, "--max-latency-ms")?;
                index += 2;
            }
            "--max-error-rate" => {
                options.max_error_rate = parse_number(args, index, "--max-error-rate")?;
                index += 2;
            }
            "--checkpoint-every" => {
                options.checkpoint_every =
                    parse_number(args, index, "--checkpoint-every")? as usize;
                index += 2;
            }
            "--help" | "-h" => {
                println!("{USAGE}");
                return Ok(());
            }
            other => return Err(format!("unknown option `{other}`")),
        }
    }
    let bundle_path = bundle_path.ok_or("--bundle is required")?;
    let mut bundle = Bundle::load(&bundle_path).map_err(|error| error.to_string())?;
    let listener =
        TcpListener::bind(&addr).map_err(|error| format!("cannot listen on {addr}: {error}"))?;
    let local = listener
        .local_addr()
        .map_err(|error| format!("cannot read the listener address: {error}"))?;
    eprintln!(
        "jeumpa-serve: serving {} ({}) on http://{local}/predict",
        bundle.name(),
        bundle.session()
    );
    match api_key.as_deref() {
        Some(_) => eprintln!("jeumpa-serve: API key required for every path except /health"),
        None => eprintln!(
            "jeumpa-serve: no API key; use --api-key or JEUMPA_API_KEY before you expose this host"
        ),
    }
    let learning = match &data {
        Some(dir) => {
            let learning = Learning::open_with(dir, &bundle_path, options.clone())?;
            let counts = learning.counts();
            eprintln!(
                "jeumpa-serve: learning in {dir} ({} rows, {} labelled, {} checkpoints)",
                counts.records,
                counts.labelled,
                learning.checkpoints().len()
            );
            Some(learning)
        }
        None => None,
    };
    let key = api_key.as_deref();
    let result = match &learning {
        Some(learning) => http::serve_learning_with_key(
            &mut bundle,
            Path::new(&bundle_path),
            listener,
            learning,
            None,
            key,
        ),
        None => http::serve_with_key(&bundle, listener, None, key),
    };
    result.map_err(|error| format!("server stopped: {error}"))?;
    Ok(())
}

fn parse_number(args: &[String], index: usize, flag: &str) -> Result<f64, String> {
    let raw = args
        .get(index + 1)
        .ok_or(format!("{flag} needs a number"))?;
    let value = raw
        .parse::<f64>()
        .map_err(|_| format!("{flag} needs a number, got `{raw}`"))?;
    if !value.is_finite() || value < 0.0 {
        return Err(format!("{flag} needs a finite number that is not negative"));
    }
    Ok(value)
}

fn run_learn(args: &[String]) -> Result<(), String> {
    let action = args
        .first()
        .ok_or("learn needs an action: status, export, checkpoint, restore, or list")?;
    if action == "--help" || action == "-h" {
        println!("{USAGE}");
        return Ok(());
    }
    let mut bundle_path: Option<String> = None;
    let mut data: Option<String> = None;
    let mut out: Option<String> = None;
    let mut checkpoint: Option<String> = None;
    let mut index = 1;
    while index < args.len() {
        match args[index].as_str() {
            "--bundle" | "--model" => {
                bundle_path = Some(args.get(index + 1).ok_or("--bundle needs a path")?.clone());
                index += 2;
            }
            "--data" => {
                data = Some(args.get(index + 1).ok_or("--data needs a path")?.clone());
                index += 2;
            }
            "--out" => {
                out = Some(args.get(index + 1).ok_or("--out needs a path")?.clone());
                index += 2;
            }
            "--checkpoint" => {
                checkpoint = Some(
                    args.get(index + 1)
                        .ok_or("--checkpoint needs a name")?
                        .clone(),
                );
                index += 2;
            }
            "--help" | "-h" => {
                println!("{USAGE}");
                return Ok(());
            }
            other => return Err(format!("unknown option `{other}`")),
        }
    }
    let bundle_path = bundle_path.ok_or("--bundle is required")?;
    let data = data.ok_or("--data is required")?;
    let learning = Learning::open(&data, &bundle_path)?;
    match action.as_str() {
        "status" | "verify" => println!("{}", learning.status_json()),
        "list" => {
            let names: Vec<String> = learning
                .checkpoints()
                .into_iter()
                .map(|checkpoint| {
                    format!(
                        "{{\"name\":\"{}\",\"created\":{},\"records\":{},\"labelled\":{}}}",
                        checkpoint.name,
                        checkpoint.created,
                        checkpoint.records,
                        checkpoint.labelled
                    )
                })
                .collect();
            println!("[");
            if !names.is_empty() {
                println!("{}", names.join(",\n"));
            }
            println!("]");
        }
        "export" => {
            let out = out
                .map(PathBuf::from)
                .ok_or("--out is required for export")?;
            let rows = learning.export(&out)?;
            println!(
                "{{\"status\":\"exported\",\"rows\":{rows},\"out\":\"{}\"}}",
                out.display()
            );
        }
        "checkpoint" => {
            let path = learning.checkpoint(Some("manual"))?;
            println!(
                "{{\"status\":\"checkpoint\",\"path\":\"{}\"}}",
                path.display()
            );
        }
        "restore" => match learning.restore(checkpoint.as_deref())? {
            Some(report) => println!("{}", report.to_json()),
            None => println!("{{\"status\":\"nothing-to-restore\"}}"),
        },
        other => {
            return Err(format!(
                "unknown action `{other}`: use status, export, checkpoint, restore, or list"
            ))
        }
    }
    Ok(())
}

/// Reads the first non-empty line from standard input.
fn read_one_line() -> Result<String, String> {
    let mut text = String::new();
    std::io::stdin()
        .read_to_string(&mut text)
        .map_err(|error| format!("cannot read standard input: {error}"))?;
    text.lines()
        .find(|line| !line.trim().is_empty())
        .map(str::to_string)
        .ok_or_else(|| "no input line on standard input".to_string())
}
