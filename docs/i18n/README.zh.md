# Jeumpa — Probability-first

Jeumpa 是一个小型概率预测与结构化决策引擎。它接收结构化观测，
输出概率分布、不确定性、prediction set 和机器可读的决策。
**它不是聊天机器人。** 生成式语言不是核心产品，也不是 v1
决策路径的前提。

当证据不足或输入超出支持分布时，Jeumpa 可以 **abstain**（回答
“我不知道”）。Abstain 是合法输出。

## 发展方向

**Probability-first，参数总量上限 4,000 万。**

4,000 万是单个推理配置中同时加载的所有神经网络参数总上限
（encoder、predictor 和 learned heads），不是目标模型大小，
也不是每个组件各自的上限。第一个有用的模型应远小于这个上限。

1. 数值基础和透明的概率 baseline。
2. 概率评估、calibration、uncertainty、conformal 和 abstain。
3. Rust inference 与 Python → ONNX → Rust parity。
4. 只有在 held-out 数据上证明价值时才增加 NCM/hierarchical。
5. 扩展到 time-series/market 等 domain。
6. core 稳定后再做 serving 和 sandboxed tools。

Attention 和 hierarchical 模型仍是研究选项，都不是概率引擎的先决条件。

## 限制与状态

| 限制 | 数值 | 状态 |
|---|---:|---|
| 同时加载的神经参数总量 | ≤40M | 硬性设计上限，由测试约束 |
| CPU 8GB inference | <500 ms | 已在较小主机上测量：p95 0.0136 ms（linear）/ 0.0698 ms（MLP），57 行批次，2 vCPU/4 GiB；8 GB 参考设备未测 |
| Calibration ECE | <0.15 | 10 seed 平均实测 0.103（合成）和 0.039（WDBC），15 个等宽 bin（seed 1337：0.101/0.018） |
| Peak RAM | <1.5 GB | 已测 5,524 KB / 6,176 KB VmRSS（同一主机）；8 GB 参考设备未测 |
| `jeumpa-core` 网络依赖 | 0 | 架构规则 |
| `unsafe` | v1 中不使用 | 项目规则 |

## 当前状态

- **阶段 0（数值基础）已通过。** `jeumpa-core` 中已实现矩阵运算、
  确定性 RNG、SHA-256、dense layer，以及带手写 backprop 和梯度
  检查的 MLP。
- **阶段 1（概率 baseline）在合成任务上通过。** Prior、softmax
  regression 和小 MLP 在 `runs/001-probability-baseline/metrics.json`
  中比较，包含 Brier、NLL、accuracy、confusion matrix、五路 split
  和实测 ECE。
- XOR 证据位于 `runs/000-baseline/metrics.json`：2,000 epoch、
  learning rate 0.5、seed 42、17 个参数、4/4 正确。最终误差在 `f32`
  下恰好为零，因为 tanh 饱和；这是四点任务的产物，不是精度声明。
- 合成 baseline 上选中的模型是 softmax regression，而不是 MLP：
  test accuracy 0.675 对 0.625，NLL 0.727 对 0.858。更大的模型
  并没有自动更好。在 10 seed（`runs/004-seed-sweep/`）中，选中模型的
  平均 accuracy 为 0.7175（0.6250–0.8167），NLL 为 0.6709；validation
  在 10/10 seed 选中 softmax regression，NLL 0.6709 对 MLP 0.7716。
  这个合成任务也有精度上限：类中心只相距约 1.85 个标准差，所以即使
  Bayes 分类器也只有 0.7165（`runs/018-bayes-ceiling/`）。平均 0.7175
  已经在这个上限上，不改变数据就没有模型能超过 0.72。
- Temperature scaling（T = 1.183）使 test NLL 0.727 → 0.717、
  Brier 0.436 → 0.432，但 ECE 从 0.0979 上升到 0.1009。校准并非
  在每个指标上都单调改善，而且 120 个 test 样本很小。10 seed 中
  T 平均 1.039（0.847–1.187），NLL 在 8/10 seed 从 0.6709 降到 0.6650，
  但 ECE 从 0.0986 升到 0.1026；+0.004 的变化小于 seed 间 SD（0.017），
  因此无法确定方向。
- Split-conformal 在 nominal 0.90 下实测 coverage 0.908，平均
  prediction set 大小 1.80（120 个 test 样本）。10 seed 中 coverage
  0.8967（0.8333–0.9333）、set 大小 1.615，4/10 seed 低于 nominal。
