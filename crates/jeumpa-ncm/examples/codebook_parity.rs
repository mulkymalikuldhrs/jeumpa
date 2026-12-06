//! Parity check for `train/codebook.py`.
//!
//! The Python pipeline must produce the same codebook as
//! `jeumpa_ncm::train_codebooks` for the same training rows, so the
//! artifact it writes can feed the Rust tokenizer without a translation
//! layer. This example retrains in Rust from the exact rows the pipeline
//! used (`train_features.txt`, one whitespace-separated row per line) and
//! prints their SHA-256 over the concatenated little-endian `f32` bytes.
//!
//! Usage:
//!
//! ```text
//! cargo run -p jeumpa-ncm --example codebook_parity -- <train_features.txt> [levels] [entries] [iterations]
//! ```

use jeumpa_core::hash::sha256_hex;
use jeumpa_ncm::train_codebooks;
use std::fs;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let path = args.first().unwrap_or_else(|| {
        panic!("usage: codebook_parity <train_features.txt> [levels] [entries] [iterations]")
    });
    let levels: usize = args
        .get(1)
        .map_or(3, |value| value.parse().expect("levels must be a usize"));
    let entries: usize = args
        .get(2)
        .map_or(16, |value| value.parse().expect("entries must be a usize"));
    let iterations: usize = args.get(3).map_or(25, |value| {
        value.parse().expect("iterations must be a usize")
    });

    let text =
        fs::read_to_string(path).unwrap_or_else(|error| panic!("cannot read {path}: {error}"));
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

    let codebooks = train_codebooks(&rows, levels, entries, iterations).expect("codebook training");
    let mut bytes = Vec::new();
    for level in &codebooks {
        for entry in level {
            for value in entry {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
        }
    }
    println!(
        "{{\"rows\": {}, \"dim\": {dim}, \"levels\": {levels}, \"entries\": {entries}, \"iterations\": {iterations}, \"codebook_sha256\": \"{}\"}}",
        rows.len(),
        sha256_hex(&bytes)
    );
}
