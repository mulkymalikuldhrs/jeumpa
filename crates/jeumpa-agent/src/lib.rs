//! jeumpa-agent — kerangka Gate 7.
//!
//! Agen kecil yang:
//! 1. hanya menulis di dalam satu direktori akar (sandbox) dan menolak jalan
//!    keluar, jalur absolut, symlink keluar, dan berkas binari;
//! 2. tidak pernah menyentuh berkas saat usul dibuat: setiap perubahan
//!    menjadi unified diff yang harus dibaca manusia;
//! 3. mencatat setiap langkah ke `audit.jsonl` dengan rantai hash SHA-256,
//!    sehingga satu baris yang diubah membuat rantai gagal diverifikasi;
//! 4. tidak menerapkan apa pun sebelum ada review `approve` tercatat;
//! 5. memilih langkah berikutnya dari audit log dengan aturan tetap, bukan
//!    model terlatih, dan bisa dilanjutkan setelah proses berhenti.
//!
//! Crate ini tidak memakai jaringan. Bukti isolasi dan sandbox ada di
//! `runs/023-agent-sandbox/`; bukti loop pemilih tindakan ada di
//! `runs/024-action-loop/`. Jalur keputusan Fase 6 tidak berubah.

pub mod action;
pub mod agent;
pub mod audit;
pub mod diff;
pub mod sandbox;

pub use action::{Action, ActionLoop, Policy};
pub use agent::{parse_plan, Agent, Change, Operation, Plan, Proposal};
pub use audit::{Audit, Record};
pub use diff::unified_diff;
pub use jeumpa_core::hash::sha256_hex;
pub use sandbox::{Limits, Sandbox, META_DIR};

use std::fmt;

/// Kesalahan kerangka agen.
#[derive(Debug)]
pub enum AgentError {
    /// Berkas atau direktori tidak bisa dibaca atau ditulis.
    Io(String),
    /// Jalur atau batas sandbox dilanggar.
    Sandbox(String),
    /// Rencana tidak sah.
    Plan(String),
    /// Audit log rusak atau tidak bisa ditulis.
    Audit(String),
    /// Urutan langkah salah, misalnya apply sebelum review.
    State(String),
}

impl fmt::Display for AgentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(message) => write!(f, "io: {message}"),
            Self::Sandbox(message) => write!(f, "sandbox: {message}"),
            Self::Plan(message) => write!(f, "plan: {message}"),
            Self::Audit(message) => write!(f, "audit: {message}"),
            Self::State(message) => write!(f, "state: {message}"),
        }
    }
}

impl std::error::Error for AgentError {}
