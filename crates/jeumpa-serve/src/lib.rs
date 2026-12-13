//! jeumpa-serve — memuat bundle model dan memberi prediksi.
//!
//! Fase 6 mulai dari bagian terkecil yang bisa dipakai: satu bundle v1
//! (`model.json` + `model.onnx`, lihat `docs/model-artifact.md`), satu baris
//! fitur mentah, satu distribusi probabilitas. Tidak ada jaringan, tidak ada
//! LLM, dan tidak ada runtime ONNX umum: graph dijalankan oleh
//! `jeumpa-onnx`.
//!
//! Urutan skoring mengikuti kontrak artefak:
//!
//! ```text
//! z = (x - mean) / std      (statistik dari train split, ada di model.json)
//! p = graph(z)              (MatMul, Add, Div T, Softmax)
//! ```
//!
//! Preprocessing adalah bagian dari artefak. Melewatinya menghasilkan
//! probabilitas yang berbeda, jadi tidak boleh dilakukan diam-diam.

#![forbid(unsafe_code)]

pub mod compat;
pub mod decide;
pub mod http;
pub mod learn;

use jeumpa_core::hash::sha256_hex;
use jeumpa_onnx::{parse_json, Json, OnnxModel};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

/// Kesalahan saat memuat bundle atau menjalankan prediksi.
#[derive(Debug)]
pub enum ServeError {
    /// Berkas bundle tidak bisa dibaca.
    Io { path: PathBuf, message: String },
    /// `model.json` bukan JSON yang sah.
    Json(String),
    /// Field wajib tidak ada atau salah tipe.
    Field {
        field: &'static str,
        message: &'static str,
    },
    /// Format atau versi bundle tidak dikenal.
    Unsupported { field: &'static str, value: String },
    /// Graph ONNX ditolak eksekutor.
    Onnx(String),
    /// Baris masukan tidak cocok dengan lebar model.
    InputLength { expected: usize, got: usize },
    /// Baris masukan berisi nilai yang tidak finite.
    NonFinite { index: usize },
    /// Graph mengembalikan bentuk yang tidak diduga.
    OutputShape { expected: usize, got: usize },
}

impl fmt::Display for ServeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ServeError::Io { path, message } => {
                write!(formatter, "cannot read {}: {message}", path.display())
            }
            ServeError::Json(message) => {
                write!(formatter, "model.json is not valid JSON: {message}")
            }
            ServeError::Field { field, message } => write!(formatter, "field `{field}` {message}"),
            ServeError::Unsupported { field, value } => {
                write!(formatter, "unsupported {field} `{value}`")
            }
            ServeError::Onnx(message) => write!(formatter, "model.onnx rejected: {message}"),
            ServeError::InputLength { expected, got } => {
                write!(formatter, "expected {expected} features, got {got}")
            }
            ServeError::NonFinite { index } => {
                write!(formatter, "feature {index} is not a finite number")
            }
            ServeError::OutputShape { expected, got } => {
                write!(formatter, "expected {expected} probabilities, got {got}")
            }
        }
    }
}

impl std::error::Error for ServeError {}

/// Hasil satu prediksi.
#[derive(Debug, Clone, PartialEq)]
pub struct Prediction {
    /// Probabilitas per kelas, urutannya sama dengan `classes`.
    pub probabilities: Vec<f32>,
    /// Indeks kelas dengan probabilitas terbesar.
    pub index: usize,
}

impl Prediction {
    /// Nama kelas terpilih, atau `None` bila indeks di luar daftar kelas.
    pub fn label<'a>(&self, classes: &'a [String]) -> Option<&'a str> {
        classes.get(self.index).map(String::as_str)
    }
}

/// Bundle model yang sudah dimuat dan divalidasi.
pub struct Bundle {
    model: OnnxModel,
    name: String,
    kind: String,
    session: String,
    classes: Vec<String>,
    mean: Vec<f32>,
    std: Vec<f32>,
    temperature: f32,
    config_hash: String,
}

impl Bundle {
    /// Memuat bundle dari direktori, atau dari `model.json` di dalamnya.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, ServeError> {
        let given = path.as_ref();
        let model_path = if given.is_dir() {
            given.join("model.json")
        } else {
            given.to_path_buf()
        };
        let text = read_text(&model_path)?;
        let json = parse_json(&text).map_err(|error| ServeError::Json(format!("{error:?}")))?;

