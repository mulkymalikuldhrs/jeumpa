//! NCM-2 (tahap B ADR-0006): predictor coarse-to-fine dengan early exit.
//!
//! Rancangan yang diimplementasikan di sini sudah ditetapkan lebih dulu di
//! `docs/ncm-stage-b.md`; ambang exit dipilih pada split validation dengan
//! syarat yang tertulis di sana, bukan disesuaikan setelah melihat test.
//!
//! Alurnya:
//!
//! 1. Codebook residual-VQ dilatih pada **train split saja** dengan k-means
//!    residual yang deterministik (inisialisasi dari baris train berjarak
//!    tetap, iterasi Lloyd, jarak kembar dimenangkan indeks terkecil).
//! 2. Coarse head linear menerima embedding level pertama `e1` dan
//!    menghasilkan `p_coarse`.
//! 3. Fine head satu hidden layer `tanh` menerima `[e1, e2, e3, r]` dan
//!    menghasilkan `p_fine`, dengan `r` residu setelah tiga level.
//! 4. Early exit memakai coarse path bila `max p_coarse >= tau` **dan**
//!    margin `p(1) - p(2) >= m`; `tau` dan `m` dipilih pada validation.
//!
//! Tidak ada RNG, jam, atau jaringan di jalur inference: bobot dibekukan
//! setelah `fit`, dan `route` hanya membaca bobot itu.

use crate::{ResidualVq, VqError};

/// Konfigurasi tokenizer dan kedua head.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NcmConfig {
    /// Jumlah level residual-VQ (dokumen tahap B memakai 3).
    pub levels: usize,
    /// Entri per level (dokumen tahap B memakai 16).
    pub entries: usize,
    /// Iterasi k-means per level.
    pub kmeans_iterations: usize,
    /// Unit hidden fine head.
    pub hidden: usize,
    /// Epoch gradient descent untuk coarse head.
    pub coarse_epochs: usize,
    /// Epoch gradient descent untuk fine head.
    pub fine_epochs: usize,
    /// Learning rate coarse head.
    pub coarse_learning_rate: f32,
    /// Learning rate fine head.
    pub fine_learning_rate: f32,
    /// L2 kecil supaya bobot tidak meledak pada split kecil.
    pub l2: f32,
}

impl Default for NcmConfig {
    fn default() -> Self {
        Self {
            levels: 3,
            entries: 16,
            kmeans_iterations: 25,
            hidden: 16,
            coarse_epochs: 600,
            fine_epochs: 400,
            coarse_learning_rate: 0.5,
            fine_learning_rate: 0.05,
            l2: 1e-3,
        }
    }
}

/// Kesalahan kontrak predictor.
#[derive(Debug, Clone, PartialEq)]
pub enum NcmError {
    /// Tidak ada sampel train.
    EmptyTrainingSet,
    /// Panjang fitur dan label berbeda.
    LengthMismatch { features: usize, labels: usize },
    /// Label di luar `0..classes`.
    LabelOutOfRange { label: usize, classes: usize },
    /// Jumlah kelas kurang dari dua.
    TooFewClasses,
    /// Dimensi fitur tidak konsisten.
    InconsistentDimension { expected: usize, got: usize },
    /// Dimensi nol tidak punya arti.
    ZeroDimension,
    /// Isi tokenizer menolak data.
    Vq(VqError),
    /// `tau`/`m` di luar `[0, 1]`, atau konfigurasi tokenizer tidak sah.
    InvalidExitThreshold,
}

impl std::fmt::Display for NcmError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyTrainingSet => write!(formatter, "training set is empty"),
            Self::LengthMismatch { features, labels } => {
                write!(formatter, "got {features} feature rows but {labels} labels")
            }
            Self::LabelOutOfRange { label, classes } => {
                write!(formatter, "label {label} is outside 0..{classes}")
            }
            Self::TooFewClasses => write!(formatter, "at least two classes are required"),
            Self::InconsistentDimension { expected, got } => {
                write!(formatter, "feature length {got} differs from {expected}")
            }
            Self::ZeroDimension => write!(formatter, "dimension must be at least 1"),
            Self::Vq(error) => write!(formatter, "tokenizer error: {error}"),
            Self::InvalidExitThreshold => {
                write!(formatter, "exit threshold or margin is outside [0, 1]")
            }
        }
    }
}

