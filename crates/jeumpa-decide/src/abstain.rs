//! Abstention and selective risk.
//!
//! Abstaining is a valid outcome (D7). This module only measures a given
//! policy; it does not choose a threshold and does not force abstention
//! into any range.
//!
//! Two policies are provided:
//!
//! - [`evaluate`] answers purely on `max_prob >= threshold` (the Gate 1
//!   baseline).
//! - [`evaluate_with_prediction_sets`] also requires a non-empty conformal
//!   prediction set. An empty set means no label reached the conformal
//!   threshold, so the sample is unbound even if the top probability is
//!   high.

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

/// Why a sample was not answered by [`evaluate_with_prediction_sets`].
///
/// The order of the variants is the precedence used when a sample fails
/// both conditions: an empty prediction set is reported first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AbstainReason {
    /// The conformal prediction set contained no label.
    EmptyPredictionSet,
    /// `max_prob` was below the policy threshold.
    LowConfidence,
}

/// Result of the combined confidence + conformal policy.
#[derive(Debug, Clone, PartialEq)]
pub struct PolicyReport {
    /// Threshold applied to the top probability.
    pub threshold: f32,
    /// Nominal coverage used to build the prediction sets.
    pub nominal_coverage: f32,
    /// Total samples.
    pub samples: usize,
    /// Number of answered samples.
    pub answered: usize,
    /// Samples abstained because their prediction set was empty.
    pub abstained_empty_set: usize,
    /// Samples abstained only because `max_prob < threshold`.
    pub abstained_low_confidence: usize,
    /// Fraction of samples that abstained.
    pub abstention_rate: f32,
    /// Error rate among answered samples (`0` when nothing was answered).
    pub selective_risk: f32,
    /// Accuracy among answered samples.
    pub answered_accuracy: f32,
}

impl PolicyReport {
    /// Total samples that abstained, whatever the reason.
    pub fn abstained(&self) -> usize {
        self.abstained_empty_set + self.abstained_low_confidence
    }

    /// Reason a sample abstained, if it did. Empty sets take precedence.
    pub fn reason(&self, prediction_set_is_empty: bool, max_prob: f32) -> Option<AbstainReason> {
        if prediction_set_is_empty {
            Some(AbstainReason::EmptyPredictionSet)
        } else if max_prob < self.threshold {
            Some(AbstainReason::LowConfidence)
        } else {
            None
        }
    }
}

