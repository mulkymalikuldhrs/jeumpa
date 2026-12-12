//! Belajar dari interaksi: dataset replay, checkpoint, dan pemulihan.
//!
//! Setiap prediksi yang dilayani boleh dicatat menjadi satu baris dataset.
//! Label sebenarnya datang belakangan lewat `POST /feedback`. Aturannya:
//!
//! - **Tanpa error.** Baris rusak, lebar fitur salah, atau nilai tak hingga
//!   tidak masuk dataset. Baris buruk yang ditemukan saat membuka dataset
//!   dipindahkan ke `rejected.jsonl` dan berkasnya ditulis ulang.
//! - **Tanpa duplikat.** Kunci baris adalah hash FNV-1a 64 dari fitur, jadi
//!   permintaan yang diulang tidak menambah baris baru.
//! - **Tanpa konflik.** Label kedua yang berbeda untuk fitur yang sama
//!   dicatat ke `conflicts.jsonl`, bukan menimpa label pertama.
//! - **Bisa dipulihkan.** Checkpoint menyimpan salinan dataset dan salinan
//!   `model.json`/`model.onnx` beserta checksum. Pemulihan memakai checkpoint
//!   terbaru yang checksum-nya cocok.
//!
//! Yang **tidak** dilakukan modul ini: mengubah bobot model. Piagam
//! `AGENTS.md` §9 melarang bobot berubah diam-diam saat inference. Modul ini
//! mengumpulkan data dan menyimpan titik pulih; training dan promosi tetap
//! offline lewat `train/` dan gate.

#![forbid(unsafe_code)]

use crate::escape;
use crate::Bundle;
use jeumpa_onnx::{parse_json, Json};
use std::collections::{HashMap, VecDeque};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

/// Berkas dataset utama, satu objek JSON per baris.
pub const DATASET_FILE: &str = "observations.jsonl";
/// Label kedua yang bertentangan dengan label pertama.
pub const CONFLICT_FILE: &str = "conflicts.jsonl";
/// Baris yang ditolak, dengan alasannya.
pub const REJECTED_FILE: &str = "rejected.jsonl";
/// Direktori titik pulih.
pub const CHECKPOINT_DIR: &str = "checkpoints";
/// Nama berkas manifest di dalam satu checkpoint.
pub const MANIFEST_FILE: &str = "manifest.json";
/// Format baris dataset dan berkas ekspor.
pub const DATASET_FORMAT: &str = "jeumpa-replay-v1";
/// Format manifest checkpoint.
pub const CHECKPOINT_FORMAT: &str = "jeumpa-checkpoint-v1";

/// Hasil satu percobaan pencatatan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Baris baru masuk dataset.
    Appended,
    /// Baris lama yang belum berlabel kini berlabel.
    Labelled,
    /// Baris dengan fitur ini sudah ada; tidak ada yang ditulis.
    Duplicate,
    /// Label berbeda untuk fitur yang sama; dicatat sebagai konflik.
    Conflict,
    /// Masukan ditolak sebelum menyentuh dataset.
    Rejected(String),
    /// Batas jumlah baris tercapai.
    Full(usize),
}

impl Outcome {
    /// Nama pendek untuk balasan HTTP dan laporan CLI.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Appended => "appended",
            Self::Labelled => "labelled",
            Self::Duplicate => "duplicate",
            Self::Conflict => "conflict",
            Self::Rejected(_) => "rejected",
            Self::Full(_) => "full",
        }
    }
}

/// Pengaturan belajar. Nilai bawaan dipilih konservatif.
#[derive(Debug, Clone, PartialEq)]
pub struct LearningOptions {
    /// Buat checkpoint otomatis setiap sekian baris baru. `0` mematikan.
    pub checkpoint_every: usize,
    /// Batas jumlah baris dataset. `None` berarti tanpa batas.
    pub max_records: Option<usize>,
    /// Ambang p95 latency sebelum pemulihan disarankan, dalam milidetik.
    pub max_latency_ms: f64,
    /// Ambang laju galat sebelum pemulihan disarankan.
    pub max_error_rate: f64,
    /// Jumlah checkpoint yang disimpan; yang lebih lama dihapus.
    pub keep_checkpoints: usize,
}

