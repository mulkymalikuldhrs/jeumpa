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
//! echo '{"features": [...]}' | jeumpa-serve predict --bundle runs/002-wdbc-baseline
//! jeumpa-serve serve --bundle runs/002-wdbc-baseline --addr 127.0.0.1:8080
//! ```
//!
//! Keluaran CLI: satu objek JSON per baris masukan, dengan `probabilities`,
//! `prediction`, dan `prediction_index`. Kesalahan ditulis ke stderr dan
//! keluar dengan kode 2.

use jeumpa_serve::{http, predict_line, Bundle};
use std::io::Read;
use std::net::TcpListener;
use std::process::ExitCode;

const USAGE: &str = "\
jeumpa-serve — structured prediction from a model bundle

Usage:
  jeumpa-serve predict --bundle <dir|model.json> [--json <line>]
  jeumpa-serve serve   --bundle <dir|model.json> [--addr 127.0.0.1:8080]
  jeumpa-serve --version
  jeumpa-serve --help

predict: the input line is one JSON object with a `features` array, or a
bare array of numbers. Without --json, one line is read from standard
input. Output is one JSON object: probabilities, prediction,
prediction_index.

serve: POST /predict with the same JSON line in the body returns the same
JSON object. Errors return 400 with an `error` field. The server needs no
network access beyond its own listener.

Other protocols read the same JSON line from a prompt or a message:
  POST /v1/chat/completions   OpenAI chat (also vLLM, llama.cpp)
  POST /v1/completions        OpenAI completions (also vLLM, llama.cpp)
  GET  /v1/models             OpenAI model list
  POST /v1/messages           Anthropic Messages
  POST /api/chat              Ollama chat
  POST /api/generate          Ollama generate
  GET  /api/tags              Ollama model list
  GET  /health                liveness check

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
        Some("serve") => match run_serve(&args[1..]) {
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
    let output = predict_line(&bundle, &line)?;
    println!("{output}");
    Ok(())
}

fn run_serve(args: &[String]) -> Result<(), String> {
    let mut bundle_path: Option<String> = None;
    let mut addr = "127.0.0.1:8080".to_string();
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
            "--help" | "-h" => {
                println!("{USAGE}");
                return Ok(());
            }
            other => return Err(format!("unknown option `{other}`")),
        }
    }
    let bundle_path = bundle_path.ok_or("--bundle is required")?;
    let bundle = Bundle::load(&bundle_path).map_err(|error| error.to_string())?;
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
    http::serve(&bundle, listener, None).map_err(|error| format!("server stopped: {error}"))?;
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
