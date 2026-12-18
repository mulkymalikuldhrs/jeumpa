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
| CPU 8GB inference | <500 ms | измерено на меньшем хосте: p95 0.0136 мс (linear) и 0.0698 мс (MLP) на пакет из 57 строк, 2 vCPU/4 GiB; на эталонном устройстве 8 GB не измерено |
| Calibration ECE | <0.15 | среднее по 10 seed: 0.103 (синтетика) и 0.039 (WDBC) на test, 15 равных bin (seed 1337: 0.101/0.018) |
| Peak RAM | <1.5 GB | измерено 5 524 КБ / 6 176 КБ VmRSS на том же хосте; на эталонном устройстве 8 GB не измерено |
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
  модель не оказалась автоматически лучше. На 10 seed
  (`runs/004-seed-sweep/`) средняя accuracy выбранной модели 0.7175
  (0.6250–0.8167), NLL 0.6709; validation выбрала softmax regression
  в 10/10 seed, NLL 0.6709 против 0.7716 у MLP. У этой синтетической
  задачи есть потолок точности: центры классов разнесены примерно на
  1,85 стандартного отклонения, поэтому даже байесовский классификатор
  даёт только 0.7165 (`runs/018-bayes-ceiling/`). Среднее 0.7175 уже на
  этом потолке, и без изменения данных ни одна модель не превысит 0.72.
- Temperature scaling (T = 1.183) снизил test NLL 0.727 → 0.717 и
  Brier 0.436 → 0.432, но ECE вырос 0.0979 → 0.1009. Калибровка не
  улучшает все метрики монотонно, а 120 test-примеров — маленькая
  выборка. На 10 seed средняя T 1.039 (0.847–1.187), NLL снизился
  0.6709 → 0.6650 в 8/10 seed, но ECE вырос 0.0986 → 0.1026; сдвиг
  +0.004 меньше SD между seed (0.017), поэтому направление не
  установлено.
- Split-conformal при nominal 0.90: измеренное coverage 0.908, средний
  размер prediction set 1.80 (120 test-примеров). На 10 seed coverage
  0.8967 (0.8333–0.9333), set 1.615, и 4/10 seed ниже nominal.
- **Фаза 1 повторена на реальных данных.** WDBC (UCI ID 17, CC BY 4.0,
  569 примеров, 30 признаков): test accuracy 0.982 у logistic и 0.965 у
  MLP, NLL 0.0484 против 0.0930; снова выбрана logistic regression.
  Temperature T = 0.399 обостряет вероятности, NLL падает до 0.0291, ECE
  с 0.0393 до 0.0184, но conformal даёт 6 пустых множеств из 57 test-
  примеров. Политика abstain теперь считает пустое множество основанием
  для abstain: 6 из 57 abstain, selective risk 0 на 51 отвеченном примере.
  Подробности: `runs/002-wdbc-baseline/REPORT.md`. На 10 seed accuracy
  0.9667 (0.9123–1.0000), NLL 0.1459; validation выбрала logistic 6/10 и
  MLP 4/10, средняя accuracy у обеих 0.9649, различает их только NLL
  (0.1189 против 0.1846). Средняя T 1.672 (0.399–3.341) снизила NLL
  0.1459 → 0.1074 в 8/10 seed, но ECE вырос 0.0365 → 0.0386. Conformal
  coverage 0.9158 (0.7895–0.9825), 0–11 пустых множеств на split
  (в среднем 3.7), 2/10 seed ниже nominal; abstain 6.5% (0–19.3%),
  selective risk 0.0202, accuracy на отвеченных 0.9798.
