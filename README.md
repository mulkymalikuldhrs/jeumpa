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
| Fast inference path | < 500 ms on 8 GB CPU | measured on a smaller host: p95 0.0136 ms (linear) and 0.0698 ms (MLP) per 57-row batch on 2 vCPU/4 GiB, 62/530 parameters (`runs/006-replay-latency-offline/`); not measured on the 8 GB reference device |
| Calibration | ECE < 0.15 | measured 10-seed mean 0.103 (synthetic) and 0.039 (WDBC) on test, 15 equal-width bins |
| Peak RAM | < 1.5 GB | measured 5,524 KB (linear) and 6,176 KB (MLP) `VmRSS` on the same host; not measured on the 8 GB reference device |
| Network inside `jeumpa-core` | zero | enforced by architecture/review |
| `unsafe` | none in v1 | project rule |

Parameter count includes every learned neural component loaded for one inference configuration: encoder, predictor, and learned heads. Quantization changes storage precision, not the parameter count.

## Use it now

This snapshot ships one server binary, `jeumpa-serve`, with two modes:
`predict` returns probabilities and a class, `decide` returns a decision
object checked against `schemas/decision.schema.json`. Both work on the
command line and over HTTP. A second binary, `jeumpa-agent`, proposes file
changes inside one directory, writes a diff for review, and records every
step in a hash-chained audit log.

Gates 0–3 and 6 pass with the written limits, and the Gate 7 skeleton
passes with its limits. Gates 4 and 5 stay open because their evidence is
negative or missing. Read `docs/criteria.md` for the exact wording, and
`docs/release.md` for the release checklist.

Everything here runs offline and needs only a Rust toolchain:

```bash
cargo test --all                                               # every test
./scripts/verify.sh                                            # fmt, clippy, tests, docs
cargo run --release -p jeumpa-core   --example xor_baseline     # Gate 0
cargo run --release -p jeumpa-decide --example wdbc_baseline    # Gates 1–2
./scripts/gate3.sh                                             # parity, replay, latency
```

The CLI loads a committed bundle and scores one raw feature row:

```bash
# one JSON line with the 30 numbers of the first WDBC row
printf '{"features":[%s]}\n' "$(sed -n 2p data/wdbc/wdbc.csv | cut -d, -f2-)" \
  | cargo run --release -p jeumpa-serve -- predict --bundle runs/002-wdbc-baseline
```

It prints one JSON line with `probabilities`, `prediction`, and
`prediction_index`, reads the line from standard input when `--json` is
absent, and exits 2 on bad input. It needs no network.

The CLI path has measured latency in `runs/021-cli-latency/`. On a 4 vCPU,
8 GiB Linux sandbox (gVisor) with the 62-parameter WDBC bundle, loading the
bundle took 0.082 ms at p50 (p95 0.119 ms), one `predict` row 0.0038 ms,
one `decide` row 0.0257 ms, and one full process 3.19 ms (`predict`) or
3.30 ms (`decide`) at p50, with up to ±0.7 ms between three runs. This is
not the host of `runs/006-replay-latency-offline/` (2 vCPU, 4 GiB), so
compare the shape, not the absolute numbers, and use the range rather than
one process figure.

Self-training runs offline and does not change the served model by itself.
`./scripts/self-train.sh` builds a replay dataset from interactions, labels
confident unlabelled rows with the current model's own prediction (top
probability ≥ 0.90), retrains a candidate softmax regression, exports it to
ONNX, and promotes it only when it beats the served bundle on held-out real
labels: lower Brier and NLL, ECE below 0.15. The first run
(`runs/028-self-training/`) held the candidate: on the 57 WDBC test rows the
served bundle scored Brier 0.0198 / NLL 0.0291 / ECE 0.0184 and the candidate
0.0231 / 0.0325 / 0.0180, with accuracy 0.9825 for both. So the served bundle
stays `runs/002-wdbc-baseline`; see `docs/self-training.md`.

The same prediction is available over HTTP:

```bash
cargo run --release -p jeumpa-serve -- serve \
  --bundle runs/002-wdbc-baseline --addr 127.0.0.1:8080
curl -X POST --data-binary "$(printf '{"features":[%s]}' \
  "$(sed -n 2p data/wdbc/wdbc.csv | cut -d, -f2-)")" \
  http://127.0.0.1:8080/predict
```

`POST /predict` takes one JSON line and returns one JSON object, the same
object the CLI prints. Bad input returns 400 with an `error` field. The
server uses only the standard library and makes no outgoing connection.

Before you put the server on a host that other machines can reach, add a
key. It is one shared key, not per-user accounts:

```bash
cargo run --release -p jeumpa-serve -- serve \
  --bundle runs/002-wdbc-baseline --addr 0.0.0.0:8080 \
  --api-key "$(cat key.txt)"
curl -X POST -H "Authorization: Bearer $(cat key.txt)" --data-binary \
  '{"features": [...]}' http://127.0.0.1:8080/predict
```

Without `--api-key` (or `JEUMPA_API_KEY`), the endpoint stays open as before.
With a key, every path except `GET /health` needs
`Authorization: Bearer <key>` or `X-API-Key: <key>`, and a missing or wrong
key returns 401.

Existing tools can call the same prediction through their own protocol:
`POST /v1/chat/completions` and `POST /v1/completions` (OpenAI, vLLM,
llama.cpp), `POST /v1/messages` (Anthropic), `POST /api/chat`, `POST /api/generate`,
`GET /api/tags`, `HEAD /`, `GET /api/version`, `POST /api/show` (Ollama),
and `POST /v1/systemone` (Kev, Jev). Each one reads the JSON
line from the prompt or the user message and answers with the class name.
This is not a language model: it does not generate free text. Setup,
Docker, systemd, and per-protocol examples are in
[`docs/deploy.md`](docs/deploy.md). Working configs for opencode,
NullClaw, and ZeroClaw are in [`docs/integrations.md`](docs/integrations.md).

## Ship it

The current release is **0.4.0** (`git tag v0.4.0`). Build the release
binaries, run the checks, then start the server:

```bash
cargo build --release -p jeumpa-serve -p jeumpa-agent
./scripts/verify.sh                         # fmt, clippy, all tests, MSRV
./scripts/self-train.sh                     # offline self-training with a held-out gate
FEATURES="$(sed -n 2p data/wdbc/wdbc.csv | cut -d, -f2-)"
./target/release/jeumpa-serve decide --bundle runs/002-wdbc-baseline \
  --json "{\"features\":[$FEATURES]}"
./target/release/jeumpa-serve serve --bundle runs/002-wdbc-baseline --addr 127.0.0.1:8080
curl -s http://127.0.0.1:8080/health
```

Docker builds the same binary into a small image:

```bash
docker build -t jeumpa-serve .
docker run --rm -p 8080:8080 jeumpa-serve
```

The sandboxed agent runs like this:

```bash
./target/release/jeumpa-agent plan   --root ./work --plan plan.json --out plan.diff
./target/release/jeumpa-agent review --root ./work --txn txn-0001 --approve --reviewer alice
./target/release/jeumpa-agent apply  --root ./work --txn txn-0001
./target/release/jeumpa-agent audit  --root ./work
```

Before a release: `./scripts/verify.sh`, one evidence run per changed gate,
and `docs/release.md`. Deploy details: `docs/deploy.md`. Mirror sync:
`scripts/sync-remotes.sh` and `docs/mirrors.md`.

## Documentation map

| File | Content |
|---|---|
| `docs/criteria.md` | gate definitions and the evidence for each gate |
| `docs/release.md` | release checklist, artefacts, limits, tag steps |
| `docs/testing.md` | test levels, metric definitions, all scripts |
| `docs/deploy.md` | host, Docker, systemd, and route reference |
| `docs/self-training.md` | offline self-training loop, promotion gate, and its limits |
| `docs/api.md` | request and response contract for the decision path |
| `docs/architecture.md` | crates and data flow |
| `docs/security.md` | threat model and operating limits |
| `docs/mirrors.md` | how the three hosts are read and synchronized |
| `docs/adr/` | architecture decisions, one file per decision |
| `TODO.md` | open tasks, gate by gate |
| `CHANGELOG.md` | what changed, release by release |
| `AGENTS.md` | project rules for people and automated agents |
| `CONTRIBUTING.md` | how to contribute, pull request steps, review rules |
| `CODE_OF_CONDUCT.md` | how we talk to each other |
| `CONTRIBUTORS.md` | people who maintain and improve the project |
| `.github/` | pull request and issue templates, CI workflow |

