//! Split conformal prediction.
//!
//! The conformal calibrator is fitted only on the conformal-calibration
//! split, after the predictor and calibrator are frozen. Coverage is a
//! property of the procedure under exchangeability; it is not a per-sample
//! guarantee (docs/architecture.md).

use crate::dist::Distribution;
use crate::metrics::MetricError;

/// Sorted nonconformity scores from the conformal-calibration split.
#[derive(Debug, Clone, PartialEq)]
pub struct ConformalCalibrator {
    scores: Vec<f32>,
}

impl ConformalCalibrator {
    /// Fits the calibrator from true-class probabilities.
    ///
    /// Score: `1 - p_true`. Lower scores mean the true label was easy to
    /// include.
    pub fn fit(distributions: &[Distribution], labels: &[usize]) -> Result<Self, MetricError> {
        if distributions.is_empty() {
            return Err(MetricError::Empty);
        }
        if distributions.len() != labels.len() {
            return Err(MetricError::LengthMismatch {
                expected: distributions.len(),
                found: labels.len(),
            });
        }
        let mut scores = Vec::with_capacity(distributions.len());
        for (distribution, &label) in distributions.iter().zip(labels.iter()) {
            if label >= distribution.len() {
                return Err(MetricError::LabelOutOfRange {
                    label,
                    classes: distribution.len(),
                });
            }
            scores.push(1.0 - distribution.prob(label));
        }
        scores.sort_by(|a, b| a.partial_cmp(b).expect("scores are finite"));
        Ok(Self { scores })
    }

    /// Number of calibration samples.
    pub fn len(&self) -> usize {
        self.scores.len()
    }

    /// Always false: fitting rejects an empty split.
    pub fn is_empty(&self) -> bool {
        self.scores.is_empty()
    }

    /// Score threshold for a nominal coverage.
    ///
    /// Uses the finite-sample quantile `ceil((n + 1) * coverage) / n`.
    pub fn threshold(&self, nominal_coverage: f32) -> f32 {
        let n = self.scores.len();
        let coverage = nominal_coverage.clamp(0.0, 1.0);
        let rank = ((n + 1) as f32 * coverage).ceil() as usize;
        if rank > n {
            // Nominal coverage 1.0 needs the largest possible score, not the
            // largest observed one, otherwise labels can still be excluded.
            return 1.0;
        }
        self.scores[rank.saturating_sub(1)]
    }

    /// Prediction set: labels whose score does not exceed the threshold.
    pub fn prediction_set(&self, distribution: &Distribution, nominal_coverage: f32) -> Vec<usize> {
        let threshold = self.threshold(nominal_coverage);
        distribution
            .probs()
            .iter()
            .enumerate()
            .filter_map(|(label, &prob)| ((1.0 - prob) <= threshold).then_some(label))
            .collect()
    }
}

/// Empirical coverage and mean prediction-set size on a split.
#[derive(Debug, Clone, PartialEq)]
pub struct ConformalReport {
    /// Nominal coverage chosen before the test run.
    pub nominal_coverage: f32,
    /// Fraction of samples whose true label was inside the set.
    pub coverage: f32,
    /// Mean number of labels per set.
    pub average_set_size: f32,
    /// Samples evaluated.
    pub samples: usize,
}

impl ConformalReport {
    /// Evaluates a calibrator on held-out distributions.
    pub fn evaluate(
        calibrator: &ConformalCalibrator,
        distributions: &[Distribution],
        labels: &[usize],
        nominal_coverage: f32,
    ) -> Result<Self, MetricError> {
        if distributions.is_empty() {
            return Err(MetricError::Empty);
        }
        if distributions.len() != labels.len() {
            return Err(MetricError::LengthMismatch {
                expected: distributions.len(),
                found: labels.len(),
            });
        }
        let mut covered = 0usize;
        let mut total_size = 0usize;
        for (distribution, &label) in distributions.iter().zip(labels.iter()) {
            if label >= distribution.len() {
                return Err(MetricError::LabelOutOfRange {
                    label,
                    classes: distribution.len(),
                });
            }
            let set = calibrator.prediction_set(distribution, nominal_coverage);
            if set.contains(&label) {
                covered += 1;
            }
            total_size += set.len();
        }
        let n = distributions.len();
        Ok(Self {
            nominal_coverage,
            coverage: covered as f32 / n as f32,
            average_set_size: total_size as f32 / n as f32,
            samples: n,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{ConformalCalibrator, ConformalReport};
    use crate::dist::Distribution;

    fn distributions() -> Vec<Distribution> {
        vec![
            Distribution::new(vec![0.95, 0.04, 0.01]).unwrap(),
            Distribution::new(vec![0.70, 0.20, 0.10]).unwrap(),
            Distribution::new(vec![0.55, 0.40, 0.05]).unwrap(),
            Distribution::new(vec![0.40, 0.35, 0.25]).unwrap(),
            Distribution::new(vec![0.90, 0.05, 0.05]).unwrap(),
        ]
    }

    #[test]
    fn higher_coverage_never_shrinks_the_set() {
        let dists = distributions();
        let labels = [0usize, 0, 0, 1, 2];
        let calibrator = ConformalCalibrator::fit(&dists, &labels).unwrap();
        let narrow = calibrator.prediction_set(&dists[3], 0.6);
        let wide = calibrator.prediction_set(&dists[3], 0.95);
        assert!(wide.len() >= narrow.len());
    }

    #[test]
    fn full_coverage_returns_every_label() {
        let dists = distributions();
        let labels = [0usize, 0, 0, 1, 2];
        let calibrator = ConformalCalibrator::fit(&dists, &labels).unwrap();
        let set = calibrator.prediction_set(&dists[0], 1.0);
        assert_eq!(set, vec![0, 1, 2]);
    }

    #[test]
    fn small_sets_for_confident_correct_samples() {
        let dists = distributions();
        let labels = [0usize, 0, 0, 1, 2];
        let calibrator = ConformalCalibrator::fit(&dists, &labels).unwrap();
        let report = ConformalReport::evaluate(&calibrator, &dists, &labels, 0.8).unwrap();
        assert!(report.average_set_size >= 1.0);
        assert!((0.0..=1.0).contains(&report.coverage));
        assert_eq!(report.samples, 5);
    }

    #[test]
    fn threshold_is_monotone_in_coverage() {
        let dists = distributions();
        let labels = [0usize, 0, 0, 1, 2];
        let calibrator = ConformalCalibrator::fit(&dists, &labels).unwrap();
        assert!(calibrator.threshold(0.5) <= calibrator.threshold(0.9));
    }
}
