//! Reload check for the canonical codebook file.
//!
//! `codebook.vq` is what a tokenizer is actually shipped as: the Python
//! pipeline writes it, and inference loads it with
//! `ResidualVq::from_text`. This example reads that file, writes it back
//! untouched, re-encodes the training rows, and compares the result with the
//! codes the pipeline recorded. It prints one JSON line on stdout so
//! `train/codebook.py --parity` can check the hashes against
//! `codebook.json`.
//!
//! Usage:
//!
//! ```text
//! cargo run -q --release -p jeumpa-ncm --example codebook_reload -- <seed dir>
//! ```

use jeumpa_core::hash::sha256_hex;
use jeumpa_ncm::ResidualVq;
use std::fs;
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seed_dir = args.first().unwrap_or_else(|| {
        panic!("usage: codebook_reload <seed dir>");
    });
    let seed_dir = Path::new(seed_dir);

    let canonical_path = seed_dir.join("codebook.vq");
    let features_path = seed_dir.join("train_features.txt");
    let codes_path = seed_dir.join("train_codes.txt");

    let text = fs::read_to_string(&canonical_path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", canonical_path.display()));
    let tokenizer = ResidualVq::from_text(&text)
        .unwrap_or_else(|error| panic!("cannot load {}: {error}", canonical_path.display()));

    let reloaded_text = tokenizer.to_text();
    let text_identical = reloaded_text == text;

    let features = fs::read_to_string(&features_path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", features_path.display()));
    let rows = parse_features(&features);

    let recorded = fs::read_to_string(&codes_path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", codes_path.display()));
    let mut reloaded_codes = String::new();
    let mut codes_identical = true;
    for (number, row) in rows.iter().enumerate() {
        let codes = tokenizer
            .encode(row)
            .unwrap_or_else(|error| panic!("line {} cannot be encoded: {error}", number + 1));
        let line: Vec<String> = codes.iter().map(u32::to_string).collect();
        let line = line.join(" ");
        let expected = recorded.lines().nth(number);
        if expected != Some(line.as_str()) {
            codes_identical = false;
        }
        reloaded_codes.push_str(&line);
        reloaded_codes.push('\n');
    }
    if recorded.lines().count() != rows.len() {
        codes_identical = false;
    }

    let entries = tokenizer
        .entries(0)
        .expect("a codebook has at least one level");
    println!(
        "{{\"format\": \"jeumpa-residual-codebook 1\", \"rows\": {}, \"dim\": {}, \"levels\": {}, \"entries\": {entries}, \"checksum_fnv1a64\": \"{:016x}\", \"file_sha256\": \"{}\", \"reloaded_codebook_sha256\": \"{}\", \"reloaded_codes_sha256\": \"{}\", \"text_identical\": {text_identical}, \"codes_identical\": {codes_identical}}}",
        rows.len(),
        tokenizer.dim(),
        tokenizer.levels(),
        tokenizer.checksum(),
        sha256_hex(text.as_bytes()),
        sha256_hex(reloaded_text.as_bytes()),
        sha256_hex(reloaded_codes.as_bytes()),
    );
}

fn parse_features(text: &str) -> Vec<Vec<f32>> {
    let mut rows: Vec<Vec<f32>> = Vec::new();
    for (number, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let row: Vec<f32> = line
            .split_whitespace()
            .map(|field| {
                field
                    .parse()
                    .unwrap_or_else(|_| panic!("line {}: unparsable {field:?}", number + 1))
            })
            .collect();
        rows.push(row);
    }
    let dim = rows.first().expect("feature file is empty").len();
    for (number, row) in rows.iter().enumerate() {
        assert_eq!(row.len(), dim, "line {}: ragged row", number + 1);
    }
    rows
}
