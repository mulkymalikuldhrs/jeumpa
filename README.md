<p align="center">
  <img src="assets/banner.svg" alt="Jeumpa — predictive · concept · decision" width="100%">
</p>

<h1 align="center">Jeumpa</h1>

<p align="center"><b>A small, probability-first intelligence engine. CPU-first. Offline-first. No hosted service required.</b></p>

<p align="center">
  <a href="README.md">English</a> ·
  <a href="docs/i18n/README.id.md">Indonesia</a> ·
  <a href="docs/i18n/README.ace.md">Aceh</a> ·
  <a href="docs/i18n/README.zh.md">中文</a> ·
  <a href="docs/i18n/README.ru.md">Русский</a> ·
  <a href="docs/i18n/README.ja.md">日本語</a>
</p>

---

## What it is

Jeumpa is a compact **probabilistic prediction and decision engine**. It turns structured observations into calibrated probability distributions, uncertainty estimates, prediction sets, and machine-readable decisions.

Jeumpa is **not a chatbot**. Generative language is not the core product or a prerequisite for the decision path. The first objective is to make probability estimates measurable, calibrated, reproducible, and safe to consume by other software.

When evidence is insufficient or an input is outside the supported distribution, Jeumpa may abstain and return **"I don't know"**. Abstention is a valid outcome.

## Direction

**Probability first. Maximum 40 million parameters.**

The first useful model should be much smaller than the parameter ceiling. Forty million is a hard upper bound for the combined deployed neural inference graph—not a target to fill and not a separate allowance for each component.

The implementation order is:

1. Numerical foundation and a transparent baseline predictor.
2. Probability evaluation, calibration, uncertainty, conformal prediction, and abstention.
3. Rust inference and Python-to-ONNX-to-Rust parity.
4. Optional hierarchical/NCM predictors, only if they beat the baseline on held-out evidence.
5. Domain extensions such as time-series and market forecasting.
6. Serving and sandboxed tools after the core path is reliable.

Attention and hierarchical models remain research options. Neither is a prerequisite for the probability engine.

## Hard limits

| Limit | Value | State |
|---|---:|---|
| Combined deployed neural model | ≤ 40M parameters | hard design limit; enforce with tests |
| Fast inference path | < 500 ms on 8 GB CPU | target, not yet measured |
| Calibration | ECE < 0.15 | measured 0.101 on the synthetic baseline (test, 15 equal-width bins); real-data target still open |
| Peak RAM | < 1.5 GB | target, not yet measured |
| Network inside `jeumpa-core` | zero | enforced by architecture/review |
| `unsafe` | none in v1 | project rule |

Parameter count includes every learned neural component loaded for one inference configuration: encoder, predictor, and learned heads. Quantization changes storage precision, not the parameter count.

## Current status

- **Phase 0 — numerical foundation: passed.** Matrix operations, a deterministic RNG, SHA-256, dense layers, and an MLP with hand-written backprop and gradient checks are implemented in `jeumpa-core`.
- **Phase 1 — probability baseline: passed on a synthetic task.** Prior, softmax regression, and a small MLP are compared in `runs/001-probability-baseline/metrics.json` with Brier, NLL, accuracy, confusion matrix, five-way splits, and a measured ECE.
- The XOR baseline is measured in `runs/000-baseline/metrics.json`: 2,000 epochs, learning rate 0.5, seed 42, 17 parameters, 4/4 correct. The final error is exactly zero at `f32` precision because tanh saturated; that is an artifact of a four-point task, not an accuracy claim.
- On the synthetic baseline the selected model is softmax regression, not the MLP: test accuracy 0.675 vs 0.625, NLL 0.727 vs 0.858. A larger model was not automatically better.
- Temperature scaling (T = 1.183) lowered test NLL 0.727 → 0.717 and Brier 0.436 → 0.432, but ECE rose 0.0979 → 0.1009. Calibration is not a monotone improvement in every metric, and 120 test samples are a small sample.
- Split-conformal at nominal 0.90 measured 0.908 empirical coverage with mean set size 1.80 on 120 test samples.
- Not established: OOD/unbound detection, the decision head and JSON-schema output, ONNX/Rust parity, latency, and peak RAM. No such result is claimed.
- This snapshot contains no attention implementation and no `jeumpa-aceh` crate. Earlier drafts of this file said otherwise; that was wrong and is corrected here. The GitLab and Codeberg mirrors could not be read during this change, so their contents are not asserted either way.