impl Default for LearningOptions {
    fn default() -> Self {
        Self {
            checkpoint_every: 200,
            max_records: None,
            max_latency_ms: 500.0,
            max_error_rate: 0.05,
            keep_checkpoints: 5,
        }
    }
}

/// Penghitung isi dataset.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    /// Baris sah di dataset.
    pub records: usize,
    /// Baris yang sudah punya label sebenarnya.
    pub labelled: usize,
    /// Permintaan berulang yang tidak ditulis.
    pub duplicates: usize,
    /// Konflik label yang dipisahkan.
    pub conflicts: usize,
    /// Masukan yang ditolak.
    pub rejected: usize,
}

/// Satu baris dataset yang sudah dibaca ulang.
struct Parsed {
    key: u64,
    label: Option<String>,
}

/// Isi dataset di memori. Kunci baris memetakan ke label sebenarnya.
struct Learner {
    dir: PathBuf,
    features: usize,
    classes: Vec<String>,
    limit: Option<usize>,
    index: HashMap<u64, Option<String>>,
    counts: Counts,
    since_checkpoint: usize,
}

impl Learner {
    fn open(
        dir: &Path,
        features: usize,
        classes: Vec<String>,
        options: &LearningOptions,
    ) -> Result<Self, String> {
        fs::create_dir_all(dir)
            .map_err(|error| format!("cannot create {}: {error}", dir.display()))?;
        fs::create_dir_all(dir.join(CHECKPOINT_DIR))
            .map_err(|error| format!("cannot create the checkpoint directory: {error}"))?;
        let mut learner = Self {
            dir: dir.to_path_buf(),
            features,
            classes,
            limit: options.max_records,
            index: HashMap::new(),
            counts: Counts::default(),
            since_checkpoint: 0,
        };
        learner.repair()?;
        Ok(learner)
    }

    fn dataset_path(&self) -> PathBuf {
        self.dir.join(DATASET_FILE)
    }

