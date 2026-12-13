//! Alur kerja agen: usul → diff → review → terapkan.
//!
//! `propose` tidak mengubah satu berkas pun. Ia hanya menghitung diff,
//! menyimpannya di `.jeumpa/diffs/`, dan mencatat rencana ke audit.
//! `review` mencatat keputusan manusia. `apply` menolak jalan bila belum ada
//! review `approve`, atau bila berkas berubah sejak usul dibuat.

use crate::audit::{quote, Audit, Record};
use crate::diff::unified_diff;
use crate::sandbox::Sandbox;
use crate::AgentError;
use jeumpa_core::hash::sha256_hex;
use jeumpa_onnx::json::{parse, Json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// Satu operasi dalam rencana.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Operation {
    /// Menulis berkas teks (membuat bila belum ada).
    Write {
        /// Jalur relatif di dalam sandbox.
        path: String,
        /// Isi baru.
        content: String,
    },
    /// Menghapus berkas.
    Delete {
        /// Jalur relatif di dalam sandbox.
        path: String,
    },
}

impl Operation {
    /// Jalur yang disentuh operasi ini.
    pub fn path(&self) -> &str {
        match self {
            Self::Write { path, .. } | Self::Delete { path } => path,
        }
    }
}

/// Rencana perubahan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// Operasi berurutan.
    pub operations: Vec<Operation>,
}

/// Satu berkas yang berubah.
#[derive(Clone, Debug)]
pub struct Change {
    /// Jalur relatif.
    pub path: String,
    /// SHA-256 isi lama, `None` bila berkas belum ada.
    pub before_sha256: Option<String>,
    /// SHA-256 isi baru, `None` bila berkas dihapus.
    pub after_sha256: Option<String>,
    /// Diff berkas ini.
    pub diff: String,
}

/// Usul yang belum diterapkan.
#[derive(Clone, Debug)]
pub struct Proposal {
    /// Id transaksi.
    pub txn: String,
    /// Berkas yang berubah.
    pub changes: Vec<Change>,
    /// Gabungan semua diff.
    pub diff: String,
    /// SHA-256 dari `diff`.
    pub diff_sha256: String,
    /// Tempat diff disimpan.
    pub diff_path: PathBuf,
}

/// Membaca rencana dari JSON:
/// `{"operations":[{"op":"write","path":"a","content":"..."},{"op":"delete","path":"b"}]}`
pub fn parse_plan(text: &str) -> Result<Plan, AgentError> {
    let value = parse(text)
        .map_err(|error| AgentError::Plan(format!("rencana bukan JSON yang sah: {error}")))?;
    let operations = value
        .get("operations")
        .and_then(Json::as_array)
        .ok_or_else(|| AgentError::Plan(String::from("rencana butuh larik `operations`")))?;
    let mut parsed = Vec::with_capacity(operations.len());
    for (index, operation) in operations.iter().enumerate() {
        let at = format!("operations[{index}]");
        let kind = operation
            .get("op")
            .and_then(Json::as_str)
            .ok_or_else(|| AgentError::Plan(format!("{at} butuh string `op`")))?;
        let path = operation
            .get("path")
            .and_then(Json::as_str)
            .ok_or_else(|| AgentError::Plan(format!("{at} butuh string `path`")))?
            .to_string();
        match kind {
            "write" => {
                let content = operation
                    .get("content")
                    .and_then(Json::as_str)
                    .ok_or_else(|| AgentError::Plan(format!("{at} butuh string `content`")))?
                    .to_string();
                parsed.push(Operation::Write { path, content });
            }
            "delete" => parsed.push(Operation::Delete { path }),
            other => {
                return Err(AgentError::Plan(format!(
                    "{at} memakai op `{other}`; yang ada hanya write dan delete"
                )));
            }
        }
    }
    Ok(Plan { operations: parsed })
}

/// Agen dengan satu sandbox dan satu audit log.
pub struct Agent {
    sandbox: Sandbox,
    audit: Audit,
}

impl Agent {
    /// Membuka akar sandbox dan audit log di `.jeumpa/audit.jsonl`.
    pub fn open(root: impl AsRef<std::path::Path>) -> Result<Self, AgentError> {
        let sandbox = Sandbox::open(root)?;
        let audit = Audit::open(sandbox.metadata_dir().join("audit.jsonl"))?;
        Ok(Self { sandbox, audit })
    }

    /// Sandbox yang dipakai.
    pub fn sandbox(&self) -> &Sandbox {
        &self.sandbox
    }

    /// Catatan audit.
    pub fn records(&self) -> &[Record] {
        self.audit.records()
    }

