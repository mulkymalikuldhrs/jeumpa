//! jeumpa-core — tensor, operasi, kuantisasi, determinisme.
//!
//! Fondasi seluruh sistem. Tidak ada I/O jaringan di sini (Piagam #6).

pub mod attention;

pub use attention::{rope, scaled_dot_product_attention, MultiHead};

use std::f32;

/// Tensor sederhana: data flat + bentuk.
#[derive(Clone, Debug)]
pub struct Tensor {
    pub data: Vec<f32>,
    pub shape: Vec<usize>,
}

impl Tensor {
    pub fn new(data: Vec<f32>, shape: Vec<usize>) -> Self {
        let n: usize = shape.iter().product();
        assert_eq!(data.len(), n, "data len {} != shape prod {}", data.len(), n);
        Self { data, shape }
    }

    pub fn zeros(shape: Vec<usize>) -> Self {
        let n: usize = shape.iter().product();
        Self {
            data: vec![0.0; n],
            shape,
        }
    }

    pub fn numel(&self) -> usize {
        self.data.len()
    }

    /// Pengisi deterministik (LCG) untuk reproduktibilitas.
    pub fn rand(shape: Vec<usize>, seed: u64) -> Self {
        let n: usize = shape.iter().product();
        let mut data = Vec::with_capacity(n);
        let mut s = seed.wrapping_add(1);
        for _ in 0..n {
            s = s
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let v = ((s >> 32) as u32) as f32 / u32::MAX as f32;
            data.push(v * 2.0 - 1.0);
        }
        Self { data, shape }
    }
}

/// matmul 2D: (m x k) @ (k x n) -> (m x n)
pub fn matmul(a: &Tensor, b: &Tensor) -> Tensor {
    assert_eq!(a.shape.len(), 2);
    assert_eq!(b.shape.len(), 2);
    let (m, k) = (a.shape[0], a.shape[1]);
    let (k2, n) = (b.shape[0], b.shape[1]);
    assert_eq!(k, k2);
    let mut out = vec![0.0f32; m * n];
    for i in 0..m {
        for j in 0..n {
            let mut acc = 0.0f32;
            for t in 0..k {
                acc += a.data[i * k + t] * b.data[t * n + j];
            }
            out[i * n + j] = acc;
        }
    }
    Tensor::new(out, vec![m, n])
}

pub fn add_bias(x: &mut [f32], bias: &[f32]) {
    let n = bias.len();
    let rows = x.len() / n;
    for r in 0..rows {
        for c in 0..n {
            x[r * n + c] += bias[c];
        }
    }
}

pub fn relu(x: &mut [f32]) {
    for v in x.iter_mut() {
        if *v < 0.0 {
            *v = 0.0;
        }
    }
}

pub fn softmax(x: &mut [f32]) {
    // softmax per baris; x flat row-major, n = lebar baris ditentukan dari panjang / 1 jika vektor
    // Untuk vektor 1D, perlakukan sebagai satu baris.
    let n = x.len();
    if n == 0 {
        return;
    }
    let mut maxv = x[0];
    for &v in &x[1..] {
        if v > maxv {
            maxv = v;
        }
    }
    let mut sum = 0.0f32;
    for v in x.iter_mut() {
        *v = (*v - maxv).exp();
        sum += *v;
    }
    for v in x.iter_mut() {
        *v /= sum;
    }
}

pub fn layernorm(x: &mut [f32], eps: f32) {
    let n = x.len();
    if n == 0 {
        return;
    }
    let mean: f32 = x.iter().sum::<f32>() / n as f32;
    let var: f32 = x.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / n as f32;
    let inv = 1.0 / (var + eps).sqrt();
    for v in x.iter_mut() {
        *v = (*v - mean) * inv;
    }
}

/// Linear layer: y = W x + b
#[derive(Clone, Debug)]
pub struct Linear {
    pub w: Vec<f32>, // [out, in]
    pub b: Vec<f32>, // [out]
    pub in_features: usize,
    pub out_features: usize,
}

impl Linear {
    pub fn new(in_features: usize, out_features: usize, seed: u64) -> Self {
        let w = Tensor::rand(vec![out_features, in_features], seed).data;
        let b = vec![0.0; out_features];
        Self {
            w,
            b,
            in_features,
            out_features,
        }
    }

    pub fn forward(&self, x: &[f32]) -> Vec<f32> {
        let mut out = vec![0.0f32; self.out_features];
        for o in 0..self.out_features {
            let mut acc = self.b[o];
            for i in 0..self.in_features {
                acc += self.w[o * self.in_features + i] * x[i];
            }
            out[o] = acc;
        }
        out
    }

    /// SGD update in-place. grads_w: [out,in], grads_b: [out]
    pub fn update(&mut self, grads_w: &[f32], grads_b: &[f32], lr: f32) {
        for i in 0..self.w.len() {
            self.w[i] -= lr * grads_w[i];
        }
        for i in 0..self.b.len() {
            self.b[i] -= lr * grads_b[i];
        }
    }
}

/// MLP sederhana dengan satu hidden layer.
#[derive(Clone, Debug)]
pub struct Mlp {
    pub l1: Linear,
    pub l2: Linear,
}