    /// Membaca ulang dataset, memindahkan baris rusak, dan membangun indeks.
    ///
    /// Ini juga yang memulihkan sisa tulisan yang terpotong: baris terakhir
    /// yang tidak utuh tidak membuat dataset gagal dibuka.
    fn repair(&mut self) -> Result<(), String> {
        let path = self.dataset_path();
        let Ok(text) = fs::read_to_string(&path) else {
            return Ok(());
        };
        let mut valid = Vec::new();
        let mut rejected: Vec<(String, String)> = Vec::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            match parse_record(line, self.features, &self.classes) {
                Ok(parsed) => {
                    self.index.insert(parsed.key, parsed.label);
                    valid.push(line.to_string());
                }
                Err(reason) => rejected.push((line.to_string(), reason)),
            }
        }
        self.counts.records = valid.len();
        self.counts.labelled = self.index.values().filter(|label| label.is_some()).count();
        if rejected.is_empty() {
            return Ok(());
        }
        self.counts.rejected += rejected.len();
        let mut quarantine = String::new();
        for (line, reason) in &rejected {
            quarantine.push_str(&format!(
                "{{\"reason\":\"{}\",\"line\":\"{}\",\"at\":{}}}\n",
                escape(reason),
                escape(line),
                now()
            ));
        }
        append(&self.dir.join(REJECTED_FILE), &quarantine)?;
        let repaired: String = valid
            .iter()
            .map(|line| format!("{line}\n"))
            .collect::<Vec<_>>()
            .join("");
        write_atomic(&path, repaired.as_bytes())
    }

    /// Mencatat satu interaksi. Tidak pernah menulis baris yang tidak sah.
    fn record(
        &mut self,
        features: &[f32],
        prediction: Option<&str>,
        label: Option<&str>,
        latency_ms: f64,
        source: &str,
    ) -> Outcome {
        if features.len() != self.features {
            return Outcome::Rejected(format!(
                "expected {} features, got {}",
                self.features,
                features.len()
            ));
        }
        if let Some(index) = features.iter().position(|value| !value.is_finite()) {
            return Outcome::Rejected(format!("feature {index} is not finite"));
        }
        if let Some(label) = label {
            if !self.classes.iter().any(|class| class == label) {
                return Outcome::Rejected(format!(
                    "label `{label}` is not one of the model classes"
                ));
            }
        }
        let key = feature_key(features);
        match (self.index.get(&key).cloned(), label) {
            (Some(Some(existing)), Some(incoming)) if existing != incoming => {
                let line = format!(
                    "{{\"key\":\"{key:016x}\",\"existing\":\"{}\",\"incoming\":\"{}\",\"at\":{}}}\n",
                    escape(&existing),
                    escape(incoming),
                    now()
                );
                if let Err(error) = append(&self.dir.join(CONFLICT_FILE), &line) {
                    return Outcome::Rejected(error);
                }
                self.counts.conflicts += 1;
                Outcome::Conflict
            }
            (Some(None), Some(incoming)) => {
                let line = encode_record(key, features, prediction, label, latency_ms, source);
                if let Err(error) = append(&self.dataset_path(), &format!("{line}\n")) {
                    return Outcome::Rejected(error);
                }
                self.index.insert(key, Some(incoming.to_string()));
                self.counts.records += 1;
                self.counts.labelled += 1;
                self.since_checkpoint += 1;
                Outcome::Labelled
            }
            (Some(_), _) => {
                self.counts.duplicates += 1;
                Outcome::Duplicate
            }
            (None, _) => {
                if let Some(limit) = self.limit {
                    if self.counts.records >= limit {
                        return Outcome::Full(limit);
                    }
                }
                let labelled = label.is_some();
                let line = encode_record(key, features, prediction, label, latency_ms, source);
                if let Err(error) = append(&self.dataset_path(), &format!("{line}\n")) {
                    return Outcome::Rejected(error);
                }
                self.index.insert(key, label.map(str::to_string));
                self.counts.records += 1;
                if labelled {
                    self.counts.labelled += 1;
                }
                self.since_checkpoint += 1;
                if labelled {
                    Outcome::Labelled
                } else {
                    Outcome::Appended
                }
            }
        }
    }
}

/// Status kesehatan jendela terakhir.
#[derive(Debug, Clone, PartialEq)]
pub struct Health {
    samples: VecDeque<(f64, bool)>,
    capacity: usize,
    max_latency_ms: f64,
    max_error_rate: f64,
    min_samples: usize,
}

impl Health {
    fn new(max_latency_ms: f64, max_error_rate: f64) -> Self {
        Self {
            samples: VecDeque::new(),
            capacity: 512,
            max_latency_ms,
            max_error_rate,
            min_samples: 20,
        }
    }

    fn observe(&mut self, latency_ms: f64, ok: bool) {
        if self.samples.len() == self.capacity {
            self.samples.pop_front();
        }
        let latency = if latency_ms.is_finite() {
            latency_ms.max(0.0)
        } else {
            0.0
        };
        self.samples.push_back((latency, ok));
    }

    /// Persentil ke-95 latency di jendela, atau `None` bila kosong.
    pub fn p95(&self) -> Option<f64> {
        if self.samples.is_empty() {
            return None;
        }
        let mut values: Vec<f64> = self.samples.iter().map(|(value, _)| *value).collect();
        values.sort_by(|left, right| left.total_cmp(right));
        let index = ((values.len() as f64 * 0.95).ceil() as usize)
            .saturating_sub(1)
            .min(values.len() - 1);
        Some(values[index])
    }

