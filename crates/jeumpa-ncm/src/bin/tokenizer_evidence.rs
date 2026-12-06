//! Bukti terukur tahap A ADR-0006: perilaku tokenizer residual-VQ pada
//! korpus yang dibangkitkan secara deterministik.
//!
//! Yang diukur di sini **bukan** kualitas model: codebook tidak dilatih,
//! hanya diambil dari bilangan acak ber-seed tetap. Yang dibuktikan adalah
//! sifat yang memang bisa diklaim tahap A — rekonstruksi, pemakaian kode,
//! dan kestabilan kode — sehingga angka di `runs/008-ncm-tokenizer/` bisa
//! direproduksi byte demi byte oleh `tests/evidence.rs`.
//!
//! Keluaran stdout adalah JSON deterministik dan **tidak** memuat waktu,
//! karena waktu berbeda di tiap mesin. `--timing` mencetak pengukuran
//! latensi ke stderr untuk dilaporkan di `REPORT.md` saja.

use jeumpa_ncm::ResidualVq;

const DIM: usize = 8;
const ENTRIES: usize = 16;
const CORPUS_VECTORS: usize = 1024;
const CODEBOOK_ROWS: usize = 64;
const SEED: u64 = 0x5EED_0A51_0000_0001;
const CONFIGS: [usize; 3] = [1, 2, 4];

/// SplitMix64: PRNG kecil dengan seed tetap. Bukan kriptografi; hanya
/// dipakai supaya korpus dan codebook sama di setiap mesin.
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut value = self.state;
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^ (value >> 31)
    }

    /// Seragam pada [-1, 1).
    fn next_unit(&mut self) -> f32 {
        let bits = (self.next_u64() >> 40) as u32;
        (bits as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
    }

    fn next_vector(&mut self) -> Vec<f32> {
        (0..DIM).map(|_| self.next_unit()).collect()
    }
}

fn codebook_rows() -> Vec<Vec<f32>> {
    let mut rng = SplitMix64::new(SEED);
    (0..CODEBOOK_ROWS).map(|_| rng.next_vector()).collect()
}

fn corpus() -> Vec<Vec<f32>> {
    let mut rng = SplitMix64::new(SEED);
    for _ in 0..CODEBOOK_ROWS {
        rng.next_vector();
    }
    (0..CORPUS_VECTORS).map(|_| rng.next_vector()).collect()
}

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// Satu langkah FNV-1a 64 untuk setiap byte. Bukan hash kriptografi;
/// tujuannya hanya membandingkan keluaran antar-jalan dan antar-mesin.
fn fnv1a64_update(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn digest(codes: &[Vec<u32>]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for row in codes {
        for &code in row {
            fnv1a64_update(&mut hash, &code.to_le_bytes());
        }
        // Pemisah baris supaya (1, 0) dan (0, 1) tidak bertabrakan.
        fnv1a64_update(&mut hash, &[0xff]);
    }
    hash
}

fn percentile(sorted: &[f32], fraction: f32) -> f32 {
    let rank = ((sorted.len() as f32 * fraction).ceil() as usize).clamp(1, sorted.len());
    sorted[rank - 1]
}

struct Report {
    levels: usize,
    mean_mse: f32,
    median_mse: f32,
    p95_mse: f32,
    used_codes: Vec<usize>,
    distinct_first_codes: usize,
    digest: u64,
}

fn measure(levels: usize, codebooks: &[Vec<f32>], corpus: &[Vec<f32>]) -> Report {
    let mut codebook = Vec::with_capacity(levels);
    for level in 0..levels {
        let start = level * ENTRIES;
        codebook.push(codebooks[start..start + ENTRIES].to_vec());
    }
    let tokenizer = ResidualVq::new(DIM, codebook).expect("generated codebook is valid");

    let mut errors = Vec::with_capacity(corpus.len());
    let mut codes = Vec::with_capacity(corpus.len());
    let mut used = vec![0usize; levels];
    let mut seen = vec![vec![false; ENTRIES]; levels];
    for row in corpus {
        let (row_codes, reconstruction) = tokenizer.quantize(row).expect("finite corpus");
        for (level, &code) in row_codes.iter().enumerate() {
            let index = code as usize;
            if !seen[level][index] {
                seen[level][index] = true;
                used[level] += 1;
            }
        }
        let error: f32 = row
            .iter()
            .zip(&reconstruction)
            .map(|(a, b)| (a - b) * (a - b))
            .sum();
        errors.push(error);
        codes.push(row_codes);
    }

    let mut sorted = errors.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).expect("finite errors"));
    let mean = errors.iter().sum::<f32>() / errors.len() as f32;
    let median = percentile(&sorted, 0.5);
    let p95 = percentile(&sorted, 0.95);

    let mut first_codes: Vec<u32> = codes.iter().map(|row| row[0]).collect();
    let mut distinct = 1usize;
    first_codes.sort_unstable();
    for pair in first_codes.windows(2) {
        if pair[0] != pair[1] {
            distinct += 1;
        }
    }

    Report {
        levels,
        mean_mse: mean,
        median_mse: median,
        p95_mse: p95,
        used_codes: used,
        distinct_first_codes: distinct,
        digest: digest(&codes),
    }
}

