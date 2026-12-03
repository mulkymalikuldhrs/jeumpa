//! Multinomial logistic regression, implemented without dependencies.
//!
//! This is the transparent Phase 1 baseline. It is fitted on the train
//! split only; calibration happens afterwards on its own split.

use crate::dist::{DistError, Distribution};
use crate::metrics::MetricError;

/// Softmax regression over `classes` classes.
#[derive(Debug, Clone)]
pub struct SoftmaxRegression {
    n_features: usize,
    n_classes: usize,
    weights: Vec<Vec<f32>>,
    bias: Vec<f32>,
    learning_rate: f32,
    epochs: usize,
    l2: f32,
}

impl SoftmaxRegression {
    /// Creates an untrained model. Initialisation matches the usual
    /// symmetry-breaking scheme: tiny random weights, zero bias.
    pub fn new(n_features: usize, n_classes: usize, seed: u64) -> Self {
        assert!(
            n_features > 0 && n_classes > 1,
            "need features and 2+ classes"
        );
        let mut rng = jeumpa_core::Rng::new(seed);
        let bound = 0.01f32;
        let weights = (0..n_classes)
            .map(|_| {
                (0..n_features)
                    .map(|_| rng.uniform(-bound, bound))
                    .collect::<Vec<f32>>()
            })
            .collect();
        Self {
            n_features,
            n_classes,
            weights,
            bias: vec![0.0; n_classes],
            learning_rate: 0.5,
            epochs: 600,
            l2: 1e-3,
        }
    }

    /// Sets the optimiser hyperparameters.
    pub fn with_hyperparameters(mut self, learning_rate: f32, epochs: usize, l2: f32) -> Self {
        assert!(learning_rate > 0.0 && epochs > 0 && l2 >= 0.0);
        self.learning_rate = learning_rate;
        self.epochs = epochs;
        self.l2 = l2;
        self
    }

    /// Number of learnable parameters.
    pub fn params(&self) -> usize {
        self.n_classes * self.n_features + self.n_classes
    }

    /// Number of input features.
    pub fn n_features(&self) -> usize {
        self.n_features
    }

    /// Number of classes.
    pub fn n_classes(&self) -> usize {
        self.n_classes
    }

    /// Weight rows, laid out as `classes x features`.
    pub fn weights(&self) -> &[Vec<f32>] {
        &self.weights
    }

    /// Per-class bias.
    pub fn bias(&self) -> &[f32] {
        &self.bias
    }

    /// Raw logits for one sample.
    pub fn logits(&self, features: &[f32]) -> Vec<f32> {
        assert_eq!(
            features.len(),
            self.n_features,
            "feature width does not match the model"
        );
        self.weights
            .iter()
            .zip(self.bias.iter())
            .map(|(row, bias)| {
                bias + row
                    .iter()
                    .zip(features.iter())
                    .map(|(weight, value)| weight * value)
                    .sum::<f32>()
            })
            .collect()
    }

    /// Probability distribution for one sample.
    pub fn predict(&self, features: &[f32]) -> Result<Distribution, DistError> {
        Distribution::from_logits(&self.logits(features))
    }

    /// Full-batch gradient descent on mean cross-entropy with L2 penalty.
    ///
    /// One shuffle per epoch decides the order only for progress logging;
    /// the gradient itself is full batch, so the update is deterministic.
    pub fn fit(&mut self, features: &[Vec<f32>], labels: &[usize]) -> Result<(), MetricError> {
        if features.is_empty() {
            return Err(MetricError::Empty);
        }
        if features.len() != labels.len() {
            return Err(MetricError::LengthMismatch {
                expected: features.len(),
                found: labels.len(),
            });
        }
        for &label in labels {
            if label >= self.n_classes {
                return Err(MetricError::LabelOutOfRange {
                    label,
                    classes: self.n_classes,
                });
            }
        }

        let n = features.len() as f32;
        let mut grad_w = vec![vec![0.0f32; self.n_features]; self.n_classes];
        let mut grad_b = vec![0.0f32; self.n_classes];

        for _ in 0..self.epochs {
            for row in &mut grad_w {
                row.fill(0.0);
            }
            grad_b.fill(0.0);

            for (sample, &label) in features.iter().zip(labels.iter()) {
                // Recompute with the current weights, not a cached pass.
                let logits: Vec<f32> = self
                    .weights
                    .iter()
                    .zip(self.bias.iter())
                    .map(|(row, bias)| {
                        bias + row
                            .iter()
                            .zip(sample.iter())
                            .map(|(weight, value)| weight * value)
                            .sum::<f32>()
                    })
                    .collect();
                let probs = crate::dist::softmax(&logits);
                for class in 0..self.n_classes {
                    let target = if class == label { 1.0 } else { 0.0 };
                    let error = probs[class] - target;
                    grad_b[class] += error;
                    for (slot, &value) in grad_w[class].iter_mut().zip(sample.iter()) {
                        *slot += error * value;
                    }
                }
            }

            for class in 0..self.n_classes {
                self.bias[class] -= self.learning_rate * (grad_b[class] / n);
                for (index, weight) in self.weights[class].iter_mut().enumerate() {
                    let regularization = self.l2 * *weight;
                    *weight -= self.learning_rate * (grad_w[class][index] / n + regularization);
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::SoftmaxRegression;

    #[test]
    fn separates_two_simple_clusters() {
        let mut features = Vec::new();
        let mut labels = Vec::new();
        for index in 0..40 {
            let shift = f32::from(index as i16) * 0.001;
            features.push(vec![-2.0 + shift, -2.0]);
            labels.push(0usize);
            features.push(vec![2.0 + shift, 2.0]);
            labels.push(1usize);
        }
        let mut model = SoftmaxRegression::new(2, 2, 42);
        model.fit(&features, &labels).unwrap();
        for (sample, &label) in features.iter().zip(labels.iter()) {
            let dist = model.predict(sample).unwrap();
            assert_eq!(dist.argmax(), label);
        }
    }

    #[test]
    fn parameter_count_includes_bias() {
        let model = SoftmaxRegression::new(4, 3, 1);
        assert_eq!(model.params(), 4 * 3 + 3);
    }

    #[test]
    fn predictions_sum_to_one() {
        let mut features = Vec::new();
        let mut labels = Vec::new();
        for index in 0..15 {
            features.push(vec![index as f32 * 0.1, 1.0]);
            labels.push(index % 3);
        }
        let mut model = SoftmaxRegression::new(2, 3, 9);
        model.fit(&features, &labels).unwrap();
        for sample in &features {
            let dist = model.predict(sample).unwrap();
            let sum: f32 = dist.probs().iter().sum();
            assert!((sum - 1.0).abs() < 1e-5);
        }
    }
}