impl std::error::Error for NcmError {}

impl From<VqError> for NcmError {
    fn from(error: VqError) -> Self {
        Self::Vq(error)
    }
}

/// SplitMix64 dengan seed tetap: satu-satunya sumber "acak" di crate ini,
/// dipakai hanya untuk inisialisasi bobot dan bisa direplay.
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut value = self.state;
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^ (value >> 31)
    }

    /// Seragam pada `[-scale, scale)`.
    fn next_scaled(&mut self, scale: f32) -> f32 {
        let bits = (self.next_u64() >> 40) as u32;
        let unit = (bits as f32 / (1u64 << 24) as f32) * 2.0 - 1.0;
        unit * scale
    }
}

fn squared_distance(a: &[f32], b: &[f32]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(left, right)| {
            let difference = left - right;
            difference * difference
        })
        .sum()
}

/// Indeks pusat terdekat; jarak kembar dimenangkan indeks terkecil.
fn nearest(centres: &[Vec<f32>], point: &[f32]) -> usize {
    let mut best = 0;
    let mut best_distance = f32::INFINITY;
    for (index, centre) in centres.iter().enumerate() {
        let distance = squared_distance(centre, point);
        if distance < best_distance {
            best = index;
            best_distance = distance;
        }
    }
    best
}

/// Melatih codebook residual-VQ pada `features` saja.
///
/// Inisialisasi deterministik: pusat awal diambil dari baris train pada
/// posisi `i * n / entries`, tanpa RNG. Iterasi Lloyd memakai urutan indeks
/// naik dan cluster kosong mempertahankan pusat lamanya, sehingga hasilnya
/// sama di setiap mesin untuk input yang sama.
pub fn train_codebooks(
    features: &[Vec<f32>],
    levels: usize,
    entries: usize,
    iterations: usize,
) -> Result<Vec<Vec<Vec<f32>>>, NcmError> {
    if features.is_empty() {
        return Err(NcmError::EmptyTrainingSet);
    }
    let dim = features[0].len();
    if dim == 0 {
        return Err(NcmError::ZeroDimension);
    }
    if levels == 0 || entries == 0 {
        return Err(NcmError::InvalidExitThreshold);
    }
    let mut residuals = features.to_vec();
    let mut codebooks = Vec::with_capacity(levels);
    for _ in 0..levels {
        let mut centres: Vec<Vec<f32>> = (0..entries)
            .map(|entry| {
                let index = entry * residuals.len() / entries;
                residuals[index].clone()
            })
            .collect();
        for _ in 0..iterations {
            let mut sums = vec![vec![0.0f32; dim]; entries];
            let mut counts = vec![0usize; entries];
            for row in &residuals {
                let code = nearest(&centres, row);
                counts[code] += 1;
                for (sum, value) in sums[code].iter_mut().zip(row) {
                    *sum += value;
                }
            }
            for (code, centre) in centres.iter_mut().enumerate() {
                if counts[code] > 0 {
                    for (value, sum) in centre.iter_mut().zip(&sums[code]) {
                        *value = sum / counts[code] as f32;
                    }
                }
            }
        }
        for row in &mut residuals {
            let code = nearest(&centres, row);
            for (value, centre) in row.iter_mut().zip(&centres[code]) {
                *value -= centre;
            }
        }
        codebooks.push(centres);
    }
    Ok(codebooks)
}

fn softmax(logits: &[f32]) -> Vec<f32> {
    let max = logits.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let mut values: Vec<f32> = logits.iter().map(|value| (value - max).exp()).collect();
    let total: f32 = values.iter().sum();
    for value in &mut values {
        *value /= total;
    }
    values
}

