# Jeumpa — Probability-first

Jeumpa は、小規模な確率予測・構造化意思決定エンジンです。構造化入力から、
確率分布、不確実性、prediction set、機械可読な判断を返します。
**チャットボットではありません。** 生成言語は中核製品でも、v1 の
意思決定経路の前提条件でもありません。

証拠が不足している場合や入力がサポート分布の外にある場合、Jeumpa は
**abstain**（「わからない」）を返せます。棄権は正当な出力です。

## 方針

**Probability-first。総パラメータ上限は 4,000 万。**

4,000 万は、1 つの推論構成で同時にロードされる encoder・predictor・
learned head の合計上限です。目標サイズでも、コンポーネントごとの
別枠でもありません。最初の有用なモデルは上限よりずっと小さいべきです。

1. 数値基盤と透明な確率 baseline
2. 確率評価、calibration、uncertainty、conformal、abstain
3. Rust inference と Python → ONNX → Rust parity
4. held-out で効果が実証された場合のみ NCM/hierarchical
5. time-series/market などの domain extension
6. core 安定後の serving と sandboxed tools

attention と hierarchical モデルは研究オプションのままで、確率エンジンの
前提条件ではありません。

## 制約と状態

| 制約 | 値 | 状態 |
|---|---:|---|
| 1 構成で同時にロードする neural parameters | ≤40M | テストで強制するハード上限 |
| CPU 8GB inference | <500 ms | 小さいホストで測定済み：p95 0.0136 ms（linear）/ 0.0698 ms（MLP）、57 行バッチ、2 vCPU/4 GiB。8 GB 参考機では未測定 |
| Calibration ECE | <0.15 | 10 seed 平均で 0.103（合成）と 0.039（WDBC）を実測、等幅 15 bin（seed 1337 は 0.101/0.018） |
| Peak RAM | <1.5 GB | 5,524 KB / 6,176 KB VmRSS を測定（同一ホスト）。8 GB 参考機では未測定 |
| `jeumpa-core` network | 0 | 設計ルール |
| `unsafe` | v1 では使用しない | プロジェクトルール |

## 現在の状態

- **Phase 0（数値基盤）は合格済み。** `jeumpa-core` に行列演算、
  決定論的 RNG、SHA-256、dense layer、手書き backprop と勾配チェック付き
  MLP を実装しました。
- **Phase 1（確率 baseline）は合成タスクで合格。** prior、softmax
  regression、small MLP を `runs/001-probability-baseline/metrics.json`
  で比較し、Brier、NLL、accuracy、confusion matrix、5 方向 split、
  実測 ECE を記録しています。
- XOR の証拠は `runs/000-baseline/metrics.json`：2,000 epoch、
  learning rate 0.5、seed 42、17 パラメータ、4/4 正解。最終誤差が
  `f32` でちょうどゼロなのは tanh が飽和したためで、4 点タスクの
  産物であり精度の主張ではありません。
- 合成 baseline で選ばれたのは MLP ではなく softmax regression です：
  test accuracy 0.675 対 0.625、NLL 0.727 対 0.858。大きいモデルが
  自動的に良いわけではありませんでした。10 seed
  （`runs/004-seed-sweep/`）では選択モデルの accuracy が平均 0.7175
  （0.6250–0.8167）、NLL 0.6709 で、validation は 10/10 seed で softmax
  regression を選択し、NLL は 0.6709 対 MLP 0.7716 でした。この合成
  タスクには精度の上限があります。クラス中心の距離は約 1.85 標準偏差
  しかないため、Bayes 分類器でも 0.7165 です
  （`runs/018-bayes-ceiling/`）。平均 0.7175 はすでにその上限にあり、
  データを変えなければ 0.72 を超えるモデルはありません。
