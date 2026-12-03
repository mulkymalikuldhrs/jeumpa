//! Calibration: temperature scaling and Expected Calibration Error.
//!
//! The calibrator is fitted only on the probability-calibration split,
//! after the predictor is frozen (docs/testing.md). ECE is reported with
//! its binning strategy and sample count, never bare.

use crate::dist::{softmax, Distribution};
use crate::metrics::MetricError;

/// One bin of a reliability diagram.
#[derive(Debug, Clone, PartialEq)]
pub struct EceBin {
    /// Bin index, lowest confidence first.
    pub index: usize,
    /// Inclusive lower confidence bound.
    pub lower: f32,
    /// Exclusive upper confidence bound, except for the last bin.
    pub upper: f32,
    /// Samples in this bin.
    pub count: usize,
    /// Mean top-class probability in this bin.
    pub mean_confidence: f32,
    /// Fraction of samples in this bin whose argmax is correct.
    pub accuracy: f32,
}

/// ECE result plus the reliability data behind it.
#[derive(Debug, Clone, PartialEq)]
pub struct EceReport {
    /// Weighted mean gap between confidence and accuracy.
    pub ece: f32,
    /// Equal-width bins over `[0, 1]`, including empty bins.
    pub bins: Vec<EceBin>,
    /// Total samples.
    pub samples: usize,
}

fn check_inputs(distributions: &[Distribution], labels: &[usize]) -> Result<(), MetricError> {
    if distributions.is_empty() {
        return Err(MetricError::Empty);
    }
    if distributions.len() != labels.len() {
        return Err(MetricError::LengthMismatch {
            expected: distributions.len(),
            found: labels.len(),
        });
    }
    let classes = distributions[0].len();
    for (distribution, &label) in distributions.iter().zip(labels.iter()) {
        if distribution.len() != classes {
            return Err(MetricError::LengthMismatch {
                expected: classes,
                found: distribution.len(),
            });
        }
        if label >= classes {
            return Err(MetricError::LabelOutOfRange { label, classes });
        }
    }
    Ok(())
}

/// Expected Calibration Error with equal-width bins.
///
/// Definition: `sum_b (n_b / n) * |accuracy_b - mean_confidence_b|`, with
/// `n_b` the number of samples whose top probability falls in bin `b`.
pub fn expected_calibration_error(
    distributions: &[Distribution],
    labels: &[usize],
    n_bins: usize,
) -> Result<EceReport, MetricError> {
    if n_bins == 0 {
        return Err(MetricError::NoBins);
    }
    check_inputs(distributions, labels)?;

    let mut counts = vec![0usize; n_bins];
    let mut confidence_sums = vec![0.0f64; n_bins];
    let mut correct = vec![0usize; n_bins];

    for (distribution, &label) in distributions.iter().zip(labels.iter()) {
        let confidence = distribution.max_prob();
        let mut index = (confidence * n_bins as f32) as usize;
        if index >= n_bins {
            index = n_bins - 1;
        }
        counts[index] += 1;
        confidence_sums[index] += f64::from(confidence);
        if distribution.argmax() == label {
            correct[index] += 1;
        }
    }

    let mut bins = Vec::with_capacity(n_bins);
    let mut ece = 0.0f64;
    let width = 1.0 / n_bins as f32;
    for index in 0..n_bins {
        let (mean_confidence, bin_accuracy) = if counts[index] == 0 {
            (0.0, 0.0)
        } else {
            (
                (confidence_sums[index] / counts[index] as f64) as f32,
                correct[index] as f32 / counts[index] as f32,
            )
        };
        if counts[index] > 0 {
            ece += (counts[index] as f64 / distributions.len() as f64)
                * f64::abs(f64::from(mean_confidence) - f64::from(bin_accuracy));
        }
        bins.push(EceBin {
            index,
            lower: index as f32 * width,
            upper: if index + 1 == n_bins {
                1.0
            } else {
                (index + 1) as f32 * width
            },
            count: counts[index],
            mean_confidence,
            accuracy: bin_accuracy,
        });
    }

    Ok(EceReport {
        ece: ece as f32,
        bins,
        samples: distributions.len(),
    })
}

/// Mean NLL computed directly from logits at a given temperature.
pub fn nll_from_logits(
    logits: &[Vec<f32>],
    labels: &[usize],
    temperature: f32,
    clip_epsilon: f32,
) -> Result<f32, MetricError> {
    if logits.is_empty() {
        return Err(MetricError::Empty);
    }
    if logits.len() != labels.len() {
        return Err(MetricError::LengthMismatch {
            expected: logits.len(),
            found: labels.len(),
        });
    }
    if !temperature.is_finite() || temperature <= 0.0 {
        return Err(MetricError::InvalidClipping);
    }
    if !clip_epsilon.is_finite() || clip_epsilon <= 0.0 || clip_epsilon >= 0.5 {
        return Err(MetricError::InvalidClipping);
    }
    let mut total = 0.0f64;
    for (row, &label) in logits.iter().zip(labels.iter()) {
        if label >= row.len() {
            return Err(MetricError::LabelOutOfRange {
                label,
                classes: row.len(),
            });
        }
        let scaled: Vec<f32> = row.iter().map(|value| value / temperature).collect();
        let probs = softmax(&scaled);
        total -= f64::from(probs[label].max(clip_epsilon)).ln();
    }
    Ok((total / logits.len() as f64) as f32)
}

