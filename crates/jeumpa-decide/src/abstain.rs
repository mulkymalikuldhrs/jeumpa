//! Abstention and selective risk.
//!
//! Abstaining is a valid outcome (D7). This module only measures a given
//! policy; it does not choose a threshold and does not force abstention
//! into any range.

use crate::dist::Distribution;
use crate::metrics::MetricError;

/// Effect of a confidence threshold on one split.
#[derive(Debug, Clone, PartialEq)]
pub struct AbstainReport {
    /// Threshold applied to the top probability.
    pub threshold: f32,
    /// Fraction of samples that abstained.
    pub abstention_rate: f32,
    /// Error rate among answered samples (`0` when nothing was answered).
    pub selective_risk: f32,
    /// Accuracy among answered samples.
    pub answered_accuracy: f32,
    /// Number of answered samples.
    pub answered: usize,
    /// Total samples.
    pub samples: usize,
}

/// Evaluates the policy "answer only when `max_prob >= threshold`".
pub fn evaluate(
    distributions: &[Distribution],
    labels: &[usize],
    threshold: f32,
) -> Result<AbstainReport, MetricError> {
    if distributions.is_empty() {
        return Err(MetricError::Empty);
    }
    if distributions.len() != labels.len() {
        return Err(MetricError::LengthMismatch {
            expected: distributions.len(),
            found: labels.len(),
        });
    }
    let mut answered = 0usize;
    let mut correct = 0usize;
    for (distribution, &label) in distributions.iter().zip(labels.iter()) {
        if label >= distribution.len() {
            return Err(MetricError::LabelOutOfRange {
                label,
                classes: distribution.len(),
            });
        }
        if distribution.max_prob() >= threshold {
            answered += 1;
            if distribution.argmax() == label {
                correct += 1;
            }
        }
    }
    let n = distributions.len();
    let answered_accuracy = if answered == 0 {
        0.0
    } else {
        correct as f32 / answered as f32
    };
    let selective_risk = if answered == 0 {
        0.0
    } else {
        (answered - correct) as f32 / answered as f32
    };
    Ok(AbstainReport {
        threshold,
        abstention_rate: (n - answered) as f32 / n as f32,
        selective_risk,
        answered_accuracy,
        answered,
        samples: n,
    })
}

#[cfg(test)]
mod tests {
    use super::evaluate;
    use crate::dist::Distribution;

    fn sample() -> (Vec<Distribution>, Vec<usize>) {
        (
            vec![
                Distribution::new(vec![0.9, 0.1]).unwrap(),
                Distribution::new(vec![0.8, 0.2]).unwrap(),
                Distribution::new(vec![0.55, 0.45]).unwrap(),
                Distribution::new(vec![0.51, 0.49]).unwrap(),
            ],
            vec![0usize, 1, 0, 1],
        )
    }

    #[test]
    fn low_threshold_answers_everything() {
        let (dists, labels) = sample();
        let report = evaluate(&dists, &labels, 0.0).unwrap();
        assert_eq!(report.answered, 4);
        assert!(report.abstention_rate.abs() < 1e-6);
        assert!((report.selective_risk - 0.5).abs() < 1e-6);
    }

    #[test]
    fn high_threshold_answers_nothing() {
        let (dists, labels) = sample();
        let report = evaluate(&dists, &labels, 0.95).unwrap();
        assert_eq!(report.answered, 0);
        assert!((report.abstention_rate - 1.0).abs() < 1e-6);
        assert!(report.selective_risk.abs() < 1e-6);
    }

    #[test]
    fn rising_threshold_cannot_reduce_abstention() {
        let (dists, labels) = sample();
        let low = evaluate(&dists, &labels, 0.5).unwrap();
        let high = evaluate(&dists, &labels, 0.7).unwrap();
        assert!(high.abstention_rate >= low.abstention_rate);
        assert!(high.answered <= low.answered);
    }
}