        let format = string_field(&json, "format")?;
        if format != "jeumpa-model-bundle" {
            return Err(ServeError::Unsupported {
                field: "format",
                value: format.to_string(),
            });
        }
        let version =
            json.get("format_version")
                .and_then(Json::as_f64)
                .ok_or(ServeError::Field {
                    field: "format_version",
                    message: "is missing or not a number",
                })?;
        if version != 1.0 {
            return Err(ServeError::Unsupported {
                field: "format_version",
                value: format!("{version}"),
            });
        }

        let model = object_field(&json, "model")?;
        let name = string_field(model, "name")?.to_string();
        let kind = string_field(model, "kind")?.to_string();
        if kind != "softmax_regression" && kind != "mlp" {
            return Err(ServeError::Unsupported {
                field: "model.kind",
                value: kind,
            });
        }
        let features = number_field(model, "features")? as usize;
        let classes: Vec<String> = model
            .get("classes")
            .and_then(Json::as_array)
            .ok_or(ServeError::Field {
                field: "model.classes",
                message: "is missing or not an array",
            })?
            .iter()
            .map(|entry| {
                entry.as_str().map(str::to_string).ok_or(ServeError::Field {
                    field: "model.classes",
                    message: "contains a non-string entry",
                })
            })
            .collect::<Result<_, _>>()?;
        if classes.len() < 2 {
            return Err(ServeError::Field {
                field: "model.classes",
                message: "needs at least two class names",
            });
        }
        let session = json
            .get("session")
            .and_then(Json::as_str)
            .unwrap_or("unknown")
            .to_string();

        let preprocessing = object_field(&json, "preprocessing")?;
        let preprocessing_type = string_field(preprocessing, "type")?;
        if preprocessing_type != "z-score" {
            return Err(ServeError::Unsupported {
                field: "preprocessing.type",
                value: preprocessing_type.to_string(),
            });
        }
        let mean = vector_field(preprocessing, "mean", features)?;
        let std = vector_field(preprocessing, "std", features)?;
        for (index, value) in std.iter().enumerate() {
            if !value.is_finite() || *value <= 0.0 {
                return Err(ServeError::Field {
                    field: "preprocessing.std",
                    message: "must be finite and positive",
                });
            }
            if !mean[index].is_finite() {
                return Err(ServeError::Field {
                    field: "preprocessing.mean",
                    message: "must be finite",
                });
            }
        }

        let calibration = object_field(&json, "calibration")?;
        let temperature = number_field(calibration, "temperature")?;
        if !(temperature.is_finite() && temperature > 0.0) {
            return Err(ServeError::Field {
                field: "calibration.temperature",
                message: "must be finite and positive",
            });
        }

        let onnx_path = match json.get("onnx").and_then(|onnx| onnx.get("path")) {
            Some(value) => {
                let name = value
                    .as_str()
                    .ok_or(ServeError::Field {
                        field: "onnx.path",
                        message: "is not a string",
                    })?
                    .to_string();
                model_path.with_file_name(name)
            }
            None => model_path.with_file_name("model.onnx"),
        };
        let onnx_bytes = read_bytes(&onnx_path)?;
        let onnx = OnnxModel::from_bytes(&onnx_bytes)
            .map_err(|error| ServeError::Onnx(format!("{error:?}")))?;

        // Satu nilai yang mewakili bundle: teks `model.json` lalu bit
        // `model.onnx`. Dipakai sebagai `metadata.config_hash` di objek
        // keputusan, sehingga keluaran menyebut versi artefak yang benar.
        let mut material = Vec::with_capacity(text.len() + onnx_bytes.len());
        material.extend_from_slice(text.as_bytes());
        material.extend_from_slice(&onnx_bytes);
        let config_hash = sha256_hex(&material);

