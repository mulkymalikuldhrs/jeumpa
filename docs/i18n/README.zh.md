<p align="center">
  <img src="../../assets/banner.svg" alt="Jeumpa — predictive · concept · decision" width="100%">
</p>

<h1 align="center">Jeumpa</h1>

<p align="center"><b>小型决策引擎。只用 CPU。离线。无服务器，无账号。</b></p>

<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="README.id.md">Indonesia</a> ·
  <a href="README.ace.md">Aceh</a> ·
  <a href="README.zh.md">中文</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.ja.md">日本語</a>
</p>

---

## 这是什么

Jeumpa 接收一个状态——文本、市场数字或图像——并返回其他代码可以直接使用的输出：一个选择、一个分数或一个概率，连同置信度。它不是聊天机器人，也不写段落。

当输入超出模型见过的范围时，它回答 **「我不知道」**。这是有效输出，不是故障。

## 硬性界限

| 界限 | 数值 | 状态 |
|---|---|---|
| 核心模型 | ≤ 4000 万参数 | 自阶段 1 起由测试守住 |
| 快速路径（不用 LLM） | 8 GB CPU 上 < 500 毫秒 | 目标 |
| 校准 | ECE < 0.15 | 目标 |
| 峰值内存 | < 1.5 GB | 目标 |
| `jeumpa-core` 内的网络 | 零 | 已守住 |
| `unsafe` | v1 不使用 | 已守住 |

## 状态

阶段 0（基础）已通过 gate。之后的一切仍是计划。

已测量，来自 `runs/000-baseline/metrics.json`：XOR 任务，2000 轮，学习率 0.5，随机种子 42，17 个参数，最终损失 `4.83e-13`，最大绝对误差 `8.34e-7`。

尚未测量：延迟、内存、ECE、任何语言模型结果。不在 `runs/` 里的数字不要引用。

## 快速开始

```bash
cargo test                                      # 张量与运算的数值测试
cargo run -p jeumpa-core --example xor_baseline  # 以 JSON 打印指标
./scripts/verify.sh                             # fmt + clippy + test
```

需要 Rust stable。不访问网络。

## 路线图

一个阶段一个 gate。gate 通过必须五项齐全：测试通过、数字记录在 `runs/<会话>/metrics.json`、写出 `USABLE.md`、向所有者解释清楚、提交信息里带数字。

| 阶段 | 内容 | Gate |
|---|---|---|
| 0 · 基础 | 张量、运算、Linear/MLP、XOR、runner 骨架 | **通过** |
| 1 · Transformer | attention、多头、RoPE、字符级语言模型、`replay.rs` | 未开始 |
| 2 · 量化 | Q4_0 反量化、三值内核、三种格式对比 | 未开始 |
| 3 · 决策引擎 | choice · score · noul 头、温度校准、conformal、弃答、文字路由、ONNX 加载 | 未开始 |
| 4 · NCM | 残差 VQ 分词器、块对角生成器、12 步采样、Rust 推理 | 未开始 |
| 5 · 分层 | 读取中层的头、通过 conformal 提前退出 | 未开始 |
| 6 · 市场 | 移植 Kronos-small、回测器、防泄漏测试、风险闸门 | 未开始 |
| 7 · 服务 | 兼容 OpenAI 的 axum API、ONNX 导出、WASM | 未开始 |
| 8 · 代理 | 沙箱工具循环、diff 评审、审计日志 | 未开始 |

逐项细节：[`TODO.md`](../../TODO.md)。gate 标准：[`docs/criteria.md`](../criteria.md)。

## 仓库结构

```
crates/jeumpa-core/      张量 · 运算 · 量化 · 确定性
crates/jeumpa-decide/    决策头 · 校准 · conformal · 路由
crates/jeumpa-ncm/       分词器 + 生成器（推理）
crates/jeumpa-market/    Kronos · 回测器 · 风险闸门
crates/jeumpa-serve/     兼容 OpenAI 的 API · CLI · WASM
train/                   Python 只在这里（ADR-0002）
docs/                    架构 · 设计 · 标准 · ADR · i18n
configs/ schemas/        模型与数据集配置 · JSON 输出模式
runs/                    每次实验一个目录，只放数字
assets/ scripts/         插图 · bench.sh · verify.sh · sync-remotes.sh
```

## 规则

- 核心用 Rust。Python 只在 `train/`。两者的契约是 ONNX。
- 没有 `runs/` 里的证据，就不写数字。
- 核心路径上无网络、无服务器、无账号。
- 不碰真钱，不做自动执行。

完整规则：[`AGENTS.md`](../../AGENTS.md)。贡献流程：[`CONTRIBUTING.md`](../../CONTRIBUTING.md)。

## 许可与致谢

Apache-2.0 — 见 [`LICENSE`](../../LICENSE)。

作者 **Mulky Malikul Dhaher**。Bungong Jeumpa，亚齐的象征之花。

---

*本文件对应 [`README.md`](../../README.md)。两者不一致时，以英文版为准。*