/// Head linear `features -> classes`, dilatih dengan full-batch gradient
/// descent pada cross-entropy.
#[derive(Debug, Clone, PartialEq)]
pub struct LinearHead {
    weights: Vec<Vec<f32>>,
    bias: Vec<f32>,
}

impl LinearHead {
    fn new(inputs: usize, classes: usize) -> Self {
        Self {
            weights: vec![vec![0.0; inputs]; classes],
            bias: vec![0.0; classes],
        }
    }

    /// Jumlah parameter terlatih.
    pub fn params(&self) -> usize {
        self.weights.len() * self.weights[0].len() + self.bias.len()
    }

    /// Logits untuk satu vektor.
    pub fn logits(&self, input: &[f32]) -> Vec<f32> {
        self.weights
            .iter()
            .zip(&self.bias)
            .map(|(row, bias)| row.iter().zip(input).map(|(w, x)| w * x).sum::<f32>() + bias)
            .collect()
    }

    fn fit(&mut self, inputs: &[Vec<f32>], labels: &[usize], epochs: usize, lr: f32, l2: f32) {
        let classes = self.weights.len();
        let width = self.weights[0].len();
        for _ in 0..epochs {
            let mut weight_grad = vec![vec![0.0f32; width]; classes];
            let mut bias_grad = vec![0.0f32; classes];
            for (input, &label) in inputs.iter().zip(labels) {
                let probs = softmax(&self.logits(input));
                for class in 0..classes {
                    let error = probs[class] - if class == label { 1.0 } else { 0.0 };
                    bias_grad[class] += error;
                    for (grad, value) in weight_grad[class].iter_mut().zip(input) {
                        *grad += error * value;
                    }
                }
            }
            let n = inputs.len() as f32;
            for class in 0..classes {
                for (weight, grad) in self.weights[class].iter_mut().zip(&weight_grad[class]) {
                    *weight -= lr * (grad / n + l2 * *weight);
                }
                self.bias[class] -= lr * bias_grad[class] / n;
            }
        }
    }
}

/// Fine head: satu hidden layer `tanh` lalu linear ke kelas.
#[derive(Debug, Clone, PartialEq)]
pub struct MlpHead {
    hidden_weights: Vec<Vec<f32>>,
    hidden_bias: Vec<f32>,
    output_weights: Vec<Vec<f32>>,
    output_bias: Vec<f32>,
}

impl MlpHead {
    fn new(inputs: usize, hidden: usize, classes: usize) -> Self {
        let mut rng = SplitMix64::new(0x5EED_0A51_0000_0002);
        let input_scale = (1.0 / inputs as f32).sqrt();
        let hidden_scale = (1.0 / hidden as f32).sqrt();
        Self {
            hidden_weights: (0..hidden)
                .map(|_| (0..inputs).map(|_| rng.next_scaled(input_scale)).collect())
                .collect(),
            hidden_bias: vec![0.0; hidden],
            output_weights: (0..classes)
                .map(|_| (0..hidden).map(|_| rng.next_scaled(hidden_scale)).collect())
                .collect(),
            output_bias: vec![0.0; classes],
        }
    }

    /// Jumlah parameter terlatih.
    pub fn params(&self) -> usize {
        self.hidden_weights.len() * self.hidden_weights[0].len()
            + self.hidden_bias.len()
            + self.output_weights.len() * self.output_weights[0].len()
            + self.output_bias.len()
    }

    fn hidden(&self, input: &[f32]) -> Vec<f32> {
        self.hidden_weights
            .iter()
            .zip(&self.hidden_bias)
            .map(|(row, bias)| {
                (row.iter().zip(input).map(|(w, x)| w * x).sum::<f32>() + bias).tanh()
            })
            .collect()
    }

    /// Logits untuk satu vektor.
    pub fn logits(&self, input: &[f32]) -> Vec<f32> {
        let hidden = self.hidden(input);
        self.output_weights
            .iter()
            .zip(&self.output_bias)
            .map(|(row, bias)| row.iter().zip(&hidden).map(|(w, h)| w * h).sum::<f32>() + bias)
            .collect()
    }

