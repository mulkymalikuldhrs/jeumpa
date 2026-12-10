//! jeumpa-serve — CLI kecil untuk Fase 6.
//!
//! Memuat satu bundle model v1 dan memberi satu prediksi dari satu baris
//! JSON. Jalur ini offline: tidak ada jaringan, tidak ada LLM, dan graph
//! dijalankan oleh `jeumpa-onnx`, bukan runtime ONNX umum.
//!
//! ```text
//! jeumpa-serve predict --bundle runs/002-wdbc-baseline \
//!   --json '{"features": [17.99, 10.38, 122.8, ...]}'
//! echo '{"features": [...]}' | jeumpa-serve predict --bundle runs/002-wdbc-baseline
//! ```
//!
//! Keluaran: satu objek JSON per baris masukan, dengan `probabilities`,
//! `prediction`, dan `prediction_index`. Kesalahan ditulis ke stderr dan
//! keluar dengan kode 2.

use jeumpa_onnx::{parse_json, Json};
use jeumpa_serve::Bundle;
use std::io::Read;
use std::process::ExitCode;

const USAGE: &str = "\
jeumpa-serve — structured prediction from a model bundle

Usage:
  jeumpa-serve predict --bundle <dir|model.json> [--json <line>]
  jeumpa-serve --version
  jeumpa-serve --help

The input line is one JSON object with a `features` array, or a bare
array of numbers. Without --json, one line is read from standard input.
Output is one JSON object: probabilities, prediction, prediction_index.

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
    let features = parse_features(&line, bundle.features())?;
    let prediction = bundle
        .predict(&features)
        .map_err(|error| error.to_string())?;
    let label = prediction
        .label(bundle.classes())
        .ok_or_else(|| "graph returned an index outside the class list".to_string())?;

    let classes: Vec<String> = bundle
        .classes()
        .iter()
        .map(|name| format!("\"{}\"", escape(name)))
        .collect();
    let probabilities: Vec<String> = prediction
        .probabilities
        .iter()
        .map(|value| format!("{value}"))
        .collect();
    println!(
        "{{\"model\":\"{}\",\"kind\":\"{}\",\"session\":\"{}\",\"classes\":[{}],\"probabilities\":[{}],\"prediction\":\"{}\",\"prediction_index\":{},\"temperature\":{}}}",
        escape(bundle.name()),
        escape(bundle.kind()),
        escape(bundle.session()),
        classes.join(","),
        probabilities.join(","),
        escape(label),
        prediction.index,
        bundle.temperature()
    );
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

/// Accepts `{"features": [...]}` or a bare array of numbers.
fn parse_features(line: &str, expected: usize) -> Result<Vec<f32>, String> {
    let json = parse_json(line).map_err(|error| format!("input is not valid JSON: {error}"))?;
    let entries = match &json {
        Json::Array(items) => items.as_slice(),
        Json::Object(_) => json
            .get("features")
            .ok_or("input object needs a `features` array")?
            .as_array()
            .ok_or("`features` is not an array")?,
        _ => return Err("input must be an object with `features` or a bare array".to_string()),
    };
    if entries.len() != expected {
        return Err(format!(
            "expected {expected} features, got {}",
            entries.len()
        ));
    }
    let mut features = Vec::with_capacity(expected);
    for (index, entry) in entries.iter().enumerate() {
        let number = entry
            .as_f64()
            .ok_or_else(|| format!("feature {index} is not a number"))?;
        if !number.is_finite() {
            return Err(format!("feature {index} is not finite"));
        }
        features.push(number as f32);
    }
    Ok(features)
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
