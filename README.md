<p align="center">
  <img src="assets/banner.svg" alt="Jeumpa — predictive · concept · decision" width="100%">
</p>

<h1 align="center">Jeumpa</h1>

<p align="center"><b>A small decision engine. CPU only. Offline. No server, no account.</b></p>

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

Jeumpa takes a state — text, market numbers, an image — and returns something code can use: a choice, a score, or a probability, with a confidence level. It is not a chatbot. It does not write prose.

When the input is outside what the model has seen, it answers **"I don't know"**. That is a valid output, not a failure.

## Hard limits

| Limit | Value | State |
|---|---|---|
| Core model | ≤ 40M parameters | enforced by tests from Phase 1 |
| Fast path, no LLM | < 500 ms on 8 GB CPU | target |
| Calibration | ECE < 0.15 | target |
| Peak RAM | < 1.5 GB | target |
| Network inside `jeumpa-core` | zero | enforced |
| `unsafe` | none in v1 | enforced |

## Status

Phase 0 (foundation) passed its gate. Everything after it is still a plan.

Measured, from `runs/000-baseline/metrics.json`: XOR task, 2000 epochs, learning rate 0.5, seed 42, 17 parameters, final loss `4.83e-13`, max absolute error `8.34e-7`.

Not measured: latency, RAM, ECE, any language-model result. Do not quote a number that is not in `runs/`.

## Quick start

```bash
cargo test                                      # numeric tests for tensor and ops
cargo run -p jeumpa-core --example xor_baseline  # prints the metrics as JSON
./scripts/verify.sh                             # fmt + clippy + test
```

Needs Rust stable. Nothing touches the network.

## Roadmap

One phase, one gate. A gate passes only when all five exist: green tests, numbers in `runs/<session>/metrics.json`, a written `USABLE.md`, the result explained to the owner, and the numbers in the commit message.

| Phase | Content | Gate |
|---|---|---|
| 0 · Foundation | tensor, ops, Linear/MLP, XOR, runner skeleton | **passed** |
| 1 · Transformer | attention ✓, multi-head ✓, RoPE ✓, character LM, `replay.rs` | open |
| 2 · Quantisation | Q4_0 dequantisation, ternary kernel, three-format comparison | open |
| 3 · Decision engine | choice · score · noul heads, temperature scaling, conformal, abstain, script router, ONNX loader | open |
| 4 · NCM | residual VQ tokeniser, block-diagonal generator, 12-step sampler, Rust inference | open |
| 5 · Hierarchical | heads reading mid-layer codes, early exit through conformal | open |
| 6 · Market | Kronos-small port, backtester, anti-leakage tests, risk gate | open |
| 7 · Serve | OpenAI-compatible axum API, ONNX export, WASM | open |
| 8 · Agent | sandboxed tool loop, diff review, audit log | open |

Item-by-item detail: [`TODO.md`](TODO.md). Gate criteria: [`docs/criteria.md`](docs/criteria.md).

## Repository

```
crates/jeumpa-core/      tensor · ops · quantisation · determinism
crates/jeumpa-decide/    decision heads · calibration · conformal · router
crates/jeumpa-ncm/       tokeniser + generator (inference)
crates/jeumpa-market/    Kronos · backtester · risk gate
crates/jeumpa-serve/     OpenAI-compatible API · CLI · WASM
crates/jeumpa-aceh/      Bahasa Aceh detection · lexicon · offline (ADR-0004)
train/                   Python lives ONLY here (ADR-0002)
docs/                    architecture · design · criteria · ADR · i18n
configs/ schemas/        model and dataset configs · JSON output schemas
runs/                    one directory per experiment, numbers only
assets/ scripts/         illustrations · bench.sh · verify.sh · sync-remotes.sh
```

## One Jeumpa

The older `jeumpallm` was a free-LLM provider gateway: 30+ providers,
an HTTP server, network on every path. It could not live beside this
repository without breaking the charter, so it is archived and only its
offline Aceh language module survives — lexicon, detection, suffix rules
in `crates/jeumpa-aceh`, with no dependencies. Reason and full list of
what was left behind: [ADR-0004](docs/adr/0004-modul-bahasa-aceh.md).

## Docs

[architecture](docs/architecture.md) · [design](docs/design.md) · [blueprint](docs/blueprint.md) · [criteria](docs/criteria.md) · [api](docs/api.md) · [data](docs/data.md) · [testing](docs/testing.md) · [security](docs/security.md) · [ops-kaggle](docs/ops-kaggle.md) · [glossary](docs/glossary.md) · [mirrors](docs/mirrors.md) · [ADR](docs/adr/)

## Rules

- Rust for the core. Python only in `train/`. The contract between them is ONNX.
- No number without evidence in `runs/`.
- No network, no server, no account on the core path.
- No real money, no automatic execution.

Full rules: [`AGENTS.md`](AGENTS.md). Contribution flow: [`CONTRIBUTING.md`](CONTRIBUTING.md).

## Licence and credit

Apache-2.0 — see [`LICENSE`](LICENSE).

Built by **Mulky Malikul Dhaher**. Bungong Jeumpa, the flower of Aceh.