/// Fits a single temperature by minimising NLL on the calibration split.
///
/// Search: 120-point log grid over `[0.05, 20]`, then a golden-section
/// refinement in log space. Deterministic, no randomness.
pub fn fit_temperature(
    logits: &[Vec<f32>],
    labels: &[usize],
    clip_epsilon: f32,
) -> Result<f32, MetricError> {
    let low = 0.05f32;
    let high = 20.0f32;
    let steps = 120;
    let ratio = (high / low).powf(1.0 / (steps - 1) as f32);

    let mut best_temperature = 1.0f32;
    let mut best_nll = f32::INFINITY;
    for step in 0..steps {
        let temperature = low * ratio.powi(step);
        let value = nll_from_logits(logits, labels, temperature, clip_epsilon)?;
        if value < best_nll {
            best_nll = value;
            best_temperature = temperature;
        }
    }

    // Golden-section search in log space around the best grid point.
    let mut left = (best_temperature / ratio).max(low).ln();
    let mut right = (best_temperature * ratio).min(high).ln();
    let phi = (5.0f32.sqrt() - 1.0) / 2.0;
    for _ in 0..60 {
        let x1 = right - phi * (right - left);
        let x2 = left + phi * (right - left);
        let f1 = nll_from_logits(logits, labels, x1.exp(), clip_epsilon)?;
        let f2 = nll_from_logits(logits, labels, x2.exp(), clip_epsilon)?;
        if f1 < f2 {
            right = x2;
        } else {
            left = x1;
        }
    }
    Ok(((left + right) / 2.0).exp())
}

#[cfg(test)]
mod tests {
    use super::{expected_calibration_error, fit_temperature, nll_from_logits};
    use crate::dist::Distribution;

    #[test]
    fn perfectly_calibrated_bins_have_zero_ece() {
        // 0.9 confidence is correct 9 of 10 times; 0.6 confidence is
        // correct 6 of 10 times. Both bins are calibrated by construction.
        let mut distributions = Vec::new();
        let mut labels = Vec::new();
        for sample in 0..10 {
            distributions.push(Distribution::new(vec![0.9, 0.1]).unwrap());
            labels.push(if sample == 0 { 1 } else { 0 });
        }
        for sample in 0..10 {
            distributions.push(Distribution::new(vec![0.6, 0.4]).unwrap());
            labels.push(if sample < 4 { 1 } else { 0 });
        }
        let report = expected_calibration_error(&distributions, &labels, 10).unwrap();
        assert!(report.ece < 1e-6, "ece {}", report.ece);
        assert_eq!(report.samples, 20);
        assert_eq!(report.bins.len(), 10);
        assert_eq!(report.bins[9].count, 10);
        assert_eq!(report.bins[6].count, 10);
        assert!((report.bins[9].accuracy - 0.9).abs() < 1e-6);
        assert!((report.bins[6].accuracy - 0.6).abs() < 1e-6);
    }

    #[test]
    fn overconfident_errors_raise_ece() {
        let distributions = vec![
            Distribution::new(vec![0.95, 0.05]).unwrap(),
            Distribution::new(vec![0.95, 0.05]).unwrap(),
            Distribution::new(vec![0.95, 0.05]).unwrap(),
            Distribution::new(vec![0.95, 0.05]).unwrap(),
        ];
        let labels = [1usize, 1, 1, 1];
        let report = expected_calibration_error(&distributions, &labels, 10).unwrap();
        assert!(report.ece > 0.9, "ece {}", report.ece);
    }

    #[test]
    fn temperature_softens_overconfident_logits() {
        // logits [3, 0] are right 80% of the time: sigmoid(3/T) = 0.8
        // implies T = 3 / ln(4) ~= 2.16, so a temperature above 1 is expected.
        let mut logits = Vec::new();
        let mut labels = Vec::new();
        for sample in 0..20 {
            logits.push(vec![3.0, 0.0]);
            labels.push(if sample < 4 { 1 } else { 0 });
        }
        let temperature = fit_temperature(&logits, &labels, 1e-12).unwrap();
        assert!(temperature > 1.5 && temperature < 4.0, "t = {temperature}");
        let before = nll_from_logits(&logits, &labels, 1.0, 1e-12).unwrap();
        let after = nll_from_logits(&logits, &labels, temperature, 1e-12).unwrap();
        assert!(after < before, "before {before} after {after}");
    }

    #[test]
    fn ece_rejects_empty_input() {
        assert!(expected_calibration_error(&[], &[], 10).is_err());
    }
}
