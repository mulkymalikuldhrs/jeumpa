//! jeumpa-core — tensor, operasi numerik, determinisme.
//!
//! Fondasi seluruh sistem. Tidak ada I/O jaringan di sini (Piagam #7).
//! Implementasi yang ada: matriks, RNG deterministik, SHA-256, layer dense,
//! dan MLP kecil dengan backprop manual serta tes gradien.

#![forbid(unsafe_code)]

pub mod hash;
pub mod linalg;
pub mod nn;
pub mod rng;

pub use linalg::{Matrix, ShapeError};
pub use nn::{Activation, Dense, Mlp};
pub use rng::Rng;

/// Hard ceiling for all neural parameters loaded together in one
/// inference configuration (AGENTS.md §2).
pub const MAX_NEURAL_PARAMS: usize = 40_000_000;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn max_parameter_ceiling_is_forty_million() {
        assert_eq!(MAX_NEURAL_PARAMS, 40_000_000);
    }

    #[test]
    fn small_baseline_is_far_below_the_ceiling() {
        let mut rng = Rng::new(42);
        let mlp = Mlp::new(&[2, 4, 1], Activation::Tanh, &mut rng);
        assert!(mlp.params() < MAX_NEURAL_PARAMS);
    }
}