Each example rewrites its own `runs/<session>/metrics.json`. On
2026-12-10 the two examples above reproduced the committed files with no
diff. `./scripts/gate3.sh` also needs the pinned data under `data/`.
`./scripts/sync-remotes.sh main --check` reports mirror drift and needs
`GH_TOKEN`, `GL_TOKEN`, and `CB_TOKEN` in the environment. Command list:
[`docs/testing.md`](docs/testing.md).

## Current status

- **Phase 0 — numerical foundation: passed.** Matrix operations, a deterministic RNG, SHA-256, dense layers, and an MLP with hand-written backprop and gradient checks are implemented in `jeumpa-core`.
- **Phase 1 — probability baseline: passed on a synthetic task and on real data.** Prior, softmax regression, and a small MLP are compared in `runs/001-probability-baseline/metrics.json` (synthetic) and `runs/002-wdbc-baseline/metrics.json` (WDBC, UCI ID 17, CC BY 4.0, 569 samples, 30 features), both with Brier, NLL, accuracy, confusion matrix, five-way splits, and a measured ECE.
- The XOR baseline is measured in `runs/000-baseline/metrics.json`: 2,000 epochs, learning rate 0.5, seed 42, 17 parameters, 4/4 correct. The final error is exactly zero at `f32` precision because tanh saturated; that is an artifact of a four-point task, not an accuracy claim.
- The synthetic task has a hard accuracy ceiling. Its three centres sit about 1.85 standard deviations apart, so the Bayes classifier itself reaches only 0.7165 (nearest-centre Monte Carlo, 200,000 samples, `runs/018-bayes-ceiling/`). The measured 10-seed mean of 0.7175 is at that ceiling, not below it, and no model can pass 0.72 on this task without changing the data. A 1.4× wider separation would raise the ceiling to 0.8339 and 2× to 0.9413; that is a new dataset, not a better model. The real-data task is the accuracy claim: WDBC averages 0.9667 over 10 seeds.
- On the synthetic baseline the selected model is softmax regression, not the MLP: seed 1337 gave test accuracy 0.675 vs 0.625 and NLL 0.727 vs 0.858. A 10-seed sweep (`runs/004-seed-sweep/`) shows what a single seed hides: synthetic accuracy spans 0.625–0.817 (mean 0.718, population SD 0.054), validation picked softmax regression in 10/10 seeds, and its NLL beat the MLP in 9/10. Per-metric variance is in `summary.json`: NLL SD 0.076 synthetic and 0.096 on WDBC (where the range is 0.008–0.348), ECE SD about 0.016 on both, and conformal-coverage SD 0.032 and 0.049. On WDBC the same sweep picked softmax regression in 6/10 seeds and the MLP in 4/10, with equal mean accuracy (0.965); their means differ only on NLL (0.119 vs 0.185). A paired bootstrap over seeds — logistic minus MLP on the same split, 10,000 resamples, `paired_logistic_vs_mlp` in `summary.json` — puts the synthetic difference at +0.034 accuracy (95 % CI 0.015–0.052) and −0.101 NLL (−0.146 to −0.059), and the WDBC difference at 0.000 accuracy (−0.007 to 0.007) and −0.066 NLL (−0.104 to −0.028). So logistic really is the better of the two on NLL for both tasks and on accuracy only on the synthetic one; the equal WDBC accuracy is a tie, not a win. A larger model was not automatically better, but "always selected" holds only on the synthetic task.
- WDBC is a much easier task, and its 57-sample test split gives roughly ±3.5 percentage points at 95%. Across 10 seeds its test accuracy ranges 0.912–1.000. Raw accuracy is not comparable across the two runs; only the pipeline and the model-selection pattern are.
- Temperature scaling (T = 1.183) lowered test NLL 0.727 → 0.717 and Brier 0.436 → 0.432, but ECE rose 0.0979 → 0.1009. Calibration is not a monotone improvement in every metric, and 120 test samples are a small sample. The 10-seed sweep confirms the direction: temperature lowered NLL on 8/10 synthetic and 8/10 WDBC seeds, but mean ECE rose on both tasks (0.0986 → 0.1026 and 0.0365 → 0.0386), so calibration is not an ECE improvement in general. That mean shift (+0.004 and +0.002) is smaller than the seed-to-seed SD of ECE (0.017 and 0.016), so even the 10-seed average does not establish a direction.
- Split-conformal at nominal 0.90 measured 0.908 coverage with mean set size 1.80 on the synthetic test split. On WDBC it measured 0.895 coverage and 6 of 57 sets were empty; the policy now treats an empty set as an abstention, so it abstained on those 6 and its selective risk on the 51 answered samples is 0. The max-probability-only result (57 answered, selective risk 0.018) is kept beside it for comparison. Across 10 seeds, WDBC coverage ranged 0.790–0.982 with 0–11 empty sets per split, and synthetic coverage 0.833–0.933, so both are consistent with nominal 0.90 only up to sampling noise.
- The 10-seed means carry 95 % percentile-bootstrap intervals (10,000 resamples, fixed PRNG seed, seed/split as the resampling unit; methods and caveats in `runs/004-seed-sweep/REPORT.md`). Synthetic: accuracy 0.718 (0.685–0.751), NLL 0.671 (0.624–0.717), calibrated ECE 0.103 (0.093–0.113), coverage 0.897 (0.876–0.916). WDBC: accuracy 0.967 (0.951–0.981), NLL 0.146 (0.088–0.206), ECE 0.039 (0.029–0.048), coverage 0.916 (0.883–0.942). These intervals describe only the 10 splits that were run. A repeated 5-fold × 5-repeat sweep on a fixed dataset (`runs/014-repeated-kfold/`) measures the split variance the bootstrap misses: it is about the same for accuracy (width ratio 1.02 synthetic, 1.37 WDBC), 1.4–1.6× wider for NLL, and 2.1–2.5× wider for calibrated ECE and conformal coverage. So quote those last two with roughly double the width above when the claim is about the procedure rather than the ten seeds, and note the run's nested splits train on fewer samples so its means are not a drop-in replacement. The WDBC NLL interval is still too wide for cross-study comparison.
- Phase 5 is measured on the pinned Bitstamp 1-minute dataset: 7,852,603 rows, 6,540,184 kept after dropping zero-volume flat bars, a chronological year split (train 2012–2018, then 2019 / 2020 / 2021, test 2022–2026) with a one-day embargo, and six anti-lookahead checks that all pass, including features that stay unchanged when every later close is multiplied by 3 (`runs/015-phase5-split/`). A prior/logistic baseline is in `runs/019-phase5-baseline/`; Kronos/Kev comparators are in `runs/020-kronos-comparison/`, `runs/026-kronos-1440/`, and `runs/027-kev-1440/`. The backtest in `runs/030-phase5-backtest/` adds fee 20 bps + spread 1 bps + slippage 5 bps per side and one-bar latency, selects the threshold on validation, and reports Brier/NLL/ECE/accuracy per test year with drift and failure flags. With base costs the net return sum is negative at all three horizons (−0.4518 / −0.6104 / −0.3400 for 5 / 60 / 1,440 minutes); even with zero cost and zero latency, 1,440 minutes is negative (−0.0476). The pure risk gate (`jeumpa_market::risk`) is available as a library with unit tests, but it is not connected to live execution; Gate 5 stays open because coverage, prediction-set size, abstention, and temperature scaling are not measured for the time-series task.
- Reliability bin counts, mean confidence, and per-bin accuracy are stored in `metrics.json` for before and after calibration on both runs.
- OOD/unbound baseline: two transparent detectors (unconfidence, standardised-feature RMS) with thresholds fixed on validation at 5% false positives. On the 57-sample test split they flagged 6 (10.5%) and 4 (7.0%) samples. On a real external cohort — WDBC Prognostic (UCI ID 16, CC BY 4.0), same 30 nucleus features, different patients — 156 of 198 rows repeat a WDBC feature vector and are dropped at evaluation time, leaving 42 cases. The confidence detector caught 2 of 42 (FNR 0.952) and the feature-RMS detector 6 of 42 (FNR 0.857): on genuine, same-schema distribution shift both detectors are close to blind, unlike the extreme synthetic corruptions they replaced. Across 10 seeds the external-set detection rate is 0–4.8% for confidence and 4.8–26.2% for feature RMS.
- Not established: a time-series/market model (Gate 5), a hierarchical model that beats the baseline (Gate 4), OOD detection strong enough to act on, and production serving. `jeumpa-serve` validates its decision output against `schemas/decision.schema.json` and passes the offline isolation test (`runs/022-decision-offline/`), but it serves each connection on its own thread with no cap on concurrent connections, has no TLS, per-user accounts, or rate limit (it does take an optional
shared API key), and is measured on one 62-parameter bundle and one host. Cross-process replay, latency, peak RAM, and the Phase 3 offline test are in `runs/006-replay-latency-offline/`; CLI latency is in `runs/021-cli-latency/`.
- This snapshot contains no attention implementation and no `jeumpa-aceh` crate. Earlier drafts of this file said otherwise; that was wrong and is corrected here. On 2026-12-13 the 0.2.0 commit and tag `v0.2.0` were pushed and read back with `git ls-remote` on GitHub, Codeberg, and GitLab at the same commit; every push was a fast-forward and no force push was used. The earlier read on 2026-12-10 also agreed. The branch `gate3-replay-offline` was read the same day with `git ls-remote` and was `414da23` on GitHub, GitLab, Codeberg, and `origin` — the same commit the local ref holds, and an ancestor of `main`. Read the hashes again before quoting them (`docs/mirrors.md`).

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
| 1 · Probability baseline | binary/multiclass distributions, logistic baseline, small MLP, Brier/NLL | **passed (synthetic + real WDBC)** |
| 2 · Calibration & uncertainty | temperature scaling, ECE, reliability, conformal, abstain, OOD | **passed with stated limits**: all measured; OOD measured on a real external cohort, where both detectors have high false-negative rates |
| 3 · Rust inference | ONNX contract/export/load, Python↔Rust parity, replay, latency/RAM | **passed with stated limits**: contract/export/parity for linear and MLP, cross-process replay identical, p95 0.014/0.070 ms and ~6 MB resident RAM, offline replay identical. Measured on a 2 vCPU/4 GiB host, small graphs only |
| 4 · Hierarchical models | NCM/residual VQ and early exit, only if benchmark-justified | optional research: Stage A measured (`runs/008-ncm-tokenizer/`); Stage B coarse-to-fine and early exit measured on 10 seeds and **stopped** — NLL 0.751/0.228 vs 0.671/0.119 for the Gate 1 baseline, so Gate 4 stays open. Canonical evidence: `runs/004-ncm-baseline/` (the 2026-12-06 rerun at the path ADR-0006 §7 requires). `runs/009-ncm-baseline/` keeps the 2026-12-05 first run as a record; its per-seed numbers are identical and only `session`, latency and session metadata differ. The codebook size sweep (`runs/016-codebook-size-sweep/`) lowers test MSE at every step in 10/10 seeds (13.49 at 1 level × 8 entries to 5.28 at 3 × 32, 2,880 parameters), but reward per parameter falls about 23×, and 3 levels × 8 entries (720 parameters, MSE 7.65) beats 1 level × 32 entries (960 parameters, MSE 10.66). The class probe (`runs/017-tokenization-probe/`) keeps accuracy 0.9509 against 0.9649 on raw features, but NLL worsens to 0.201 from 0.119 and Brier to 0.083 from 0.055 |
| 5 · Domain extension | time-series/market distributions, backtester, anti-leakage, risk gate | **in progress**: target, horizon (5/60/1,440 minutes), chronological split with a one-day embargo (`runs/015-phase5-split/`), logistic baseline (`runs/019-phase5-baseline/`), and a costed backtest with per-year metrics and drift/failure flags (`runs/030-phase5-backtest/`) are measured; base costs make the net return negative at all horizons. The pure risk gate (`jeumpa_market::risk`) exists as a library; Gate 5 stays open because coverage, abstention, and temperature scaling are not measured |
| 6 · Serving | structured API, CLI; WASM after runtime stability | **passed with stated limits**: `jeumpa-serve predict` and `POST /predict` load a bundle and score one JSON row; `decide` and `POST /decision` emit a decision object checked against `schemas/decision.schema.json` (77 tests, four over real sockets, including two concurrent requests); the decision path runs under `unshare -rn` (`runs/022-decision-offline/`). The `state`/`question` envelope, a cap on concurrent connections, TLS, per-user accounts, rate limits, and WASM are not done (a shared API key is available) |
| 7 · Agent tools | sandbox, diff review, audit log, action loop | **skeleton passed with stated limits**: `jeumpa-agent` restricts one root directory, turns every change into a unified diff, refuses to apply without an approved review, and keeps a SHA-256 hash-chained audit log (`runs/023-agent-sandbox/`). A rule-based action loop picks propose, review, apply or stop from the audit log, resumes without repeating plans, and approves only paths under `--allow` and changes under a byte limit (`runs/024-action-loop/`, 34 tests). The sandbox limits the library, not the kernel; review is a recorded name; the selector is rules, not a trained model. The Phase 6 decision path is unchanged |