- **阶段 1 也在真实数据上重跑。** WDBC（UCI ID 17，CC BY 4.0，569 个
  样本，30 个特征）test accuracy 为 logistic 0.982、MLP 0.965，NLL
  0.0484 对 0.0930，仍选中 logistic。Temperature T = 0.399 使 NLL 降到
  0.0291、ECE 从 0.0393 降到 0.0184，但 conformal 在 57 个 test 样本中
  产生 6 个空集。abstain policy 现在把空集视为 abstain：6/57 弃权，回答的
  51 个样本 selective risk 为 0。详见 `runs/002-wdbc-baseline/REPORT.md`。
  10 seed 中 accuracy 0.9667（0.9123–1.0000）、NLL 0.1459；validation 选中
  logistic 6/10、MLP 4/10，两者平均 accuracy 同为 0.9649，只有 NLL 能区分
  （0.1189 对 0.1846）。T 平均 1.672（0.399–3.341），NLL 在 8/10 seed 从
  0.1459 降到 0.1074，但 ECE 从 0.0365 升到 0.0386。conformal coverage
  0.9158（0.7895–0.9825），每个 split 0–11 个空集（平均 3.7），2/10 seed
  低于 nominal；abstain 6.5%（0–19.3%），selective risk 0.0202，回答部分
  accuracy 0.9798。
- 10 seed 平均值的 95% 置信区间用 percentile bootstrap 计算（10,000 次重抽样，
  以 seed/split 为单位，结果可复现），保存在 `summary.json`：合成任务
  accuracy 0.718（0.685–0.751）、NLL 0.671（0.624–0.717）、ECE 0.103
  （0.093–0.113）、coverage 0.897（0.876–0.916）；WDBC accuracy 0.967
  （0.951–0.981）、NLL 0.146（0.088–0.206）、ECE 0.039（0.029–0.048）、
  coverage 0.916（0.883–0.942）。校准前 ECE 也有区间：合成 0.099（0.088–0.109）、
  WDBC 0.037（0.027–0.047）。这些区间只重抽样已运行的 10 个 split，
  不是总体保证。split 程序的方差已在 5 折 × 5 次重复中单独测量
  （`runs/014-repeated-kfold/`）：10 seed bootstrap 对 ECE 和 coverage
  窄 2.1–2.5 倍。
- 已建立：decision head 作为库存在并通过 `schemas/decision.schema.json`；
  ONNX/Rust parity 1e-5、跨进程 replay、latency 和 peak RAM 已测
  （`runs/006-replay-latency-offline/`）。输出对决策 schema 的校验已通过
  CLI `decide` 和 `POST /decision` 提供。尚未建立：time-series 模型；
  CLI 预测与小 HTTP 端点已在 `jeumpa-serve` 中可用。
- Reliability bins 已存入 `metrics.json`。OOD/unbound 基线在 validation
  上把 false-positive 定在 0.05：WDBC test 上 confidence 检测器标记
  6/57（FPR 0.105），特征距离检测器 4/57（0.070）。
  unbound 集已换成真实数据 **WDBC Prognostic**（UCI ID 16，
  CC BY 4.0）：同样是 30 个细胞核特征，不同患者群与不同终点。198 行中
  有 156 行重复了 WDBC 的特征向量，评估时剔除，仅剩 42 例；confidence
  只检出 2/42（FNR 0.952），特征距离检出 6/42（FNR 0.857）。10 seed 中
  平均 FPR 为 0.046/0.065。外部检出率合计为 0.029（每个 seed 的范围
  0–0.048）与 0.143（0.048–0.262），FNR 0.971/0.857。面对真实的分布偏移，两个检测器几乎失效。
- 本快照不包含 attention 实现，也没有 `jeumpa-aceh` crate。早期
  文档中的相反说法已在此更正。`main` 在 2026-12-10 于三个主机上读取，
  GitHub、Codeberg 和 GitLab 返回同一 commit；每次 push 都是 fast-forward，
  没有使用 force push。分支 `gate3-replay-offline` 同一天用 `git ls-remote`
  读取，在 GitHub、GitLab、Codeberg 和 `origin` 上都是 `414da23` —— 与本地
  ref 相同，并且是 `main` 的祖先。引用这些 hash 之前请重新读取
  （`docs/mirrors.md`）。

## 现在可用

已有小 CLI（`jeumpa-serve predict`）和小 HTTP 端点（`POST /predict`）。
带 schema 校验的决策 API 已通过 `decide` 和 `POST /decision` 提供，
Gate 6 以声明的限制通过。其余可用部分是 Rust 库、该 CLI，以及复现已记录
run 的示例。发布检查表见 `docs/release.md`。下面所有命令都离线运行，
只需要 Rust toolchain：

```bash
cargo test --all                                               # 全部测试
./scripts/verify.sh                                            # fmt、clippy、测试、文档
cargo run --release -p jeumpa-core   --example xor_baseline     # Gate 0
cargo run --release -p jeumpa-decide --example wdbc_baseline    # Gate 1–2
./scripts/gate3.sh                                             # parity、replay、latency
```

