//! jeumpa-ncm — tokenizer dan generator Next-Concept (inference).
//!
//! Coarse-to-fine: kelopak membuka berlapis (Piagam #2). Tahap A ADR-0006
//! mengisi tokenizer residual-VQ deterministik di sini.
//!
//! # Residual VQ
//!
//! Setiap level punya codebook sendiri. Encoding mengambil vektor terdekat
//! pada level itu, mengurangi residunya, lalu mengulang ke level berikutnya;
//! decoding menjumlahkan vektor yang dipilih. Semua kode adalah indeks
//! `u32`, bukan vektor, sehingga hasilnya ringkas dan bisa dibandingkan
//! byte demi byte.
//!
//! Determinisme bukan klaim tambahan melainkan sifat konstruksinya:
//!
//! - tidak ada RNG dan tidak ada waktu di jalur encode/decode;
//! - pencarian tetangga berjalan dalam urutan indeks naik, dan jarak yang
//!   sama dimenangkan indeks terkecil (bukan "salah satu yang terdekat");
//! - penjumlahan residu mengikuti urutan level yang tetap.
//!
//! Input non-finite ditolak sebelum menyentuh codebook, karena NaN akan
//! membuat semua perbandingan jarak bernilai false dan diam-diam memilih
//! kode nol. Jarak kuadrat yang meluap menjadi tak hingga juga ditolak,
//! bukan diterima sebagai "semua entri sama jauh": dulu build debug panik
//! pada `debug_assert` sementara build release mengembalikan kode 0, dua
//! perilaku berbeda untuk input yang sama.
//!
//! # Menyimpan tokenizer
//!
//! `ResidualVq::to_text` dan `ResidualVq::from_text` (modul [`codec`])
//! menyimpan codebook sebagai bit `f32` heksadesimal, bukan angka desimal,
//! sehingga tokenizer yang dimuat di mesin lain menghasilkan kode yang sama
//! persis. Berkas yang berubah satu bit ditolak lewat checksum, bukan dibaca
//! sebagai codebook lain.
//!
//! # Contoh
//!
//! ```
//! use jeumpa_ncm::ResidualVq;
//!
//! let tokenizer = ResidualVq::new(
//!     2,
//!     vec![
//!         vec![vec![0.0, 0.0], vec![1.0, 0.0]],
//!         vec![vec![0.0, 0.5], vec![0.5, 0.0]],
//!     ],
//! )
//! .expect("valid codebooks");
//!
//! let codes = tokenizer.encode(&[1.2, 0.3]).expect("finite input");
//! assert_eq!(codes, vec![1, 0]);
//! assert_eq!(tokenizer.decode(&codes).expect("known codes"), vec![1.0, 0.5]);
//! ```

use std::fmt;

pub mod codec;
pub mod predictor;

pub use codec::CodecError;
pub use predictor::{train_codebooks, LinearHead, MlpHead, NcmConfig, NcmError, NcmPredictor};

/// Kesalahan kontrak tokenizer. Semua varian menyebut nilai yang salah,
/// bukan menggantinya dengan default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VqError {
    /// `dim` nol tidak mendefinisikan ruang vektor.
    ZeroDimension,
    /// Tidak ada satu pun level codebook.
    NoLevels,
    /// Satu level tidak punya vektor.
    EmptyLevel { level: usize },
    /// Panjang vektor pada satu level tidak sama dengan `dim`.
    VectorLength {
        level: usize,
        entry: usize,
        expected: usize,
        got: usize,
    },
    /// `input` panjangnya tidak sama dengan `dim`.
    InputLength { expected: usize, got: usize },
    /// `input` memuat NaN atau tak hingga pada indeks ini.
    NonFiniteInput { index: usize },
    /// Codebook memuat NaN atau tak hingga pada level/entri/indeks ini.
    NonFiniteCodebook {
        level: usize,
        entry: usize,
        index: usize,
    },
    /// Jarak kuadrat ke entri ini meluap menjadi tak hingga pada `f32`.
    DistanceOverflow { level: usize, entry: usize },
    /// Penjumlahan vektor terpilih meluap menjadi tak hingga pada level ini.
    ReconstructionOverflow { level: usize, index: usize },
    /// Jumlah kode tidak sama dengan jumlah level.
    CodeCount { expected: usize, got: usize },
    /// Kode menunjuk di luar codebook level itu.
    UnknownCode {
        level: usize,
        code: u32,
        entries: usize,
    },
}

