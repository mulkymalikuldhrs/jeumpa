//! Keputusan terstruktur: prediksi bundle menjadi objek JSON
//! `schemas/decision.schema.json`.
//!
//! Ini titik awal Fase 6 yang terukur. Yang dikerjakan hanya yang bisa
//! dipertanggungjawabkan oleh artefak yang ada:
//!
//! - `prediction.probabilities` datang dari graph bundle, bukan dari angka
//!   yang dikarang di sini.
//! - `prediction_set` berisi satu kelas teratas. Repo ini belum punya
//!   kalibrator conformal untuk bundle mana pun, jadi `calibrated` bernilai
//!   `false`, `calibration_method` dan `nominal_coverage` bernilai `null`.
//! - `uncertainty.abstain` dan `decision.choice` mengikuti policy Gate 2
//!   dari `jeumpa_decide::DecisionHead`: abstain bila set kosong atau bila
//!   probabilitas teratas di bawah ambang. Karena set tidak pernah kosong
//!   di sini, satu-satunya alasan abstain adalah `low_confidence`.
//! - `metadata.config_hash` adalah SHA-256 `model.json` + `model.onnx`, dan
//!   `metadata.ms` adalah waktu prediksi yang benar-benar diukur.
//!
//! Keluaran diperiksa terhadap skema sebelum dicetak. Bila skema dan kode
//! berbeda, perintah gagal dengan kode galat, bukan mencetak dokumen yang
//! tidak sah.

#![forbid(unsafe_code)]

use crate::{evaluate_line, Bundle};
use jeumpa_decide::decision::{DecisionHead, DecisionRequest, PredictionType};
use jeumpa_decide::schema::validate_decision_json;
use jeumpa_decide::Distribution;
use std::time::Instant;

/// Ambang policy bawaan, sama dengan policy Gate 2 (`docs/criteria.md`).
pub const DEFAULT_THRESHOLD: f32 = 0.60;

/// Pilihan policy untuk satu keputusan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DecideOptions {
    /// Ambang probabilitas teratas agar policy menjawab.
    pub threshold: f32,
    /// `false` membuat policy selalu menjawab; alasannya tetap dilaporkan.
    pub allow_abstain: bool,
}

impl Default for DecideOptions {
    fn default() -> Self {
        Self {
            threshold: DEFAULT_THRESHOLD,
            allow_abstain: true,
        }
    }
}

/// Menilai satu baris masukan dan mengembalikan objek keputusan JSON.
///
/// Baris masukan sama dengan `predict`: `{"features": [...]}` atau array
/// angka langsung.
pub fn decide_line(bundle: &Bundle, line: &str, options: &DecideOptions) -> Result<String, String> {
    let started = Instant::now();
    let report = evaluate_line(bundle, line)?;
    let ms = started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64;

    let classes: Vec<&str> = bundle.classes().iter().map(String::as_str).collect();
    let distribution = Distribution::new(report.probabilities.clone())
        .map_err(|error| format!("graph output is not a distribution: {error}"))?;
    let prediction_set = [report.index];

    let head = DecisionHead::new(
        format!("{}@{}", bundle.name(), bundle.session()),
        bundle.config_hash(),
        options.threshold,
    )
    .with_abstain_allowed(options.allow_abstain);

    let output = head
        .decide(&DecisionRequest {
            classes: &classes,
            probabilities: &distribution,
            prediction_set: &prediction_set,
            prediction_type: if classes.len() == 2 {
                PredictionType::Binary
            } else {
                PredictionType::Multiclass
            },
            levels_used: None,
            ms,
        })
        .map_err(|error| format!("cannot build a decision: {error}"))?;

    let json = output.to_json();
    validate_decision_json(&json)
        .map_err(|error| format!("decision output does not match the schema: {error}"))?;
    Ok(json)
}