fn check_lengths(distributions: &[Distribution], labels: &[usize]) -> Result<(), MetricError> {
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

fn check_label(distribution: &Distribution, label: usize) -> Result<(), MetricError> {
    if label >= distribution.len() {
        return Err(MetricError::LabelOutOfRange {
            label,
            classes: distribution.len(),
        });
    }
    Ok(())
}

/// Evaluates the policy "answer only when `max_prob >= threshold`".
pub fn evaluate(
    distributions: &[Distribution],
    labels: &[usize],
    threshold: f32,
) -> Result<AbstainReport, MetricError> {
    check_lengths(distributions, labels)?;
    let mut answered = 0usize;
    let mut correct = 0usize;
    for (distribution, &label) in distributions.iter().zip(labels.iter()) {
        check_label(distribution, label)?;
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

/// Evaluates the combined policy: answer only when the conformal
/// prediction set is non-empty **and** `max_prob >= threshold`.
///
/// The empty set is the stronger condition: it means no label cleared the
/// conformal score threshold, so the sample is unbound regardless of its
/// top probability. When both conditions fail, the sample is counted under
/// [`AbstainReason::EmptyPredictionSet`]. This precedence is also what the
/// per-reason counts in [`PolicyReport`] use, so the two reasons always sum
/// to the total number of abstentions.
pub fn evaluate_with_prediction_sets(
    distributions: &[Distribution],
    labels: &[usize],
    threshold: f32,
    prediction_sets: &[Vec<usize>],
    nominal_coverage: f32,
) -> Result<PolicyReport, MetricError> {
    check_lengths(distributions, labels)?;
    if prediction_sets.len() != distributions.len() {
        return Err(MetricError::LengthMismatch {
            expected: distributions.len(),
            found: prediction_sets.len(),
        });
    }
    let mut answered = 0usize;
    let mut correct = 0usize;
    let mut abstained_empty_set = 0usize;
    let mut abstained_low_confidence = 0usize;
    for ((distribution, &label), set) in distributions
        .iter()
        .zip(labels.iter())
        .zip(prediction_sets.iter())
    {
        check_label(distribution, label)?;
        if set.is_empty() {
            abstained_empty_set += 1;
        } else if distribution.max_prob() < threshold {
            abstained_low_confidence += 1;
        } else {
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
    Ok(PolicyReport {
        threshold,
        nominal_coverage,
        samples: n,
        answered,
        abstained_empty_set,
        abstained_low_confidence,
        abstention_rate: (n - answered) as f32 / n as f32,
        selective_risk,
        answered_accuracy,
    })
}

#[cfg(test)]
mod tests {
    use super::{evaluate, evaluate_with_prediction_sets, AbstainReason};
    use crate::dist::Distribution;
    use crate::metrics::MetricError;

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

    #[test]
    fn empty_set_abstains_even_at_high_confidence() {
        let (dists, labels) = sample();
        // Every set is empty and every sample is confident: the old
        // max_prob-only policy would answer all four.
        let sets = vec![Vec::new(); dists.len()];
        let report = evaluate_with_prediction_sets(&dists, &labels, 0.5, &sets, 0.90).unwrap();
        assert_eq!(report.answered, 0);
        assert_eq!(report.abstained_empty_set, 4);
        assert_eq!(report.abstained_low_confidence, 0);
        assert!((report.abstention_rate - 1.0).abs() < 1e-6);
        assert!(report.selective_risk.abs() < 1e-6);
    }

    #[test]
    fn empty_set_takes_precedence_over_low_confidence() {
        let (dists, labels) = sample();
        let sets = vec![Vec::new(), vec![1], Vec::new(), vec![1]];
        let report = evaluate_with_prediction_sets(&dists, &labels, 0.95, &sets, 0.90).unwrap();
        assert_eq!(report.abstained_empty_set, 2);
        assert_eq!(report.abstained_low_confidence, 2);
        assert_eq!(report.answered, 0);
        assert_eq!(report.abstained(), 4);
        assert_eq!(
            report.reason(true, 0.99),
            Some(AbstainReason::EmptyPredictionSet)
        );
    }

    #[test]
    fn non_empty_sets_reproduce_the_confidence_policy() {
        let (dists, labels) = sample();
        let sets: Vec<Vec<usize>> = vec![vec![0], vec![1], vec![0], vec![0]];
        let combined = evaluate_with_prediction_sets(&dists, &labels, 0.6, &sets, 0.90).unwrap();
        let confidence = evaluate(&dists, &labels, 0.6).unwrap();
        assert_eq!(combined.answered, confidence.answered);
        assert!((combined.selective_risk - confidence.selective_risk).abs() < 1e-6);
        assert_eq!(combined.abstained_empty_set, 0);
        assert_eq!(combined.abstained_low_confidence, 2);
    }

    #[test]
    fn reason_counts_sum_to_abstentions() {
        let (dists, labels) = sample();
        let sets = vec![Vec::new(), vec![1], vec![0], vec![0]];
        let report = evaluate_with_prediction_sets(&dists, &labels, 0.6, &sets, 0.90).unwrap();
        assert_eq!(report.abstained(), report.samples - report.answered);
        assert!(
            (report.abstention_rate - report.abstained() as f32 / report.samples as f32).abs()
                < 1e-6
        );
    }

    #[test]
    fn prediction_set_length_must_match() {
        let (dists, labels) = sample();
        let sets = vec![vec![0], vec![1]];
        assert!(matches!(
            evaluate_with_prediction_sets(&dists, &labels, 0.6, &sets, 0.90),
            Err(MetricError::LengthMismatch {
                expected: 4,
                found: 2
            })
        ));
    }
}
