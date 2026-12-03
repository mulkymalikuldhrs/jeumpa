//! Prints deterministic matrix fixtures and Rust results as JSON.
//!
//! `scripts/numpy_parity.py` compares this output with NumPy and writes
//! `runs/000-baseline/numpy_parity.json`.

use jeumpa_core::Matrix;

fn value(row: usize, col: usize, salt: usize) -> f32 {
    (((row * 3 + col * 7 + salt) % 11) as f32 - 5.0) / 7.0
}

fn json_matrix(matrix: &Matrix) -> String {
    let rows: Vec<String> = (0..matrix.rows())
        .map(|row| {
            let values: Vec<String> = (0..matrix.cols())
                .map(|col| format!("{:.9}", matrix.at(row, col)))
                .collect();
            format!("[{}]", values.join(", "))
        })
        .collect();
    format!("[{}]", rows.join(", "))
}

fn main() {
    let a = Matrix::from_row_major(
        3,
        4,
        (0..3)
            .flat_map(|row| (0..4).map(move |col| value(row, col, 1)))
            .collect(),
    )
    .expect("fixture A");
    let b = Matrix::from_row_major(
        4,
        5,
        (0..4)
            .flat_map(|row| (0..5).map(move |col| value(row, col, 2)))
            .collect(),
    )
    .expect("fixture B");

    let product = a.matmul(&b).expect("shapes are compatible");
    let transposed = a.transpose();

    println!(
        "{{\"a\": {}, \"b\": {}, \"product\": {}, \"transpose_a\": {}}}",
        json_matrix(&a),
        json_matrix(&b),
        json_matrix(&product),
        json_matrix(&transposed)
    );
}