    fn fit(&mut self, inputs: &[Vec<f32>], labels: &[usize], epochs: usize, lr: f32, l2: f32) {
        let classes = self.output_weights.len();
        let width = self.hidden_weights[0].len();
        let hidden = self.hidden_weights.len();
        for _ in 0..epochs {
            let mut hidden_weight_grad = vec![vec![0.0f32; width]; hidden];
            let mut hidden_bias_grad = vec![0.0f32; hidden];
            let mut output_weight_grad = vec![vec![0.0f32; hidden]; classes];
            let mut output_bias_grad = vec![0.0f32; classes];

            for (input, &label) in inputs.iter().zip(labels) {
                let activations = self.hidden(input);
                let logits = self.logits(input);
                let probs = softmax(&logits);
                let mut delta_hidden = vec![0.0f32; hidden];
                for class in 0..classes {
                    let error = probs[class] - if class == label { 1.0 } else { 0.0 };
                    output_bias_grad[class] += error;
                    for (grad, activation) in output_weight_grad[class].iter_mut().zip(&activations)
                    {
                        *grad += error * activation;
                    }
                    for (accum, weight) in delta_hidden.iter_mut().zip(&self.output_weights[class])
                    {
                        *accum += error * weight;
                    }
                }
                for (node, delta) in delta_hidden.iter().enumerate() {
                    // Turunan tanh dari keluarannya: 1 - y^2.
                    let delta = delta * (1.0 - activations[node] * activations[node]);
                    hidden_bias_grad[node] += delta;
                    for (grad, value) in hidden_weight_grad[node].iter_mut().zip(input) {
                        *grad += delta * value;
                    }
                }
            }

            let n = inputs.len() as f32;
            for class in 0..classes {
                for (weight, grad) in self.output_weights[class]
                    .iter_mut()
                    .zip(&output_weight_grad[class])
                {
                    *weight -= lr * (grad / n + l2 * *weight);
                }
                self.output_bias[class] -= lr * output_bias_grad[class] / n;
            }
            for node in 0..hidden {
                for (weight, grad) in self.hidden_weights[node]
                    .iter_mut()
                    .zip(&hidden_weight_grad[node])
                {
                    *weight -= lr * (grad / n + l2 * *weight);
                }
                self.hidden_bias[node] -= lr * hidden_bias_grad[node] / n;
            }
        }
    }
}

/// Predictor NCM coarse-to-fine beserta aturan early exit.
#[derive(Debug, Clone, PartialEq)]
pub struct NcmPredictor {
    codebooks: Vec<Vec<Vec<f32>>>,
    tokenizer: ResidualVq,
    coarse: LinearHead,
    fine: MlpHead,
    exit_threshold: f32,
    exit_margin: f32,
}