impl Mlp {
    pub fn new(in_features: usize, hidden: usize, out_features: usize, seed: u64) -> Self {
        Self {
            l1: Linear::new(in_features, hidden, seed),
            l2: Linear::new(hidden, out_features, seed.wrapping_add(7)),
        }
    }

    pub fn forward(&self, x: &[f32]) -> Vec<f32> {
        let mut h = self.l1.forward(x);
        relu(&mut h);
        self.l2.forward(&h)
    }
}

/// MSE rata-rata.
pub fn mse(pred: &[f32], target: &[f32]) -> f32 {
    assert_eq!(pred.len(), target.len());
    let n = pred.len() as f32;
    pred.iter()
        .zip(target.iter())
        .map(|(a, b)| (a - b).powi(2))
        .sum::<f32>()
        / n
}

/// Latih MLP untuk XOR, kembalikan riwayat loss.
pub fn train_xor(epochs: usize, lr: f32, seed: u64) -> (Mlp, Vec<f32>) {
    let mut model = Mlp::new(2, 4, 1, seed);
    let data: [([f32; 2], f32); 4] = [
        ([0.0, 0.0], 0.0),
        ([0.0, 1.0], 1.0),
        ([1.0, 0.0], 1.0),
        ([1.0, 1.0], 0.0),
    ];
    let mut losses = Vec::with_capacity(epochs);
    for _ in 0..epochs {
        // akumulasi gradien batch atas 4 contoh
        let mut gw1 = vec![0.0f32; model.l1.w.len()];
        let mut gb1 = vec![0.0f32; model.l1.b.len()];
        let mut gw2 = vec![0.0f32; model.l2.w.len()];
        let mut gb2 = vec![0.0f32; model.l2.b.len()];
        let mut total = 0.0f32;
        for (x, y) in data.iter() {
            // forward
            let z1 = model.l1.forward(x);
            let mut h = z1.clone();
            relu(&mut h);
            let out = model.l2.forward(&h);
            let p = out[0];
            let l = (p - y).powi(2);
            total += l;
            // backprop
            let dout = 2.0 * (p - y);
            // grad l2
            for o in 0..model.l2.out_features {
                gb2[o] += dout;
                for i in 0..model.l2.in_features {
                    gw2[o * model.l2.in_features + i] += dout * h[i];
                }
            }
            // grad hidden
            let mut dh = vec![0.0f32; model.l1.out_features];
            for i in 0..model.l1.out_features {
                let mut acc = 0.0f32;
                for o in 0..model.l2.out_features {
                    acc += model.l2.w[o * model.l2.in_features + i] * dout;
                }
                dh[i] = if z1[i] > 0.0 { acc } else { 0.0 };
            }
            for i in 0..model.l1.out_features {
                gb1[i] += dh[i];
                for j in 0..model.l1.in_features {
                    gw1[i * model.l1.in_features + j] += dh[i] * x[j];
                }
            }
        }
        let n = data.len() as f32;
        for v in gw1.iter_mut() {
            *v /= n;
        }
        for v in gb1.iter_mut() {
            *v /= n;
        }
        for v in gw2.iter_mut() {
            *v /= n;
        }
        for v in gb2.iter_mut() {
            *v /= n;
        }
        model.l1.update(&gw1, &gb1, lr);
        model.l2.update(&gw2, &gb2, lr);
        losses.push(total / 4.0);
    }
    (model, losses)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matmul_basic() {
        let a = Tensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]);
        let b = Tensor::new(vec![5.0, 6.0, 7.0, 8.0], vec![2, 2]);
        let c = matmul(&a, &b);
        assert_eq!(c.data, vec![19.0, 22.0, 43.0, 50.0]);
    }

    #[test]
    fn softmax_sums_one() {
        let mut v = vec![1.0, 2.0, 3.0];
        softmax(&mut v);
        let s: f32 = v.iter().sum();
        assert!((s - 1.0).abs() < 1e-6);
    }

    #[test]
    fn layernorm_zero_mean() {
        let mut v = vec![1.0, 2.0, 3.0, 4.0];
        layernorm(&mut v, 1e-5);
        let mean: f32 = v.iter().sum::<f32>() / v.len() as f32;
        assert!(mean.abs() < 1e-6);
    }

    #[test]
    fn relu_clips() {
        let mut v = vec![-1.0, 0.0, 2.0];
        relu(&mut v);
        assert_eq!(v, vec![0.0, 0.0, 2.0]);
    }

    #[test]
    fn xor_converges() {
        let (model, losses) = train_xor(2000, 0.5, 42);
        let last = *losses.last().unwrap();
        // semua 4 input harus dekat target
        for (x, y) in [
            ([0.0f32, 0.0], 0.0f32),
            ([0.0, 1.0], 1.0),
            ([1.0, 0.0], 1.0),
            ([1.0, 1.0], 0.0),
        ] {
            let p = model.forward(&x)[0];
            assert!(
                (p - y).abs() < 0.3,
                "xor {} {} -> {} (target {})",
                x[0],
                x[1],
                p,
                y
            );
        }
        assert!(last < 0.1, "final loss {} not < 0.1", last);
    }
}
