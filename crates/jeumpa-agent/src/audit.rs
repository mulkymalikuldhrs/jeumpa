//! Audit log berantai hash.
//!
//! Setiap baris di `audit.jsonl` adalah satu objek JSON dengan `seq`, `time`,
//! `action`, `txn`, `detail`, `prev`, dan `hash`. `hash` adalah SHA-256 dari
//! `seq|time|action|txn|detail|prev`. Baris pertama memakai `prev` berisi 64
//! nol. Mengubah satu baris membuat rantai gagal saat dibuka, jadi log tidak
//! bisa disunting diam-diam tanpa jejak.

use crate::AgentError;
use jeumpa_core::hash::sha256_hex;
use jeumpa_onnx::json::{parse, Json};
use std::path::{Path, PathBuf};

/// Nilai `prev` untuk baris pertama.
pub const GENESIS: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// Satu catatan audit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// Nomor urut, mulai dari 1.
    pub seq: u64,
    /// Waktu Unix, detik.
    pub time: u64,
    /// `plan`, `review`, atau `apply`.
    pub action: String,
    /// Id transaksi, misalnya `txn-0001`.
    pub txn: String,
    /// Rincian bebas, satu baris.
    pub detail: String,
    /// Hash catatan sebelumnya.
    pub prev: String,
    /// Hash catatan ini.
    pub hash: String,
}

impl Record {
    fn canonical(&self) -> String {
        format!(
            "{}|{}|{}|{}|{}|{}",
            self.seq, self.time, self.action, self.txn, self.detail, self.prev
        )
    }

    fn compute_hash(&self) -> String {
        sha256_hex(self.canonical().as_bytes())
    }

    fn to_json(&self) -> String {
        let mut out = String::from("{");
        out.push_str(&format!("\"seq\":{},", self.seq));
        out.push_str(&format!("\"time\":{},", self.time));
        out.push_str(&format!("\"action\":{},", quote(&self.action)));
        out.push_str(&format!("\"txn\":{},", quote(&self.txn)));
        out.push_str(&format!("\"detail\":{},", quote(&self.detail)));
        out.push_str(&format!("\"prev\":{},", quote(&self.prev)));
        out.push_str(&format!("\"hash\":{}", quote(&self.hash)));
        out.push('}');
        out
    }

    fn from_json(line: &str) -> Result<Self, String> {
        let value = parse(line).map_err(|error| error.to_string())?;
        Ok(Self {
            seq: number(&value, "seq")?,
            time: number(&value, "time")?,
            action: text(&value, "action")?,
            txn: text(&value, "txn")?,
            detail: text(&value, "detail")?,
            prev: text(&value, "prev")?,
            hash: text(&value, "hash")?,
        })
    }
}

/// Audit log yang dibuka dari satu berkas.
pub struct Audit {
    path: PathBuf,
    records: Vec<Record>,
}