- 95 % доверительные интервалы для средних по 10 seed считаются
  percentile bootstrap-ом (10 000 ресемплов, единица — seed/split,
  результат воспроизводим) и лежат в `summary.json`: синтетика accuracy
  0.718 (0.685–0.751), NLL 0.671 (0.624–0.717), ECE 0.103 (0.093–0.113),
  coverage 0.897 (0.876–0.916); WDBC accuracy 0.967 (0.951–0.981), NLL
  0.146 (0.088–0.206), ECE 0.039 (0.029–0.048), coverage 0.916
  (0.883–0.942). Для ECE до калибровки интервалы тоже посчитаны: синтетика
  0.099 (0.088–0.109), WDBC 0.037 (0.027–0.047). Интервалы описывают
  только эти 10 split-ов, а не генеральную совокупность. Дисперсия
  процедуры split измерена отдельно на 5 фолдах × 5 повторах
  (`runs/014-repeated-kfold/`): bootstrap по 10 seed уже в 2.1–2.5 раза
  для ECE и coverage.
- Установлено: decision head существует как библиотека и проходит
  `schemas/decision.schema.json`; parity ONNX/Rust 1e-5, межпроцессный
  replay, latency и peak RAM измерены
  (`runs/006-replay-latency-offline/`). Проверка выхода по schema решения
  есть в CLI `decide` и `POST /decision`. Не установлено: time-series
  модель. CLI-прогноз и небольшой HTTP-эндпоинт уже есть в `jeumpa-serve`.
- Reliability bins сохранены в `metrics.json`. OOD/unbound baseline:
  порог на validation при false-positive 0.05; на test WDBC детектор
  confidence пометил 6 из 57 (FPR 0.105), детектор расстояния в
  признаках — 4 из 57 (0.070). OOD-набор теперь реальный:
  **WDBC Prognostic** (UCI ID 16, CC BY 4.0) — те же 30 ядерных
  признаков, другие пациенты и другой исход. 156 из 198 строк повторяют
  вектор признаков WDBC, поэтому они исключаются при оценке; остаётся
  42 случая. Confidence находит 2/42 (FNR 0.952), расстояние — 6/42
  (FNR 0.857). На 10 seed средний FPR 0.046/0.065. Обнаружение на внешнем
  наборе суммарно 0.029 (разброс по seed 0–0.048) и 0.143
  (0.048–0.262), FNR 0.971/0.857:
  при реальном сдвиге оба детектора почти слепы.
- В этом снимке нет реализации attention и нет crate `jeumpa-aceh`.
  Обратные утверждения в ранних версиях документации исправлены здесь.
  `main` был прочитан 2026-12-10 на всех трёх хостах и вернул одинаковый
  commit на GitHub, Codeberg и GitLab; каждый push был fast-forward, force
  push не использовался. Ветка `gate3-replay-offline` была прочитана в тот
  же день через `git ls-remote` и была `414da23` на GitHub, GitLab,
  Codeberg и `origin` — тот же commit, что и в локальном ref, и ancestor
  `main`. Перед цитированием хешей прочитайте их заново
  (`docs/mirrors.md`).

## Как использовать сейчас

Есть небольшой CLI (`jeumpa-serve predict`) и небольшой HTTP-эндпоинт
(`POST /predict`). API решений с проверкой схемы уже есть: `decide` и
`POST /decision`, и Gate 6 пройден с оговорёнными ограничениями. Работают
Rust-библиотеки, этот CLI и примеры, которые воспроизводят записанные run.
Чек-лист релиза: `docs/release.md`. Все команды ниже идут offline и требуют
только toolchain Rust:

```bash
cargo test --all                                               # все тесты
./scripts/verify.sh                                            # fmt, clippy, тесты, документы
cargo run --release -p jeumpa-core   --example xor_baseline     # Gate 0
cargo run --release -p jeumpa-decide --example wdbc_baseline    # Gate 1–2
./scripts/gate3.sh                                             # parity, replay, latency
```

CLI загружает зафиксированный bundle и оценивает одну строку сырых
признаков:

```bash
# одна строка JSON с 30 числами первой строки WDBC
printf '{"features":[%s]}\n' "$(sed -n 2p data/wdbc/wdbc.csv | cut -d, -f2-)" \
  | cargo run --release -p jeumpa-serve -- predict --bundle runs/002-wdbc-baseline
```

