//! Serialisasi kanonik codebook residual-VQ (format `jeumpa-residual-codebook`
//! versi 1).
//!
//! Tokenizer yang disimpan harus menghasilkan kode yang sama persis setelah
//! dimuat di mesin lain. Karena itu teks ini tidak pernah menulis angka
//! desimal: setiap nilai disimpan sebagai **bit IEEE-754 `f32`** dalam 8 digit
//! heksadesimal, sehingga tidak ada pembulatan konversi teks→float yang bisa
//! menggeser jarak dan membalik pemenang pada jarak kembar.
//!
//! Formatnya satu arah, bukan "best effort": urutan header tetap, indeks level
//! harus berurutan, jumlah entri per level disebut eksplisit, dan berkas
//! diakhiri checksum FNV-1a 64 atas payload bit yang sama dengan
//! `codebook_sha256` di artefak Python. Berkas yang terpotong, berubah satu
//! bit, atau memakai versi lain ditolak, bukan dibaca sebagian.
//!
//! ```text
//! jeumpa-residual-codebook 1
//! dim 30
//! levels 3
//! level 0 entries 16
//! 00000000 3f800000 ...            (dim token per entri, 8 hex digit)
//! ...                              (entries baris)
//! level 1 entries 16
//! ...
//! checksum 0123456789abcdef
//! ```
//!
//! Spesifikasi lengkap dan contoh: `docs/codebook-format.md`.

use crate::{ResidualVq, VqError};
use std::fmt;

/// Token pembuka berkas kanonik.
pub const MAGIC: &str = "jeumpa-residual-codebook";

/// Versi format yang ditulis dan diterima pembaca ini.
pub const VERSION: &str = "1";

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// Kesalahan membaca teks kanonik. Setiap varian menyebut token yang salah;
/// tidak ada field yang diganti dengan nilai default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodecError {
    /// Token pertama bukan [`MAGIC`].
    BadMagic { found: String },
    /// Versi format tidak dikenal pembaca ini.
    UnsupportedVersion { found: String },
    /// Token yang diharapkan (header atau checksum) tidak ada atau berbeda.
    Expected { what: &'static str, found: String },
    /// Angka desimal yang rusak, bertanda, atau berawalan nol.
    BadNumber { what: &'static str, found: String },
    /// Token bit bukan 8 digit heksadesimal huruf kecil.
    BadBits {
        level: usize,
        entry: usize,
        index: usize,
        found: String,
    },
    /// Berkas berakhir sebelum semua nilai codebook terbaca.
    Truncated {
        what: &'static str,
        expected: usize,
        got: usize,
    },
    /// Indeks level tidak sesuai urutan kemunculannya.
    LevelOrder { expected: usize, found: usize },
    /// Checksum yang tertulis tidak sama dengan isi berkas.
    ChecksumMismatch { declared: u64, computed: u64 },
    /// Masih ada token setelah checksum.
    TrailingData { found: String },
    /// Bit yang sah tetapi membentuk codebook yang ditolak `ResidualVq::new`
    /// (misalnya NaN atau tak hingga).
    InvalidCodebook(VqError),
}

impl From<VqError> for CodecError {
    fn from(error: VqError) -> Self {
        Self::InvalidCodebook(error)
    }
}

impl fmt::Display for CodecError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadMagic { found } => {
                write!(formatter, "expected codebook magic {MAGIC:?}, got {found:?}")
            }
            Self::UnsupportedVersion { found } => write!(
                formatter,
                "unsupported codebook format version {found:?}, this reader accepts {VERSION}"
            ),
            Self::Expected { what, found } => {
                write!(formatter, "expected {what}, got {found:?}")
            }
            Self::BadNumber { what, found } => {
                write!(formatter, "expected {what} as a decimal number, got {found:?}")
            }
            Self::BadBits {
                level,
                entry,
                index,
                found,
            } => write!(
                formatter,
                "level {level} entry {entry} value at index {index} is {found:?}, expected 8 lowercase hex digits"
            ),
            Self::Truncated {
                what,
                expected,
                got,
            } => write!(
                formatter,
                "codebook ends inside {what}: expected {expected} values, found {got}"
            ),
            Self::LevelOrder { expected, found } => write!(
                formatter,
                "expected level index {expected}, got {found}"
            ),
            Self::ChecksumMismatch { declared, computed } => write!(
                formatter,
                "codebook checksum {declared:016x} does not match its contents {computed:016x}"
            ),
            Self::TrailingData { found } => {
                write!(formatter, "unexpected token after the checksum: {found:?}")
            }
            Self::InvalidCodebook(error) => write!(formatter, "invalid codebook: {error}"),
        }
    }
}

