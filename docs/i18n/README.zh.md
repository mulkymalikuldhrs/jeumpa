# Jeumpa — Probability-first

Jeumpa 是一个小型概率预测与结构化决策引擎。它接收结构化观测，
输出概率分布、不确定性、prediction set 和机器可读的决策。
**它不是聊天机器人。** v1 的核心决策路径不依赖 LLM。

## 发展方向

**Probability-first，参数总量上限 4,000 万。**

4,000 万是单个推理配置中同时加载的所有神经网络参数总上限
（encoder、predictor 和 learned heads），不是目标模型大小。
先从能够通过测量验证的最小模型开始。

1. 数值基础和透明的概率 baseline。
2. Brier Score、NLL、calibration、uncertainty、conformal、abstain。
3. Rust inference 与 Python → ONNX → Rust parity。
4. 只有在 held-out 数据上证明有价值时才增加 NCM/hierarchical。
5. 扩展到 time-series/market。
6. core 稳定后再做 serving 和 sandboxed tools。

现有 attention 和 Aceh 语言模块会保留，但它们不代表概率
baseline 已通过 gate。

## 限制与状态

| 限制 | 数值 | 状态 |
|---|---:|---|
| 同时加载的神经参数总量 | ≤40M | 硬上限 |
| CPU 8GB inference | <500 ms | 目标，尚未测量 |
| ECE | <0.15 | 目标，尚未测量 |
| Peak RAM | <1.5 GB | 目标，尚未测量 |
| `jeumpa-core` 网络依赖 | 0 | 架构规则 |

阶段 0（数值基础）已通过。XOR 证据位于
`runs/000-baseline/metrics.json`。Brier、NLL、ECE、conformal
coverage、latency 和 RAM 尚无可声明的实测结果。

## 路线图

| 阶段 | 内容 | 状态 |
|---|---|---|
| 0 · Foundation | tensor、ops、MLP、XOR | **通过** |
| 1 · Probability baseline | binary/multiclass、logistic regression、small MLP、Brier/NLL | 计划 |
| 2 · Calibration | ECE、reliability、conformal、abstain、OOD | 计划 |
| 3 · Rust inference | ONNX、parity、replay、latency/RAM | 计划 |
| 4 · NCM | hierarchical predictor，可选研究 | 可选 |
| 5 · Time-series/market | 分布预测、backtest、anti-leakage | 计划 |
| 6 · Serving | structured API、CLI | 计划 |
| 7 · Agent | sandbox、diff review、audit log | 暂缓 |

详情见[主 README](../../README.md)、[`TODO.md`](../../TODO.md)和
[`docs/criteria.md`](../criteria.md)。
