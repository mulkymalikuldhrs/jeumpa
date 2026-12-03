//! Explicit five-way split protocol (docs/data.md).
//!
//! Train, validation, probability calibration, conformal calibration, and
//! final test are separate roles. A manifest is an assignment per sample
//! index; nothing is inferred implicitly.

use jeumpa_core::Rng;
use std::fmt;

/// The five roles required by the data protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SplitRole {
    /// Weight updates.
    Train,
    /// Model and hyperparameter selection.
    Validation,
    /// Temperature or calibrator fitting, after the predictor is frozen.
    ProbabilityCalibration,
    /// Conformal score/quantile fitting, after predictor and calibrator.
    ConformalCalibration,
    /// Final evaluation. Never used for fitting or tuning.
    Test,
}

impl SplitRole {
    /// All roles, in allocation order.
    pub const ALL: [SplitRole; 5] = [
        Self::Train,
        Self::Validation,
        Self::ProbabilityCalibration,
        Self::ConformalCalibration,
        Self::Test,
    ];

    /// Stable identifier for reports.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Train => "train",
            Self::Validation => "validation",
            Self::ProbabilityCalibration => "probability_calibration",
            Self::ConformalCalibration => "conformal_calibration",
            Self::Test => "test",
        }
    }
}

/// Split allocation failures.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SplitError {
    /// At least five samples are needed to give every role one sample.
    TooFewSamples { samples: usize },
    /// Ratios must be finite, positive, and sum to one.
    InvalidRatios { sum: f64 },
    /// A role would receive zero samples at this ratio.
    EmptyRole { role: SplitRole },
    /// The manifest does not cover every index exactly once.
    InconsistentManifest { samples: usize },
}

impl fmt::Display for SplitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooFewSamples { samples } => {
                write!(f, "need at least 5 samples for five roles, got {samples}")
            }
            Self::InvalidRatios { sum } => {
                write!(f, "ratios must be positive and sum to 1, sum is {sum}")
            }
            Self::EmptyRole { role } => {
                write!(f, "role {} received zero samples", role.as_str())
            }
            Self::InconsistentManifest { samples } => {
                write!(f, "manifest does not partition {samples} samples")
            }
        }
    }
}

impl std::error::Error for SplitError {}

/// Assignment of every sample index to one role.
#[derive(Debug, Clone, PartialEq)]
pub struct SplitManifest {
    assignments: Vec<SplitRole>,
}

impl SplitManifest {
    /// Deterministically assigns `samples` indices using `ratios`.
    ///
    /// Ratios are in [`SplitRole::ALL`] order. The indices are shuffled with
    /// the supplied seed before allocation, so roles are not correlated with
    /// generation order.
    pub fn from_ratios(samples: usize, ratios: [f64; 5], seed: u64) -> Result<Self, SplitError> {
        if samples < 5 {
            return Err(SplitError::TooFewSamples { samples });
        }
        let sum: f64 = ratios.iter().sum();
        if (sum - 1.0).abs() > 1e-9 || ratios.iter().any(|value| *value <= 0.0) {
            return Err(SplitError::InvalidRatios { sum });
        }

        let mut order: Vec<usize> = (0..samples).collect();
        let mut rng = Rng::new(seed);
        rng.shuffle(&mut order);

        let mut sizes = [0usize; 5];
        let mut cumulative = 0.0f64;
        let mut allocated = 0usize;
        for (index, ratio) in ratios.iter().enumerate() {
            cumulative += ratio;
            let boundary = if index == 4 {
                samples
            } else {
                ((cumulative * samples as f64).round() as usize).min(samples)
            };
            sizes[index] = boundary.saturating_sub(allocated);
            allocated = boundary;
        }
        // Repair rounding so every index is allocated exactly once.
        let assigned: usize = sizes.iter().sum();
        if assigned < samples {
            sizes[0] += samples - assigned;
        } else if assigned > samples {
            sizes[0] -= assigned - samples;
        }
        for (index, role) in SplitRole::ALL.iter().enumerate() {
            if sizes[index] == 0 {
                return Err(SplitError::EmptyRole { role: *role });
            }
        }

        let mut assignments = vec![SplitRole::Train; samples];
        let mut cursor = 0usize;
        for (index, role) in SplitRole::ALL.iter().enumerate() {
            for _ in 0..sizes[index] {
                assignments[order[cursor]] = *role;
                cursor += 1;
            }
        }
        Ok(Self { assignments })
    }

    /// Role of a sample.
    pub fn role_of(&self, index: usize) -> Option<SplitRole> {
        self.assignments.get(index).copied()
    }

    /// Indices assigned to `role`, in ascending order.
    pub fn indices(&self, role: SplitRole) -> Vec<usize> {
        self.assignments
            .iter()
            .enumerate()
            .filter_map(|(index, assigned)| (*assigned == role).then_some(index))
            .collect()
    }

    /// Counts per role in [`SplitRole::ALL`] order.
    pub fn counts(&self) -> [usize; 5] {
        let mut counts = [0usize; 5];
        for role in &self.assignments {
            for (index, candidate) in SplitRole::ALL.iter().enumerate() {
                if role == candidate {
                    counts[index] += 1;
                }
            }
        }
        counts
    }

    /// Verifies the manifest is a partition of `samples` indices.
    pub fn validate(&self, samples: usize) -> Result<(), SplitError> {
        if self.assignments.len() != samples {
            return Err(SplitError::InconsistentManifest { samples });
        }
        let total: usize = self.counts().iter().sum();
        if total != samples {
            return Err(SplitError::InconsistentManifest { samples });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{SplitError, SplitManifest, SplitRole};

    #[test]
    fn ratios_partition_every_index_exactly_once() {
        let manifest = SplitManifest::from_ratios(1200, [0.5, 0.15, 0.15, 0.1, 0.1], 42).unwrap();
        assert_eq!(manifest.counts(), [600, 180, 180, 120, 120]);
        manifest.validate(1200).unwrap();
        let mut seen = vec![0usize; 1200];
        for role in SplitRole::ALL {
            for index in manifest.indices(role) {
                seen[index] += 1;
            }
        }
        assert!(seen.iter().all(|count| *count == 1));
    }

    #[test]
    fn same_seed_same_manifest() {
        let a = SplitManifest::from_ratios(100, [0.6, 0.1, 0.1, 0.1, 0.1], 7).unwrap();
        let b = SplitManifest::from_ratios(100, [0.6, 0.1, 0.1, 0.1, 0.1], 7).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn roles_are_not_in_generation_order() {
        let manifest = SplitManifest::from_ratios(200, [0.4, 0.2, 0.2, 0.1, 0.1], 3).unwrap();
        let test_indices = manifest.indices(SplitRole::Test);
        assert!(!test_indices.windows(2).all(|pair| pair[1] == pair[0] + 1));
    }

    #[test]
    fn rejects_bad_ratios_and_tiny_inputs() {
        assert!(matches!(
            SplitManifest::from_ratios(100, [0.5, 0.2, 0.2, 0.2, 0.2], 1),
            Err(SplitError::InvalidRatios { .. })
        ));
        assert!(matches!(
            SplitManifest::from_ratios(4, [0.2, 0.2, 0.2, 0.2, 0.2], 1),
            Err(SplitError::TooFewSamples { .. })
        ));
    }

    #[test]
    fn rejects_a_role_that_rounds_to_zero() {
        assert!(matches!(
            SplitManifest::from_ratios(10, [0.96, 0.01, 0.01, 0.01, 0.01], 1),
            Err(SplitError::EmptyRole { .. })
        ));
    }
}