impl std::error::Error for CodecError {}

impl ResidualVq {
    /// Menulis codebook ke teks kanonik format versi 1.
    ///
    /// Keluaran tidak bergantung pada locale, platform, atau versi rustc:
    /// hanya urutan level/entri/dimensi, 8 digit heksadesimal huruf kecil
    /// untuk setiap bit `f32`, dan checksum FNV-1a 64.
    pub fn to_text(&self) -> String {
        use std::fmt::Write as _;

        let mut output = String::new();
        writeln!(output, "{MAGIC} {VERSION}").expect("writing to a String cannot fail");
        writeln!(output, "dim {}", self.dim).expect("writing to a String cannot fail");
        writeln!(output, "levels {}", self.codebooks.len())
            .expect("writing to a String cannot fail");
        for (level, entries) in self.codebooks.iter().enumerate() {
            writeln!(output, "level {level} entries {}", entries.len())
                .expect("writing to a String cannot fail");
            for entry in entries {
                for (index, value) in entry.iter().enumerate() {
                    if index > 0 {
                        output.push(' ');
                    }
                    write!(output, "{:08x}", value.to_bits())
                        .expect("writing to a String cannot fail");
                }
                output.push('\n');
            }
        }
        writeln!(output, "checksum {:016x}", self.checksum())
            .expect("writing to a String cannot fail");
        output
    }

    /// Membaca teks kanonik dan mengembalikan tokenizer yang bit-identik.
    ///
    /// Menolak berkas yang bukan format ini, versi lain, token yang rusak,
    /// level yang tidak berurutan, isi yang terpotong, checksum yang tidak
    /// cocok, sisa token setelah checksum, dan nilai non-finite.
    pub fn from_text(text: &str) -> Result<Self, CodecError> {
        let mut tokens = Tokens::new(text);

        let magic = tokens.next_expected("the format magic")?;
        if magic != MAGIC {
            return Err(CodecError::BadMagic {
                found: magic.to_string(),
            });
        }
        let version = tokens.next_expected("the format version")?;
        if version != VERSION {
            return Err(CodecError::UnsupportedVersion {
                found: version.to_string(),
            });
        }

        tokens.expect_literal("dim")?;
        let dim = parse_count("dim", tokens.next_expected("dim")?)?;
        tokens.expect_literal("levels")?;
        let levels = parse_count("levels", tokens.next_expected("levels")?)?;

        let mut codebooks: Vec<Vec<Vec<f32>>> = Vec::with_capacity(levels.min(tokens.remaining()));
        for level in 0..levels {
            tokens.expect_literal("level")?;
            let found = parse_count("level index", tokens.next_expected("level index")?)?;
            if found != level {
                return Err(CodecError::LevelOrder {
                    expected: level,
                    found,
                });
            }
            tokens.expect_literal("entries")?;
            let entries = parse_count("entries", tokens.next_expected("entries")?)?;

            let needed = dim.checked_mul(entries).ok_or(CodecError::BadNumber {
                what: "dim times entries",
                found: format!("{dim} x {entries}"),
            })?;
            if needed > tokens.remaining() {
                return Err(CodecError::Truncated {
                    what: "codebook values",
                    expected: needed,
                    got: tokens.remaining(),
                });
            }

            let mut vectors = Vec::with_capacity(entries);
            for entry in 0..entries {
                let mut vector = Vec::with_capacity(dim);
                for index in 0..dim {
                    let token = tokens.next_expected("a codebook value")?;
                    vector.push(parse_bits(level, entry, index, token)?);
                }
                vectors.push(vector);
            }
            codebooks.push(vectors);
        }

        tokens.expect_literal("checksum")?;
        let declared = parse_checksum(tokens.next_expected("the checksum")?)?;
        if let Some(token) = tokens.next() {
            return Err(CodecError::TrailingData {
                found: token.to_string(),
            });
        }

        let tokenizer = Self::new(dim, codebooks)?;
        let computed = tokenizer.checksum();
        if declared != computed {
            return Err(CodecError::ChecksumMismatch { declared, computed });
        }
        Ok(tokenizer)
    }

