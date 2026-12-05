//! Bukti tahap A tersambung ke `runs/008-ncm-tokenizer/metrics.json`.
//!
//! Dua hal yang dibuktikan:
//!
//! 1. Bin `tokenizer_evidence` mencetak JSON yang **sama persis** dengan
//!    berkas bukti yang di-commit. Kalau korpus, codebook, atau algoritma
//!    encode berubah, angka di `runs/` tidak lagi cocok dan tes gagal.
//! 2. Dua proses terpisah menghasilkan keluaran identik, jadi angka itu
//!    bukan efek satu proses (alamat memori, urutan iterasi, jam).

use std::process::Command;

const COMMITTED: &str = include_str!("../../../runs/008-ncm-tokenizer/metrics.json");

fn run() -> String {
    let binary = env!("CARGO_BIN_EXE_tokenizer_evidence");
    let finished = Command::new(binary)
        .output()
        .expect("tokenizer_evidence could not start");
    assert!(
        finished.status.success(),
        "tokenizer_evidence exited with {}: {}",
        finished.status,
        String::from_utf8_lossy(&finished.stderr)
    );
    String::from_utf8(finished.stdout).expect("evidence output is UTF-8")
}

#[test]
fn committed_metrics_match_a_fresh_run() {
    assert_eq!(
        run(),
        COMMITTED,
        "runs/008-ncm-tokenizer/metrics.json is stale; regenerate it with \
         `cargo run -p jeumpa-ncm --bin tokenizer_evidence > runs/008-ncm-tokenizer/metrics.json`"
    );
}

#[test]
fn two_processes_produce_the_same_evidence() {
    let first = run();
    let second = run();
    assert_eq!(first, second, "two runs disagreed");
}
