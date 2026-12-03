# Jeumpa — Probability-first

Jeumpa は、小規模な確率予測・構造化意思決定エンジンです。構造化入力から、確率分布、不確実性、prediction set、機械可読な判断を返します。**チャットボットではありません。** LLM は v1 の意思決定経路に必要ありません。

## 方針

**Probability-first。総パラメータ上限は 4,000 万。**

4,000 万は、1 つの推論構成で同時にロードされる encoder・predictor・learned head の合計上限です。目標サイズではありません。小さなモデルから始め、評価結果に基づいて複雑さを追加します。

1. 数値基盤と透明な確率 baseline
2. Brier Score、NLL、calibration、uncertainty、conformal、abstain
3. Rust inference と Python → ONNX → Rust parity
4. 効果が実証された場合のみ NCM/hierarchical predictor
5. time-series/market domain extension
6. serving と sandboxed tools

既存の attention 実装と Aceh 言語モジュールは保持しますが、確率 baseline の合格を意味しません。

## 制約と状態

| 制約 | 値 | 状態 |
|---|---:|---|
| 合計 neural parameters | ≤40M | ハード上限 |
| CPU 8GB inference | <500 ms | 未測定の目標 |
| ECE | <0.15 | 未測定の目標 |
| Peak RAM | <1.5 GB | 未測定の目標 |
| `jeumpa-core` network | 0 | 設計ルール |

Phase 0（数値基盤）は合格済みです。XOR の証拠は
`runs/000-baseline/metrics.json` にあります。Brier、NLL、ECE、
conformal coverage、latency、RAM はまだ実測結果がありません。

## Roadmap

| Phase | 内容 | 状態 |
|---|---|---|
| 0 · Foundation | tensor、ops、MLP、XOR | **合格** |
| 1 · Probability baseline | binary/multiclass、logistic regression、small MLP、Brier/NLL | 計画 |
| 2 · Calibration | ECE、reliability、conformal、abstain、OOD | 計画 |
| 3 · Rust inference | ONNX、parity、replay、latency/RAM | 計画 |
| 4 · NCM | hierarchical predictor、任意の研究 | オプション |
| 5 · Time-series/market | 分布予測、backtest、anti-leakage | 計画 |
| 6 · Serving | structured API、CLI | 計画 |
| 7 · Agent | sandbox、diff review、audit log | 保留 |

詳細は [英語版 README](../../README.md)、[`TODO.md`](../../TODO.md)、
[`docs/criteria.md`](../criteria.md) を参照してください。