- Temperature scaling（T = 1.183）で test NLL 0.727 → 0.717、
  Brier 0.436 → 0.432 に下がりましたが、ECE は 0.0979 → 0.1009 に
  上昇しました。calibration はすべての指標を単調に改善するものでは
  なく、120 個の test サンプルは小さい標本です。10 seed では T 平均
  1.039（0.847–1.187）、NLL は 8/10 seed で 0.6709 → 0.6650 に下がる
  一方、ECE は 0.0986 → 0.1026 に上昇しました。+0.004 の変化は seed 間
  SD（0.017）より小さく、方向は断定できません。
- Split-conformal（nominal 0.90）は coverage 0.908、平均 set サイズ
  1.80 を実測（120 test サンプル）。10 seed では coverage 0.8967
  （0.8333–0.9333）、set 1.615 で、4/10 seed が nominal を下回りました。
- **Phase 1 は実データでも再実行しました。** WDBC（UCI ID 17、CC BY 4.0、
  569 サンプル、30 特徴）で test accuracy は logistic 0.982、MLP 0.965、
  NLL は 0.0484 対 0.0930 で、再び logistic が選ばれました。
  Temperature T = 0.399 は確率を鋭くし、NLL 0.0291、ECE 0.0393 → 0.0184
  に改善しましたが、conformal は 57 test サンプル中 6 個が空集合でした。
  abstain policy は空集合を abstain として扱うため、6/57 が abstain し、
  回答した 51 件の selective risk は 0 です。
  詳細は `runs/002-wdbc-baseline/REPORT.md`。10 seed では accuracy
  0.9667（0.9123–1.0000）、NLL 0.1459。validation は logistic 6/10・
  MLP 4/10 を選び、平均 accuracy はどちらも 0.9649 で、差は NLL のみ
  （0.1189 対 0.1846）。T 平均 1.672（0.399–3.341）で NLL は 8/10 seed
  で 0.1459 → 0.1074 に下がりましたが、ECE は 0.0365 → 0.0386 に上昇。
  conformal coverage 0.9158（0.7895–0.9825）、split あたり空集合 0–11
  （平均 3.7）、2/10 seed が nominal 未満。abstain 6.5%（0–19.3%）、
  selective risk 0.0202、回答分の accuracy 0.9798。
- 10 seed 平均の 95% 信頼区間を percentile bootstrap で計算し（10,000 回
  リサンプル、seed/split を単位、再現可能）、`summary.json` に保存：
  合成 accuracy 0.718（0.685–0.751）、NLL 0.671（0.624–0.717）、ECE
  0.103（0.093–0.113）、coverage 0.897（0.876–0.916）。WDBC は
  accuracy 0.967（0.951–0.981）、NLL 0.146（0.088–0.206）、ECE 0.039
  （0.029–0.048）、coverage 0.916（0.883–0.942）。較正前の ECE の区間も計算しています：合成 0.099（0.088–0.109）、
  WDBC 0.037（0.027–0.047）。これらの区間は実行した 10 split のみを
  対象とし、母集団の保証ではありません。split 手続きの分散は
  5 分割 × 5 回の反復で別途測定済みです（`runs/014-repeated-kfold/`）：
  10 seed bootstrap は ECE と coverage で 2.1–2.5 倍狭くなります。
- 確立済み：decision head はライブラリとして存在し
  `schemas/decision.schema.json` を通過します。ONNX/Rust parity 1e-5、
  プロセス間 replay、latency、peak RAM は測定済みです
  （`runs/006-replay-latency-offline/`）。出力を decision schema で検証する
  ことは CLI `decide` と `POST /decision` で利用できます。未確立：
  time-series モデル。CLI 予測と小さな HTTP エンドポイントは
  `jeumpa-serve` で利用できます。
- reliability bins は `metrics.json` に保存しました。OOD/unbound は
  validation で false-positive 0.05 に閾値を固定：WDBC test では
  confidence 検出器が 6/57（FPR 0.105）、特徴距離が 4/57（0.070）。
  OOD 集合は実データ **WDBC Prognostic**（UCI ID 16、CC BY 4.0）で、
  同じ 30 個の細胞核特徴・別の患者集団・別のエンドポイントです。
  198 行のうち 156 行は WDBC の特徴ベクトルをそのまま繰り返すため
  評価時に除外し、42 例が残ります。confidence は 2/42（FNR 0.952）、
  特徴距離は 6/42（FNR 0.857）しか検出できません。10 seed では FPR 平均
  0.046/0.065 でした。外部検出率は合算で 0.029（seed ごとの範囲
  0–0.048）と 0.143（0.048–0.262）、FNR 0.971/0.857 です。実分布シフトではどちらの検出器もほぼ盲目です。
