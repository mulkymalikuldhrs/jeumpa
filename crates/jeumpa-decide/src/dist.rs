//! Probability distributions with explicit semantics.
//!
//! A `Distribution` is a finished probability distribution over mutually
//! exclusive classes: finite, non-negative, and summing to one within a
//! stated tolerance. Logits and confidence are different things and are
//! never stored here as if they were probabilities.

use std::fmt;

/// Numerical tolerance for "sums to one".
pub const SUM_TOLERANCE: f32 = 1e-5;

/// Reasons a vector cannot be treated as a probability distribution.
#[derive(Debug, Clone, PartialEq)]
pub enum DistError {
    /// No classes were supplied.
    Empty,
    /// A value was NaN or infinite.
    NonFinite { index: usize },
    /// A value was negative.
    Negative { index: usize, value: f32 },
    /// The vector does not sum to one within [`SUM_TOLERANCE`].
    NotNormalized { sum: f32 },
    /// Temperature must be finite and greater than zero.
    InvalidTemperature { value: f32 },
}

impl fmt::Display for DistError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "distribution must contain at least one class"),
            Self::NonFinite { index } => write!(f, "value at index {index} is not finite"),
            Self::Negative { index, value } => {
                write!(f, "probability at index {index} is negative ({value})")
            }
            Self::NotNormalized { sum } => {
                write!(
                    f,
                    "probabilities sum to {sum}, not 1 within {SUM_TOLERANCE}"
                )
            }
            Self::InvalidTemperature { value } => {
                write!(f, "temperature must be finite and positive, got {value}")
            }
        }
    }
}

impl std::error::Error for DistError {}

/// A validated probability distribution over mutually exclusive classes.
#[derive(Debug, Clone, PartialEq)]
pub struct Distribution {
    probs: Vec<f32>,
}

impl Distribution {
    /// Validates and stores a probability vector.
    pub fn new(probs: Vec<f32>) -> Result<Self, DistError> {
        if probs.is_empty() {
            return Err(DistError::Empty);
        }
        for (index, &value) in probs.iter().enumerate() {
            if !value.is_finite() {
                return Err(DistError::NonFinite { index });
            }
            if value < 0.0 {
                return Err(DistError::Negative { index, value });
            }
        }
        let sum: f32 = probs.iter().sum();
        if (sum - 1.0).abs() > SUM_TOLERANCE {
            return Err(DistError::NotNormalized { sum });
        }
        Ok(Self { probs })
    }

    /// Uniform distribution over `classes` classes.
    pub fn uniform(classes: usize) -> Result<Self, DistError> {
        if classes == 0 {
            return Err(DistError::Empty);
        }
        let p = 1.0 / classes as f32;
        let mut probs = vec![p; classes];
        // Repair the float residue on the first class only.
        let sum: f32 = probs.iter().sum();
        probs[0] += 1.0 - sum;
        Self::new(probs)
    }

    /// Builds a distribution from logits via a numerically stable softmax.
    pub fn from_logits(logits: &[f32]) -> Result<Self, DistError> {
        if logits.is_empty() {
            return Err(DistError::Empty);
        }
        for (index, &value) in logits.iter().enumerate() {
            if !value.is_finite() {
                return Err(DistError::NonFinite { index });
            }
        }
        Self::new(softmax(logits))
    }

    /// Builds a distribution from logits divided by `temperature`.
    pub fn from_logits_with_temperature(
        logits: &[f32],
        temperature: f32,
    ) -> Result<Self, DistError> {
        if !temperature.is_finite() || temperature <= 0.0 {
            return Err(DistError::InvalidTemperature { value: temperature });
        }
        let scaled: Vec<f32> = logits.iter().map(|value| value / temperature).collect();
        Self::from_logits(&scaled)
    }

    /// The probability vector.
    pub fn probs(&self) -> &[f32] {
        &self.probs
    }

    /// Number of classes.
    pub fn len(&self) -> usize {
        self.probs.len()
    }

