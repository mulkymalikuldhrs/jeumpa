use jeumpa_core::train_xor;

fn main() {
    let (model, losses) = train_xor(2000, 0.5, 42);
    let final_loss = *losses.last().unwrap();
    let mut max_err = 0.0f32;
    for (x, y) in [
        ([0.0f32, 0.0], 0.0f32),
        ([0.0, 1.0], 1.0),
        ([1.0, 0.0], 1.0),
        ([1.0, 1.0], 0.0),
    ] {
        let p = model.forward(&x)[0];
        max_err = max_err.max((p - y).abs());
    }
    println!("{{\"task\":\"xor\",\"epochs\":2000,\"lr\":0.5,\"seed\":42,\"final_loss\":{},\"max_abs_err\":{},\"params\":{}}}", final_loss, max_err, model.l1.w.len() + model.l1.b.len() + model.l2.w.len() + model.l2.b.len());
}