    /// FNV-1a 64 atas bit `f32` little-endian, level→entri→dimensi.
    ///
    /// Payload-nya sama dengan yang di-SHA-256 menjadi `codebook_sha256` di
    /// artefak Python, jadi dua angka itu menamai isi codebook yang sama.
    pub fn checksum(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        for entries in &self.codebooks {
            for entry in entries {
                for value in entry {
                    for byte in value.to_le_bytes() {
                        hash ^= u64::from(byte);
                        hash = hash.wrapping_mul(FNV_PRIME);
                    }
                }
            }
        }
        hash
    }
}

struct Tokens<'a> {
    items: Vec<&'a str>,
    position: usize,
}

impl<'a> Tokens<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            items: text.split_ascii_whitespace().collect(),
            position: 0,
        }
    }

    fn next(&mut self) -> Option<&'a str> {
        let item = self.items.get(self.position).copied()?;
        self.position += 1;
        Some(item)
    }

    fn next_expected(&mut self, what: &'static str) -> Result<&'a str, CodecError> {
        self.next().ok_or_else(|| CodecError::Expected {
            what,
            found: "<end of input>".to_string(),
        })
    }

    fn expect_literal(&mut self, literal: &'static str) -> Result<(), CodecError> {
        let found = self.next_expected(literal)?;
        if found != literal {
            return Err(CodecError::Expected {
                what: literal,
                found: found.to_string(),
            });
        }
        Ok(())
    }

    fn remaining(&self) -> usize {
        self.items.len() - self.position
    }
}

fn parse_count(what: &'static str, token: &str) -> Result<usize, CodecError> {
    let invalid = || CodecError::BadNumber {
        what,
        found: token.to_string(),
    };
    if token.is_empty() || !token.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(invalid());
    }
    if token.len() > 1 && token.starts_with('0') {
        return Err(invalid());
    }
    token.parse::<usize>().map_err(|_| invalid())
}

fn parse_bits(level: usize, entry: usize, index: usize, token: &str) -> Result<f32, CodecError> {
    let valid = token.len() == 8
        && token
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
    if !valid {
        return Err(CodecError::BadBits {
            level,
            entry,
            index,
            found: token.to_string(),
        });
    }
    let bits = u32::from_str_radix(token, 16).map_err(|_| CodecError::BadBits {
        level,
        entry,
        index,
        found: token.to_string(),
    })?;
    Ok(f32::from_bits(bits))
}