impl fmt::Display for VqError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroDimension => write!(formatter, "dim must be at least 1"),
            Self::NoLevels => write!(formatter, "at least one codebook level is required"),
            Self::EmptyLevel { level } => {
                write!(formatter, "codebook level {level} has no vectors")
            }
            Self::VectorLength {
                level,
                entry,
                expected,
                got,
            } => write!(
                formatter,
                "level {level} entry {entry} has length {got}, expected {expected}"
            ),
            Self::InputLength { expected, got } => {
                write!(formatter, "input has length {got}, expected {expected}")
            }
            Self::NonFiniteInput { index } => {
                write!(formatter, "input value at index {index} is not finite")
            }
            Self::NonFiniteCodebook {
                level,
                entry,
                index,
            } => write!(
                formatter,
                "codebook level {level} entry {entry} value at index {index} is not finite"
            ),
            Self::DistanceOverflow { level, entry } => write!(
                formatter,
                "level {level} entry {entry}: squared distance is not finite (f32 overflow)"
            ),
            Self::ReconstructionOverflow { level, index } => write!(
                formatter,
                "level {level} value at index {index}: reconstruction is not finite (f32 overflow)"
            ),
            Self::CodeCount { expected, got } => {
                write!(formatter, "expected {expected} codes, got {got}")
            }
            Self::UnknownCode {
                level,
                code,
                entries,
            } => write!(
                formatter,
                "level {level} code {code} is outside 0..{entries}"
            ),
        }
    }
}

impl std::error::Error for VqError {}

/// Tokenizer residual-VQ deterministik dengan satu codebook per level.
#[derive(Debug, Clone, PartialEq)]
pub struct ResidualVq {
    dim: usize,
    codebooks: Vec<Vec<Vec<f32>>>,
}

impl ResidualVq {
    /// Membangun tokenizer dari `codebooks[level][entry][dimension]`.
    ///
    /// Menolak dimensi nol, level kosong, entri kosong, panjang vektor yang
    /// tidak cocok, dan bobot non-finite.
    pub fn new(dim: usize, codebooks: Vec<Vec<Vec<f32>>>) -> Result<Self, VqError> {
        if dim == 0 {
            return Err(VqError::ZeroDimension);
        }
        if codebooks.is_empty() {
            return Err(VqError::NoLevels);
        }
        for (level, entries) in codebooks.iter().enumerate() {
            if entries.is_empty() {
                return Err(VqError::EmptyLevel { level });
            }
            for (entry, vector) in entries.iter().enumerate() {
                if vector.len() != dim {
                    return Err(VqError::VectorLength {
                        level,
                        entry,
                        expected: dim,
                        got: vector.len(),
                    });
                }
                if let Some(index) = vector.iter().position(|value| !value.is_finite()) {
                    return Err(VqError::NonFiniteCodebook {
                        level,
                        entry,
                        index,
                    });
                }
            }
        }
        Ok(Self { dim, codebooks })
    }

    /// Dimensi satu vektor.
    pub fn dim(&self) -> usize {
        self.dim
    }

    /// Jumlah level coarse-to-fine.
    pub fn levels(&self) -> usize {
        self.codebooks.len()
    }

    /// Jumlah entri pada satu level, atau `None` bila level tidak ada.
    pub fn entries(&self, level: usize) -> Option<usize> {
        self.codebooks.get(level).map(Vec::len)
    }

    /// Vektor codebook pada `level`/`entry`, atau `None` bila di luar jangkauan.
    pub fn codebook_entry(&self, level: usize, entry: usize) -> Option<&[f32]> {
        self.codebooks
            .get(level)
            .and_then(|entries| entries.get(entry))
            .map(Vec::as_slice)
    }