Detailed tasks: [`TODO.md`](TODO.md). Gate definitions: [`docs/criteria.md`](docs/criteria.md). Decision history: [`docs/adr/`](docs/adr/).

## Repository

```
crates/jeumpa-core/      tensors · numeric ops · deterministic primitives
crates/jeumpa-decide/    probability · calibration · conformal · decisions
crates/jeumpa-ncm/       residual-VQ tokenizer + stage-B predictor (measured, stopped)
crates/jeumpa-market/    time-series split · anti-lookahead · backtest cost helpers · pure risk gate
crates/jeumpa-serve/     CLI predict + HTTP: /predict, OpenAI, Anthropic, Ollama, System One shapes
crates/jeumpa-agent/     sandbox · unified diff · review · audit log · rule-based action loop (Gate 7 skeleton)
train/                   Python ONLY for training and evaluation (ADR-0002)
docs/                    architecture · design · criteria · ADR · i18n
configs/ schemas/        model/data configs · validated output schemas
data/                    small licensed datasets with recorded provenance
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

Full rules: [`AGENTS.md`](AGENTS.md).

## Contributing

Contributions are welcome: code, tests, docs, translations, bug reports, and
measured negative results. Read [`CONTRIBUTING.md`](CONTRIBUTING.md) for the
full steps and [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md) for how we talk to
each other.

Small fix or new feature:

1. Open an issue for a large change, or go straight to a pull request for a
   small fix.
2. Fork the repo and create a branch from `main`
   (`git checkout -b feat/short-name`).
3. Make the change and add or update tests when behavior changes.
4. Run `./scripts/verify.sh`.
5. Commit with `type(scope): summary`, push your branch, and open a pull
   request against `main` using the template in
   [`.github/PULL_REQUEST_TEMPLATE.md`](.github/PULL_REQUEST_TEMPLATE.md).

A pull request is ready when `cargo fmt --check`, `cargo clippy --all-targets
-- -D warnings`, and `cargo test --all` pass, claims have evidence under
`runs/`, and no credentials, raw data, or large models are committed. CI runs
the same checks. Contributors are listed in
[`CONTRIBUTORS.md`](CONTRIBUTORS.md) after their first merged pull request.

## Licence and credit

Apache-2.0 — see [`LICENSE`](LICENSE).

Built by **Mulky Malikul Dhaher**. Bungong Jeumpa, the flower of Aceh.