        Ok(Self {
            model: onnx,
            name,
            kind,
            session,
            classes,
            mean,
            std,
            temperature,
            config_hash,
        })
    }

    /// Nama model di dalam bundle.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Keluarga model: `softmax_regression` atau `mlp`.
    pub fn kind(&self) -> &str {
        &self.kind
    }

    /// Direktori `runs/<session>/` asal model, bila tercatat.
    pub fn session(&self) -> &str {
        &self.session
    }

    /// Urutan kelas; indeks probabilitas mengikuti urutan ini.
    pub fn classes(&self) -> &[String] {
        &self.classes
    }

    /// Jumlah fitur yang diharapkan.
    pub fn features(&self) -> usize {
        self.mean.len()
    }

    /// Temperature yang sudah tertanam di graph.
    pub fn temperature(&self) -> f32 {
        self.temperature
    }

    /// SHA-256 `model.json` + `model.onnx`, dipakai sebagai `config_hash`.
    pub fn config_hash(&self) -> &str {
        &self.config_hash
    }

    /// Statistik z-score yang tercatat di bundle: `(mean, std)`.
    pub fn preprocessing(&self) -> (&[f32], &[f32]) {
        (&self.mean, &self.std)
    }

    /// Memprediksi satu baris fitur **mentah** (belum distandardisasi).
    pub fn predict(&self, raw: &[f32]) -> Result<Prediction, ServeError> {
        if raw.len() != self.features() {
            return Err(ServeError::InputLength {
                expected: self.features(),
                got: raw.len(),
            });
        }
        let mut scaled = Vec::with_capacity(raw.len());
        for (index, value) in raw.iter().enumerate() {
            if !value.is_finite() {
                return Err(ServeError::NonFinite { index });
            }
            scaled.push((value - self.mean[index]) / self.std[index]);
        }
        let mut rows = self
            .model
            .run(&[scaled])
            .map_err(|error| ServeError::Onnx(format!("{error:?}")))?;
        let probabilities = rows.pop().ok_or(ServeError::OutputShape {
            expected: self.classes.len(),
            got: 0,
        })?;
        if probabilities.len() != self.classes.len() {
            return Err(ServeError::OutputShape {
                expected: self.classes.len(),
                got: probabilities.len(),
            });
        }
        let mut index = 0usize;
        for (candidate, value) in probabilities.iter().enumerate() {
            if *value > probabilities[index] {
                index = candidate;
            }
        }
        Ok(Prediction {
            probabilities,
            index,
        })
    }
}

/// Menilai satu baris masukan dan mengubahnya menjadi satu objek JSON.
///
/// Baris boleh berupa `{"features": [...]}` atau array angka langsung.
/// Jalur ini dipakai CLI dan endpoint HTTP, sehingga keduanya memberi
/// keluaran yang sama untuk masukan yang sama.
pub fn predict_line(bundle: &Bundle, line: &str) -> Result<String, String> {
    let report = evaluate_line(bundle, line)?;
    Ok(render_line(bundle, &report))
}

/// Hasil satu baris masukan, tanpa teks JSON.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    /// Probabilitas per kelas, urutannya sama dengan `classes`.
    pub probabilities: Vec<f32>,
    /// Indeks kelas dengan probabilitas terbesar.
    pub index: usize,
    /// Nama kelas terpilih.
    pub label: String,
}

/// Menilai satu baris masukan dan mengembalikan bagian-bagiannya.
///
/// Lapisan kompatibilitas memakainya untuk menyusun bentuk balasan yang
/// berbeda-beda dari satu hasil yang sama.
pub fn evaluate_line(bundle: &Bundle, line: &str) -> Result<Report, String> {
    let features = parse_features(line, bundle.features())?;
    let prediction = bundle
        .predict(&features)
        .map_err(|error| error.to_string())?;
    let label = prediction
        .label(bundle.classes())
        .ok_or_else(|| "graph returned an index outside the class list".to_string())?
        .to_string();
    Ok(Report {
        probabilities: prediction.probabilities,
        index: prediction.index,
        label,
    })
}

/// Menyusun objek JSON yang dicetak CLI dan endpoint `/predict`.
fn render_line(bundle: &Bundle, report: &Report) -> String {
    let label = report.label.as_str();
    let probabilities: Vec<String> = report
        .probabilities
        .iter()
        .map(|value| format_probability(*value))
        .collect();
    let classes: Vec<String> = bundle
        .classes()
        .iter()
        .map(|name| format!("\"{}\"", escape(name)))
        .collect();
    format!(
        "{{\"model\":\"{}\",\"kind\":\"{}\",\"session\":\"{}\",\"classes\":[{}],\"probabilities\":[{}],\"prediction\":\"{}\",\"prediction_index\":{},\"temperature\":{}}}",
        escape(bundle.name()),
        escape(bundle.kind()),
        escape(bundle.session()),
        classes.join(","),
        probabilities.join(","),
        escape(label),
        report.index,
        bundle.temperature()
    )
}