    /// Laju galat di jendela, atau `None` bila kosong.
    pub fn error_rate(&self) -> Option<f64> {
        if self.samples.is_empty() {
            return None;
        }
        let errors = self.samples.iter().filter(|(_, ok)| !ok).count();
        Some(errors as f64 / self.samples.len() as f64)
    }

    /// Alasan pemulihan, bila jendela melewati ambang.
    pub fn degraded(&self) -> Option<String> {
        if self.samples.len() < self.min_samples {
            return None;
        }
        if let Some(p95) = self.p95() {
            if p95 > self.max_latency_ms {
                return Some(format!(
                    "p95 latency {p95:.1} ms is above {:.1} ms",
                    self.max_latency_ms
                ));
            }
        }
        if let Some(rate) = self.error_rate() {
            if rate > self.max_error_rate {
                return Some(format!(
                    "error rate {rate:.3} is above {:.3}",
                    self.max_error_rate
                ));
            }
        }
        None
    }
}

/// Laporan satu pemulihan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreReport {
    /// Nama checkpoint yang dipakai.
    pub checkpoint: String,
    /// Model yang dipulihkan.
    pub model: String,
    /// Sesinya.
    pub session: String,
    /// Checkpoint yang dilewati karena checksum tidak cocok.
    pub skipped: Vec<String>,
}

impl RestoreReport {
    /// Bentuk JSON satu baris.
    pub fn to_json(&self) -> String {
        let skipped: Vec<String> = self
            .skipped
            .iter()
            .map(|name| format!("\"{}\"", escape(name)))
            .collect();
        format!(
            "{{\"status\":\"restored\",\"checkpoint\":\"{}\",\"model\":\"{}\",\"session\":\"{}\",\"skipped\":[{}]}}",
            escape(&self.checkpoint),
            escape(&self.model),
            escape(&self.session),
            skipped.join(",")
        )
    }
}

/// Satu titik pulih yang tercatat di disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckpointInfo {
    /// Nama direktori checkpoint.
    pub name: String,
    /// Waktu pembuatan, detik epoch.
    pub created: u64,
    /// Jumlah baris dataset di dalamnya.
    pub records: usize,
    /// Jumlah baris berlabel di dalamnya.
    pub labelled: usize,
}

/// Keadaan belajar yang dipakai server dan CLI.
pub struct Learning {
    dir: PathBuf,
    bundle_dir: PathBuf,
    model: String,
    session: String,
    checkpoint_every: usize,
    keep_checkpoints: usize,
    learner: Mutex<Learner>,
    health: Mutex<Health>,
}

impl Learning {
    /// Membuka direktori data dengan pengaturan bawaan.
    pub fn open(dir: impl AsRef<Path>, bundle_dir: impl AsRef<Path>) -> Result<Self, String> {
        Self::open_with(dir, bundle_dir, LearningOptions::default())
    }

    /// Membuka direktori data, membuatnya bila belum ada.
    pub fn open_with(
        dir: impl AsRef<Path>,
        bundle_dir: impl AsRef<Path>,
        options: LearningOptions,
    ) -> Result<Self, String> {
        let dir = dir.as_ref();
        let bundle_dir = bundle_dir.as_ref();
        let bundle = Bundle::load(bundle_dir).map_err(|error| error.to_string())?;
        let learner = Learner::open(dir, bundle.features(), bundle.classes().to_vec(), &options)?;
        Ok(Self {
            dir: dir.to_path_buf(),
            bundle_dir: bundle_dir.to_path_buf(),
            model: bundle.name().to_string(),
            session: bundle.session().to_string(),
            checkpoint_every: options.checkpoint_every,
            keep_checkpoints: options.keep_checkpoints.max(1),
            learner: Mutex::new(learner),
            health: Mutex::new(Health::new(options.max_latency_ms, options.max_error_rate)),
        })
    }