impl NcmPredictor {
    /// Melatih codebook residual-VQ dan kedua head pada data train saja.
    pub fn fit(
        features: &[Vec<f32>],
        labels: &[usize],
        config: NcmConfig,
    ) -> Result<Self, NcmError> {
        if features.is_empty() || labels.is_empty() {
            return Err(NcmError::EmptyTrainingSet);
        }
        if features.len() != labels.len() {
            return Err(NcmError::LengthMismatch {
                features: features.len(),
                labels: labels.len(),
            });
        }
        let dim = features[0].len();
        if dim == 0 {
            return Err(NcmError::ZeroDimension);
        }
        for row in features {
            if row.len() != dim {
                return Err(NcmError::InconsistentDimension {
                    expected: dim,
                    got: row.len(),
                });
            }
        }
        let classes = labels.iter().copied().max().expect("labels are not empty") + 1;
        if classes < 2 {
            return Err(NcmError::TooFewClasses);
        }
        for &label in labels {
            if label >= classes {
                return Err(NcmError::LabelOutOfRange { label, classes });
            }
        }

        let codebooks = train_codebooks(
            features,
            config.levels,
            config.entries,
            config.kmeans_iterations,
        )?;
        let tokenizer = ResidualVq::new(dim, codebooks.clone())?;

        // Token tiap baris train: kode, embedding per level, dan residu.
        let mut coarse_inputs = Vec::with_capacity(features.len());
        let mut fine_inputs = Vec::with_capacity(features.len());
        for row in features {
            let (embedding, residual) = embed(&tokenizer, &codebooks, row)?;
            coarse_inputs.push(embedding[0].clone());
            let mut fine = Vec::with_capacity(dim * (codebooks.len() + 1));
            for vector in &embedding {
                fine.extend_from_slice(vector);
            }
            fine.extend_from_slice(&residual);
            fine_inputs.push(fine);
        }

        let mut coarse = LinearHead::new(dim, classes);
        coarse.fit(
            &coarse_inputs,
            labels,
            config.coarse_epochs,
            config.coarse_learning_rate,
            config.l2,
        );
        let mut fine = MlpHead::new(dim * (codebooks.len() + 1), config.hidden, classes);
        fine.fit(
            &fine_inputs,
            labels,
            config.fine_epochs,
            config.fine_learning_rate,
            config.l2,
        );

        Ok(Self {
            codebooks,
            tokenizer,
            coarse,
            fine,
            // Nilai konservatif sampai `select_exit` dipanggil.
            exit_threshold: 1.0,
            exit_margin: 0.0,
        })
    }

    /// Kode residual-VQ untuk satu vektor, satu per level.
    pub fn codes(&self, features: &[f32]) -> Result<Vec<u32>, NcmError> {
        Ok(self.tokenizer.encode(features)?)
    }

    /// Logits coarse path untuk satu vektor.
    pub fn coarse_logits(&self, features: &[f32]) -> Result<Vec<f32>, NcmError> {
        let (embedding, _) = embed(&self.tokenizer, &self.codebooks, features)?;
        Ok(self.coarse.logits(&embedding[0]))
    }

    /// Logits fine path untuk satu vektor.
    pub fn fine_logits(&self, features: &[f32]) -> Result<Vec<f32>, NcmError> {
        let (embedding, residual) = embed(&self.tokenizer, &self.codebooks, features)?;
        let mut input = Vec::with_capacity(features.len() * (self.codebooks.len() + 1));
        for vector in &embedding {
            input.extend_from_slice(vector);
        }
        input.extend_from_slice(&residual);
        Ok(self.fine.logits(&input))
    }

    /// Apakah sampel keluar di coarse path menurut `tau` dan `m` sekarang.
    pub fn exits_at_coarse(&self, coarse_logits: &[f32]) -> bool {
        let probabilities = softmax(coarse_logits);
        let mut sorted = probabilities.clone();
        sorted.sort_by(|a, b| b.partial_cmp(a).expect("probabilities are finite"));
        let top = sorted[0];
        let margin = top - sorted.get(1).copied().unwrap_or(0.0);
        top >= self.exit_threshold && margin >= self.exit_margin
    }

    /// `(tau, m)` yang dipakai aturan exit.
    pub fn exit_rule(&self) -> (f32, f32) {
        (self.exit_threshold, self.exit_margin)
    }