- このスナップショットに attention 実装はなく、`jeumpa-aceh` crate も
  ありません。以前の文書の記述はここで訂正します。`main` は 2026-12-10 に
  3 つのホストで読み、GitHub、Codeberg、GitLab が同じ commit を返しました。
  どの push も fast-forward で、force push は使っていません。branch
  `gate3-replay-offline` も同じ日に `git ls-remote` で読み、GitHub、GitLab、
  Codeberg、`origin` のすべてで `414da23` でした。ローカル ref と同じ
  commit で、`main` の ancestor です。これらの hash は引用する前に
  読み直してください（`docs/mirrors.md`）。

## 今すぐ使う

小さな CLI（`jeumpa-serve predict`）と小さな HTTP エンドポイント
（`POST /predict`）があります。schema 検証付きの decision API は
`decide` と `POST /decision` で利用でき、Gate 6 は明示した制限付きで
通過しています。動いているのは Rust ライブラリ、その CLI、そして
記録済み run を再現する例です。リリース手順は `docs/release.md`。以下のコマンドはすべて
offline で動き、Rust toolchain だけが必要です：

```bash
cargo test --all                                               # すべてのテスト
./scripts/verify.sh                                            # fmt、clippy、テスト、文書
cargo run --release -p jeumpa-core   --example xor_baseline     # Gate 0
cargo run --release -p jeumpa-decide --example wdbc_baseline    # Gate 1–2
./scripts/gate3.sh                                             # parity、replay、latency
```

CLI は固定済み bundle を読み、生の特徴 1 行を採点します：

```bash
# WDBC の 1 行目の 30 個の数値を含む JSON 1 行
printf '{"features":[%s]}\n' "$(sed -n 2p data/wdbc/wdbc.csv | cut -d, -f2-)" \
  | cargo run --release -p jeumpa-serve -- predict --bundle runs/002-wdbc-baseline
```

`probabilities`、`prediction`、`prediction_index` を含む JSON 1 行を
出力します。`--json` がない場合は標準入力から読み、不正な入力は終了
コード 2 で終わります。ネットワークは不要です。

CLI 経路の latency は `runs/021-cli-latency/` で測定済みです。4 vCPU・
8 GiB の Linux sandbox（gVisor）で 62 パラメータの WDBC bundle を使うと、
bundle のロードは p50 0.082 ms（p95 0.119 ms）、`predict` 1 行は
0.0038 ms、`decide` 1 行は 0.0257 ms、プロセス全体は p50 で 3.19 ms
（`predict`）または 3.30 ms（`decide`）で、3 回の実行間の差は最大
±0.7 ms でした。これは `runs/006-replay-latency-offline/` のホスト
（2 vCPU・4 GiB）ではないため、絶対値ではなく形を比較し、単一の
プロセス値ではなく範囲を使ってください。

Self-training はオフラインで動き、配信中のモデルを自分で書き換えません。
`./scripts/self-train.sh` はインタラクションから replay を作り、ラベルのない行の
うち現在のモデル自身の予測（上位確率 ≥ 0.90）だけを疑似ラベルとして使い、
候補の softmax regression を学習して ONNX にエクスポートし、ラベル付きの
ホールドアウトデータで現在の bundle を上回るときだけ昇格します：Brier と NLL
が下がり、ECE が 0.15 未満。最初の実行（`runs/028-self-training/`）は候補を
保留しました：WDBC のテスト 57 行で配信中 bundle は Brier 0.0198 / NLL 0.0291 /
ECE 0.0184、候補は 0.0231 / 0.0325 / 0.0180、精度はどちらも 0.9825 でした。
したがって配信中の bundle は `runs/002-wdbc-baseline` のままです。
[`docs/self-training.md`](../self-training.md) を参照してください。