    /// Direktori data.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Jumlah fitur yang diterima dataset.
    pub fn features(&self) -> usize {
        lock(&self.learner).features
    }

    /// Nama kelas yang sah untuk label.
    pub fn classes(&self) -> Vec<String> {
        lock(&self.learner).classes.clone()
    }

    /// Mencatat satu interaksi.
    pub fn record(
        &self,
        features: &[f32],
        prediction: Option<&str>,
        label: Option<&str>,
        latency_ms: f64,
        source: &str,
    ) -> Outcome {
        lock(&self.learner).record(features, prediction, label, latency_ms, source)
    }

    /// Mencatat satu permintaan untuk pemantauan latency dan galat.
    pub fn observe(&self, latency_ms: f64, ok: bool) {
        lock(&self.health).observe(latency_ms, ok);
    }

    /// Alasan pemulihan, bila kesehatan jendela sudah melewati ambang.
    pub fn needs_restore(&self) -> Option<String> {
        lock(&self.health).degraded()
    }

    /// Mengosongkan jendela kesehatan setelah pemulihan.
    pub fn reset_health(&self) {
        let mut health = lock(&self.health);
        health.samples.clear();
    }

    /// Penghitung saat ini.
    pub fn counts(&self) -> Counts {
        lock(&self.learner).counts
    }

    /// Status satu baris JSON: isi dataset, checkpoint, kesehatan.
    pub fn status_json(&self) -> String {
        let (counts, since, samples, p95, error_rate, reason) = {
            let learner = lock(&self.learner);
            let health = lock(&self.health);
            (
                learner.counts,
                learner.since_checkpoint,
                health.samples.len(),
                health.p95(),
                health.error_rate(),
                health.degraded(),
            )
        };
        let checkpoints = list_checkpoints(&self.dir).len();
        let number = |value: Option<f64>| match value {
            Some(value) => format!("{value:.3}"),
            None => "null".to_string(),
        };
        let reason = match reason {
            Some(reason) => format!("\"{}\"", escape(&reason)),
            None => "null".to_string(),
        };
        format!(
            "{{\"format\":\"{DATASET_FORMAT}\",\"model\":\"{}\",\"session\":\"{}\",\"records\":{},\"labelled\":{},\"duplicates\":{},\"conflicts\":{},\"rejected\":{},\"checkpoints\":{},\"since_checkpoint\":{},\"health\":{{\"samples\":{},\"p95_latency_ms\":{},\"error_rate\":{},\"restore_needed\":{},\"reason\":{}}}}}",
            escape(&self.model),
            escape(&self.session),
            counts.records,
            counts.labelled,
            counts.duplicates,
            counts.conflicts,
            counts.rejected,
            checkpoints,
            since,
            samples,
            number(p95),
            number(error_rate),
            reason != "null",
            reason
        )
    }

    /// Menulis checkpoint dataset dan model, lalu menghapus yang paling lama.
    pub fn checkpoint(&self, label: Option<&str>) -> Result<PathBuf, String> {
        let counts = lock(&self.learner).counts;
        let created = now();
        let mut name = format!("cp-{created:010}");
        let mut attempt = 1usize;
        while self.dir.join(CHECKPOINT_DIR).join(&name).exists() {
            name = format!("cp-{created:010}-{attempt}");
            attempt += 1;
        }
        let target = self.dir.join(CHECKPOINT_DIR).join(&name);
        fs::create_dir_all(&target)
            .map_err(|error| format!("cannot create checkpoint: {error}"))?;

        let dataset = self.dir.join(DATASET_FILE);
        let dataset_text = fs::read_to_string(&dataset).unwrap_or_default();
        let dataset_name = DATASET_FILE;
        write_atomic(&target.join(dataset_name), dataset_text.as_bytes())?;

        let mut files: Vec<(String, String)> = vec![(
            dataset_name.to_string(),
            format!("{:016x}", fnv1a(dataset_text.as_bytes())),
        )];
        for entry in fs::read_dir(&self.bundle_dir)
            .map_err(|error| format!("cannot read the bundle directory: {error}"))?
        {
            let entry = entry.map_err(|error| format!("cannot read a bundle entry: {error}"))?;
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let is_model = path
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| extension == "onnx")
                || path.file_name().is_some_and(|name| name == "model.json");
            if !is_model {
                continue;
            }
            let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            let bytes = fs::read(&path)
                .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
            write_atomic(&target.join(file_name), &bytes)?;
            files.push((file_name.to_string(), format!("{:016x}", fnv1a(&bytes))));
        }

