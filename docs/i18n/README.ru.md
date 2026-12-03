# Jeumpa — Probability-first

Jeumpa — компактный движок вероятностного прогнозирования и
структурированных решений. Он принимает структурированные наблюдения
и возвращает распределения вероятностей, неопределённость, prediction
sets и машинно-читаемые решения. **Это не чат-бот.** LLM не требуется
для основного пути принятия решений v1.

## Направление

**Сначала вероятности. Максимум 40 миллионов параметров.**

40 млн — общий жёсткий предел всех нейронных параметров, одновременно
загруженных в одной конфигурации inference (encoder, predictor и
обучаемые heads). Это не целевой размер. Начинаем с минимальной модели,
которая подтверждает качество на измерениях.

Порядок:
1. Численная основа и прозрачный вероятностный baseline.
2. Brier Score, NLL, calibration, uncertainty, conformal и abstain.
3. Rust inference и проверка parity Python → ONNX → Rust.
4. NCM/hierarchical predictor только при доказанной пользе на held-out.
5. Расширение на time-series/market.
6. Serving и sandboxed tools после стабилизации core.

Существующая реализация attention и модуль языка Aceh сохраняются, но
не означают, что probability baseline уже прошёл gate.

## Ограничения и статус

| Ограничение | Значение | Статус |
|---|---:|---|
| Общие neural parameters | ≤40M | жёсткий предел |
| CPU 8GB inference | <500 ms | цель, не измерено |
| ECE | <0.15 | цель, не измерено |
| Peak RAM | <1.5 GB | цель, не измерено |
| Network в `jeumpa-core` | 0 | правило архитектуры |

Фаза 0 (численная основа) пройдена. Данные XOR находятся в
`runs/000-baseline/metrics.json`. Brier, NLL, ECE, conformal coverage,
latency и RAM пока не подтверждены измерениями.

## План

| Фаза | Содержание | Статус |
|---|---|---|
| 0 · Foundation | tensor, ops, MLP, XOR | **пройдена** |
| 1 · Probability baseline | binary/multiclass, logistic regression, small MLP, Brier/NLL | план |
| 2 · Calibration | ECE, reliability, conformal, abstain, OOD | план |
| 3 · Rust inference | ONNX, parity, replay, latency/RAM | план |
| 4 · NCM | hierarchical predictor, опциональное исследование | опционально |
| 5 · Time-series/market | распределения, backtest, anti-leakage | план |
| 6 · Serving | structured API, CLI | план |
| 7 · Agent | sandbox, diff review, audit log | отложено |

Подробности: [основной README](../../README.md), [`TODO.md`](../../TODO.md),
[`docs/criteria.md`](../criteria.md).