    /// Mengubah vektor menjadi satu kode per level.
    ///
    /// Level pertama mengodekan input, level berikutnya mengodekan residu
    /// dari level sebelumnya.
    pub fn encode(&self, input: &[f32]) -> Result<Vec<u32>, VqError> {
        self.check_input(input)?;
        let mut residual = input.to_vec();
        let mut codes = Vec::with_capacity(self.codebooks.len());
        for (level, entries) in self.codebooks.iter().enumerate() {
            let code = nearest(entries, &residual, level)?;
            let chosen = &entries[code];
            for (value, center) in residual.iter_mut().zip(chosen) {
                *value -= center;
            }
            codes.push(u32::try_from(code).expect("codebook index fits u32"));
        }
        Ok(codes)
    }

    /// Mengembalikan kembali vektor dari kode, yaitu jumlah vektor terpilih.
    pub fn decode(&self, codes: &[u32]) -> Result<Vec<f32>, VqError> {
        if codes.len() != self.codebooks.len() {
            return Err(VqError::CodeCount {
                expected: self.codebooks.len(),
                got: codes.len(),
            });
        }
        let mut output = vec![0.0; self.dim];
        for (level, (&code, entries)) in codes.iter().zip(&self.codebooks).enumerate() {
            let index = code as usize;
            if index >= entries.len() {
                return Err(VqError::UnknownCode {
                    level,
                    code,
                    entries: entries.len(),
                });
            }
            for (value, center) in output.iter_mut().zip(&entries[index]) {
                *value += center;
            }
            // Penjumlahan nilai finite bisa meluap menjadi tak hingga; itu
            // bukan rekonstruksi yang boleh dikembalikan sebagai hasil sah.
            if let Some(at) = output.iter().position(|value| !value.is_finite()) {
                return Err(VqError::ReconstructionOverflow { level, index: at });
            }
        }
        Ok(output)
    }

    /// Kode dan rekonstruksinya dalam satu lintasan.
    pub fn quantize(&self, input: &[f32]) -> Result<(Vec<u32>, Vec<f32>), VqError> {
        let codes = self.encode(input)?;
        let reconstruction = self.decode(&codes)?;
        Ok((codes, reconstruction))
    }

    fn check_input(&self, input: &[f32]) -> Result<(), VqError> {
        if input.len() != self.dim {
            return Err(VqError::InputLength {
                expected: self.dim,
                got: input.len(),
            });
        }
        if let Some(index) = input.iter().position(|value| !value.is_finite()) {
            return Err(VqError::NonFiniteInput { index });
        }
        Ok(())
    }
}

