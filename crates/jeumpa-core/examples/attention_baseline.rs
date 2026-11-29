//! Prints the Phase 1 attention numbers as JSON. No arguments, no I/O.
//!
//! `cargo run -p jeumpa-core --example attention_baseline`

use jeumpa_core::{rope, scaled_dot_product_attention, MultiHead};

fn main() {
    let seq = 4usize;
    let d_model = 8usize;
    let heads = 2usize;
    let seed = 42u64;

    let x: Vec<f32> = (0..seq * d_model)
        .map(|i| ((i as f32 + 1.0) * 0.17).sin())
        .collect();
    let mh = MultiHead::new(d_model, heads, seed);

    let first = mh.forward(&x, seq, true);
    let second = mh.forward(&x, seq, true);
    let repeat_diff = first
        .iter()
        .zip(second.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f32, f32::max);
    let checksum: f32 = first.iter().sum();

    // A causal row must not move when a future value changes.
    let q = vec![1.0, 0.0, 0.5, 0.5];
    let k = vec![1.0, 0.0, 0.0, 1.0];
    let v_a = vec![10.0, 20.0, -3.0, 7.0];
    let mut v_b = v_a.clone();
    v_b[2] = 1000.0;
    v_b[3] = -1000.0;
    let a = scaled_dot_product_attention(&q, &k, &v_a, 2, 2, true);
    let b = scaled_dot_product_attention(&q, &k, &v_b, 2, 2, true);
    let causal_error = (a[0] - b[0]).abs().max((a[1] - b[1]).abs());

    let mut r = vec![0.3f32, -1.2, 0.7, 2.0, -0.4, 0.9];
    let before: f32 = r.iter().map(|v| v * v).sum();
    rope(&mut r, 7, 10_000.0);
    let after: f32 = r.iter().map(|v| v * v).sum();
    let rope_error = (before - after).abs();

    println!(
        "{{\"seq\":{seq},\"d_model\":{d_model},\"heads\":{heads},\"seed\":{seed},\
         \"params_multi_head\":{params},\"checksum\":{checksum:.8},\
         \"repeat_max_abs_diff\":{repeat_diff:.3e},\
         \"causal_isolation_max_abs_diff\":{causal_error:.3e},\
         \"rope_norm_drift\":{rope_error:.3e}}}",
        params = 4 * (d_model * d_model + d_model)
    );
}