Вывод — одна строка JSON с `probabilities`, `prediction` и
`prediction_index`. Без `--json` строка читается из standard input,
а неверный ввод завершается с кодом 2. Сеть не нужна.

Латентность пути CLI измерена в `runs/021-cli-latency/`. На Linux-sandbox
с 4 vCPU и 8 GiB (gVisor) с bundle WDBC на 62 параметра загрузка bundle
заняла 0.082 мс по p50 (p95 0.119 мс), одна строка `predict` — 0.0038 мс,
одна строка `decide` — 0.0257 мс, а полный процесс — 3.19 мс (`predict`)
или 3.30 мс (`decide`) по p50, с разбросом до ±0.7 мс между тремя
запусками. Это не тот хост, что в `runs/006-replay-latency-offline/`
(2 vCPU, 4 GiB), поэтому сравнивайте форму, а не абсолютные значения,
и берите диапазон, а не одно число процесса.

Self-training работает офлайн и сам не меняет обслуживаемую модель.
`./scripts/self-train.sh` строит replay из взаимодействий, помечает
псевдометками только строки без метки по предсказанию самой модели (верхняя
вероятность ≥ 0.90), обучает кандидата softmax regression, экспортирует его
в ONNX и продвигает только если кандидат лучше текущего bundle на размеченных
отложенных данных: Brier и NLL ниже, ECE ниже 0.15. Первый запуск
(`runs/028-self-training/`) задержал кандидата: на 57 тестовых строках WDBC
обслуживаемый bundle получил Brier 0.0198 / NLL 0.0291 / ECE 0.0184, а
кандидат 0.0231 / 0.0325 / 0.0180, точность у обоих 0.9825. Поэтому
обслуживаемый bundle остаётся `runs/002-wdbc-baseline`; см.
[`docs/self-training.md`](../self-training.md).

Тот же прогноз доступен по HTTP:

```bash
cargo run --release -p jeumpa-serve -- serve \
  --bundle runs/002-wdbc-baseline --addr 127.0.0.1:8080
curl -X POST --data-binary "$(printf '{"features":[%s]}' \
  "$(sed -n 2p data/wdbc/wdbc.csv | cut -d, -f2-)")" \
  http://127.0.0.1:8080/predict
```

`POST /predict` принимает одну строку JSON и возвращает один объект JSON,
как и CLI. Неверный ввод получает 400 с полем `error`. Сервер использует
только стандартную библиотеку и не открывает исходящих соединений.

Другие инструменты могут вызывать тот же прогноз своим протоколом:
`POST /v1/chat/completions` и `POST /v1/completions` (OpenAI, vLLM,
llama.cpp), `POST /v1/messages` (Anthropic), а также `POST /api/chat`,
`POST /api/generate`, `GET /api/tags` (Ollama), `POST /v1/systemone`
(System One, Kev/Jev). Каждый читает строку JSON
из prompt или сообщения пользователя и отвечает именем класса. Это не
языковая модель: свободный текст не генерируется. Установка, Docker,
systemd и примеры для каждого протокола — в [`docs/deploy.md`](../deploy.md).
Рабочие конфигурации для opencode, NullClaw и ZeroClaw — в
[`docs/integrations.md`](../integrations.md).