fn parse_checksum(token: &str) -> Result<u64, CodecError> {
    let invalid = || CodecError::BadNumber {
        what: "the checksum",
        found: token.to_string(),
    };
    let valid = token.len() == 16
        && token
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
    if !valid {
        return Err(invalid());
    }
    u64::from_str_radix(token, 16).map_err(|_| invalid())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Teks di bawah ditulis eksplisit, bukan dihasilkan ulang, supaya
    /// perubahan header, padding, huruf besar/kecil, atau checksum terlihat
    /// sebagai kegagalan. Bit 0.0, -0.0, 1.0, dan -2.5 bisa diperiksa tangan;
    /// checksum FNV-1a 64-nya juga dihitung ulang oleh `train/codebook.py`.
    const PINNED: &str = "\
jeumpa-residual-codebook 1
dim 2
levels 1
level 0 entries 2
00000000 80000000
3f800000 c0200000
checksum f55720385e4fdc98
";

    fn tricky() -> ResidualVq {
        ResidualVq::new(
            2,
            vec![
                vec![
                    vec![0.0, -0.0],
                    vec![1.0, -2.5],
                    vec![f32::MIN_POSITIVE, f32::from_bits(1)],
                    vec![f32::MAX, f32::MIN],
                    vec![0.1, 1.0 / 3.0],
                ],
                vec![vec![-1.0, 2.0]],
            ],
        )
        .expect("tricky codebook is finite")
    }

    #[test]
    fn writer_emits_the_pinned_text() {
        let tokenizer =
            ResidualVq::new(2, vec![vec![vec![0.0, -0.0], vec![1.0, -2.5]]]).expect("valid");
        assert_eq!(tokenizer.to_text(), PINNED);
        assert_eq!(tokenizer.checksum(), 0xf557_2038_5e4f_dc98);
    }

    #[test]
    fn round_trip_preserves_every_bit() {
        let tokenizer = tricky();
        let text = tokenizer.to_text();
        let reloaded = ResidualVq::from_text(&text).expect("canonical text is readable");
        assert_eq!(reloaded, tokenizer);
        assert_eq!(reloaded.to_text(), text);
        assert_eq!(reloaded.checksum(), tokenizer.checksum());

        // Bit demi bit, termasuk -0.0 dan subnormal yang tidak boleh
        // disamakan oleh perbandingan float biasa.
        for level in 0..tokenizer.levels() {
            for entry in 0..tokenizer.entries(level).expect("known level") {
                let before = tokenizer.codebook_entry(level, entry).expect("known entry");
                let after = reloaded.codebook_entry(level, entry).expect("known entry");
                for (index, (a, b)) in before.iter().zip(after).enumerate() {
                    assert_eq!(
                        a.to_bits(),
                        b.to_bits(),
                        "level {level} entry {entry} index {index}"
                    );
                }
            }
        }
    }

    #[test]
    fn codes_survive_a_save_and_load() {
        // Codebook ini tidak memuat f32::MAX: jarak kuadratnya sendiri sudah
        // meluap ke tak hingga, dan overflow itu bukan yang sedang diuji.
        let tokenizer = ResidualVq::new(
            2,
            vec![
                vec![vec![0.0, -0.0], vec![1.0, -2.5], vec![-1.0, 0.5]],
                vec![vec![0.25, 0.0], vec![-0.25, 0.0]],
            ],
        )
        .expect("valid");
        let reloaded = ResidualVq::from_text(&tokenizer.to_text()).expect("readable");
        let inputs = [
            vec![0.0, 0.0],
            vec![-0.0, 1.0],
            vec![1.5, -3.0],
            vec![1.0e6, -1.0e6],
            vec![0.1, 0.25],
        ];
        for input in inputs {
            assert_eq!(
                reloaded.encode(&input).expect("finite"),
                tokenizer.encode(&input).expect("finite"),
                "input {input:?}"
            );
        }
    }

    #[test]
    fn line_endings_and_extra_whitespace_do_not_change_the_codebook() {
        let tokenizer = tricky();
        let text = tokenizer.to_text();
        let messy = format!("\r\n  {}\r\n\r\n", text.replace('\n', "\r\n\t"));
        let reloaded = ResidualVq::from_text(&messy).expect("whitespace is not part of the format");
        assert_eq!(reloaded, tokenizer);
    }

    #[test]
    fn rejects_foreign_or_newer_files() {
        assert_eq!(
            ResidualVq::from_text(""),
            Err(CodecError::Expected {
                what: "the format magic",
                found: "<end of input>".to_string(),
            })
        );
        assert_eq!(
            ResidualVq::from_text("jeumpa-model-bundle 1\n"),
            Err(CodecError::BadMagic {
                found: "jeumpa-model-bundle".to_string()
            })
        );
        assert_eq!(
            ResidualVq::from_text("jeumpa-residual-codebook 2\n"),
            Err(CodecError::UnsupportedVersion {
                found: "2".to_string()
            })
        );
    }

    #[test]
    fn rejects_truncation_and_trailing_data() {
        let text = tricky().to_text();
        let truncated = text.rsplit_once("checksum").expect("has checksum").0;
        let error = ResidualVq::from_text(truncated).expect_err("truncated file is not readable");
        assert!(matches!(error, CodecError::Expected { .. }), "{error}");

        let mut extra = text.clone();
        extra.push_str("00000000\n");
        assert_eq!(
            ResidualVq::from_text(&extra),
            Err(CodecError::TrailingData {
                found: "00000000".to_string()
            })
        );

        // Level yang mengaku lebih banyak entri daripada isi berkas ditolak
        // sebelum ada alokasi besar.
        let short = text.replace("level 0 entries 5", "level 0 entries 500000000");
        assert!(matches!(
            ResidualVq::from_text(&short),
            Err(CodecError::Truncated { .. })
        ));
    }

    #[test]
    fn rejects_a_single_flipped_bit() {
        let text = tricky().to_text();
        let flipped = text.replacen("3f800000", "3f800001", 1);
        let error = ResidualVq::from_text(&flipped).expect_err("checksum must catch the edit");
        assert!(
            matches!(error, CodecError::ChecksumMismatch { .. }),
            "{error}"
        );
    }

    #[test]
    fn rejects_malformed_fields() {
        let tokenizer = tricky();
        let text = tokenizer.to_text();

        for (from, to, expected) in [
            ("dim 2", "dim +2", "decimal number"),
            ("dim 2", "dim 02", "decimal number"),
            ("levels 2", "levels 3", "expected level"),
            ("level 1 entries 1", "level 2 entries 1", "level index"),
            ("3f800000", "3F800000", "8 lowercase hex digits"),
            ("3f800000", "3f80000", "8 lowercase hex digits"),
        ] {
            let edited = text.replacen(from, to, 1);
            let error = ResidualVq::from_text(&edited).expect_err("malformed text is rejected");
            let message = error.to_string();
            assert!(
                message.contains(expected),
                "editing {from:?} to {to:?} gave {message:?}"
            );
        }
    }

    #[test]
    fn rejects_non_finite_bits_after_a_valid_checksum() {
        // NaN dan tak hingga lolos sebagai bit, jadi penolakannya harus
        // datang dari kontrak codebook, bukan dari parser.
        for bits in ["7fc00000", "7f800000", "ff800000"] {
            let codebooks = vec![vec![vec![f32::from_bits(0x3f80_0000)]]];
            let tokenizer = ResidualVq::new(1, codebooks).expect("valid");
            let text = tokenizer.to_text().replacen("3f800000", bits, 1);
            let error = ResidualVq::from_text(&text).expect_err("non-finite is rejected");
            assert!(
                matches!(
                    error,
                    CodecError::InvalidCodebook(VqError::NonFiniteCodebook { .. })
                ),
                "{error}"
            );
        }
    }

    #[test]
    fn rejects_zero_entries_and_zero_dimension() {
        // Bentuk yang sah secara sintaks tetapi tidak sah sebagai codebook:
        // checksum payload kosong adalah offset basis FNV-1a 64.
        let empty_checksum = format!("{FNV_OFFSET_BASIS:016x}");
        let text = format!(
            "{MAGIC} {VERSION}\ndim 2\nlevels 1\nlevel 0 entries 0\nchecksum {empty_checksum}\n"
        );
        assert_eq!(
            ResidualVq::from_text(&text),
            Err(CodecError::InvalidCodebook(VqError::EmptyLevel {
                level: 0
            }))
        );

        let text = format!(
            "{MAGIC} {VERSION}\ndim 0\nlevels 1\nlevel 0 entries 1\nchecksum {empty_checksum}\n"
        );
        assert_eq!(
            ResidualVq::from_text(&text),
            Err(CodecError::InvalidCodebook(VqError::ZeroDimension))
        );
    }
}
