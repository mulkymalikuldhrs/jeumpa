//! OOD / unbound detection baselines.
//!
//! Two transparent detectors, both reduced to a score where **higher means
//! more likely unbound**:
//!
//! - `unconfidence`: `1 - max_prob`. A model that is unsure may be seeing
//!   an input it was not trained for.
//! - `standardized_feature_rms`: root-mean-square of the z-scores of one
//!   sample. Inputs far from the training distribution in feature space
//!   score high even when the model happens to be confident.
//!
//! A threshold is chosen on a held-out split at a stated false-positive
//! rate; detection is then measured on an unbound sample set. The module
//! does not decide what "OOD" means for a domain, and it does not claim
//! these detectors are sufficient. It only makes the trade-off countable.

use crate::dist::Distribution;
use crate::metrics::MetricError;

/// Threshold such that roughly `false_positive_rate` of `scores` are
/// flagged, where a sample is flagged when `score >= threshold`.
///
/// Uses the empirical quantile: with `n` scores and
/// `k = ceil(rate * n)`, the threshold is the `k`-th largest score. Ties
/// can flag more than `k` samples; the realised rate is reported by the
/// caller instead of being assumed.
pub fn threshold_for_false_positive_rate(
    scores: &[f32],
    false_positive_rate: f32,
) -> Result<f32, MetricError> {
    if scores.is_empty() {
        return Err(MetricError::Empty);
    }
    if !false_positive_rate.is_finite() || !(0.0..=1.0).contains(&false_positive_rate) {
        return Err(MetricError::InvalidRate);
    }
    if scores.iter().any(|score| !score.is_finite()) {
        return Err(MetricError::NonFiniteScore);
    }

    let mut sorted = scores.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).expect("scores are finite"));

    let n = sorted.len();
    let k = (f64::from(false_positive_rate) * n as f64).ceil() as usize;
    if k == 0 {
        // Nothing may be flagged: no observed score can reach this.
        return Ok(f32::INFINITY);
    }
    let k = k.min(n);
    Ok(sorted[n - k])
}

/// Unbound score from a predicted distribution: `1 - max_prob`.
pub fn unconfidence(distribution: &Distribution) -> f32 {
    1.0 - distribution.max_prob()
}

/// Unbound score from standardised features: RMS of the per-feature
/// z-scores. The caller must pass features standardised with train-split
/// statistics, otherwise the score is not comparable to its threshold.
pub fn standardized_feature_rms(features: &[f32]) -> f32 {
    if features.is_empty() {
        return 0.0;
    }
    let sum: f64 = features
        .iter()
        .map(|value| f64::from(*value) * f64::from(*value))
        .sum();
    (sum / features.len() as f64).sqrt() as f32
}

/// Confusion counts for one detector on one unbound set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DetectionReport {
    /// Unbound samples flagged as unbound.
    pub true_positive: usize,
    /// Unbound samples missed.
    pub false_negative: usize,
    /// In-distribution samples wrongly flagged.
    pub false_positive: usize,
    /// In-distribution samples correctly accepted.
    pub true_negative: usize,
    /// Number of in-distribution samples evaluated.
    pub in_distribution: usize,
    /// Number of unbound samples evaluated.
    pub unbound: usize,
}

impl DetectionReport {
    /// Counts flags against ground truth. `in_distribution_flags` are
    /// flags on samples that really are in-distribution; any `true` there
    /// is a false positive.
    pub fn evaluate(
        in_distribution_flags: &[bool],
        unbound_flags: &[bool],
    ) -> Result<Self, MetricError> {
        if in_distribution_flags.is_empty() || unbound_flags.is_empty() {
            return Err(MetricError::Empty);
        }
        let true_negative = in_distribution_flags
            .iter()
            .filter(|flagged| !**flagged)
            .count();
        let false_positive = in_distribution_flags.len() - true_negative;
        let true_positive = unbound_flags.iter().filter(|flagged| **flagged).count();
        let false_negative = unbound_flags.len() - true_positive;
        Ok(Self {
            true_positive,
            false_negative,
            false_positive,
            true_negative,
            in_distribution: in_distribution_flags.len(),
            unbound: unbound_flags.len(),
        })
    }

    /// `false_positive / in_distribution`, or `0` when that set is empty.
    pub fn false_positive_rate(&self) -> f32 {
        if self.in_distribution == 0 {
            0.0
        } else {
            self.false_positive as f32 / self.in_distribution as f32
        }
    }

    /// `false_negative / unbound`, or `0` when that set is empty.
    pub fn false_negative_rate(&self) -> f32 {
        if self.unbound == 0 {
            0.0
        } else {
            self.false_negative as f32 / self.unbound as f32
        }
    }

    /// `true_positive / unbound`, or `0` when that set is empty.
    pub fn detection_rate(&self) -> f32 {
        1.0 - self.false_negative_rate()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        standardized_feature_rms, threshold_for_false_positive_rate, unconfidence, DetectionReport,
    };
    use crate::dist::Distribution;

    #[test]
    fn threshold_lets_the_requested_fraction_through() {
        let scores = [0.1f32, 0.2, 0.3, 0.4];
        let threshold = threshold_for_false_positive_rate(&scores, 0.25).unwrap();
        assert!((threshold - 0.4).abs() < 1e-6);
        let flagged = scores.iter().filter(|score| **score >= threshold).count();
        assert_eq!(flagged, 1);
    }

    #[test]
    fn zero_rate_flags_nothing() {
        let scores = [0.1f32, 0.9];
        let threshold = threshold_for_false_positive_rate(&scores, 0.0).unwrap();
        assert!(threshold.is_infinite());
        assert!(scores.iter().all(|score| *score < threshold));
    }

    #[test]
    fn full_rate_flags_everything() {
        let scores = [0.1f32, 0.5, 0.9];
        let threshold = threshold_for_false_positive_rate(&scores, 1.0).unwrap();
        assert!((threshold - 0.1).abs() < 1e-6);
        assert!(scores.iter().all(|score| *score >= threshold));
    }

    #[test]
    fn bad_rates_and_scores_are_rejected() {
        assert!(threshold_for_false_positive_rate(&[], 0.05).is_err());
        assert!(threshold_for_false_positive_rate(&[0.1], -0.1).is_err());
        assert!(threshold_for_false_positive_rate(&[f32::NAN], 0.05).is_err());
    }

    #[test]
    fn counts_split_into_four_cells() {
        // 5 in-distribution samples, 1 wrongly flagged; 4 unbound, 3 caught.
        let in_flags = [true, false, false, false, false];
        let unbound_flags = [true, true, true, false];
        let report = DetectionReport::evaluate(&in_flags, &unbound_flags).unwrap();
        assert_eq!(report.false_positive, 1);
        assert_eq!(report.true_negative, 4);
        assert_eq!(report.true_positive, 3);
        assert_eq!(report.false_negative, 1);
        assert!((report.false_positive_rate() - 0.2).abs() < 1e-6);
        assert!((report.false_negative_rate() - 0.25).abs() < 1e-6);
        assert!((report.detection_rate() - 0.75).abs() < 1e-6);
    }

    #[test]
    fn scores_match_their_definitions() {
        let distribution = Distribution::new(vec![0.8, 0.2]).unwrap();
        assert!((unconfidence(&distribution) - 0.2).abs() < 1e-6);
        // z-scores [1, -1] have RMS 1.
        assert!((standardized_feature_rms(&[1.0, -1.0]) - 1.0).abs() < 1e-6);
        assert!((standardized_feature_rms(&[3.0]) - 3.0).abs() < 1e-6);
    }
}
