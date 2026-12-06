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

/// Bukti replay lintas lingkungan (`scripts/replay-cross.sh`) harus tetap
/// menyertakan sumbu toolchain, target bytecode, dan ISA native, dan tidak
/// boleh di-commit dalam keadaan ada pemeriksaan yang gagal.
#[test]
fn cross_environment_evidence_covers_three_axes() {
    let report = include_str!("../../../runs/010-replay-cross/report.txt");
    let environments: Vec<&str> = report
        .lines()
        .filter(|line| line.starts_with("environment: "))
        .collect();

    assert!(
        environments.len() >= 3,
        "expected host, another toolchain, and another target: {environments:?}"
    );
    for environment in &environments {
        assert!(
            environment.contains("tokenizer=match"),
            "tokenizer is not identical: {environment}"
        );
        assert!(
            !environment.contains("replay=mismatch") && !environment.contains("replay=run-failed"),
            "a replay check failed: {environment}"
        );
    }
    assert!(
        environments
            .iter()
            .any(|line| line.contains("id=toolchain-")),
        "no second compiler version in the evidence"
    );
    assert!(
        environments
            .iter()
            .any(|line| line.contains("target=wasm32-wasip1")),
        "no bytecode target in the evidence"
    );
    assert!(
        environments
            .iter()
            .any(|line| line.contains("target=aarch64-unknown-linux-gnu")),
        "no native ARM ISA in the evidence"
    );
    assert!(
        environments
            .iter()
            .filter(|line| line.contains("replay=match"))
            .count()
            >= 2,
        "host and the second toolchain must match exactly"
    );
}

/// Bukti drift 10 seed (`scripts/replay-drift.sh`): setiap lingkungan harus
/// mempertahankan seluruh medan keputusan pada 10/10 seed, dan geseran
/// besaran harus tetap di bawah toleransi yang dilaporkan (<1e-3).
#[test]
fn ten_seed_drift_keeps_decisions_within_tolerance() {
    let summary = include_str!("../../../runs/011-replay-drift/summary.json");
    for seed in 1337..=1346 {
        assert!(
            summary.contains(&format!("\n    {seed}")),
            "seed {seed} is missing from the drift evidence"
        );
    }
    for environment in ["aarch64-unknown-linux-gnu", "wasm32-wasip1"] {
        assert!(
            summary.contains(&format!("\"{environment}\": {{")),
            "environment {environment} is missing from the drift evidence"
        );
    }
    assert_eq!(
        summary
            .matches("\"decision_fields_identical_seeds\": 10")
            .count(),
        2,
        "every environment must keep every decision field on all 10 seeds"
    );
    assert_eq!(
        summary.matches("\"replay_mismatch_seeds\": 0").count(),
        2,
        "a replay line disagreed on fields other than the probability digests"
    );
    assert!(
        summary.contains("\"replay_digest_drift_seeds\": 10"),
        "the drift evidence no longer records digest-only drift"
    );

    let mut maxima = 0usize;
    for (index, _) in summary.match_indices("\"max_abs_delta\": ") {
        let rest = &summary[index + "\"max_abs_delta\": ".len()..];
        let value = rest
            .split([',', '\n'])
            .next()
            .expect("a value after max_abs_delta")
            .parse::<f64>()
            .expect("max_abs_delta must be numeric");
        assert!(
            value < 1e-3,
            "measured drift {value} exceeds the reported tolerance"
        );
        maxima += 1;
    }
    assert!(
        maxima >= 2,
        "expected per-environment max_abs_delta entries"
    );
}