    /// Membuat usul dari teks rencana. Tidak menyentuh berkas kerja.
    pub fn propose(&mut self, plan_text: &str) -> Result<Proposal, AgentError> {
        let plan = parse_plan(plan_text)?;
        if plan.operations.is_empty() {
            return Err(AgentError::Plan(String::from("rencana kosong")));
        }
        if plan.operations.len() > self.sandbox.limits().max_ops {
            return Err(AgentError::Plan(format!(
                "rencana punya {} operasi, batas {}",
                plan.operations.len(),
                self.sandbox.limits().max_ops
            )));
        }

        let mut seen = BTreeSet::new();
        let mut changes = Vec::new();
        let mut base: Vec<(String, Option<String>)> = Vec::new();
        for operation in &plan.operations {
            let path = operation.path();
            if !seen.insert(path.to_string()) {
                return Err(AgentError::Plan(format!(
                    "jalur `{path}` muncul lebih dari sekali"
                )));
            }
            let before = self.sandbox.read(path)?;
            let after = match operation {
                Operation::Write { content, .. } => Some(content.clone()),
                Operation::Delete { .. } => None,
            };
            let before_sha256 = before.as_deref().map(|text| sha256_hex(text.as_bytes()));
            let after_sha256 = after.as_deref().map(|text| sha256_hex(text.as_bytes()));
            base.push((path.to_string(), before_sha256.clone()));
            if before == after {
                continue;
            }
            let diff = unified_diff(
                path,
                before.as_deref().unwrap_or(""),
                after.as_deref().unwrap_or(""),
            );
            changes.push(Change {
                path: path.to_string(),
                before_sha256,
                after_sha256,
                diff,
            });
        }
        if changes.is_empty() {
            return Err(AgentError::Plan(String::from(
                "rencana tidak mengubah apa pun",
            )));
        }

        let txn = format!("txn-{:04}", self.audit.len() + 1);
        let mut diff = String::new();
        for change in &changes {
            diff.push_str(&change.diff);
        }
        let diff_sha256 = sha256_hex(diff.as_bytes());
        let diff_path = self
            .sandbox
            .metadata_dir()
            .join("diffs")
            .join(format!("{txn}.diff"));
        write_metadata_file(&diff_path, &diff)?;

        let pending = self
            .sandbox
            .metadata_dir()
            .join("pending")
            .join(format!("{txn}.json"));
        write_metadata_file(
            &pending,
            &pending_json(&txn, plan_text, &diff_sha256, &base),
        )?;

        let paths: Vec<&str> = changes.iter().map(|change| change.path.as_str()).collect();
        self.audit.append(
            "plan",
            &txn,
            &format!(
                "changes={} diff_sha256={} paths={}",
                changes.len(),
                diff_sha256,
                paths.join(",")
            ),
        )?;

        Ok(Proposal {
            txn,
            changes,
            diff,
            diff_sha256,
            diff_path,
        })
    }

    /// Mencatat keputusan review manusia. Satu transaksi hanya sekali.
    pub fn review(&mut self, txn: &str, approve: bool, reviewer: &str) -> Result<(), AgentError> {
        let reviewer = reviewer.trim();
        if reviewer.is_empty() {
            return Err(AgentError::Plan(String::from(
                "review butuh nama reviewer yang tidak kosong",
            )));
        }
        if reviewer.chars().any(char::is_control) {
            return Err(AgentError::Plan(String::from(
                "nama reviewer tidak boleh memuat karakter kontrol",
            )));
        }
        if !self
            .audit
            .records()
            .iter()
            .any(|record| record.txn == txn && record.action == "plan")
        {
            return Err(AgentError::State(format!(
                "transaksi `{txn}` tidak dikenal"
            )));
        }
        if self
            .audit
            .records()
            .iter()
            .any(|record| record.txn == txn && record.action == "review")
        {
            return Err(AgentError::State(format!(
                "transaksi `{txn}` sudah direview"
            )));
        }
        if self.applied(txn) {
            return Err(AgentError::State(format!(
                "transaksi `{txn}` sudah diterapkan"
            )));
        }
        let decision = if approve { "approve" } else { "reject" };
        self.audit
            .append("review", txn, &format!("{decision} reviewer={reviewer}"))?;
        Ok(())
    }

