# Jeumpa — Probability-first

Jeumpa — компактный движок вероятностного прогнозирования и
структурированных решений. Он принимает структурированные наблюдения
и возвращает распределения вероятностей, оценку неопределённости,
prediction sets и машинно-читаемые решения. **Это не чат-бот.**
Генерация текста не является ни ядром продукта, ни условием для
пути принятия решений v1.

Если доказательств недостаточно или вход вне поддерживаемого
распределения, Jeumpa может **abstain** — ответить «не знаю».
Отказ от ответа — допустимый результат.

## Направление

**Сначала вероятности. Максимум 40 миллионов параметров.**

40 млн — общий жёсткий предел всех нейронных параметров, одновременно
загруженных в одной конфигурации inference (encoder, predictor и
обучаемые heads). Это не целевой размер и не отдельная квота для
каждого компонента. Первая полезная модель должна быть значительно
меньше предела.

1. Численная основа и прозрачный вероятностный baseline.
2. Оценка вероятностей, calibration, uncertainty, conformal и abstain.
3. Rust inference и проверка parity Python → ONNX → Rust.
4. NCM/hierarchical predictor только при доказанной пользе на held-out.
5. Расширение на time-series/market.
6. Serving и sandboxed tools после стабилизации core.

Attention и иерархические модели остаются исследовательскими
опциями; ни одна из них не требуется для вероятностного движка.

## Ограничения и статус

| Ограничение | Значение | Статус |
|---|---:|---|
| Общие neural parameters одной конфигурации | ≤40M | жёсткий предел, проверяется тестами |
| CPU 8GB inference | <500 ms | цель, не измерено |
| Calibration ECE | <0.15 | измерено 0.101 (синтетика) и 0.018 (WDBC) на test, 15 равных bin |
| Peak RAM | <1.5 GB | цель, не измерено |
| Network в `jeumpa-core` | 0 | правило архитектуры |
| `unsafe` | не используется в v1 | правило проекта |

## Текущий статус

- **Фаза 0 (численная основа) пройдена.** В `jeumpa-core` реализованы
  матричные операции, детерминированный RNG, SHA-256, dense-слои и
  MLP с ручным backprop и проверкой градиентов.
- **Фаза 1 (вероятностный baseline) пройдена на синтетической задаче.**
  Prior, softmax regression и небольшая MLP сравниваются в
  `runs/001-probability-baseline/metrics.json`: Brier, NLL, accuracy,
  confusion matrix, пять split-ов и измеренный ECE.
- Данные XOR находятся в `runs/000-baseline/metrics.json`: 2 000 эпох,
  learning rate 0.5, seed 42, 17 параметров, 4/4 верно. Итоговая ошибка
  ровно ноль во `f32`, потому что tanh насыщается; это артефакт задачи
  из четырёх точек, а не заявление о точности.
- На синтетическом baseline выбрана softmax regression, а не MLP:
  test accuracy 0.675 против 0.625, NLL 0.727 против 0.858. Большая
  модель не оказалась автоматически лучше.
- Temperature scaling (T = 1.183) снизил test NLL 0.727 → 0.717 и
  Brier 0.436 → 0.432, но ECE вырос 0.0979 → 0.1009. Калибровка не
  улучшает все метрики монотонно, а 120 test-примеров — маленькая
  выборка.
- Split-conformal при nominal 0.90: измеренное coverage 0.908, средний
  размер prediction set 1.80 (120 test-примеров).
- **Фаза 1 повторена на реальных данных.** WDBC (UCI ID 17, CC BY 4.0,
  569 примеров, 30 признаков): test accuracy 0.982 у logistic и 0.965 у
  MLP, NLL 0.0484 против 0.0930; снова выбрана logistic regression.
  Temperature T = 0.399 обостряет вероятности, NLL падает до 0.0291, ECE
  с 0.0393 до 0.0184, но conformal даёт 6 пустых множеств из 57 test-
  примеров. Политика abstain теперь считает пустое множество основанием
  для abstain: 6 из 57 abstain, selective risk 0 на 51 отвеченном примере.
  Подробности: `runs/002-wdbc-baseline/REPORT.md`.
- Не установлено: decision head и вывод по JSON Schema, ONNX/Rust
  parity, latency и peak RAM. Такие результаты не заявляются.
- Reliability bins сохранены в `metrics.json`. OOD/unbound baseline:
  порог на validation при false-positive 0.05; на test WDBC детектор
  confidence пометил 6 из 57 (FPR 0.105), детектор расстояния в
  признаках — 4 из 57 (0.070). OOD-набор теперь реальный:
  **WDBC Prognostic** (UCI ID 16, CC BY 4.0) — те же 30 ядерных
  признаков, другие пациенты и другой исход. 156 из 198 строк повторяют
  вектор признаков WDBC, поэтому они исключаются при оценке; остаётся
  42 случая. Confidence находит 2/42 (FNR 0.952), расстояние — 6/42
  (FNR 0.857): при реальном сдвиге оба детектора почти слепы.
- В этом снимке нет реализации attention и нет crate `jeumpa-aceh`.
  Обратные утверждения в ранних версиях документации исправлены здесь.

## Архитектура

```
структурированный вход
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
проверенный структурированный выход
```

Predictor оценивает исход, calibration проверяет надёжность
вероятностей, conformal строит множество кандидатов при заявленных
допущениях, decision head применяет правило, risk gate может отклонить
небезопасное действие. Эти обязанности нельзя сворачивать в один
непрозрачный confidence-score.

## План

Одна фаза — один gate. Gate пройден только при наличии всех пяти
пунктов: зелёные тесты, метрики в `runs/<session>/metrics.json`,
написанный `USABLE.md`, результат объяснён владельцу, доказательство
в commit.

| Фаза | Содержание | Статус |
|---|---|---|
| 0 · Foundation | tensor, ops, Linear/MLP, XOR | **пройдена** |
| 1 · Probability baseline | binary/multiclass, logistic baseline, small MLP, Brier/NLL | **пройдена (синтетика + реальные данные WDBC)** |
| 2 · Calibration & uncertainty | temperature scaling, ECE, reliability, conformal, abstain, OOD | **пройдена с оговоркой**: измерено всё; OOD на реальной внешней когорте, но оба детектора слабы (FNR 0.952/0.857) |
| 3 · Rust inference | ONNX, parity, replay, latency/RAM | **частично**: контракт, экспорт и parity измерены; replay, latency/RAM и офлайн-тест ещё нет |
| 4 · Hierarchical/NCM | только при доказанной пользе на benchmark | опциональное исследование |
| 5 · Domain extension | time-series/market, backtest, anti-leakage, risk gate | план |
| 6 · Serving | structured API, CLI; WASM позже | план |
| 7 · Agent tools | sandbox, diff review, audit log | отложено |

Подробности: [основной README](../../README.md), [`TODO.md`](../../TODO.md),
[`docs/criteria.md`](../criteria.md), [`docs/adr/`](../adr/).

## Технические правила

- Rust для core, inference и serving. Python только в `train/`.
  ONNX — формат обмена.
- Путь решений v1 не требует LLM или сети.
- Training отделён от production inference; никаких скрытых онлайн-
  обновлений весов.
- Никаких чисел без воспроизводимых доказательств в `runs/`.
- Train, model-selection, probability-calibration, conformal-calibration
  и final test должны быть разделены.
- Никакого исполнения реальных денежных операций. Прогноз — не приказ.

Полные правила: [`AGENTS.md`](../../AGENTS.md). Лицензия Apache-2.0.