fn timing_ms(tokenizer: &ResidualVq, corpus: &[Vec<f32>]) -> (f64, f64) {
    // Satu pass pemanasan lalu 20 pass penuh; dilaporkan sebagai ms per
    // 1.024 vektor, bukan per vektor, supaya angka mikrodetik tidak
    // tenggelam di resolusi jam.
    for row in corpus {
        tokenizer.encode(row).expect("finite corpus");
    }
    let mut per_pass = Vec::with_capacity(20);
    for _ in 0..20 {
        let start = std::time::Instant::now();
        for row in corpus {
            tokenizer.encode(row).expect("finite corpus");
        }
        per_pass.push(start.elapsed().as_secs_f64() * 1e3);
    }
    per_pass.sort_by(|a, b| a.partial_cmp(b).expect("finite timings"));
    let mean = per_pass.iter().sum::<f64>() / per_pass.len() as f64;
    (mean, percentile_f64(&per_pass, 0.95))
}

fn percentile_f64(sorted: &[f64], fraction: f64) -> f64 {
    let rank = ((sorted.len() as f64 * fraction).ceil() as usize).clamp(1, sorted.len());
    sorted[rank - 1]
}

fn main() {
    let with_timing = std::env::args().any(|arg| arg == "--timing");
    let codebooks = codebook_rows();
    let corpus = corpus();

    let reports: Vec<Report> = CONFIGS
        .iter()
        .map(|&levels| measure(levels, &codebooks, &corpus))
        .collect();

    let mut json = String::new();
    json.push_str("{\n");
    json.push_str("  \"session\": \"008-ncm-tokenizer\",\n");
    json.push_str("  \"stage\": \"ADR-0006 tahap A (tokenizer residual-VQ)\",\n");
    json.push_str(&format!(
        "  \"prng\": \"SplitMix64, seed 0x{SEED:016X}\",\n"
    ));
    json.push_str(&format!("  \"dim\": {DIM},\n"));
    json.push_str(&format!("  \"entries_per_level\": {ENTRIES},\n"));
    json.push_str(&format!("  \"corpus_vectors\": {CORPUS_VECTORS},\n"));
    json.push_str(&format!("  \"codebook_rows\": {CODEBOOK_ROWS},\n"));
    json.push_str(
        "  \"codebook_source\": \"64 rows drawn from the same PRNG stream before the corpus; no training, no k-means\",\n",
    );
    json.push_str("  \"codebook_digest\": \"");
    json.push_str(&codebook_digest(&codebooks));
    json.push_str("\",\n");
    json.push_str("  \"configs\": [\n");
    for (index, report) in reports.iter().enumerate() {
        let used: Vec<String> = report.used_codes.iter().map(|v| v.to_string()).collect();
        json.push_str("    {\n");
        json.push_str(&format!("      \"levels\": {},\n", report.levels));
        json.push_str(&format!("      \"mean_mse\": {:.6},\n", report.mean_mse));
        json.push_str(&format!(
            "      \"median_mse\": {:.6},\n",
            report.median_mse
        ));
        json.push_str(&format!("      \"p95_mse\": {:.6},\n", report.p95_mse));
        json.push_str(&format!(
            "      \"used_codes_per_level\": [{}],\n",
            used.join(", ")
        ));
        json.push_str(&format!(
            "      \"distinct_first_level_codes\": {},\n",
            report.distinct_first_codes
        ));
        json.push_str(&format!(
            "      \"codes_digest_fnv1a64\": \"0x{:016x}\"\n",
            report.digest
        ));
        json.push_str(if index + 1 == reports.len() {
            "    }\n"
        } else {
            "    },\n"
        });
    }
    json.push_str("  ],\n");
    json.push_str(
        "  \"notes\": [\n    \"Codebook tidak dilatih; angka ini mengukur tokenizer pada codebook acak ber-seed tetap, bukan kualitas model.\",\n    \"MSE adalah jumlah kuadrat selisih per vektor (8 dimensi), dihitung pada 1.024 vektor yang tidak dipakai sebagai codebook.\",\n    \"Latensi sengaja tidak ada di berkas ini karena berbeda antar-mesin; lihat REPORT.md.\"\n  ]\n}\n",
    );

    print!("{json}");

    if with_timing {
        let tokenizer = ResidualVq::new(
            DIM,
            (0..3)
                .map(|level| codebooks[level * ENTRIES..(level + 1) * ENTRIES].to_vec())
                .collect(),
        )
        .expect("generated codebook is valid");
        let (mean, p95) = timing_ms(&tokenizer, &corpus);
        eprintln!(
            "timing: 3 levels, {CORPUS_VECTORS} vectors, mean {mean:.3} ms/pass, p95 {p95:.3} ms/pass"
        );
    }
}

/// FNV-1a 64 atas bit `f32` codebook, dengan awalan algoritmanya.
///
/// Sengaja bukan SHA-256: crate ini tidak punya dependensi hash, dan
/// tujuannya hanya memberi identitas isi yang bisa dibandingkan. Awalan
/// `fnv1a64:` membuat pembaca tidak salah mengira ini SHA-256.
fn codebook_digest(codebooks: &[Vec<f32>]) -> String {
    let mut hash = FNV_OFFSET_BASIS;
    for row in codebooks {
        for &value in row {
            fnv1a64_update(&mut hash, &value.to_bits().to_le_bytes());
        }
    }
    format!("fnv1a64:0x{hash:016x}")
}