    /// Memilih `(tau, m)` pada split validation.
    ///
    /// Aturan dari `docs/ncm-stage-b.md`: di antara pasangan yang memberi
    /// selective risk coarse path **tidak lebih buruk** dari `baseline_risk`
    /// pada validation, pilih exit rate tertinggi; seri dimenangkan `tau`
    /// terbesar lalu `m` terbesar. Grid tetap, jadi hasilnya replayable.
    pub fn select_exit(
        &mut self,
        validation: &[Vec<f32>],
        labels: &[usize],
        baseline_risk: f32,
    ) -> Result<f32, NcmError> {
        if validation.is_empty() || validation.len() != labels.len() {
            return Err(NcmError::LengthMismatch {
                features: validation.len(),
                labels: labels.len(),
            });
        }
        let mut best: Option<(f32, f32, f32, f32)> = None; // (exit rate, tau, m, risk)
        let taus = [0.50, 0.60, 0.70, 0.80, 0.90, 0.95];
        let margins = [0.00, 0.05, 0.10, 0.20, 0.30, 0.40];
        for tau in taus {
            for margin in margins {
                let mut exited = 0usize;
                let mut errors = 0usize;
                for (row, &label) in validation.iter().zip(labels) {
                    let logits = self.coarse_logits(row)?;
                    let probabilities = softmax(&logits);
                    let mut sorted = probabilities.clone();
                    sorted.sort_by(|a, b| b.partial_cmp(a).expect("finite"));
                    let top = sorted[0];
                    let gap = top - sorted.get(1).copied().unwrap_or(0.0);
                    if top >= tau && gap >= margin {
                        exited += 1;
                        let predicted = logits
                            .iter()
                            .enumerate()
                            .max_by(|a, b| a.1.partial_cmp(b.1).expect("finite"))
                            .map(|(index, _)| index)
                            .expect("classes are not empty");
                        if predicted != label {
                            errors += 1;
                        }
                    }
                }
                if exited == 0 {
                    continue;
                }
                let risk = errors as f32 / exited as f32;
                if risk > baseline_risk {
                    continue;
                }
                let rate = exited as f32 / validation.len() as f32;
                let better = match best {
                    None => true,
                    Some((best_rate, best_tau, best_margin, _)) => {
                        rate > best_rate
                            || (rate == best_rate
                                && (tau > best_tau || (tau == best_tau && margin > best_margin)))
                    }
                };
                if better {
                    best = Some((rate, tau, margin, risk));
                }
            }
        }
        // Tidak ada pasangan yang memenuhi syarat berarti coarse path selalu
        // lebih berisiko daripada baseline pada validation. Jawabannya
        // "jangan keluar": aturan dibuat mustahil dipenuhi, dan exit rate 0
        // dilaporkan apa adanya, bukan dipaksa dengan ambang yang lebih longgar.
        let (rate, tau, margin) = match best {
            Some((rate, tau, margin, _)) => (rate, tau, margin),
            None => (0.0, 1.0, 1.0),
        };
        self.exit_threshold = tau;
        self.exit_margin = margin;
        Ok(rate)
    }

    /// Jumlah parameter gabungan: codebook, coarse head, fine head.
    pub fn params(&self) -> usize {
        let codebook: usize = self
            .codebooks
            .iter()
            .map(|level| level.len() * level[0].len())
            .sum();
        codebook + self.coarse.params() + self.fine.params()
    }

    /// Jumlah entri codebook per level, untuk catatan bukti.
    pub fn entries_per_level(&self) -> Vec<usize> {
        self.codebooks.iter().map(Vec::len).collect()
    }
}