impl Audit {
    /// Membuka log; berkas yang sudah ada langsung diverifikasi.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, AgentError> {
        let path = path.as_ref().to_path_buf();
        let mut audit = Self {
            path,
            records: Vec::new(),
        };
        audit.load()?;
        Ok(audit)
    }

    fn load(&mut self) -> Result<(), AgentError> {
        if !self.path.exists() {
            return Ok(());
        }
        let text = std::fs::read_to_string(&self.path).map_err(|error| {
            AgentError::Audit(format!(
                "`{}` tidak bisa dibaca: {error}",
                self.path.display()
            ))
        })?;
        let mut records: Vec<Record> = Vec::new();
        let mut previous = String::from(GENESIS);
        for (index, line) in text.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let record = Record::from_json(line).map_err(|error| {
                AgentError::Audit(format!("baris audit {} tidak sah: {error}", index + 1))
            })?;
            if record.seq != records.len() as u64 + 1 {
                return Err(AgentError::Audit(format!(
                    "baris audit {} punya seq {}, seharusnya {}",
                    index + 1,
                    record.seq,
                    records.len() + 1
                )));
            }
            if record.prev != previous {
                return Err(AgentError::Audit(format!(
                    "baris audit {} tidak menyambung ke hash sebelumnya",
                    index + 1
                )));
            }
            if record.hash != record.compute_hash() {
                return Err(AgentError::Audit(format!(
                    "hash baris audit {} tidak cocok dengan isinya",
                    index + 1
                )));
            }
            previous = record.hash.clone();
            records.push(record);
        }
        self.records = records;
        Ok(())
    }

    /// Hash catatan terakhir, atau `GENESIS` bila log kosong.
    pub fn head(&self) -> &str {
        self.records
            .last()
            .map(|record| record.hash.as_str())
            .unwrap_or(GENESIS)
    }

    /// Jumlah catatan.
    pub fn len(&self) -> usize {
        self.records.len()
    }

    /// Apakah log kosong.
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// Semua catatan.
    pub fn records(&self) -> &[Record] {
        &self.records
    }

    /// Menambah satu catatan dan menulisnya ke berkas.
    pub fn append(&mut self, action: &str, txn: &str, detail: &str) -> Result<Record, AgentError> {
        let seq = self.records.len() as u64 + 1;
        let mut record = Record {
            seq,
            time: unix_time(),
            action: action.to_string(),
            txn: txn.to_string(),
            detail: detail.to_string(),
            prev: self.head().to_string(),
            hash: String::new(),
        };
        record.hash = record.compute_hash();

        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| {
                AgentError::Io(format!("`{}` tidak bisa dibuat: {error}", parent.display()))
            })?;
        }
        if let Ok(metadata) = std::fs::symlink_metadata(&self.path) {
            if metadata.file_type().is_symlink() {
                return Err(AgentError::Audit(format!(
                    "`{}` adalah symlink; audit log harus berkas biasa",
                    self.path.display()
                )));
            }
        }
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .map_err(|error| {
                AgentError::Audit(format!(
                    "`{}` tidak bisa dibuka: {error}",
                    self.path.display()
                ))
            })?;
        let line = format!("{}\n", record.to_json());
        file.write_all(line.as_bytes()).map_err(|error| {
            AgentError::Audit(format!(
                "`{}` tidak bisa ditulis: {error}",
                self.path.display()
            ))
        })?;
        self.records.push(record.clone());
        Ok(record)
    }

    /// Membaca ulang berkas dan memeriksa rantai dari awal.
    pub fn verify(&self) -> Result<usize, AgentError> {
        let reread = Self::open(&self.path)?;
        if reread.records != self.records {
            return Err(AgentError::Audit(String::from(
                "audit log berubah di disk sejak dibuka",
            )));
        }
        Ok(reread.records.len())
    }
}

/// Mengutip teks sebagai string JSON satu baris.
pub(crate) fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn text(value: &Json, key: &str) -> Result<String, String> {
    value
        .get(key)
        .and_then(Json::as_str)
        .map(str::to_string)
        .ok_or_else(|| format!("`{key}` harus string"))
}

fn number(value: &Json, key: &str) -> Result<u64, String> {
    let raw = value
        .get(key)
        .and_then(Json::as_f64)
        .ok_or_else(|| format!("`{key}` harus angka"))?;
    if !(0.0..=9.0e15).contains(&raw) || raw.fract() != 0.0 {
        return Err(format!("`{key}` harus bilangan bulat tidak negatif"));
    }
    Ok(raw as u64)
}

fn unix_time() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::{quote, Audit};

    fn scratch(name: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("jeumpa-audit-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn appends_a_chain_that_verifies() {
        let scratch = scratch("chain");
        let path = scratch.join("audit.jsonl");
        let mut audit = Audit::open(&path).unwrap();
        assert!(audit.is_empty());
        audit.append("plan", "txn-0001", "changes=1").unwrap();
        audit
            .append("review", "txn-0001", "approve reviewer=owner")
            .unwrap();
        assert_eq!(audit.len(), 2);
        assert_eq!(audit.verify().unwrap(), 2);

        let reopened = Audit::open(&path).unwrap();
        assert_eq!(reopened.len(), 2);
        assert_eq!(reopened.head(), audit.head());
        assert_eq!(reopened.records()[1].prev, reopened.records()[0].hash);
        assert_eq!(reopened.records()[0].prev, super::GENESIS);
        std::fs::remove_dir_all(&scratch).unwrap();
    }

    #[test]
    fn edited_line_breaks_the_chain() {
        let scratch = scratch("tamper");
        let path = scratch.join("audit.jsonl");
        let mut audit = Audit::open(&path).unwrap();
        audit.append("plan", "txn-0001", "changes=1").unwrap();
        audit.append("apply", "txn-0001", "files=1").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let edited = text.replace("\"files=1\"", "\"files=9\"");
        assert_ne!(text, edited);
        std::fs::write(&path, edited).unwrap();
        assert!(Audit::open(&path).is_err());
        std::fs::remove_dir_all(&scratch).unwrap();
    }

    #[test]
    fn quotes_control_characters() {
        assert_eq!(quote("a\"b\nc"), "\"a\\\"b\\nc\"");
        assert_eq!(quote("\u{0001}"), "\"\\u0001\"");
    }
}
