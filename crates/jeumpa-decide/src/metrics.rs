//! Probability metrics with explicit definitions.
//!
//! Accuracy never replaces Brier or NLL (docs/testing.md). Every metric
//! here documents its definition in the doc comment, because a number
//! without a definition is not evidence.

use crate::dist::Distribution;
use std::fmt;

/// Errors from metric computation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricError {
    /// No samples were supplied.
    Empty,
    /// Two sample collections have different lengths.
    LengthMismatch { expected: usize, found: usize },
    /// A label index is outside the class range.
    LabelOutOfRange { label: usize, classes: usize },
    /// The number of classes must be positive.
    NoClasses,
    /// Clipping epsilon must be finite and in `(0, 0.5)`.
    InvalidClipping,
    /// A requested bin count of zero is meaningless.
    NoBins,
    /// A rate must be finite and inside `[0, 1]`.
    InvalidRate,
    /// A score used for thresholding was not finite.
    NonFiniteScore,
}

impl fmt::Display for MetricError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "metric needs at least one sample"),
            Self::LengthMismatch { expected, found } => {
                write!(f, "expected {expected} samples, found {found}")
            }
            Self::LabelOutOfRange { label, classes } => {
                write!(f, "label {label} is outside 0..{classes}")
            }
            Self::NoClasses => write!(f, "at least one class is required"),
            Self::InvalidClipping => write!(f, "clipping epsilon must be in (0, 0.5)"),
            Self::NoBins => write!(f, "bin count must be positive"),
            Self::InvalidRate => write!(f, "rate must be finite and in [0, 1]"),
            Self::NonFiniteScore => write!(f, "score must be finite"),
        }
    }
}

impl std::error::Error for MetricError {}

fn check(distributions: &[Distribution], labels: &[usize]) -> Result<(), MetricError> {
    if distributions.is_empty() {
        return Err(MetricError::Empty);
    }
    if distributions.len() != labels.len() {
        return Err(MetricError::LengthMismatch {
            expected: distributions.len(),
            found: labels.len(),
        });
    }
    Ok(())
}

fn check_labels(labels: &[usize], classes: usize) -> Result<(), MetricError> {
    if classes == 0 {
        return Err(MetricError::NoClasses);
    }
    for &label in labels {
        if label >= classes {
            return Err(MetricError::LabelOutOfRange { label, classes });
        }
    }
    Ok(())
}

/// Multiclass Brier score.
///
/// Definition: mean over samples of `sum_k (p_k - y_k)^2`, where `y` is the
/// one-hot label vector. Lower is better; the range is `[0, 2]`.
pub fn brier_multiclass(
    distributions: &[Distribution],
    labels: &[usize],
) -> Result<f32, MetricError> {
    check(distributions, labels)?;
    let mut total = 0.0f64;
    for (distribution, &label) in distributions.iter().zip(labels.iter()) {
        check_labels(&[label], distribution.len())?;
        let mut sample = 0.0f64;
        for (index, &prob) in distribution.probs().iter().enumerate() {
            let target = if index == label { 1.0 } else { 0.0 };
            let diff = f64::from(prob) - target;
            sample += diff * diff;
        }
        total += sample;
    }
    Ok((total / distributions.len() as f64) as f32)
}

/// Negative log likelihood of the true class.
///
/// Definition: mean of `-ln(clip(p_true, eps, 1))`. The clipping policy is
/// part of the result: two different epsilons are not comparable.
pub fn nll(
    distributions: &[Distribution],
    labels: &[usize],
    clip_epsilon: f32,
) -> Result<f32, MetricError> {
    if !clip_epsilon.is_finite() || clip_epsilon <= 0.0 || clip_epsilon >= 0.5 {
        return Err(MetricError::InvalidClipping);
    }
    check(distributions, labels)?;
    let mut total = 0.0f64;
    for (distribution, &label) in distributions.iter().zip(labels.iter()) {
        check_labels(&[label], distribution.len())?;
        let prob = f64::from(distribution.prob(label).max(clip_epsilon));
        total -= prob.ln();
    }
    Ok((total / distributions.len() as f64) as f32)
}