/// Vektor terdekat menurut jarak Euclidean kuadrat.
///
/// Urutan indeks naik dengan pembandingan `<` yang ketat membuat jarak
/// kembar selalu dimenangkan indeks terkecil; itu yang membuat kode stabil
/// dan bukan bergantung pada urutan iterasi yang kebetulan dipakai.
///
/// Jarak yang meluap menjadi tak hingga adalah kesalahan, bukan alasan
/// memilih indeks 0: tanpa pemeriksaan ini perilakunya bergantung pada
/// profil build (`debug_assert` panik di debug, kode 0 di release).
fn nearest(entries: &[Vec<f32>], point: &[f32], level: usize) -> Result<usize, VqError> {
    let mut best = 0;
    let mut best_distance = f32::INFINITY;
    for (index, center) in entries.iter().enumerate() {
        let distance: f32 = center
            .iter()
            .zip(point)
            .map(|(a, b)| {
                let difference = a - b;
                difference * difference
            })
            .sum();
        if !distance.is_finite() {
            return Err(VqError::DistanceOverflow {
                level,
                entry: index,
            });
        }
        if distance < best_distance {
            best = index;
            best_distance = distance;
        }
    }
    Ok(best)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> ResidualVq {
        ResidualVq::new(
            2,
            vec![
                vec![vec![0.0, 0.0], vec![1.0, 0.0]],
                vec![vec![0.0, 0.5], vec![0.5, 0.0]],
            ],
        )
        .expect("fixture codebooks are valid")
    }

    #[test]
    fn round_trip_is_exact_for_a_sum_of_code_vectors() {
        let tokenizer = fixture();
        // [1.0, 0.5] adalah level 0 entri 1 ditambah level 1 entri 0, jadi
        // rekonstruksinya harus persis sama tanpa sisa. [1.0, 0.0] tidak
        // dipakai: level 1 hanya bisa menambah [0.0, 0.5] atau [0.5, 0.0].
        let (codes, reconstruction) = tokenizer.quantize(&[1.0, 0.5]).expect("finite input");
        assert_eq!(codes, vec![1, 0]);
        assert_eq!(reconstruction, vec![1.0, 0.5]);
    }

    #[test]
    fn extra_level_reduces_error_on_this_fixture() {
        let one_level =
            ResidualVq::new(2, vec![vec![vec![0.0, 0.0], vec![1.0, 0.0]]]).expect("valid");
        let two_levels = fixture();
        let input = [1.2, 0.3];

        let (_, coarse) = one_level.quantize(&input).expect("finite");
        let (_, fine) = two_levels.quantize(&input).expect("finite");

        let error = |reconstruction: &[f32]| {
            reconstruction
                .iter()
                .zip(input)
                .map(|(a, b)| (a - b) * (a - b))
                .sum::<f32>()
        };
        assert!(error(&fine) <= error(&coarse));
    }

    #[test]
    fn extra_level_can_increase_error_without_a_centre_near_zero() {
        // Residual-VQ serakah tidak menjamin error monoton turun: level baru
        // hanya memilih pusat terdekat, dan bila tidak ada pusat dekat nol,
        // level itu bisa menjauhkan rekonstruksi. Tes ini mengunci perilaku
        // yang sebenarnya, supaya dokumen tidak menjanjikan monotonisitas.
        let one_level = ResidualVq::new(1, vec![vec![vec![0.0]]]).expect("valid");
        let two_levels =
            ResidualVq::new(1, vec![vec![vec![0.0]], vec![vec![10.0]]]).expect("valid");
        let input = [1.0];

        let (_, coarse) = one_level.quantize(&input).expect("finite");
        let (_, fine) = two_levels.quantize(&input).expect("finite");
        assert_eq!(coarse, vec![0.0], "level 1 is exact");
        assert_eq!(fine, vec![10.0], "level 2 can only pick 10");
    }

    #[test]
    fn codes_are_stable_across_calls_threads_and_runs() {
        let tokenizer = fixture();
        let input = [1.2, 0.3];

        // Nilai yang diharapkan ditulis di sini, bukan dihitung ulang, supaya
        // perubahan urutan pencarian atau penanganan jarak kembar terlihat
        // sebagai kegagalan dan bukan sebagai "hasil baru yang wajar".
        let expected = vec![1, 0];
        assert_eq!(tokenizer.encode(&input).expect("finite"), expected);
        assert_eq!(tokenizer.encode(&input).expect("finite"), expected);

        let handles: Vec<_> = (0..4)
            .map(|_| {
                let tokenizer = tokenizer.clone();
                std::thread::spawn(move || tokenizer.encode(&input).expect("finite"))
            })
            .collect();
        for handle in handles {
            assert_eq!(handle.join().expect("thread"), expected);
        }
    }

    #[test]
    fn ties_resolve_to_the_lowest_index() {
        let tokenizer = ResidualVq::new(1, vec![vec![vec![0.0], vec![0.0], vec![0.0]]])
            .expect("duplicate centres are valid");
        assert_eq!(tokenizer.encode(&[5.0]).expect("finite"), vec![0]);
    }

    #[test]
    fn residual_levels_see_the_remaining_error() {
        let tokenizer = ResidualVq::new(
            1,
            vec![vec![vec![0.0], vec![10.0]], vec![vec![0.0], vec![1.0]]],
        )
        .expect("valid");
        let (codes, reconstruction) = tokenizer.quantize(&[9.0]).expect("finite");
        assert_eq!(codes, vec![1, 0]);
        assert_eq!(reconstruction, vec![10.0]);
    }

    #[test]
    fn rejects_distance_overflow_instead_of_returning_index_zero() {
        // Selisih dua nilai finite bisa meluap sebelum dikuadratkan.
        let opposite = ResidualVq::new(1, vec![vec![vec![f32::MAX]]]).expect("centre is finite");
        assert_eq!(
            opposite.encode(&[-f32::MAX]),
            Err(VqError::DistanceOverflow { level: 0, entry: 0 })
        );
        // Selisih yang finite pun bisa meluap saat dikuadratkan.
        let zero = ResidualVq::new(1, vec![vec![vec![0.0]]]).expect("centre is finite");
        assert_eq!(
            zero.encode(&[f32::MAX]),
            Err(VqError::DistanceOverflow { level: 0, entry: 0 })
        );
        // Pencocokan persis tidak menghitung jarak besar, jadi tetap sah.
        assert_eq!(opposite.encode(&[f32::MAX]).expect("exact match"), vec![0]);
    }

    #[test]
    fn rejects_reconstruction_overflow() {
        let one_level = ResidualVq::new(1, vec![vec![vec![f32::MAX]]]).expect("centre is finite");
        assert_eq!(
            one_level.decode(&[0]),
            Ok(vec![f32::MAX]),
            "one level is still representable"
        );

        let tokenizer = ResidualVq::new(1, vec![vec![vec![f32::MAX]], vec![vec![f32::MAX]]])
            .expect("centres are finite");
        assert_eq!(
            tokenizer.decode(&[0, 0]),
            Err(VqError::ReconstructionOverflow { level: 1, index: 0 })
        );
    }

    #[test]
    fn rejects_non_finite_input() {
        let tokenizer = fixture();
        assert_eq!(
            tokenizer.encode(&[f32::NAN, 0.0]),
            Err(VqError::NonFiniteInput { index: 0 })
        );
        assert_eq!(
            tokenizer.encode(&[0.0, f32::INFINITY]),
            Err(VqError::NonFiniteInput { index: 1 })
        );
        assert_eq!(
            tokenizer.encode(&[f32::NEG_INFINITY, 0.0]),
            Err(VqError::NonFiniteInput { index: 0 })
        );
    }

    #[test]
    fn rejects_non_finite_codebook_values() {
        let error = ResidualVq::new(2, vec![vec![vec![0.0, f32::NAN]]]).unwrap_err();
        assert_eq!(
            error,
            VqError::NonFiniteCodebook {
                level: 0,
                entry: 0,
                index: 1
            }
        );
    }

    #[test]
    fn rejects_malformed_codebooks() {
        assert_eq!(
            ResidualVq::new(0, vec![vec![vec![]]]),
            Err(VqError::ZeroDimension)
        );
        assert_eq!(ResidualVq::new(2, vec![]), Err(VqError::NoLevels));
        assert_eq!(
            ResidualVq::new(2, vec![vec![]]),
            Err(VqError::EmptyLevel { level: 0 })
        );
        assert_eq!(
            ResidualVq::new(2, vec![vec![vec![0.0, 0.0]], vec![vec![1.0]]]),
            Err(VqError::VectorLength {
                level: 1,
                entry: 0,
                expected: 2,
                got: 1,
            })
        );
    }

    #[test]
    fn rejects_malformed_input_and_codes() {
        let tokenizer = fixture();
        assert_eq!(
            tokenizer.encode(&[1.0]),
            Err(VqError::InputLength {
                expected: 2,
                got: 1
            })
        );
        assert_eq!(
            tokenizer.decode(&[0]),
            Err(VqError::CodeCount {
                expected: 2,
                got: 1
            })
        );
        assert_eq!(
            tokenizer.decode(&[0, 7]),
            Err(VqError::UnknownCode {
                level: 1,
                code: 7,
                entries: 2
            })
        );
    }

    #[test]
    fn reconstruction_error_is_reported_not_hidden() {
        let tokenizer = fixture();
        let input = [3.0, -4.0];
        let (_, reconstruction) = tokenizer.quantize(&input).expect("finite");
        let error: f32 = reconstruction
            .iter()
            .zip(input)
            .map(|(a, b)| (a - b) * (a - b))
            .sum();
        // Input berada jauh di luar codebook; tokenizer tidak boleh
        // mengklaim rekonstruksi sempurna.
        assert!(error > 0.0);
    }
}