        let members: Vec<String> = files
            .iter()
            .map(|(file, hash)| format!("\"{}\":\"{hash}\"", escape(file)))
            .collect();
        let label = match label {
            Some(label) => format!("\"{}\"", escape(label)),
            None => "null".to_string(),
        };
        let manifest = format!(
            "{{\"format\":\"{CHECKPOINT_FORMAT}\",\"name\":\"{}\",\"created\":{created},\"label\":{label},\"model\":\"{}\",\"session\":\"{}\",\"features\":{},\"records\":{},\"labelled\":{},\"files\":{{{}}}}}\n",
            escape(&name),
            escape(&self.model),
            escape(&self.session),
            self.features(),
            counts.records,
            counts.labelled,
            members.join(",")
        );
        write_atomic(&target.join(MANIFEST_FILE), manifest.as_bytes())?;

        lock(&self.learner).since_checkpoint = 0;
        self.prune_checkpoints()?;
        Ok(target)
    }

    /// Membuat checkpoint hanya bila sudah cukup banyak baris baru.
    pub fn maybe_checkpoint(&self) -> Result<Option<PathBuf>, String> {
        if self.checkpoint_every == 0 {
            return Ok(None);
        }
        let due = lock(&self.learner).since_checkpoint >= self.checkpoint_every;
        if !due {
            return Ok(None);
        }
        self.checkpoint(Some("automatic")).map(Some)
    }

    /// Memulihkan model dari checkpoint terbaru yang checksum-nya cocok.
    ///
    /// Berkas model ditulis ulang secara atomik. Bila checkpoint terbaru
    /// rusak, checkpoint yang lebih lama dicoba dan namanya dilaporkan.
    pub fn restore(&self, name: Option<&str>) -> Result<Option<RestoreReport>, String> {
        let mut skipped = Vec::new();
        let candidates = match name {
            Some(name) => vec![name.to_string()],
            None => list_checkpoints(&self.dir)
                .into_iter()
                .map(|checkpoint| checkpoint.name)
                .collect(),
        };
        for candidate in candidates {
            let dir = self.dir.join(CHECKPOINT_DIR).join(&candidate);
            let manifest_path = dir.join(MANIFEST_FILE);
            let Ok(text) = fs::read_to_string(&manifest_path) else {
                skipped.push(candidate);
                continue;
            };
            let Ok(json) = parse_json(text.trim()) else {
                skipped.push(candidate);
                continue;
            };
            if json.get("format").and_then(Json::as_str) != Some(CHECKPOINT_FORMAT) {
                skipped.push(candidate);
                continue;
            }
            let Some(files) = json.get("files") else {
                skipped.push(candidate);
                continue;
            };
            let mut verified: Vec<(String, Vec<u8>)> = Vec::new();
            let mut intact = true;
            for entry in bundle_files(&dir) {
                let Some(file_name) = entry.file_name().and_then(|name| name.to_str()) else {
                    continue;
                };
                if file_name == MANIFEST_FILE || !is_model_file(&entry) {
                    continue;
                }
                let bytes = match fs::read(&entry) {
                    Ok(bytes) => bytes,
                    Err(_) => {
                        intact = false;
                        break;
                    }
                };
                let expected = files.get(file_name).and_then(Json::as_str);
                if expected != Some(format!("{:016x}", fnv1a(&bytes)).as_str()) {
                    intact = false;
                    break;
                }
                verified.push((file_name.to_string(), bytes));
            }
            if !intact || verified.is_empty() {
                skipped.push(candidate);
                continue;
            }
            for (file_name, bytes) in verified {
                write_atomic(&self.bundle_dir.join(file_name), &bytes)?;
            }
            return Ok(Some(RestoreReport {
                checkpoint: candidate,
                model: json
                    .get("model")
                    .and_then(Json::as_str)
                    .unwrap_or_default()
                    .to_string(),
                session: json
                    .get("session")
                    .and_then(Json::as_str)
                    .unwrap_or_default()
                    .to_string(),
                skipped,
            }));
        }
        Ok(None)
    }

    /// Menulis baris berlabel ke satu berkas untuk training offline.
    pub fn export(&self, out: impl AsRef<Path>) -> Result<usize, String> {
        let (features, classes) = {
            let learner = lock(&self.learner);
            (learner.features, learner.classes.clone())
        };
        let text = fs::read_to_string(self.dir.join(DATASET_FILE)).unwrap_or_default();
        let mut exported = Vec::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let Ok(parsed) = parse_record(line, features, &classes) else {
                continue;
            };
            let Some(json) = parse_json(line).ok() else {
                continue;
            };
            let Some(label) = parsed.label else {
                continue;
            };
            let Some(entries) = json.get("features").and_then(Json::as_array) else {
                continue;
            };
            let values: Vec<String> = entries
                .iter()
                .filter_map(Json::as_f64)
                .map(|value| format!("{value}"))
                .collect();
            exported.push(format!(
                "{{\"format\":\"{DATASET_FORMAT}\",\"features\":[{}],\"label\":\"{}\",\"prediction\":\"{}\"}}",
                values.join(","),
                escape(&label),
                escape(json.get("prediction").and_then(Json::as_str).unwrap_or(""))
            ));
        }
        let body = exported
            .iter()
            .map(|line| format!("{line}\n"))
            .collect::<String>();
        write_atomic(out.as_ref(), body.as_bytes())?;
        Ok(exported.len())
    }

    /// Daftar titik pulih, terbaru lebih dulu.
    pub fn checkpoints(&self) -> Vec<CheckpointInfo> {
        list_checkpoints(&self.dir)
    }

    fn prune_checkpoints(&self) -> Result<(), String> {
        let checkpoints = list_checkpoints(&self.dir);
        for checkpoint in checkpoints.into_iter().skip(self.keep_checkpoints) {
            let path = self.dir.join(CHECKPOINT_DIR).join(&checkpoint.name);
            fs::remove_dir_all(&path)
                .map_err(|error| format!("cannot remove {}: {error}", path.display()))?;
        }
        Ok(())
    }
}

