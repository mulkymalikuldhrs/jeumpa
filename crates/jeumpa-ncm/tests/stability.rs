//! Tes kontrak tahap A ADR-0006 untuk kode yang stabil antar-jalan.
//!
//! Dua hal yang dibuktikan di sini dan tidak bisa dibuktikan oleh tes unit di
//! dalam `lib.rs`:
//!
//! 1. Angka pada `data/golden-tokenizer.txt` cocok dengan hasil `encode` yang
//!    dihitung di proses ini. Fixture itu ditulis tangan dari codebook yang
//!    bisa dihitung manual, bukan disalin dari keluaran kode.
//! 2. Kode untuk input yang sama identik ketika encode dijalankan di proses
//!    terpisah. Bin `ncm_codes` dijalankan beberapa kali sebagai proses anak,
//!    sehingga RNG, jam, alamat memori, atau urutan iterasi hash yang berbeda
//!    antar-jalan akan terlihat sebagai perbedaan keluaran.
//! 3. `data/golden-codebook.vq` — bentuk kanonik yang disimpan — dimuat ulang
//!    menjadi tokenizer yang bit dan kodenya sama dengan fixture desimal.

use jeumpa_ncm::ResidualVq;
use std::process::Command;

const GOLDEN: &str = include_str!("../data/golden-tokenizer.txt");
const GOLDEN_VQ: &str = include_str!("../data/golden-codebook.vq");

struct Golden {
    dim: usize,
    codebooks: Vec<Vec<Vec<f32>>>,
    cases: Vec<(Vec<f32>, Vec<u32>)>,
}

fn parse(text: &str) -> Golden {
    let mut dim = None;
    let mut codebooks: Vec<Vec<Vec<f32>>> = Vec::new();
    let mut cases = Vec::new();

    for (number, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (directive, rest) = line
            .split_once(' ')
            .unwrap_or_else(|| panic!("line {} has no directive body", number + 1));
        match directive {
            "dim" => {
                dim = Some(
                    rest.trim()
                        .parse::<usize>()
                        .unwrap_or_else(|_| panic!("line {} has a bad dim", number + 1)),
                );
            }
            "level" => {
                let entries = rest
                    .split('|')
                    .map(|entry| {
                        entry
                            .split_whitespace()
                            .map(|value| {
                                value.parse::<f32>().unwrap_or_else(|_| {
                                    panic!("line {} has a bad codebook value", number + 1)
                                })
                            })
                            .collect::<Vec<f32>>()
                    })
                    .collect::<Vec<_>>();
                codebooks.push(entries);
            }
            "input" => {
                let (values, codes) = rest
                    .split_once("->")
                    .unwrap_or_else(|| panic!("line {} has no -> separator", number + 1));
                let values = values
                    .split_whitespace()
                    .map(|value| {
                        value
                            .parse::<f32>()
                            .unwrap_or_else(|_| panic!("line {} has a bad input", number + 1))
                    })
                    .collect::<Vec<f32>>();
                let codes = codes
                    .split_whitespace()
                    .map(|code| {
                        code.parse::<u32>()
                            .unwrap_or_else(|_| panic!("line {} has a bad code", number + 1))
                    })
                    .collect::<Vec<u32>>();
                cases.push((values, codes));
            }
            other => panic!("line {} has unknown directive {other}", number + 1),
        }
    }

    Golden {
        dim: dim.expect("fixture declares dim"),
        codebooks,
        cases,
    }
}

fn build(golden: &Golden) -> ResidualVq {
    ResidualVq::new(golden.dim, golden.codebooks.clone()).expect("golden codebook is valid")
}

fn expected_stdout(golden: &Golden) -> String {
    let mut output = String::new();
    for (_, codes) in &golden.cases {
        let codes: Vec<String> = codes.iter().map(u32::to_string).collect();
        output.push_str(&codes.join(" "));
        output.push('\n');
    }
    output
}

#[test]
fn canonical_file_loads_into_the_golden_tokenizer() {
    let golden = parse(GOLDEN);
    let tokenizer = ResidualVq::from_text(GOLDEN_VQ).expect("golden-codebook.vq loads");

    // Teks yang ditulis kembali harus byte-identik: tidak ada normalisasi
    // diam-diam yang membuat format bergeser antar-versi.
    assert_eq!(tokenizer.to_text(), GOLDEN_VQ, "canonical text changed");
    assert_eq!(tokenizer.dim(), golden.dim);
    assert_eq!(tokenizer.levels(), golden.codebooks.len());

    // Bit hasil muat harus sama dengan angka desimal di fixture, jadi hex
    // di berkas kanonik bukan sekadar bisa dibaca, tetapi menamai nilai
    // yang sama persis.
    for (level, entries) in golden.codebooks.iter().enumerate() {
        assert_eq!(tokenizer.entries(level), Some(entries.len()));
        for (entry, expected) in entries.iter().enumerate() {
            let actual: Vec<u32> = tokenizer
                .codebook_entry(level, entry)
                .expect("fixture entry exists")
                .iter()
                .map(|value| value.to_bits())
                .collect();
            let expected: Vec<u32> = expected.iter().map(|value| value.to_bits()).collect();
            assert_eq!(actual, expected, "level {level} entry {entry}");
        }
    }

    for (input, expected) in &golden.cases {
        assert_eq!(
            &tokenizer.encode(input).expect("golden input is finite"),
            expected,
            "input {input:?}"
        );
    }
}

#[test]
fn golden_fixture_matches_in_process_encoding() {
    let golden = parse(GOLDEN);
    assert_eq!(golden.dim, 2, "fixture dimension");
    assert_eq!(golden.codebooks.len(), 3, "fixture level count");
    assert!(golden.cases.len() >= 8, "fixture case count");

    let tokenizer = build(&golden);
    for (input, expected) in &golden.cases {
        assert_eq!(
            &tokenizer.encode(input).expect("golden input is finite"),
            expected,
            "input {input:?}"
        );
    }
}

#[test]
fn codes_are_identical_in_separately_launched_processes() {
    let golden = parse(GOLDEN);
    let expected = expected_stdout(&golden);
    let binary = env!("CARGO_BIN_EXE_ncm_codes");

    let mut outputs = Vec::new();
    for run in 0..3 {
        let finished = Command::new(binary)
            .output()
            .unwrap_or_else(|error| panic!("run {run} could not start ncm_codes: {error}"));
        assert!(
            finished.status.success(),
            "run {run} exited with {}: {}",
            finished.status,
            String::from_utf8_lossy(&finished.stderr)
        );
        let stdout = String::from_utf8(finished.stdout).expect("codes are ASCII");
        assert_eq!(stdout, expected, "run {run} disagrees with the fixture");
        outputs.push(stdout);
    }
    assert!(
        outputs.windows(2).all(|pair| pair[0] == pair[1]),
        "two runs of the same binary produced different codes"
    );
}

#[test]
fn decoding_and_re_encoding_the_fixture_returns_the_same_codes() {
    let golden = parse(GOLDEN);
    let tokenizer = build(&golden);
    for (input, expected) in &golden.cases {
        let reconstruction = tokenizer.decode(expected).expect("fixture codes are known");
        // Rekonstruksi adalah jumlah vektor codebook, jadi encode ulang harus
        // memilih kode yang sama persis: tidak ada sisa yang membuat level
        // berikutnya berubah pikiran.
        assert_eq!(
            tokenizer
                .encode(&reconstruction)
                .expect("reconstruction is finite"),
            *expected,
            "input {input:?} re-encoded differently"
        );
    }
}