## Architecture at a glance

```
structured input
    ↓
codec / feature encoder
    ↓
probabilistic predictor → raw distribution
    ↓
calibration
    ↓
uncertainty + conformal prediction
    ↓
decision head + abstain policy
    ↓
validated structured output
```

The predictor estimates outcomes. Calibration evaluates probability reliability. Conformal prediction produces a set of plausible labels under its stated assumptions. The decision head applies the question or policy. A risk gate can reject unsafe downstream actions. These responsibilities must not be collapsed into one opaque confidence score.

## Roadmap

One phase, one gate. A gate passes only when all five exist: green tests, metrics in `runs/<session>/metrics.json`, a written `USABLE.md`, the result explained to the owner, and evidence in the commit message.

| Phase | Content | State |
|---|---|---|
| 0 · Foundation | tensor, ops, Linear/MLP, XOR baseline | **passed** |
| 1 · Probability baseline | binary/multiclass distributions, logistic baseline, small MLP, Brier/NLL | **passed (synthetic task)** |
| 2 · Calibration & uncertainty | temperature scaling, ECE, reliability, conformal, abstain, OOD | partial: calibration, conformal, abstain measured; OOD pending |
| 3 · Rust inference | ONNX export/load, parity, replay, latency/RAM | planned |
| 4 · Hierarchical models | NCM/residual VQ and early exit, only if benchmark-justified | optional research |
| 5 · Domain extension | time-series/market distributions, backtester, anti-leakage, risk gate | planned |
| 6 · Serving | structured API, CLI; WASM after runtime stability | planned |
| 7 · Agent tools | sandbox, diff review, audit log | deferred |

Detailed tasks: [`TODO.md`](TODO.md). Gate definitions: [`docs/criteria.md`](docs/criteria.md). Decision history: [`docs/adr/`](docs/adr/).

## Repository

```
crates/jeumpa-core/      tensors · numeric ops · deterministic primitives
crates/jeumpa-decide/    probability · calibration · conformal · decisions
crates/jeumpa-ncm/       optional hierarchical codec/predictor inference
crates/jeumpa-market/    time-series adapters · backtest · risk gate
crates/jeumpa-serve/     structured API · CLI · later WASM
crates/jeumpa-aceh/      offline Acehnese detection and lexicon
train/                   Python ONLY for training and evaluation (ADR-0002)
docs/                    architecture · design · criteria · ADR · i18n
configs/ schemas/        model/data configs · validated output schemas
runs/                    experiment evidence and metrics
assets/ scripts/         illustrations · benchmark · verification · mirror sync
```

## Engineering rules

- Rust for core, inference, and serving. Python only under `train/`. ONNX is the interchange format.
- The v1 decision path does not require an LLM or network access.
- Training is offline from production inference. No silent online weight updates.
- No number without reproducible evidence in `runs/`.
- Keep train, model-selection, probability-calibration, conformal-calibration, and final test data separate.
- No live-money execution or automatic transactions. A prediction is not an order.

Full rules: [`AGENTS.md`](AGENTS.md). Contribution flow: [`CONTRIBUTING.md`](CONTRIBUTING.md).

## Licence and credit

Apache-2.0 — see [`LICENSE`](LICENSE).

Built by **Mulky Malikul Dhaher**. Bungong Jeumpa, the flower of Aceh.