    /// Always false: an empty distribution is rejected at construction.
    pub fn is_empty(&self) -> bool {
        self.probs.is_empty()
    }

    /// Largest probability.
    pub fn max_prob(&self) -> f32 {
        self.probs.iter().copied().fold(0.0, f32::max)
    }

    /// Index of the largest probability. Ties resolve to the lower index.
    pub fn argmax(&self) -> usize {
        let mut best = 0;
        for index in 1..self.probs.len() {
            if self.probs[index] > self.probs[best] {
                best = index;
            }
        }
        best
    }

    /// Probability assigned to `label`, or 0 when out of range.
    pub fn prob(&self, label: usize) -> f32 {
        self.probs.get(label).copied().unwrap_or(0.0)
    }

    /// Renormalises. Only used after a calibrator produced valid values.
    pub fn normalized(mut self) -> Result<Self, DistError> {
        let sum: f32 = self.probs.iter().sum();
        if !sum.is_finite() || sum <= 0.0 {
            return Err(DistError::NotNormalized { sum });
        }
        for value in &mut self.probs {
            *value /= sum;
        }
        Self::new(self.probs)
    }
}

/// Numerically stable softmax.
pub fn softmax(logits: &[f32]) -> Vec<f32> {
    let max = logits.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let mut exps: Vec<f32> = logits.iter().map(|value| (value - max).exp()).collect();
    let sum: f32 = exps.iter().sum();
    if sum > 0.0 && sum.is_finite() {
        for value in &mut exps {
            *value /= sum;
        }
    }
    exps
}

#[cfg(test)]
mod tests {
    use super::{softmax, DistError, Distribution};

    #[test]
    fn logits_become_a_valid_distribution() {
        let dist = Distribution::from_logits(&[1.0, 2.0, 3.0]).unwrap();
        let sum: f32 = dist.probs().iter().sum();
        assert!((sum - 1.0).abs() < 1e-6);
        assert_eq!(dist.argmax(), 2);
    }

    #[test]
    fn rejects_unormalised_vectors() {
        assert!(matches!(
            Distribution::new(vec![0.2, 0.2]),
            Err(DistError::NotNormalized { .. })
        ));
    }

    #[test]
    fn rejects_negative_and_non_finite() {
        assert!(matches!(
            Distribution::new(vec![-0.1, 1.1]),
            Err(DistError::Negative { index: 0, .. })
        ));
        assert!(matches!(
            Distribution::from_logits(&[f32::NAN, 1.0]),
            Err(DistError::NonFinite { index: 0 })
        ));
        assert!(matches!(
            Distribution::from_logits(&[f32::INFINITY, 1.0]),
            Err(DistError::NonFinite { index: 0 })
        ));
    }

    #[test]
    fn uniform_sums_to_one_for_awkward_class_counts() {
        for classes in 1..=37 {
            let dist = Distribution::uniform(classes).unwrap();
            let sum: f32 = dist.probs().iter().sum();
            assert!((sum - 1.0).abs() < 1e-6, "classes {classes} sum {sum}");
        }
    }

    #[test]
    fn temperature_softens_the_distribution() {
        let sharp = Distribution::from_logits_with_temperature(&[4.0, 0.0], 0.5).unwrap();
        let soft = Distribution::from_logits_with_temperature(&[4.0, 0.0], 4.0).unwrap();
        assert!(sharp.max_prob() > soft.max_prob());
    }

    #[test]
    fn invalid_temperature_is_rejected() {
        assert!(matches!(
            Distribution::from_logits_with_temperature(&[1.0, 2.0], 0.0),
            Err(DistError::InvalidTemperature { .. })
        ));
    }

    #[test]
    fn softmax_survives_large_logits() {
        let values = softmax(&[10_000.0, 10_001.0]);
        assert!(values.iter().all(|value| value.is_finite()));
        assert!((values.iter().sum::<f32>() - 1.0).abs() < 1e-6);
    }
}