/// Fraction of predictions equal to the label.
pub fn accuracy(predictions: &[usize], labels: &[usize]) -> Result<f32, MetricError> {
    if predictions.is_empty() {
        return Err(MetricError::Empty);
    }
    if predictions.len() != labels.len() {
        return Err(MetricError::LengthMismatch {
            expected: predictions.len(),
            found: labels.len(),
        });
    }
    let hits = predictions
        .iter()
        .zip(labels.iter())
        .filter(|(predicted, actual)| predicted == actual)
        .count();
    Ok(hits as f32 / predictions.len() as f32)
}

/// Confusion matrix indexed as `matrix[actual][predicted]`.
pub fn confusion_matrix(
    classes: usize,
    predictions: &[usize],
    labels: &[usize],
) -> Result<Vec<Vec<u32>>, MetricError> {
    if classes == 0 {
        return Err(MetricError::NoClasses);
    }
    if predictions.is_empty() {
        return Err(MetricError::Empty);
    }
    if predictions.len() != labels.len() {
        return Err(MetricError::LengthMismatch {
            expected: predictions.len(),
            found: labels.len(),
        });
    }
    check_labels(predictions, classes)?;
    check_labels(labels, classes)?;
    let mut matrix = vec![vec![0u32; classes]; classes];
    for (&predicted, &actual) in predictions.iter().zip(labels.iter()) {
        matrix[actual][predicted] += 1;
    }
    Ok(matrix)
}

#[cfg(test)]
mod tests {
    use super::{accuracy, brier_multiclass, confusion_matrix, nll, MetricError};
    use crate::dist::Distribution;

    #[test]
    fn brier_of_a_perfect_prediction_is_zero() {
        let distributions = vec![
            Distribution::new(vec![1.0, 0.0]).unwrap(),
            Distribution::new(vec![0.0, 1.0]).unwrap(),
        ];
        let score = brier_multiclass(&distributions, &[0, 1]).unwrap();
        assert!(score.abs() < 1e-7);
    }

    #[test]
    fn brier_matches_hand_computation() {
        // One sample: (0.5-1)^2 + (0.5-0)^2 = 0.5
        let distributions = vec![Distribution::new(vec![0.5, 0.5]).unwrap()];
        assert!((brier_multiclass(&distributions, &[0]).unwrap() - 0.5).abs() < 1e-6);
    }

    #[test]
    fn nll_penalises_confident_mistakes() {
        let confident_wrong = vec![Distribution::new(vec![0.99, 0.01]).unwrap()];
        let unsure = vec![Distribution::new(vec![0.5, 0.5]).unwrap()];
        let bad = nll(&confident_wrong, &[1], 1e-12).unwrap();
        let mild = nll(&unsure, &[1], 1e-12).unwrap();
        assert!(bad > mild);
    }

    #[test]
    fn metrics_reject_length_mismatch() {
        let distributions = vec![Distribution::uniform(2).unwrap()];
        assert!(matches!(
            brier_multiclass(&distributions, &[0, 1]),
            Err(MetricError::LengthMismatch { .. })
        ));
    }

    #[test]
    fn metrics_reject_out_of_range_labels() {
        let distributions = vec![Distribution::uniform(2).unwrap()];
        assert!(matches!(
            brier_multiclass(&distributions, &[2]),
            Err(MetricError::LabelOutOfRange { .. })
        ));
    }

    #[test]
    fn accuracy_and_confusion_matrix_agree() {
        let predictions = [0usize, 1, 1, 2, 2, 2];
        let labels = [0usize, 0, 1, 1, 2, 2];
        let acc = accuracy(&predictions, &labels).unwrap();
        assert!((acc - 4.0 / 6.0).abs() < 1e-6);
        let matrix = confusion_matrix(3, &predictions, &labels).unwrap();
        assert_eq!(matrix[0][0], 1);
        assert_eq!(matrix[0][1], 1);
        assert_eq!(matrix[1][1], 1);
        assert_eq!(matrix[1][2], 1);
        assert_eq!(matrix[2][2], 2);
    }

    #[test]
    fn invalid_clipping_is_rejected() {
        let distributions = vec![Distribution::uniform(2).unwrap()];
        assert!(matches!(
            nll(&distributions, &[0], 0.0),
            Err(MetricError::InvalidClipping)
        ));
    }
}
