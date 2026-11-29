//! Attention primitives: scaled dot-product, causal mask, multi-head, RoPE.
//!
//! Phase 1 of the roadmap. Everything here is plain `f32` and deterministic:
//! same input, same bytes out. No allocation inside the inner loops beyond the
//! score row.

use crate::softmax;
use crate::Linear;

fn check_matrix(name: &str, data: &[f32], seq: usize, dim: usize) {
    assert_eq!(
        data.len(),
        seq * dim,
        "{name}: len {} != {seq}x{dim}",
        data.len()
    );
    assert!(seq > 0 && dim > 0, "{name}: empty matrix");
}

/// One attention head, `seq x dim` row-major matrices.
///
/// `scores[i][j] = q_i · k_j / sqrt(dim)`, softmax over `j`, then
/// `out_i = sum_j p_ij v_j`. With `causal`, positions `j > i` are masked
/// to `-inf` before the softmax, so a token never reads the future.
pub fn scaled_dot_product_attention(
    q: &[f32],
    k: &[f32],
    v: &[f32],
    seq: usize,
    dim: usize,
    causal: bool,
) -> Vec<f32> {
    check_matrix("q", q, seq, dim);
    check_matrix("k", k, seq, dim);
    check_matrix("v", v, seq, dim);
    let scale = 1.0 / (dim as f32).sqrt();
    let mut out = vec![0.0f32; seq * dim];
    let mut scores = vec![0.0f32; seq];
    for i in 0..seq {
        for (j, score) in scores.iter_mut().enumerate() {
            if causal && j > i {
                *score = f32::NEG_INFINITY;
                continue;
            }
            let mut acc = 0.0f32;
            for d in 0..dim {
                acc += q[i * dim + d] * k[j * dim + d];
            }
            *score = acc * scale;
        }
        softmax(&mut scores);
        for d in 0..dim {
            let mut acc = 0.0f32;
            for (j, p) in scores.iter().enumerate() {
                acc += p * v[j * dim + d];
            }
            out[i * dim + d] = acc;
        }
    }
    out
}

/// Rotary position embedding applied in place to one vector of even length.
///
/// Pair `(2i, 2i+1)` rotates by `pos * theta^(-2i/d)`. Rotation preserves the
/// vector norm, which is the property the test checks.
pub fn rope(x: &mut [f32], pos: usize, theta: f32) {
    let d = x.len();
    assert!(d.is_multiple_of(2), "rope needs an even dimension, got {d}");
    let half = d / 2;
    for i in 0..half {
        let inv_freq = theta.powf(-2.0 * i as f32 / d as f32);
        let angle = pos as f32 * inv_freq;
        let (sin, cos) = angle.sin_cos();
        let a = x[2 * i];
        let b = x[2 * i + 1];
        x[2 * i] = a * cos - b * sin;
        x[2 * i + 1] = a * sin + b * cos;
    }
}

/// Multi-head self-attention with learned Q/K/V/O projections.
#[derive(Clone, Debug)]
pub struct MultiHead {
    pub wq: Linear,
    pub wk: Linear,
    pub wv: Linear,
    pub wo: Linear,
    pub heads: usize,
    pub d_model: usize,
}

impl MultiHead {
    pub fn new(d_model: usize, heads: usize, seed: u64) -> Self {
        assert!(heads > 0, "need at least one head");
        assert_eq!(
            d_model % heads,
            0,
            "d_model {d_model} not divisible by heads {heads}"
        );
        Self {
            wq: Linear::new(d_model, d_model, seed),
            wk: Linear::new(d_model, d_model, seed.wrapping_add(1)),
            wv: Linear::new(d_model, d_model, seed.wrapping_add(2)),
            wo: Linear::new(d_model, d_model, seed.wrapping_add(3)),
            heads,
            d_model,
        }
    }

    pub fn head_dim(&self) -> usize {
        self.d_model / self.heads
    }