/// Menerima `{"features": [...]}` atau array angka langsung.
pub(crate) fn parse_features(line: &str, expected: usize) -> Result<Vec<f32>, String> {
    let json = parse_json(line).map_err(|error| format!("input is not valid JSON: {error}"))?;
    let entries = match &json {
        Json::Array(items) => items.as_slice(),
        Json::Object(_) => json
            .get("features")
            .ok_or("input object needs a `features` array")?
            .as_array()
            .ok_or("`features` is not an array")?,
        _ => return Err("input must be an object with `features` or a bare array".to_string()),
    };
    if entries.len() != expected {
        return Err(format!(
            "expected {expected} features, got {}",
            entries.len()
        ));
    }
    let mut features = Vec::with_capacity(expected);
    for (index, entry) in entries.iter().enumerate() {
        let number = entry
            .as_f64()
            .ok_or_else(|| format!("feature {index} is not a number"))?;
        if !number.is_finite() {
            return Err(format!("feature {index} is not finite"));
        }
        features.push(number as f32);
    }
    Ok(features)
}

/// Menulis satu probabilitas untuk JSON. Nilai yang sangat kecil memakai
/// bentuk eksponen (`2.46e-26`), bukan deretan nol yang sulit dihitung.
/// Ambangnya sama dengan `jeumpa-decide` supaya jalur predict dan decision
/// mencetak angka dengan cara yang sama.
pub(crate) fn format_probability(value: f32) -> String {
    if value != 0.0 && value.abs() < 1.0e-4 {
        format!("{value:e}")
    } else {
        format!("{value}")
    }
}

pub(crate) fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out
}

fn read_text(path: &Path) -> Result<String, ServeError> {
    fs::read_to_string(path).map_err(|error| ServeError::Io {
        path: path.to_path_buf(),
        message: error.to_string(),
    })
}

fn read_bytes(path: &Path) -> Result<Vec<u8>, ServeError> {
    fs::read(path).map_err(|error| ServeError::Io {
        path: path.to_path_buf(),
        message: error.to_string(),
    })
}

fn object_field<'a>(value: &'a Json, field: &'static str) -> Result<&'a Json, ServeError> {
    let entry = value.get(field).ok_or(ServeError::Field {
        field,
        message: "is missing",
    })?;
    if !matches!(entry, Json::Object(_)) {
        return Err(ServeError::Field {
            field,
            message: "is not an object",
        });
    }
    Ok(entry)
}

fn string_field<'a>(value: &'a Json, field: &'static str) -> Result<&'a str, ServeError> {
    value
        .get(field)
        .and_then(Json::as_str)
        .ok_or(ServeError::Field {
            field,
            message: "is missing or not a string",
        })
}

fn number_field(value: &Json, field: &'static str) -> Result<f32, ServeError> {
    let number = value
        .get(field)
        .and_then(Json::as_f64)
        .ok_or(ServeError::Field {
            field,
            message: "is missing or not a number",
        })?;
    if !number.is_finite() {
        return Err(ServeError::Field {
            field,
            message: "must be finite",
        });
    }
    Ok(number as f32)
}

fn vector_field(
    value: &Json,
    field: &'static str,
    expected: usize,
) -> Result<Vec<f32>, ServeError> {
    let entries = value
        .get(field)
        .and_then(Json::as_array)
        .ok_or(ServeError::Field {
            field,
            message: "is missing or not an array",
        })?;
    if entries.len() != expected {
        return Err(ServeError::Field {
            field,
            message: "length does not match model.features",
        });
    }
    entries
        .iter()
        .map(|entry| {
            let number = entry.as_f64().ok_or(ServeError::Field {
                field,
                message: "contains a non-number",
            })?;
            Ok(number as f32)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::format_probability;

    #[test]
    fn tiny_probabilities_print_with_an_exponent() {
        assert_eq!(format_probability(2.46e-26), "2.46e-26");
        assert_eq!(format_probability(0.0), "0");
        assert_eq!(format_probability(0.0001), "0.0001");
        assert_eq!(format_probability(1.0), "1");
    }
}
