//! Minimal dense layers and a multilayer perceptron.
//!
//! This is the transparent baseline the project needs before any larger
//! model. Gradients are written out by hand; there is no autodiff and no
//! dependency. Training is offline only.

use crate::linalg::Matrix;
use crate::rng::Rng;

/// Element-wise activation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activation {
    /// `x`
    Identity,
    /// `max(0, x)`
    Relu,
    /// `tanh(x)`
    Tanh,
}

impl Activation {
    /// Applies the activation to a value.
    pub fn apply(self, x: f32) -> f32 {
        match self {
            Self::Identity => x,
            Self::Relu => x.max(0.0),
            Self::Tanh => x.tanh(),
        }
    }

    /// Derivative expressed in terms of the activation output `y`.
    pub fn derivative_from_output(self, y: f32) -> f32 {
        match self {
            Self::Identity => 1.0,
            Self::Relu => {
                if y > 0.0 {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Tanh => 1.0 - y * y,
        }
    }
}

/// Fully connected layer with a bias term.
#[derive(Debug, Clone)]
pub struct Dense {
    in_features: usize,
    out_features: usize,
    weights: Matrix,
    bias: Vec<f32>,
    grad_weights: Matrix,
    grad_bias: Vec<f32>,
    last_input: Vec<f32>,
    last_output: Vec<f32>,
}

impl Dense {
    /// Creates a layer with weights in `[-bound, bound)`.
    pub fn new(in_features: usize, out_features: usize, bound: f32, rng: &mut Rng) -> Self {
        assert!(
            in_features > 0 && out_features > 0,
            "layer sizes must be positive"
        );
        let mut weights = vec![0.0; in_features * out_features];
        for value in &mut weights {
            *value = rng.uniform(-bound, bound);
        }
        Self {
            in_features,
            out_features,
            weights: Matrix::from_row_major(out_features, in_features, weights)
                .expect("layer weights have a valid shape"),
            bias: vec![0.0; out_features],
            grad_weights: Matrix::zeros(out_features, in_features)
                .expect("gradient has a valid shape"),
            grad_bias: vec![0.0; out_features],
            last_input: vec![0.0; in_features],
            last_output: vec![0.0; out_features],
        }
    }

    /// Input width.
    pub fn in_features(&self) -> usize {
        self.in_features
    }

    /// Output width.
    pub fn out_features(&self) -> usize {
        self.out_features
    }

    /// Number of learnable parameters (`weights + bias`).
    pub fn params(&self) -> usize {
        self.in_features * self.out_features + self.out_features
    }

    /// Learned weights, `out_features` rows of `in_features` values.
    pub fn weights(&self) -> &[f32] {
        self.weights.data()
    }

    /// Bias, one value per output feature.
    pub fn bias(&self) -> &[f32] {
        &self.bias
    }

    /// Linear forward pass without activation.
    pub fn forward(&mut self, input: &[f32]) -> &[f32] {
        assert_eq!(
            input.len(),
            self.in_features,
            "input width does not match layer input"
        );
        self.last_input.copy_from_slice(input);
        for (out_index, out_value) in self.last_output.iter_mut().enumerate() {
            let row = &self.weights.data()
                [out_index * self.in_features..(out_index + 1) * self.in_features];
            let mut sum = self.bias[out_index];
            for (weight, value) in row.iter().zip(input.iter()) {
                sum += weight * value;
            }
            *out_value = sum;
        }
        &self.last_output
    }

    /// Backward pass. Returns the gradient with respect to the input.
    pub fn backward(&mut self, grad_output: &[f32]) -> Vec<f32> {
        assert_eq!(
            grad_output.len(),
            self.out_features,
            "gradient width does not match layer output"
        );
        for (out_index, &grad) in grad_output.iter().enumerate() {
            self.grad_bias[out_index] += grad;
            let weight_row = &mut self.grad_weights.data_mut()
                [out_index * self.in_features..(out_index + 1) * self.in_features];
            for (slot, &value) in weight_row.iter_mut().zip(self.last_input.iter()) {
                *slot += grad * value;
            }
        }

        let mut grad_input = vec![0.0; self.in_features];
        for (out_index, &grad) in grad_output.iter().enumerate() {
            let weight_row = &self.weights.data()
                [out_index * self.in_features..(out_index + 1) * self.in_features];
            for (slot, &weight) in grad_input.iter_mut().zip(weight_row.iter()) {
                *slot += grad * weight;
            }
        }
        grad_input
    }

    fn zero_grad(&mut self) {
        self.grad_weights.data_mut().fill(0.0);
        self.grad_bias.fill(0.0);
    }

    fn step(&mut self, learning_rate: f32) {
        for (weight, &grad) in self
            .weights
            .data_mut()
            .iter_mut()
            .zip(self.grad_weights.data().iter())
        {
            *weight -= learning_rate * grad;
        }
        for (bias, &grad) in self.bias.iter_mut().zip(self.grad_bias.iter()) {
            *bias -= learning_rate * grad;
        }
    }
}

/// Multilayer perceptron with one activation for every hidden layer.
///
/// The final layer is linear: it returns logits, not probabilities.
/// Softmax and calibration belong to `jeumpa-decide`.
#[derive(Debug, Clone)]
pub struct Mlp {
    layers: Vec<Dense>,
    activation: Activation,
    last_hidden: Vec<Vec<f32>>,
}

impl Mlp {
    /// Builds a network from layer widths, e.g. `[4, 16, 3]`.
    pub fn new(widths: &[usize], activation: Activation, rng: &mut Rng) -> Self {
        assert!(
            widths.len() >= 2,
            "a network needs at least input and output"
        );
        let mut layers = Vec::with_capacity(widths.len() - 1);
        for pair in widths.windows(2) {
            let bound = (6.0 / (pair[0] + pair[1]) as f32).sqrt();
            layers.push(Dense::new(pair[0], pair[1], bound, rng));
        }
        let hidden_layers = layers.len() - 1;
        Self {
            layers,
            activation,
            last_hidden: vec![Vec::new(); hidden_layers],
        }
    }

    /// Number of learnable parameters in the whole network.
    pub fn params(&self) -> usize {
        self.layers.iter().map(Dense::params).sum()
    }

    /// Layers in execution order: hidden layers first, logits last.
    pub fn layers(&self) -> &[Dense] {
        &self.layers
    }

    /// Activation applied after every hidden layer.
    pub fn activation(&self) -> Activation {
        self.activation
    }

    /// Forward pass returning logits.
    pub fn forward(&mut self, input: &[f32]) -> Vec<f32> {
        let mut current = input.to_vec();
        let last_index = self.layers.len() - 1;
        for (index, layer) in self.layers.iter_mut().enumerate() {
            let linear = layer.forward(&current).to_vec();
            if index == last_index {
                return linear;
            }
            let activated: Vec<f32> = linear
                .iter()
                .map(|&value| self.activation.apply(value))
                .collect();
            self.last_hidden[index].clone_from(&activated);
            current = activated;
        }
        unreachable!("the network always has an output layer")
    }

    /// Backward pass given the gradient of the loss with respect to the logits.
    pub fn backward(&mut self, grad_logits: &[f32]) {
        let mut gradient = grad_logits.to_vec();
        let last_index = self.layers.len() - 1;
        for index in (0..self.layers.len()).rev() {
            if index != last_index {
                let output = &self.last_hidden[index];
                for (slot, &value) in gradient.iter_mut().zip(output.iter()) {
                    *slot *= self.activation.derivative_from_output(value);
                }
            }
            gradient = self.layers[index].backward(&gradient);
        }
    }

    /// Clears accumulated gradients.
    pub fn zero_grad(&mut self) {
        for layer in &mut self.layers {
            layer.zero_grad();
        }
    }

    /// Applies one gradient-descent step.
    pub fn step(&mut self, learning_rate: f32) {
        for layer in &mut self.layers {
            layer.step(learning_rate);
        }
    }

    /// Convenience: zero gradients, backpropagate, and update.
    pub fn apply_gradients(&mut self, grad_logits: &[f32], learning_rate: f32) {
        self.zero_grad();
        self.backward(grad_logits);
        self.step(learning_rate);
    }
}

#[cfg(test)]
mod tests {
    use super::{Activation, Dense, Mlp};
    use crate::rng::Rng;

    #[test]
    fn dense_forward_is_a_linear_map() {
        let mut rng = Rng::new(11);
        let mut layer = Dense::new(2, 1, 0.5, &mut rng);
        layer.weights.set(0, 0, 2.0);
        layer.weights.set(0, 1, -1.0);
        layer.bias[0] = 0.5;
        let output = layer.forward(&[3.0, 4.0]).to_vec();
        assert!((output[0] - 2.5).abs() < 1e-6, "{output:?}");
    }

    #[test]
    fn dense_backward_matches_finite_difference() {
        let mut rng = Rng::new(5);
        let mut layer = Dense::new(3, 2, 0.4, &mut rng);
        let input = [0.5, -1.0, 2.0];
        let grad_output = [0.7, -0.3];

        let before = layer.forward(&input).to_vec();
        layer.backward(&grad_output);
        let analytic_w = layer.grad_weights.at(0, 1);

        let epsilon = 1e-4;
        let original = layer.weights.at(0, 1);
        layer.weights.set(0, 1, original + epsilon);
        let plus = layer.forward(&input)[0];
        layer.weights.set(0, 1, original - epsilon);
        let minus = layer.forward(&input)[0];
        layer.weights.set(0, 1, original);
        let numeric = (plus - minus) / (2.0 * epsilon);
        let _ = before;
        assert!(
            (analytic_w - numeric * grad_output[0]).abs() < 1e-3,
            "analytic {analytic_w} numeric {}",
            numeric * grad_output[0]
        );
    }

    #[test]
    fn relu_derivative_uses_output_sign() {
        assert_eq!(Activation::Relu.derivative_from_output(0.4), 1.0);
        assert_eq!(Activation::Relu.derivative_from_output(0.0), 0.0);
        assert!((Activation::Tanh.derivative_from_output(0.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn parameter_count_matches_manual_sum() {
        let mut rng = Rng::new(1);
        let mlp = Mlp::new(&[2, 4, 1], Activation::Tanh, &mut rng);
        // (2*4 + 4) + (4*1 + 1) = 17
        assert_eq!(mlp.params(), 17);
    }

    #[test]
    fn forward_keeps_shapes() {
        let mut rng = Rng::new(9);
        let mut mlp = Mlp::new(&[4, 8, 3], Activation::Tanh, &mut rng);
        let logits = mlp.forward(&[0.1, 0.2, 0.3, 0.4]);
        assert_eq!(logits.len(), 3);
        assert!(logits.iter().all(|value| value.is_finite()));
    }
}