CLI 加载已提交的 bundle 并为一行原始特征打分：

```bash
# 一行 JSON，包含 WDBC 第一行的 30 个数字
printf '{"features":[%s]}\n' "$(sed -n 2p data/wdbc/wdbc.csv | cut -d, -f2-)" \
  | cargo run --release -p jeumpa-serve -- predict --bundle runs/002-wdbc-baseline
```

输出一行 JSON，包含 `probabilities`、`prediction` 和 `prediction_index`。
没有 `--json` 时从标准输入读取；输入错误以退出码 2 结束。不需要网络。

CLI 路径的 latency 已在 `runs/021-cli-latency/` 实测。在 4 vCPU、8 GiB
的 Linux sandbox（gVisor）上使用 62 参数的 WDBC bundle：加载 bundle 为
p50 0.082 ms（p95 0.119 ms），一行 `predict` 为 0.0038 ms，一行
`decide` 为 0.0257 ms，完整进程为 p50 3.19 ms（`predict`）或 3.30 ms
（`decide`），三次运行之间相差最多 ±0.7 ms。这不是
`runs/006-replay-latency-offline/` 的主机（2 vCPU、4 GiB），所以只比较
形状，不比较绝对值，并使用区间而不是单个进程数字。

Self-training 离线运行，不会自行改动正在服务的模型。`./scripts/self-train.sh`
从交互记录构建 replay，只对模型自身预测（最高概率 ≥ 0.90）的无标签行打伪标签，
训练候选 softmax regression，导出为 ONNX，并只在真实标签的留出数据上优于当前
bundle 时才提升：Brier 和 NLL 更低，ECE 低于 0.15。第一次运行
（`runs/028-self-training/`）拦下了候选：在 57 行 WDBC 测试数据上，当前 bundle
为 Brier 0.0198 / NLL 0.0291 / ECE 0.0184，候选为 0.0231 / 0.0325 / 0.0180，
准确率同为 0.9825。因此服务的 bundle 仍是 `runs/002-wdbc-baseline`；见
[`docs/self-training.md`](../self-training.md)。

同一个预测也可通过 HTTP 使用：

```bash
cargo run --release -p jeumpa-serve -- serve \
  --bundle runs/002-wdbc-baseline --addr 127.0.0.1:8080
curl -X POST --data-binary "$(printf '{"features":[%s]}' \
  "$(sed -n 2p data/wdbc/wdbc.csv | cut -d, -f2-)")" \
  http://127.0.0.1:8080/predict
```

`POST /predict` 接收一行 JSON 并返回一个 JSON 对象，与 CLI 输出相同。
错误输入返回 400 和 `error` 字段。服务器只使用标准库，不建立对外连接。

其他工具可以用自己的协议调用同一个预测：`POST /v1/chat/completions`
和 `POST /v1/completions`（OpenAI、vLLM、llama.cpp）、`POST /v1/messages`
（Anthropic）、`POST /api/chat`、`POST /api/generate`、`GET /api/tags`
（Ollama）、`POST /v1/systemone`（System One，Kev/Jev）。它们从 prompt 或用户消息中读取那行 JSON，再回答类别名。
这不是语言模型：不生成自由文本。安装、Docker、systemd 和各协议示例见
[`docs/deploy.md`](../deploy.md)。opencode、NullClaw 和 ZeroClaw 的可用
配置见 [`docs/integrations.md`](../integrations.md)。

每个示例都会重写自己的 `runs/<session>/metrics.json`。2026-12-10 上述
两个示例重新生成已提交的文件，没有任何差异。`./scripts/gate3.sh` 也需要
`data/` 中固定的数据。`./scripts/sync-remotes.sh main --check` 报告镜像差异，
需要环境中的 `GH_TOKEN`、`GL_TOKEN` 和 `CB_TOKEN`。命令清单：
[`docs/testing.md`](../testing.md)。

## 架构概览

```
结构化输入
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
经过校验的结构化输出
```

Predictor 估计结果，calibration 检验概率可靠性，conformal 在
声明的假设下生成候选集合，decision head 应用决策规则，risk gate
可以拒绝不安全的下游动作。这些职责不能被压缩成一个不透明的
confidence 分数。

## 路线图

一个阶段一个 gate。gate 只有在五项全部具备时才通过：测试通过、
`runs/<session>/metrics.json` 中有指标、有书面 `USABLE.md`、
向所有者解释结果、commit 中有证据。