同じ予測は HTTP でも使えます：

```bash
cargo run --release -p jeumpa-serve -- serve \
  --bundle runs/002-wdbc-baseline --addr 127.0.0.1:8080
curl -X POST --data-binary "$(printf '{"features":[%s]}' \
  "$(sed -n 2p data/wdbc/wdbc.csv | cut -d, -f2-)")" \
  http://127.0.0.1:8080/predict
```

`POST /predict` は JSON 1 行を受け取り、CLI と同じ JSON オブジェクトを
返します。不正な入力には 400 と `error` フィールドを返します。サーバーは
標準ライブラリだけを使い、外向き接続を開きません。

他のツールは自分のプロトコルで同じ予測を呼べます：
`POST /v1/chat/completions` と `POST /v1/completions`（OpenAI、vLLM、
llama.cpp）、`POST /v1/messages`（Anthropic）、`POST /api/chat`、
`POST /api/generate`、`GET /api/tags`（Ollama）、`POST /v1/systemone`
（System One、Kev/Jev）。いずれも prompt または
ユーザーメッセージから JSON 1 行を読み、クラス名で答えます。言語モデル
ではないため、自由なテキストは生成しません。導入、Docker、systemd、
各プロトコルの例は [`docs/deploy.md`](../deploy.md) にあります。
opencode、NullClaw、ZeroClaw の動作する設定は
[`docs/integrations.md`](../integrations.md) にあります。

各例は自分の `runs/<session>/metrics.json` を書き直します。2026-12-10 に
上の 2 つの例は commit 済みのファイルを差分なしで再現しました。
`./scripts/gate3.sh` も `data/` に固定したデータを必要とします。
`./scripts/sync-remotes.sh main --check` はミラーのずれを報告し、
環境の `GH_TOKEN`、`GL_TOKEN`、`CB_TOKEN` を必要とします。コマンド一覧：
[`docs/testing.md`](../testing.md)。

## アーキテクチャ

```
構造化入力
    ↓
codec / feature encoder
    ↓
probabilistic predictor
    ↓
calibration
    ↓
uncertainty + conformal prediction
    ↓
decision head + abstain policy
    ↓
検証済みの構造化出力
```

predictor が結果を推定し、calibration が確率の信頼性を評価し、
conformal が宣言した仮定の下で候補集合を作り、decision head が判断
ルールを適用し、risk gate が危険な下流動作を拒否できます。これらを
1 つの不透明な confidence スコアにまとめてはいけません。

## Roadmap

1 フェーズにつき 1 ゲート。ゲートは次の 5 つが揃ったときだけ合格です：
テストが緑、`runs/<session>/metrics.json` に指標、`USABLE.md` の
記述、所有者への説明、commit 内の証拠。

