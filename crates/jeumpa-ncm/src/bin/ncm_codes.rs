//! Mencetak kode tokenizer golden, satu baris per input.
//!
//! Bin ini ada supaya tes `tests/stability.rs` dapat menjalankan encode di
//! proses terpisah dan membandingkan hasilnya dengan proses lain, bukan
//! hanya memanggil fungsi yang sama dua kali di satu proses.
//!
//! Codebook dan input di sini harus sama dengan
//! `data/golden-tokenizer.txt`; tes tersebut membandingkan keluaran bin ini
//! dengan angka pada fixture, sehingga perubahan di salah satu sisi
//! menggagalkan tes.

use jeumpa_ncm::ResidualVq;

fn main() {
    let codebooks = vec![
        vec![
            vec![0.0, 0.0],
            vec![2.0, 0.0],
            vec![0.0, 2.0],
            vec![2.0, 2.0],
        ],
        vec![
            vec![0.5, 0.0],
            vec![-0.5, 0.0],
            vec![0.0, 0.5],
            vec![0.0, -0.5],
        ],
        vec![
            vec![0.25, 0.0],
            vec![-0.25, 0.0],
            vec![0.0, 0.25],
            vec![0.0, -0.25],
        ],
    ];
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

    let tokenizer = ResidualVq::new(2, codebooks).expect("golden codebook is valid");
    for input in inputs {
        let codes = tokenizer.encode(&input).expect("golden input is finite");
        let codes: Vec<String> = codes.iter().map(u32::to_string).collect();
        println!("{}", codes.join(" "));
    }
}