| 阶段 | 内容 | 状态 |
|---|---|---|
| 0 · Foundation | tensor、ops、Linear/MLP、XOR | **通过** |
| 1 · Probability baseline | binary/multiclass 分布、logistic baseline、small MLP、Brier/NLL | **通过（合成任务 + WDBC 真实数据）** |
| 2 · Calibration & uncertainty | temperature scaling、ECE、reliability、conformal、abstain、OOD | **带限制通过**：全部已实测；OOD 在真实外部群组上测量，但两个检测器仍很弱（FNR 0.971/0.857） |
| 3 · Rust inference | ONNX 导出/加载、parity、replay、latency/RAM | **带限制通过**：parity 1e-5、跨进程 replay 一致、p95 0.0136/0.0698 ms、~6 MB RAM、离线 replay 一致；2 vCPU/4 GiB 主机、小型图 |
| 4 · Hierarchical models | NCM/residual VQ、early exit，仅在 benchmark 证明后 | 可选研究：Stage A 已实测（`runs/008-ncm-tokenizer/`）；Stage B 在 10 seed 上实测并**停止**，NLL 0.751/0.228 对 Gate 1 baseline 的 0.671/0.119，所以 Gate 4 保持开放（`runs/004-ncm-baseline/`，规范证据；首次运行存档 `runs/009-ncm-baseline/`）。codebook 尺寸扫描（`runs/016-codebook-size-sweep/`）在 10/10 seed 的每一步都降低 test MSE（1 level × 8 entries 的 13.49 降到 3 × 32、2,880 parameter 的 5.28），但每个 parameter 的收益下降约 23 倍，且 3 level × 8 entries（720 parameter，MSE 7.65）优于 1 level × 32 entries（960 parameter，MSE 10.66）。类别 probe（`runs/017-tokenization-probe/`）把准确率保持在 0.9509（原始特征为 0.9649），但 NLL 从 0.119 变差到 0.201，Brier 从 0.055 变差到 0.083 |
| 5 · Domain extension | time-series/market 分布、backtest、anti-leakage、risk gate | **进行中**：在固定的 Bitstamp 数据集上已测 target、horizon（5/60/1440 分钟）、按年历时序 split 加一天 embargo（`runs/015-phase5-split/`）、logistic baseline（`runs/019-phase5-baseline/`），以及含 fee/spread/slippage/latency、按年份 regime 指标和 drift/失败标记的 backtest（`runs/030-phase5-backtest/`）。基础成本下三个 horizon 均为负。risk gate 库已存在（`jeumpa_market::risk`），但 coverage、abstain、temperature scaling 尚未测量，Gate 5 保持开放 |
| 6 · Serving | structured API、CLI；运行时稳定后做 WASM | **以声明的限制通过**：`jeumpa-serve predict` 与 `POST /predict` 加载 bundle 并对一行 JSON 打分；`decide` 与 `POST /decision` 输出经 `schemas/decision.schema.json` 校验的决策对象（71 个测试，四个走真实套接字，包括两个并发请求）；决策路径在 `unshare -rn` 下运行（`runs/022-decision-offline/`）。`state`/`question` 信封、并发连接上限、TLS、按用户账号、限速与 WASM 尚未完成；已有一个共享 API 密钥 |
| 7 · Agent tools | sandbox、diff review、audit log | **骨架以声明的限制通过**：`jeumpa-agent` 限制单一根目录，把每次改动写成 unified diff，没有审核就拒绝 apply，并保存 SHA-256 哈希链审计日志（`runs/023-agent-sandbox/`）。基于规则的行动选择循环从审计日志选择提议、审核、应用或停止，只批准 `--allow` 下的路径（`runs/024-action-loop/`，34 个测试） |

详情见[主 README](../../README.md)、[`TODO.md`](../../TODO.md)、
[`docs/criteria.md`](../criteria.md) 和 [`docs/adr/`](../adr/)。

## 技术规则

- Rust 用于 core、inference 和 serving；Python 只在 `train/` 下；
  ONNX 是交换格式。
- v1 决策路径不需要 LLM 或网络访问。
- Training 与生产 inference 分离，不做静默在线权重更新。
- 没有可复现证据（`runs/`）的数字不写进文档。
- Train、model-selection、probability-calibration、
  conformal-calibration 和 final test 数据必须分开。
- 不执行真实资金交易。预测不是下单指令。

完整规则：[`AGENTS.md`](../../AGENTS.md)。许可证：Apache-2.0。

## 贡献

通过向 `main` 分支提交 pull request 来贡献。完整步骤、提交规范和 PR 检查清单见
[`CONTRIBUTING.md`](../../CONTRIBUTING.md)。问题请用 `.github/ISSUE_TEMPLATE/`
中的模板提交 issue。行为准则见 [`CODE_OF_CONDUCT.md`](../../CODE_OF_CONDUCT.md)，
贡献者名单见 [`CONTRIBUTORS.md`](../../CONTRIBUTORS.md)。