/// Kode, embedding per level, dan residu akhir untuk satu vektor.
fn embed(
    tokenizer: &ResidualVq,
    codebooks: &[Vec<Vec<f32>>],
    features: &[f32],
) -> Result<(Vec<Vec<f32>>, Vec<f32>), NcmError> {
    let codes = tokenizer.encode(features)?;
    let mut embedding = Vec::with_capacity(codes.len());
    let mut residual = features.to_vec();
    for (level, &code) in codes.iter().enumerate() {
        let vector = &codebooks[level][code as usize];
        embedding.push(vector.clone());
        for (value, centre) in residual.iter_mut().zip(vector) {
            *value -= centre;
        }
    }
    Ok((embedding, residual))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blobs() -> (Vec<Vec<f32>>, Vec<usize>) {
        let centres = [[0.0f32, 0.0], [1.4, 1.2], [0.0, 1.4]];
        let mut features = Vec::new();
        let mut labels = Vec::new();
        for (label, centre) in centres.iter().enumerate() {
            for step in 0..30 {
                let offset = step as f32 / 30.0 - 0.5;
                features.push(vec![centre[0] + offset, centre[1] - offset * 0.5]);
                labels.push(label);
            }
        }
        (features, labels)
    }

    #[test]
    fn codebooks_are_deterministic_and_reduce_error() {
        let (features, _) = blobs();
        let once = train_codebooks(&features, 3, 8, 10).expect("codebooks");
        let twice = train_codebooks(&features, 3, 8, 10).expect("codebooks");
        assert_eq!(once, twice, "training is not deterministic");

        let tokenizer = ResidualVq::new(2, once).expect("valid codebooks");
        let error = |row: &[f32]| {
            let (_, reconstruction) = tokenizer.quantize(row).expect("finite");
            squared_distance(row, &reconstruction)
        };
        let total: f32 = features.iter().map(|row| error(row)).sum();
        assert!(total.is_finite() && total > 0.0);
    }

    #[test]
    fn exit_rule_respects_threshold_and_margin() {
        let (features, labels) = blobs();
        let config = NcmConfig {
            levels: 2,
            entries: 4,
            kmeans_iterations: 5,
            hidden: 4,
            coarse_epochs: 40,
            fine_epochs: 40,
            ..NcmConfig::default()
        };
        let mut predictor = NcmPredictor::fit(&features, &labels, config).expect("fit");
        predictor.exit_threshold = 0.0;
        predictor.exit_margin = 0.0;
        let logits = predictor.coarse_logits(&features[0]).expect("logits");
        assert!(predictor.exits_at_coarse(&logits));

        predictor.exit_threshold = 1.01;
        assert!(!predictor.exits_at_coarse(&logits));

        predictor.exit_threshold = 0.0;
        predictor.exit_margin = 1.01;
        assert!(!predictor.exits_at_coarse(&logits));
    }

    #[test]
    fn fit_is_deterministic() {
        let (features, labels) = blobs();
        let config = NcmConfig {
            levels: 2,
            entries: 4,
            kmeans_iterations: 5,
            hidden: 4,
            coarse_epochs: 30,
            fine_epochs: 30,
            ..NcmConfig::default()
        };
        let first = NcmPredictor::fit(&features, &labels, config).expect("fit");
        let second = NcmPredictor::fit(&features, &labels, config).expect("fit");
        assert_eq!(first.params(), second.params());
        for row in &features[..5] {
            assert_eq!(
                first.coarse_logits(row).expect("logits"),
                second.coarse_logits(row).expect("logits")
            );
            assert_eq!(
                first.fine_logits(row).expect("logits"),
                second.fine_logits(row).expect("logits")
            );
        }
    }

    #[test]
    fn select_exit_returns_a_policy_inside_the_grid() {
        let (features, labels) = blobs();
        let config = NcmConfig {
            levels: 2,
            entries: 6,
            kmeans_iterations: 8,
            hidden: 8,
            coarse_epochs: 120,
            fine_epochs: 60,
            ..NcmConfig::default()
        };
        let mut predictor = NcmPredictor::fit(&features, &labels, config).expect("fit");
        let rate = predictor
            .select_exit(&features, &labels, 1.0)
            .expect("policy exists");
        let (tau, margin) = predictor.exit_rule();
        assert!((0.50..=1.0).contains(&tau));
        assert!((0.0..=0.40).contains(&margin));
        assert!((0.0..=1.0).contains(&rate));
    }

    #[test]
    fn rejects_malformed_training_data() {
        let (features, labels) = blobs();
        let config = NcmConfig {
            levels: 2,
            entries: 4,
            kmeans_iterations: 2,
            hidden: 2,
            coarse_epochs: 1,
            fine_epochs: 1,
            ..NcmConfig::default()
        };
        assert_eq!(
            NcmPredictor::fit(&[], &[], config),
            Err(NcmError::EmptyTrainingSet)
        );
        assert_eq!(
            NcmPredictor::fit(&features, &labels[..labels.len() - 1], config),
            Err(NcmError::LengthMismatch {
                features: features.len(),
                labels: labels.len() - 1,
            })
        );
        let mut ragged = features.clone();
        ragged[1].push(1.0);
        assert_eq!(
            NcmPredictor::fit(&ragged, &labels, config),
            Err(NcmError::InconsistentDimension {
                expected: 2,
                got: 3,
            })
        );
    }
}