/// Kunci tanpa panik bila thread lain pernah panik.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|error| error.into_inner())
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

/// FNV-1a 64 atas byte masukan.
fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Kunci satu baris: hash bit fitur. `-0.0` disamakan dengan `0.0`.
pub fn feature_key(features: &[f32]) -> u64 {
    let mut bytes = Vec::with_capacity(features.len() * 4);
    for value in features {
        let canonical = if *value == 0.0 { 0.0 } else { *value };
        bytes.extend_from_slice(&canonical.to_bits().to_le_bytes());
    }
    fnv1a(&bytes)
}

fn encode_record(
    key: u64,
    features: &[f32],
    prediction: Option<&str>,
    label: Option<&str>,
    latency_ms: f64,
    source: &str,
) -> String {
    let values: Vec<String> = features.iter().map(|value| format!("{value}")).collect();
    let prediction = match prediction {
        Some(value) => format!("\"{}\"", escape(value)),
        None => "null".to_string(),
    };
    let label = match label {
        Some(value) => format!("\"{}\"", escape(value)),
        None => "null".to_string(),
    };
    let latency = if latency_ms.is_finite() {
        latency_ms.max(0.0)
    } else {
        0.0
    };
    format!(
        "{{\"format\":\"{DATASET_FORMAT}\",\"key\":\"{key:016x}\",\"features\":[{}],\"prediction\":{prediction},\"label\":{label},\"latency_ms\":{latency:.3},\"source\":\"{}\",\"at\":{}}}",
        values.join(","),
        escape(source),
        now()
    )
}