    /// Menerapkan transaksi yang sudah di-approve dan belum basi.
    pub fn apply(&mut self, txn: &str) -> Result<usize, AgentError> {
        if self.applied(txn) {
            return Err(AgentError::State(format!(
                "transaksi `{txn}` sudah diterapkan"
            )));
        }
        let approved = self.audit.records().iter().any(|record| {
            record.txn == txn
                && record.action == "review"
                && record.detail.starts_with("approve reviewer=")
        });
        if !approved {
            return Err(AgentError::State(format!(
                "`{txn}` belum di-approve; jalankan review dulu"
            )));
        }

        let pending = self
            .sandbox
            .metadata_dir()
            .join("pending")
            .join(format!("{txn}.json"));
        let text = std::fs::read_to_string(&pending).map_err(|error| {
            AgentError::State(format!(
                "`{}` tidak bisa dibaca: {error}",
                pending.display()
            ))
        })?;
        let (plan_text, base) = parse_pending(&text)?;
        let plan = parse_plan(&plan_text)?;

        // Periksa semua dasar dulu, baru tulis. Bila satu berkas berubah,
        // tidak ada yang diterapkan.
        for operation in &plan.operations {
            let path = operation.path();
            let current = self.sandbox.read(path)?;
            let sha = current.as_deref().map(|text| sha256_hex(text.as_bytes()));
            let expected = base.get(path).ok_or_else(|| {
                AgentError::State(format!("catatan pending tidak punya hash dasar `{path}`"))
            })?;
            if &sha != expected {
                return Err(AgentError::State(format!(
                    "`{path}` berubah sejak usul dibuat; buat rencana baru"
                )));
            }
        }

        let mut applied = Vec::new();
        for operation in &plan.operations {
            match operation {
                Operation::Write { path, content } => {
                    self.sandbox.write(path, content)?;
                    applied.push(path.clone());
                }
                Operation::Delete { path } => {
                    if self.sandbox.remove(path)? {
                        applied.push(path.clone());
                    }
                }
            }
        }
        if applied.is_empty() {
            return Err(AgentError::State(String::from("tidak ada yang diterapkan")));
        }
        self.audit.append(
            "apply",
            txn,
            &format!("files={} paths={}", applied.len(), applied.join(",")),
        )?;
        Ok(applied.len())
    }

    /// Memeriksa ulang rantai audit dari disk.
    pub fn verify_audit(&self) -> Result<usize, AgentError> {
        self.audit.verify()
    }

    /// Menambah satu catatan bebas ke audit log, misalnya pilihan loop.
    pub fn note(&mut self, action: &str, txn: &str, detail: &str) -> Result<(), AgentError> {
        if action.is_empty() || action.chars().any(char::is_control) {
            return Err(AgentError::Plan(String::from(
                "nama aksi audit harus tidak kosong dan tanpa karakter kontrol",
            )));
        }
        self.audit.append(action, txn, detail).map(|_| ())
    }

    /// Rencana yang tersimpan untuk satu transaksi, bila masih ada.
    pub fn pending_plan(&self, txn: &str) -> Result<Option<Plan>, AgentError> {
        let path = self
            .sandbox
            .metadata_dir()
            .join("pending")
            .join(format!("{txn}.json"));
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                let (plan_text, _) = parse_pending(&text)?;
                Ok(Some(parse_plan(&plan_text)?))
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(AgentError::Io(format!(
                "`{}` tidak bisa dibaca: {error}",
                path.display()
            ))),
        }
    }

    fn applied(&self, txn: &str) -> bool {
        self.audit
            .records()
            .iter()
            .any(|record| record.txn == txn && record.action == "apply")
    }
}

fn pending_json(
    txn: &str,
    plan_text: &str,
    diff_sha256: &str,
    base: &[(String, Option<String>)],
) -> String {
    let mut out = String::from("{");
    out.push_str(&format!("\"txn\":{},", quote(txn)));
    out.push_str(&format!("\"plan\":{},", quote(plan_text)));
    out.push_str(&format!("\"diff_sha256\":{},", quote(diff_sha256)));
    out.push_str("\"base\":[");
    for (index, (path, sha)) in base.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str("{\"path\":");
        out.push_str(&quote(path));
        out.push_str(",\"sha256\":");
        match sha {
            Some(sha) => out.push_str(&quote(sha)),
            None => out.push_str("null"),
        }
        out.push('}');
    }
    out.push_str("]}");
    out
}

fn parse_pending(text: &str) -> Result<(String, BTreeMap<String, Option<String>>), AgentError> {
    let value = parse(text).map_err(|error| {
        AgentError::State(format!("catatan pending bukan JSON yang sah: {error}"))
    })?;
    let plan = value
        .get("plan")
        .and_then(Json::as_str)
        .ok_or_else(|| AgentError::State(String::from("catatan pending tidak punya `plan`")))?
        .to_string();
    let entries = value
        .get("base")
        .and_then(Json::as_array)
        .ok_or_else(|| AgentError::State(String::from("catatan pending tidak punya `base`")))?;
    let mut base = BTreeMap::new();
    for entry in entries {
        let path = entry
            .get("path")
            .and_then(Json::as_str)
            .ok_or_else(|| AgentError::State(String::from("`base` butuh string `path`")))?
            .to_string();
        let sha = entry
            .get("sha256")
            .and_then(Json::as_str)
            .map(str::to_string);
        base.insert(path, sha);
    }
    Ok((plan, base))
}

fn write_metadata_file(path: &std::path::Path, text: &str) -> Result<(), AgentError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| {
            AgentError::Io(format!("`{}` tidak bisa dibuat: {error}", parent.display()))
        })?;
    }
    std::fs::write(path, text).map_err(|error| {
        AgentError::Io(format!("`{}` tidak bisa ditulis: {error}", path.display()))
    })
}
