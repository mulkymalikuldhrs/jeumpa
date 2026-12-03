//! Gate 0 evidence: a 2-4-1 tanh MLP learns XOR.
//!
//! Writes `runs/000-baseline/metrics.json`. Numbers in that file come from
//! this run; nothing is copied from a previous claim.

use jeumpa_core::hash::sha256_hex;
use jeumpa_core::{Activation, Mlp, Rng, MAX_NEURAL_PARAMS};
use std::fs;
use std::path::Path;

const SEED: u64 = 42;
const EPOCHS: usize = 2_000;
const LEARNING_RATE: f32 = 0.5;

fn main() {
    let inputs = [[0.0f32, 0.0], [0.0, 1.0], [1.0, 0.0], [1.0, 1.0]];
    let targets = [-1.0f32, 1.0, 1.0, -1.0];

    let mut rng = Rng::new(SEED);
    let mut mlp = Mlp::new(&[2, 4, 1], Activation::Tanh, &mut rng);
    let params = mlp.params();
    assert_eq!(params, 17, "documented baseline uses 17 parameters");
    assert!(params <= MAX_NEURAL_PARAMS);

    // Full-batch gradient descent: bootstrapping a tiny tanh network with
    // per-sample updates at this learning rate diverges to NaN.
    for _ in 0..EPOCHS {
        mlp.zero_grad();
        for (index, input) in inputs.iter().enumerate() {
            let prediction = mlp.forward(input)[0];
            let error = prediction - targets[index];
            mlp.backward(&[2.0 * error / inputs.len() as f32]);
        }
        mlp.step(LEARNING_RATE);
    }

    let mut predictions = Vec::with_capacity(inputs.len());
    let mut squared_error = 0.0f32;
    let mut max_abs_error = 0.0f32;
    for (index, input) in inputs.iter().enumerate() {
        let prediction = mlp.forward(input)[0];
        predictions.push(prediction);
        let error = (prediction - targets[index]).abs();
        squared_error += error * error;
        max_abs_error = max_abs_error.max(error);
    }
    let loss = squared_error / inputs.len() as f32;
    let correct = predictions
        .iter()
        .zip(targets.iter())
        .filter(|(prediction, target)| (**prediction > 0.0) == (**target > 0.0))
        .count();

    let config = format!(
        "xor-mlp widths=[2,4,1] activation=tanh loss=mse epochs={EPOCHS} lr={LEARNING_RATE} seed={SEED}"
    );
    let config_hash = sha256_hex(config.as_bytes());
    let predictions_json: Vec<String> = predictions
        .iter()
        .map(|value| format!("{value:.12}"))
        .collect();

    let metrics = format!(
        concat!(
            "{{\n",
            "  \"session\": \"000-baseline\",\n",
            "  \"date\": \"2026-12-03\",\n",
            "  \"task\": \"xor\",\n",
            "  \"config\": \"{}\",\n",
            "  \"config_sha256\": \"{}\",\n",
            "  \"seed\": {},\n",
            "  \"epochs\": {},\n",
            "  \"learning_rate\": {},\n",
            "  \"architecture\": \"2-4-1 tanh\",\n",
            "  \"parameters\": {},\n",
            "  \"parameter_ceiling\": {},\n",
            "  \"final_loss_mse\": {:.6e},\n",
            "  \"max_absolute_error\": {:.6e},\n",
            "  \"correct_of_4\": {},\n",
            "  \"predictions\": [{}],\n",
            "  \"targets\": [-1.0, 1.0, 1.0, -1.0],\n",
            "  \"limits\": \"Only the XOR baseline is established. No probability, calibration, latency, or RAM claim follows from this run.\"\n",
            "}}\n"
        ),
        config,
        config_hash,
        SEED,
        EPOCHS,
        LEARNING_RATE,
        params,
        MAX_NEURAL_PARAMS,
        loss,
        max_abs_error,
        correct,
        predictions_json.join(", ")
    );

    let path = Path::new("runs/000-baseline/metrics.json");
    fs::create_dir_all(path.parent().expect("path has a parent")).expect("create runs dir");
    fs::write(path, &metrics).expect("write metrics");

    println!("xor: params={params} loss={loss:.3e} max_abs_error={max_abs_error:.3e} correct={correct}/4");
    println!("wrote {}", path.display());
}