fn parse_record(line: &str, features: usize, classes: &[String]) -> Result<Parsed, String> {
    let json = parse_json(line).map_err(|error| format!("not JSON: {error}"))?;
    let entries = json
        .get("features")
        .and_then(Json::as_array)
        .ok_or_else(|| "no features array".to_string())?;
    if entries.len() != features {
        return Err(format!(
            "expected {features} features, got {}",
            entries.len()
        ));
    }
    let mut values = Vec::with_capacity(features);
    for (index, entry) in entries.iter().enumerate() {
        let number = entry
            .as_f64()
            .ok_or_else(|| format!("feature {index} is not a number"))?;
        if !number.is_finite() {
            return Err(format!("feature {index} is not finite"));
        }
        values.push(number as f32);
    }
    let label = match json.get("label") {
        None | Some(Json::Null) => None,
        Some(Json::String(value)) => {
            if !classes.iter().any(|class| class == value) {
                return Err(format!("label `{value}` is not one of the model classes"));
            }
            Some(value.clone())
        }
        Some(_) => return Err("label is not a string".to_string()),
    };
    Ok(Parsed {
        key: feature_key(&values),
        label,
    })
}

fn append(path: &Path, text: &str) -> Result<(), String> {
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|error| format!("cannot open {}: {error}", path.display()))?;
    file.write_all(text.as_bytes())
        .map_err(|error| format!("cannot append to {}: {error}", path.display()))?;
    file.sync_all()
        .map_err(|error| format!("cannot flush {}: {error}", path.display()))
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("{} has no file name", path.display()))?;
    let temp = path.with_file_name(format!("{file_name}.tmp"));
    {
        let mut file = File::create(&temp)
            .map_err(|error| format!("cannot write {}: {error}", temp.display()))?;
        file.write_all(bytes)
            .map_err(|error| format!("cannot write {}: {error}", temp.display()))?;
        file.sync_all()
            .map_err(|error| format!("cannot flush {}: {error}", temp.display()))?;
    }
    fs::rename(&temp, path).map_err(|error| format!("cannot replace {}: {error}", path.display()))
}

fn is_model_file(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name == "model.json")
        || path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension == "onnx")
}

fn bundle_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .collect();
    files.sort();
    files
}

/// Checkpoint yang ada di `dir`, terbaru lebih dulu.
pub fn list_checkpoints(dir: &Path) -> Vec<CheckpointInfo> {
    let root = dir.join(CHECKPOINT_DIR);
    let Ok(entries) = fs::read_dir(&root) else {
        return Vec::new();
    };
    let mut checkpoints: Vec<CheckpointInfo> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let Ok(text) = fs::read_to_string(path.join(MANIFEST_FILE)) else {
            continue;
        };
        let Ok(json) = parse_json(text.trim()) else {
            continue;
        };
        if json.get("format").and_then(Json::as_str) != Some(CHECKPOINT_FORMAT) {
            continue;
        }
        checkpoints.push(CheckpointInfo {
            name: name.to_string(),
            created: json.get("created").and_then(Json::as_f64).unwrap_or(0.0) as u64,
            records: json.get("records").and_then(Json::as_f64).unwrap_or(0.0) as usize,
            labelled: json.get("labelled").and_then(Json::as_f64).unwrap_or(0.0) as usize,
        });
    }
    checkpoints.sort_by(|left, right| {
        right
            .created
            .cmp(&left.created)
            .then_with(|| right.name.cmp(&left.name))
    });
    checkpoints
}