    /// `x` is `seq x d_model`, row-major. Returns the same shape.
    pub fn forward(&self, x: &[f32], seq: usize, causal: bool) -> Vec<f32> {
        check_matrix("x", x, seq, self.d_model);
        let hd = self.head_dim();
        let q: Vec<Vec<f32>> = (0..seq)
            .map(|t| {
                self.wq
                    .forward(&x[t * self.d_model..(t + 1) * self.d_model])
            })
            .collect();
        let k: Vec<Vec<f32>> = (0..seq)
            .map(|t| {
                self.wk
                    .forward(&x[t * self.d_model..(t + 1) * self.d_model])
            })
            .collect();
        let v: Vec<Vec<f32>> = (0..seq)
            .map(|t| {
                self.wv
                    .forward(&x[t * self.d_model..(t + 1) * self.d_model])
            })
            .collect();

        let mut joined = vec![0.0f32; seq * self.d_model];
        for h in 0..self.heads {
            let base = h * hd;
            let mut qh = vec![0.0f32; seq * hd];
            let mut kh = vec![0.0f32; seq * hd];
            let mut vh = vec![0.0f32; seq * hd];
            for t in 0..seq {
                qh[t * hd..(t + 1) * hd].copy_from_slice(&q[t][base..base + hd]);
                kh[t * hd..(t + 1) * hd].copy_from_slice(&k[t][base..base + hd]);
                vh[t * hd..(t + 1) * hd].copy_from_slice(&v[t][base..base + hd]);
            }
            let oh = scaled_dot_product_attention(&qh, &kh, &vh, seq, hd, causal);
            for t in 0..seq {
                joined[t * self.d_model + base..t * self.d_model + base + hd]
                    .copy_from_slice(&oh[t * hd..(t + 1) * hd]);
            }
        }

        let mut out = Vec::with_capacity(seq * self.d_model);
        for t in 0..seq {
            out.extend(
                self.wo
                    .forward(&joined[t * self.d_model..(t + 1) * self.d_model]),
            );
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn causal_first_row_reads_only_itself() {
        // Row 0 may only attend to position 0, so its output must be v_0.
        let q = vec![1.0, 0.0, 0.5, 0.5];
        let k = vec![1.0, 0.0, 0.0, 1.0];
        let v = vec![10.0, 20.0, -3.0, 7.0];
        let out = scaled_dot_product_attention(&q, &k, &v, 2, 2, true);
        assert!((out[0] - 10.0).abs() < 1e-6);
        assert!((out[1] - 20.0).abs() < 1e-6);
    }

    #[test]
    fn causal_mask_ignores_a_changed_future() {
        let q = vec![1.0, 0.0, 0.5, 0.5];
        let k = vec![1.0, 0.0, 0.0, 1.0];
        let v_a = vec![10.0, 20.0, -3.0, 7.0];
        let mut v_b = v_a.clone();
        v_b[2] = 1000.0;
        v_b[3] = -1000.0;
        let a = scaled_dot_product_attention(&q, &k, &v_a, 2, 2, true);
        let b = scaled_dot_product_attention(&q, &k, &v_b, 2, 2, true);
        assert!((a[0] - b[0]).abs() < 1e-6, "past changed by future edit");
        assert!((a[1] - b[1]).abs() < 1e-6);
    }

    #[test]
    fn uniform_attention_averages_values() {
        // All scores equal -> softmax uniform -> mean over j.
        let q = vec![0.0, 0.0, 0.0, 0.0];
        let k = vec![0.0, 0.0, 0.0, 0.0];
        let v = vec![1.0, 2.0, 3.0, 5.0];
        let out = scaled_dot_product_attention(&q, &k, &v, 2, 2, false);
        assert!((out[0] - 2.0).abs() < 1e-6);
        assert!((out[1] - 3.5).abs() < 1e-6);
        assert!((out[2] - 2.0).abs() < 1e-6);
        assert!((out[3] - 3.5).abs() < 1e-6);
    }

    #[test]
    fn rope_preserves_norm() {
        let mut x = vec![0.3, -1.2, 0.7, 2.0, -0.4, 0.9];
        let before: f32 = x.iter().map(|v| v * v).sum();
        rope(&mut x, 7, 10_000.0);
        let after: f32 = x.iter().map(|v| v * v).sum();
        assert!((before - after).abs() < 1e-5, "{before} vs {after}");
    }

    #[test]
    fn rope_at_position_zero_is_identity() {
        let x = vec![0.3, -1.2, 0.7, 2.0];
        let mut y = x.clone();
        rope(&mut y, 0, 10_000.0);
        for (a, b) in x.iter().zip(y.iter()) {
            assert!((a - b).abs() < 1e-7);
        }
    }

    #[test]
    fn multi_head_is_deterministic_and_shaped() {
        let mh = MultiHead::new(8, 2, 42);
        let x: Vec<f32> = (0..4 * 8).map(|i| (i as f32 * 0.1).sin()).collect();
        let a = mh.forward(&x, 4, true);
        let b = mh.forward(&x, 4, true);
        assert_eq!(a.len(), 4 * 8);
        assert_eq!(a, b);
        assert!(a.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn multi_head_rejects_bad_divisibility() {
        let r = std::panic::catch_unwind(|| MultiHead::new(6, 4, 1));
        assert!(r.is_err());
    }
}
