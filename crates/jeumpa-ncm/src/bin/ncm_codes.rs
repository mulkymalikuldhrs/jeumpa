//! Mencetak kode tokenizer golden, satu baris per input.
//!
//! Bin ini ada supaya tes `tests/stability.rs` dapat menjalankan encode di
//! proses terpisah dan membandingkan hasilnya dengan proses lain, bukan
//! hanya memanggil fungsi yang sama dua kali di satu proses.
//!
//! Codebook dibaca dari `data/golden-codebook.vq` lewat
//! `ResidualVq::from_text`, jadi yang diuji adalah berkas kanonik yang
//! benar-benar disimpan dan dimuat, bukan array yang ditulis ulang di kode.
//! Input dan angka kode harapan ada di `data/golden-tokenizer.txt`; tes
//! membandingkan keluaran bin ini dengan fixture itu.

use jeumpa_ncm::ResidualVq;

const GOLDEN_CODEBOOK: &str = include_str!("../../data/golden-codebook.vq");

fn main() {
    let inputs: [[f32; 2]; 8] = [
        [0.0, 0.0],
        [2.0, 2.0],
        [1.0, 1.0],
        [2.5, 0.0],
        [-0.75, 0.0],
        [0.0, -0.25],
        [100.0, -100.0],
        [1.5, 0.0],
    ];

    let tokenizer = ResidualVq::from_text(GOLDEN_CODEBOOK).expect("golden codebook loads");
    for input in inputs {
        let codes = tokenizer.encode(&input).expect("golden input is finite");
        let codes: Vec<String> = codes.iter().map(u32::to_string).collect();
        println!("{}", codes.join(" "));
    }
}