| Phase | 内容 | 状態 |
|---|---|---|
| 0 · Foundation | tensor、ops、Linear/MLP、XOR | **合格** |
| 1 · Probability baseline | binary/multiclass 分布、logistic baseline、small MLP、Brier/NLL | **合格（合成タスク + 実データ WDBC）** |
| 2 · Calibration & uncertainty | temperature scaling、ECE、reliability、conformal、abstain、OOD | **条件付き合格**：すべて実測済み。OOD は実在の外部コホートで測定したが、両検出器はまだ弱い（FNR 0.971/0.857） |
| 3 · Rust inference | ONNX、parity、replay、latency/RAM | **条件付き合格**：parity 1e-5、プロセス間 replay 一致、p95 0.0136/0.0698 ms、~6 MB RAM、オフライン replay 一致。2 vCPU/4 GiB ホスト、小規模グラフ |
| 4 · Hierarchical models | NCM/residual VQ、early exit。benchmark で正当化された場合のみ | 任意の研究：Stage A は実測済み（`runs/008-ncm-tokenizer/`）；Stage B は 10 seed で実測して**停止**。NLL 0.751/0.228 対 Gate 1 baseline 0.671/0.119 のため Gate 4 は未達のまま（`runs/004-ncm-baseline/` が正、初回実行は `runs/009-ncm-baseline/` に保存）。codebook サイズのスイープ（`runs/016-codebook-size-sweep/`）は 10/10 seed のすべての段階で test MSE を下げた（1 level × 8 entries の 13.49 から 3 × 32・2,880 parameter の 5.28 へ）。ただし parameter 当たりの利得は約 23 倍低下し、3 level × 8 entries（720 parameter、MSE 7.65）は 1 level × 32 entries（960 parameter、MSE 10.66）より良い。クラス probe（`runs/017-tokenization-probe/`）は精度を 0.9509 に保つ（元の特徴量では 0.9649）が、NLL は 0.119 から 0.201 へ、Brier は 0.055 から 0.083 へ悪化した |
| 5 · Domain extension | time-series/market、backtest、anti-leakage、risk gate | **進行中**：固定した Bitstamp データで target、horizon（5/60/1440 分）、年暦ごとの時系列 split と 1 日 embargo（`runs/015-phase5-split/`）、logistic baseline（`runs/019-phase5-baseline/`）、fee/spread/slippage/latency を含む backtest と年ごとの regime 指標・drift/失敗フラグ（`runs/030-phase5-backtest/`）を測定済み。基本コストでは 3 horizon とも負。risk gate は純粋なライブラリとして存在します（`jeumpa_market::risk`）。coverage、abstain、temperature scaling は未測定のため Gate 5 は未達 |
| 6 · Serving | structured API、CLI。WASM は後 | **明示した制限付きで通過**：`jeumpa-serve predict` と `POST /predict` が bundle を読み、1 行の JSON を採点します。`decide` と `POST /decision` は `schemas/decision.schema.json` で検証した決定オブジェクトを返します（71 テスト、うち 4 つは実ソケット経由で、同時 2 リクエストを含む）。決定経路は `unshare -rn` で動作します（`runs/022-decision-offline/`）。`state`/`question` エンベロープ、同時接続数の上限、TLS、ユーザー別アカウント、レート制限、WASM は未実装（共有 API キーは利用可能） |
| 7 · Agent tools | sandbox、diff review、audit log | **骨格は明示した制限付きで通過**：`jeumpa-agent` は単一ルートを制限し、すべての変更を unified diff にし、review なしの apply を拒否し、SHA-256 ハッシュチェーンの audit log を保存します（`runs/023-agent-sandbox/`）。ルールベースの行動選択ループが監査ログから提案・レビュー・適用・停止を選び、`--allow` 配下のパスだけを承認します（`runs/024-action-loop/`、34 テスト） |

詳細は [英語版 README](../../README.md)、[`TODO.md`](../../TODO.md)、
[`docs/criteria.md`](../criteria.md)、[`docs/adr/`](../adr/) を参照。

## 技術ルール

- core・inference・serving は Rust。Python は `train/` のみ。ONNX が
  交換形式。
- v1 の意思決定経路は LLM もネットワークも必要としない。
- training と production inference は分離。隠れたオンライン重み更新は
  しない。
- `runs/` に再現可能な証拠がない数値を書かない。
- train、model-selection、probability-calibration、
  conformal-calibration、final test を分離する。
- 実資金の執行や自動取引はしない。予測は注文ではない。

完全なルール：[`AGENTS.md`](../../AGENTS.md)。ライセンス：Apache-2.0。

## 貢献

`main` ブランチへの pull request で貢献できます。手順、コミット規則、PR の
チェックリストは [`CONTRIBUTING.md`](../../CONTRIBUTING.md) にあります。問題は
`.github/ISSUE_TEMPLATE/` のテンプレートで issue に報告してください。行動規範は
[`CODE_OF_CONDUCT.md`](../../CODE_OF_CONDUCT.md)、貢献者一覧は
[`CONTRIBUTORS.md`](../../CONTRIBUTORS.md) です。