Каждый пример перезаписывает свой `runs/<session>/metrics.json`. 2026-12-10
оба примера выше воспроизвели зафиксированные файлы без разницы.
`./scripts/gate3.sh` тоже требует закреплённые данные в `data/`.
`./scripts/sync-remotes.sh main --check` сообщает о расхождении зеркал и
требует `GH_TOKEN`, `GL_TOKEN` и `CB_TOKEN` в окружении. Список команд:
[`docs/testing.md`](../testing.md).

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
| 2 · Calibration & uncertainty | temperature scaling, ECE, reliability, conformal, abstain, OOD | **пройдена с оговоркой**: измерено всё; OOD на реальной внешней когорте, но оба детектора слабы (FNR 0.971/0.857) |
| 3 · Rust inference | ONNX, parity, replay, latency/RAM | **пройдена с оговоркой**: parity 1e-5, межпроцессный replay идентичен, p95 0.0136/0.0698 мс и ~6 МБ RAM, офлайн-replay идентичен; хост 2 vCPU/4 GiB, малые графы |
| 4 · Hierarchical/NCM | только при доказанной пользе на benchmark | опциональное исследование: Stage A измерен (`runs/008-ncm-tokenizer/`); Stage B измерен на 10 seed и **остановлен** — NLL 0.751/0.228 против 0.671/0.119 у baseline Gate 1, поэтому Gate 4 остаётся открытым (`runs/004-ncm-baseline/` — канонический; первый запуск сохранён в `runs/009-ncm-baseline/`). Перебор размера codebook (`runs/016-codebook-size-sweep/`) снижает test MSE на каждом шаге в 10/10 seed (с 13.49 при 1 level × 8 entries до 5.28 при 3 × 32, 2 880 parameter), но отдача на parameter падает примерно в 23 раза, и 3 level × 8 entries (720 parameter, MSE 7.65) лучше 1 level × 32 entries (960 parameter, MSE 10.66). Probe класса (`runs/017-tokenization-probe/`) сохраняет accuracy 0.9509 против 0.9649 на исходных признаках, но NLL ухудшается с 0.119 до 0.201, а Brier — с 0.055 до 0.083 |
| 5 · Domain extension | time-series/market, backtest, anti-leakage, risk gate | **в работе**: на закреплённом наборе Bitstamp измерены target, horizon (5/60/1440 минут), хронологический split по годам с однодневным embargo (`runs/015-phase5-split/`), logistic baseline (`runs/019-phase5-baseline/`), а также backtest с fee/spread/slippage/latency, метриками по годам и флагами drift/отказов (`runs/030-phase5-backtest/`). При базовых издержках все три горизонта убыточны. Risk gate есть как чистая библиотека (`jeumpa_market::risk`), но coverage, abstain и temperature scaling ещё не измерены, поэтому Gate 5 открыт |
| 6 · Serving | structured API, CLI; WASM позже | **пройден с оговорёнными ограничениями**: `jeumpa-serve predict` и `POST /predict` загружают bundle и оценивают одну строку JSON; `decide` и `POST /decision` выдают объект решения, проверенный по `schemas/decision.schema.json` (71 тест, четыре через реальные сокеты, включая два одновременных запроса); путь решения работает под `unshare -rn` (`runs/022-decision-offline/`). Конверт `state`/`question`, предел числа соединений, TLS, учётные записи пользователей, ограничение частоты и WASM не сделаны; общий API-ключ уже есть |
| 7 · Agent tools | sandbox, diff review, audit log | **каркас пройден с оговорёнными ограничениями**: `jeumpa-agent` ограничивает один корневой каталог, пишет unified diff для каждого изменения, отказывает в apply без review и хранит audit log с цепочкой SHA-256 (`runs/023-agent-sandbox/`). Цикл выбора действий на правилах выбирает предложение, ревью, применение или остановку по журналу аудита и одобряет только пути под `--allow` (`runs/024-action-loop/`, 34 теста) |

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

## Вклад

Вклад вносится через pull request в ветку `main`. Полные шаги, правила
коммитов и чек-лист PR описаны в [`CONTRIBUTING.md`](../../CONTRIBUTING.md).
О проблемах сообщайте через issue по шаблонам в `.github/ISSUE_TEMPLATE/`.
Кодекс поведения: [`CODE_OF_CONDUCT.md`](../../CODE_OF_CONDUCT.md). Список
участников: [`CONTRIBUTORS.md`](../../CONTRIBUTORS.md).
