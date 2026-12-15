//! Fase 5 backtest and regime report for the logistic baseline (ADR-0007 §7).
//!
//! For each horizon (5, 60, 1440 minutes) this example:
//! 1. fits the same softmax regression baseline as `runs/019-phase5-baseline/`;
//! 2. selects a directional confidence threshold on the validation split only;
//! 3. evaluates Brier, NLL, ECE, accuracy, and the backtest on every labelled
//!    test row, split by calendar year (regime);
//! 4. includes fee, spread, slippage, and 1-bar latency in the base backtest,
//!    and writes cost/latency sensitivity scenarios.
//!
//! The backtest is offline and never places an order. It is not part of the
//! Fase 6 serving decision path.
//!
//! Usage: `phase5_backtest [csv] [out_dir]`

use jeumpa_core::hash::sha256_hex;
use jeumpa_decide::{Distribution, SoftmaxRegression};
use jeumpa_market::backtest::{directional_signal, net_trade_return, CostModel, TradeStats};
use jeumpa_market::{
    calendar_splits, class_thresholds, classify, is_tradable, log_return_features,
    log_return_label, next_big_gap, parse_bar_line, purge, utc_string, utc_year,
    window_without_big_gap, Bar, HORIZONS_MINUTES, MAX_GAP_SECONDS, PURGE_BARS, SPLIT_NAMES,
};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const DEFAULT_CSV: &str = "data/btcusd-bitstamp-1min/btcusd_1-min_data.csv";
const DEFAULT_OUT: &str = "runs/030-phase5-backtest";
const SESSION: &str = "030-phase5-backtest";
const DATE: &str = "2026-12-15";
const FEE_BPS_PER_SIDE: f64 = 20.0;
const SPREAD_BPS_PER_SIDE: f64 = 1.0;
const SLIPPAGE_BPS_PER_SIDE: f64 = 5.0;
const LATENCY_BARS: usize = 1;
const THRESHOLD_GRID: [f32; 9] = [0.50, 0.55, 0.60, 0.65, 0.70, 0.75, 0.80, 0.85, 0.90];
const MIN_VALIDATION_TRADES: usize = 100;
const CLIP_EPSILON: f32 = 1e-12;
const BINS: usize = 15;
const FIT_ROW_CAP: usize = 300_000;
const EPOCHS: usize = 500;
const LEARNING_RATE: f32 = 0.5;
const L2: f32 = 1e-3;
const SEED: u64 = 2026_1212;
const FEATURE_NAMES: [&str; 4] = [
    "log_return_1m",
    "log_return_5m",
    "log_return_15m",
    "realized_vol_15m",
];

struct Bars {
    rows: Vec<Bar>,
    sha256: String,
    data_rows: usize,
    dropped_fill: usize,
    invalid_rows: usize,
}

fn load_bars(path: &Path) -> Result<Bars, String> {
    let bytes =
        fs::read(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let sha256 = sha256_hex(&bytes);
    let text = std::str::from_utf8(&bytes).map_err(|error| format!("csv is not utf-8: {error}"))?;
    let mut rows: Vec<Bar> = Vec::new();
    let mut data_rows = 0usize;
    let mut dropped_fill = 0usize;
    let mut invalid_rows = 0usize;
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        if data_rows == 0 && line.starts_with("Timestamp") {
            continue;
        }
        data_rows += 1;
        match parse_bar_line(line) {
            Ok(bar) if is_tradable(&bar) => rows.push(bar),
            Ok(_) => dropped_fill += 1,
            Err(_) => invalid_rows += 1,
        }
    }
    drop(bytes);
    if rows.is_empty() {
        return Err("no bars kept".to_string());
    }
    Ok(Bars {
        rows,
        sha256,
        data_rows,
        dropped_fill,
        invalid_rows,
    })
}

#[derive(Clone, Copy, Debug)]
struct Signal {
    t: usize,
    p_down: f32,
    p_up: f32,
}

#[derive(Clone, Default)]
struct MetricAcc {
    samples: usize,
    brier_sum: f64,
    nll_sum: f64,
    correct: usize,
    class_counts: [usize; 3],
    bin_counts: [usize; BINS],
    bin_conf_sum: [f64; BINS],
    bin_correct: [usize; BINS],
    confidence_sum: f64,
    vol_sum: f64,
}

impl MetricAcc {
    fn record(&mut self, distribution: &Distribution, label: usize, raw: &[f64; 4]) {
        let probs = distribution.probs();
        let mut sample_brier = 0.0f64;
        for (index, &prob) in probs.iter().enumerate() {
            let target = if index == label { 1.0 } else { 0.0 };
            let diff = f64::from(prob) - target;
            sample_brier += diff * diff;
        }
        self.brier_sum += sample_brier;
        self.nll_sum -= f64::from(distribution.prob(label).max(CLIP_EPSILON)).ln();
        let argmax = distribution.argmax();
        if argmax == label {
            self.correct += 1;
        }
        let confidence = distribution.max_prob();
        let mut bin = (confidence * BINS as f32) as usize;
        if bin >= BINS {
            bin = BINS - 1;
        }
        self.bin_counts[bin] += 1;
        self.bin_conf_sum[bin] += f64::from(confidence);
        if argmax == label {
            self.bin_correct[bin] += 1;
        }
        self.confidence_sum += f64::from(confidence);
        self.vol_sum += raw[3];
        self.class_counts[label] += 1;
        self.samples += 1;
    }

    fn brier(&self) -> f64 {
        self.brier_sum / self.samples.max(1) as f64
    }

    fn nll(&self) -> f64 {
        self.nll_sum / self.samples.max(1) as f64
    }

    fn accuracy(&self) -> f64 {
        self.correct as f64 / self.samples.max(1) as f64
    }

    fn ece(&self) -> f64 {
        if self.samples == 0 {
            return 0.0;
        }
        let total = self.samples as f64;
        let mut ece = 0.0f64;
        for bin in 0..BINS {
            let count = self.bin_counts[bin];
            if count == 0 {
                continue;
            }
            let mean_confidence = self.bin_conf_sum[bin] / count as f64;
            let accuracy = self.bin_correct[bin] as f64 / count as f64;
            ece += (count as f64 / total) * (mean_confidence - accuracy).abs();
        }
        ece
    }

    fn mean_confidence(&self) -> f64 {
        self.confidence_sum / self.samples.max(1) as f64
    }

    fn mean_vol(&self) -> f64 {
        self.vol_sum / self.samples.max(1) as f64
    }
}

fn prior_metrics(class_counts: &[usize; 3], prior: &[f64; 3]) -> (f64, f64, f64) {
    let total: usize = class_counts.iter().sum();
    if total == 0 {
        return (0.0, 0.0, 0.0);
    }
    let total_f = total as f64;
    let mut brier = 0.0f64;
    let mut nll_value = 0.0f64;
    for (label, &count) in class_counts.iter().enumerate() {
        let share = count as f64 / total_f;
        let mut sample_brier = 0.0f64;
        for (index, &p) in prior.iter().enumerate() {
            let target = if index == label { 1.0 } else { 0.0 };
            sample_brier += (p - target) * (p - target);
        }
        brier += share * sample_brier;
        nll_value -= share * prior[label].max(f64::from(CLIP_EPSILON)).ln();
    }
    let argmax = if prior[0] >= prior[1] && prior[0] >= prior[2] {
        0
    } else if prior[1] >= prior[2] {
        1
    } else {
        2
    };
    let accuracy = class_counts[argmax] as f64 / total_f;
    (brier, nll_value, accuracy)
}

struct SimConfig<'a> {
    bars: &'a [Bar],
    next_gap: &'a [usize],
    role_end: usize,
    horizon: usize,
    latency: usize,
    threshold: f32,
    costs: &'a CostModel,
}

fn simulate_signals(
    signals: &[Signal],
    cfg: &SimConfig<'_>,
) -> (TradeStats, BTreeMap<i64, TradeStats>) {
    let span = cfg.horizon + cfg.latency;
    let mut total = TradeStats::default();
    let mut by_year: BTreeMap<i64, TradeStats> = BTreeMap::new();
    let mut next_available = 0usize;
    for signal in signals {
        if signal.t < next_available {
            continue;
        }
        let direction = directional_signal(signal.p_down, signal.p_up, cfg.threshold);
        if direction == 0 {
            continue;
        }
        let Some(entry_index) = signal.t.checked_add(cfg.latency) else {
            continue;
        };
        let Some(exit_index) = signal.t.checked_add(span) else {
            continue;
        };
        if exit_index >= cfg.role_end || exit_index >= cfg.bars.len() {
            continue;
        }
        if !window_without_big_gap(cfg.next_gap, signal.t, span) {
            continue;
        }
        let entry_price = cfg.bars[entry_index].close;
        let exit_price = cfg.bars[exit_index].close;
        let Some((gross, net)) = net_trade_return(direction, entry_price, exit_price, cfg.costs)
        else {
            continue;
        };
        total.record(direction, gross, net, cfg.horizon);
        by_year
            .entry(utc_year(cfg.bars[signal.t].timestamp))
            .or_default()
            .record(direction, gross, net, cfg.horizon);
        next_available = exit_index + 1;
    }
    (total, by_year)
}

fn stats_json(stats: &TradeStats) -> String {
    format!(
        "{{\"trades\": {}, \"long_trades\": {}, \"short_trades\": {}, \"wins\": {}, \"win_rate\": {:.6}, \"gross_return_sum\": {:.8}, \"net_return_sum\": {:.8}, \"mean_net_return\": {:.8}, \"exposure_bars\": {}}}",
        stats.trades,
        stats.long_trades,
        stats.short_trades,
        stats.wins,
        stats.win_rate(),
        stats.gross_return_sum,
        stats.net_return_sum,
        stats.mean_net_return(),
        stats.exposure_bars
    )
}

fn metric_json(acc: &MetricAcc) -> String {
    format!(
        "{{\"samples\": {}, \"brier\": {:.6}, \"nll\": {:.6}, \"ece\": {:.6}, \"accuracy\": {:.6}, \"mean_confidence\": {:.6}, \"mean_vol_15m\": {:.9}, \"class_counts\": {{\"down\": {}, \"flat\": {}, \"up\": {}}}}}",
        acc.samples,
        acc.brier(),
        acc.nll(),
        acc.ece(),
        acc.accuracy(),
        acc.mean_confidence(),
        acc.mean_vol(),
        acc.class_counts[0],
        acc.class_counts[1],
        acc.class_counts[2]
    )
}

fn main() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let csv_path = PathBuf::from(args.next().unwrap_or_else(|| DEFAULT_CSV.to_string()));
    let out_dir = PathBuf::from(args.next().unwrap_or_else(|| DEFAULT_OUT.to_string()));
    let bars = load_bars(&csv_path)?;
    let rows = &bars.rows;
    let n = rows.len();
    let next_gap = next_big_gap(rows, MAX_GAP_SECONDS);
    let splits = calendar_splits(rows)
        .ok_or_else(|| "dataset does not cover the ADR-0007 year boundaries".to_string())?;

    let base_costs = CostModel::new(FEE_BPS_PER_SIDE, SPREAD_BPS_PER_SIDE, SLIPPAGE_BPS_PER_SIDE)
        .ok_or_else(|| "invalid base cost model".to_string())?;

    let scenarios: Vec<(&str, CostModel, usize)> = vec![
        (
            "zero_cost_no_latency",
            CostModel::new(0.0, 0.0, 0.0).expect("valid"),
            0,
        ),
        (
            "zero_cost_latency_1",
            CostModel::new(0.0, 0.0, 0.0).expect("valid"),
            1,
        ),
        (
            "fee_20bps_latency_0",
            CostModel::new(20.0, 0.0, 0.0).expect("valid"),
            0,
        ),
        (
            "base_fee20_spread1_slip5_latency1",
            base_costs,
            LATENCY_BARS,
        ),
        (
            "bitstamp_taker_30bps",
            CostModel::new(30.0, 1.0, 5.0).expect("valid"),
            LATENCY_BARS,
        ),
        (
            "bitstamp_taker_40bps",
            CostModel::new(40.0, 1.0, 5.0).expect("valid"),
            LATENCY_BARS,
        ),
        (
            "double_base_cost",
            CostModel::new(40.0, 2.0, 10.0).expect("valid"),
            LATENCY_BARS,
        ),
    ];

    let buy_hold_return = {
        let start = rows[splits[4].start].close;
        let end = rows[n - 1].close;
        if start > 0.0 && end > 0.0 {
            end / start - 1.0
        } else {
            0.0
        }
    };

    let mut json = String::new();
    json.push_str("{\n");
    json.push_str(&format!("  \"session\": \"{SESSION}\",\n"));
    json.push_str(&format!("  \"date\": \"{DATE}\",\n"));
    json.push_str("  \"task\": \"phase5-backtest-costs-regimes-drift\",\n");
    json.push_str(
        "  \"command\": \"cargo run --release -p jeumpa-market --example phase5_backtest\",\n",
    );
    json.push_str("  \"gate_choice\": \"Gate 5 (time-series/market) over Gate 4 (NCM): Gate 4 Stage B is stopped with a negative result and no new design; Gate 5 has a pinned dataset, chronological split, and baseline with explicit open checkboxes for costs, per-regime metrics, and drift. This run closes those three checkboxes without touching the Fase 6 decision path.\",\n");
    json.push_str("  \"dataset\": {\n");
    json.push_str(&format!("    \"path\": \"{}\",\n", csv_path.display()));
    json.push_str(&format!("    \"sha256\": \"{}\",\n", bars.sha256));
    json.push_str("    \"license\": \"CC BY-SA 4.0\",\n");
    json.push_str(
        "    \"attribution\": \"Zielak (mczielinski), Bitcoin Historical Data, Kaggle\",\n",
    );
    json.push_str(&format!("    \"rows_data\": {},\n", bars.data_rows));
    json.push_str(&format!("    \"rows_kept\": {n},\n"));
    json.push_str(&format!(
        "    \"rows_dropped_zero_volume_flat\": {},\n",
        bars.dropped_fill
    ));
    json.push_str(&format!("    \"rows_invalid\": {}\n", bars.invalid_rows));
    json.push_str("  },\n");
    json.push_str("  \"split\": {\n");
    json.push_str("    \"source\": \"runs/015-phase5-split/summary.json\",\n");
    json.push_str(&format!("    \"purge_bars_per_role\": {PURGE_BARS},\n"));
    json.push_str(&format!("    \"gap_rule_seconds\": {MAX_GAP_SECONDS},\n"));
    json.push_str("    \"roles\": [");
    for (index, name) in SPLIT_NAMES.iter().enumerate() {
        let comma = if index + 1 == SPLIT_NAMES.len() {
            ""
        } else {
            ", "
        };
        json.push_str(&format!("\"{name}\"{comma}"));
    }
    json.push_str("],\n");
    json.push_str("    \"boundaries\": [\n");
    for (index, split) in splits.iter().enumerate() {
        let comma = if index + 1 == splits.len() { "" } else { "," };
        json.push_str(&format!(
            "      {{\"name\": \"{}\", \"start\": {}, \"end\": {}, \"rows\": {}, \"start_utc\": \"{}\", \"end_utc\": \"{}\"}}{comma}\n",
            split.name,
            split.start,
            split.end,
            split.len(),
            utc_string(rows[split.start].timestamp),
            utc_string(rows[split.end - 1].timestamp)
        ));
    }
    json.push_str("    ]\n");
    json.push_str("  },\n");
    json.push_str("  \"assumptions\": {\n");
    json.push_str(&format!("    \"fee_bps_per_side\": {FEE_BPS_PER_SIDE},\n"));
    json.push_str(&format!(
        "    \"spread_bps_per_side\": {SPREAD_BPS_PER_SIDE},\n"
    ));
    json.push_str(&format!(
        "    \"slippage_bps_per_side\": {SLIPPAGE_BPS_PER_SIDE},\n"
    ));
    json.push_str(&format!("    \"latency_bars\": {LATENCY_BARS},\n"));
    json.push_str(&format!(
        "    \"round_trip_cost_fraction\": {:.8},\n",
        base_costs.round_trip_cost()
    ));
    json.push_str(&format!("    \"threshold_grid\": {THRESHOLD_GRID:?},\n"));
    json.push_str(&format!(
        "    \"min_validation_trades\": {MIN_VALIDATION_TRADES},\n"
    ));
    json.push_str("    \"execution\": \"signal at close(t); enter at close(t + latency); exit at close(t + latency + H); non-overlapping trades; fixed 1-unit stake; additive returns; no funding or borrow cost\",\n");
    json.push_str("    \"fee_verification\": \"Read 2026-12-15 from https://www.bitstamp.net/en/fee-schedule/ : standard pair taker is 0.40% below $10k, 0.30% above $10k, and 0.20% above $100k 30-day volume. The ADR 0.20% per side matches the $100k+ taker tier; 30 bps and 40 bps are in the sensitivity table.\"\n");
    json.push_str("  },\n");
    json.push_str("  \"method\": {\n");
    json.push_str(&format!("    \"features\": {FEATURE_NAMES:?},\n"));
    json.push_str("    \"normalization\": \"z-score with mean and standard deviation from the fitted train sample only\",\n");
    json.push_str("    \"classes\": \"down if r < q33, flat if q33 <= r <= q67, up if r > q67; q33/q67 from train only\",\n");
    json.push_str(&format!("    \"fit_row_cap\": {FIT_ROW_CAP},\n"));
    json.push_str(&format!("    \"metric_binning\": \"equal-width, {BINS} bins, same definition as jeumpa_decide::expected_calibration_error\",\n"));
    json.push_str(&format!("    \"clip_epsilon\": {CLIP_EPSILON}\n"));
    json.push_str("  },\n");
    json.push_str(&format!(
        "  \"test_buy_and_hold_simple_return\": {buy_hold_return:.6},\n"
    ));
    json.push_str("  \"horizons\": [\n");

    let mut horizon_blocks: Vec<String> = Vec::new();
    for horizon in HORIZONS_MINUTES {
        let purged = splits.map(|split| purge(split, PURGE_BARS, n));

        // Train labels, features, thresholds, and fitting sample.
        let mut train_raw: Vec<[f64; 4]> = Vec::new();
        let mut train_labels: Vec<f64> = Vec::new();
        let mut train_skipped = 0usize;
        for t in purged[0].start..purged[0].end {
            if !window_without_big_gap(&next_gap, t, horizon) {
                train_skipped += 1;
                continue;
            }
            let (Some(label), Some(raw)) = (
                log_return_label(rows, t, horizon),
                log_return_features(rows, t),
            ) else {
                train_skipped += 1;
                continue;
            };
            train_labels.push(label);
            train_raw.push(raw);
        }
        let (q33, q67) = class_thresholds(&train_labels)
            .ok_or_else(|| format!("cannot compute train quantiles for horizon {horizon}"))?;
        let train_classes: Vec<usize> = train_labels
            .iter()
            .map(|label| classify(*label, q33, q67))
            .collect();
        let mut class_counts = [0usize; 3];
        for &class in &train_classes {
            class_counts[class] += 1;
        }
        let train_rows = train_classes.len();
        let prior: [f64; 3] = [
            class_counts[0] as f64 / train_rows as f64,
            class_counts[1] as f64 / train_rows as f64,
            class_counts[2] as f64 / train_rows as f64,
        ];

        let stride = train_rows.div_ceil(FIT_ROW_CAP).max(1);
        let sampled: Vec<usize> = (0..train_rows).step_by(stride).collect();
        let mut mean = [0.0f64; 4];
        for index in &sampled {
            for (slot, value) in mean.iter_mut().zip(train_raw[*index].iter()) {
                *slot += value / sampled.len() as f64;
            }
        }
        let mut std = [0.0f64; 4];
        for (feature, slot) in std.iter_mut().enumerate() {
            let mut total = 0.0f64;
            for index in &sampled {
                let diff = train_raw[*index][feature] - mean[feature];
                total += diff * diff;
            }
            let value = (total / sampled.len() as f64).sqrt();
            *slot = if value.is_finite() && value > 1e-12 {
                value
            } else {
                1.0
            };
        }
        let feature_rows: Vec<Vec<f32>> = sampled
            .iter()
            .map(|index| {
                let raw = train_raw[*index];
                (0..4)
                    .map(|feature| ((raw[feature] - mean[feature]) / std[feature]) as f32)
                    .collect()
            })
            .collect();
        let labels: Vec<usize> = sampled.iter().map(|index| train_classes[*index]).collect();
        let mut model =
            SoftmaxRegression::new(4, 3, SEED).with_hyperparameters(LEARNING_RATE, EPOCHS, L2);
        model
            .fit(&feature_rows, &labels)
            .map_err(|error| format!("cannot fit horizon {horizon}: {error}"))?;

        // Validation: collect all eligible rows, then choose a threshold on
        // validation only (never on test).
        let mut validation_signals: Vec<Signal> = Vec::new();
        for t in purged[1].start..purged[1].end {
            if !window_without_big_gap(&next_gap, t, horizon) {
                continue;
            }
            let (Some(_label), Some(raw)) = (
                log_return_label(rows, t, horizon),
                log_return_features(rows, t),
            ) else {
                continue;
            };
            let normalised: Vec<f32> = (0..4)
                .map(|feature| ((raw[feature] - mean[feature]) / std[feature]) as f32)
                .collect();
            let distribution = model
                .predict(&normalised)
                .map_err(|error| format!("invalid prediction: {error}"))?;
            let probs = distribution.probs();
            validation_signals.push(Signal {
                t,
                p_down: probs[0],
                p_up: probs[2],
            });
        }
        let mut validation_grid: Vec<(f32, TradeStats)> = Vec::new();
        for threshold in THRESHOLD_GRID {
            let cfg = SimConfig {
                bars: rows,
                next_gap: &next_gap,
                role_end: splits[1].end,
                horizon,
                latency: LATENCY_BARS,
                threshold,
                costs: &base_costs,
            };
            let (stats, _) = simulate_signals(&validation_signals, &cfg);
            validation_grid.push((threshold, stats));
        }
        let chosen = validation_grid
            .iter()
            .filter(|(_, stats)| stats.trades >= MIN_VALIDATION_TRADES)
            .max_by(|left, right| left.1.net_return_sum.total_cmp(&right.1.net_return_sum))
            .or_else(|| {
                validation_grid
                    .iter()
                    .filter(|(_, stats)| stats.trades > 0)
                    .max_by(|left, right| left.1.net_return_sum.total_cmp(&right.1.net_return_sum))
            })
            .map(|(threshold, _)| *threshold)
            .unwrap_or(0.50);

        // Test: metrics over every labelled test row, plus candidate signals
        // for the chosen threshold and per-year breakdowns.
        let mut test_acc = MetricAcc::default();
        let mut by_year_acc: BTreeMap<i64, MetricAcc> = BTreeMap::new();
        let mut test_signals: Vec<Signal> = Vec::new();
        for t in purged[4].start..purged[4].end {
            if !window_without_big_gap(&next_gap, t, horizon) {
                continue;
            }
            let (Some(label), Some(raw)) = (
                log_return_label(rows, t, horizon),
                log_return_features(rows, t),
            ) else {
                continue;
            };
            let class = classify(label, q33, q67);
            let normalised: Vec<f32> = (0..4)
                .map(|feature| ((raw[feature] - mean[feature]) / std[feature]) as f32)
                .collect();
            let distribution = model
                .predict(&normalised)
                .map_err(|error| format!("invalid prediction: {error}"))?;
            test_acc.record(&distribution, class, &raw);
            by_year_acc
                .entry(utc_year(rows[t].timestamp))
                .or_default()
                .record(&distribution, class, &raw);
            let probs = distribution.probs();
            if directional_signal(probs[0], probs[2], chosen) != 0 {
                test_signals.push(Signal {
                    t,
                    p_down: probs[0],
                    p_up: probs[2],
                });
            }
        }

        let base_cfg = SimConfig {
            bars: rows,
            next_gap: &next_gap,
            role_end: splits[4].end,
            horizon,
            latency: LATENCY_BARS,
            threshold: chosen,
            costs: &base_costs,
        };
        let (base_stats, base_by_year) = simulate_signals(&test_signals, &base_cfg);
        let mut sensitivity_blocks: Vec<String> = Vec::new();
        for (name, costs, latency) in &scenarios {
            let cfg = SimConfig {
                bars: rows,
                next_gap: &next_gap,
                role_end: splits[4].end,
                horizon,
                latency: *latency,
                threshold: chosen,
                costs,
            };
            let (stats, _) = simulate_signals(&test_signals, &cfg);
            sensitivity_blocks.push(format!(
                "      {{\"name\": \"{name}\", \"fee_bps_per_side\": {}, \"spread_bps_per_side\": {}, \"slippage_bps_per_side\": {}, \"latency_bars\": {}, \"round_trip_cost_fraction\": {:.8}, \"stats\": {}}}",
                costs.fee_bps_per_side,
                costs.spread_bps_per_side,
                costs.slippage_bps_per_side,
                latency,
                costs.round_trip_cost(),
                stats_json(&stats)
            ));
        }

        let mut regime_blocks: Vec<String> = Vec::new();
        for (year, acc) in &by_year_acc {
            let (prior_brier, prior_nll, prior_accuracy) = prior_metrics(&acc.class_counts, &prior);
            let backtest = base_by_year.get(year).copied().unwrap_or_default();
            let mut flags: Vec<&str> = Vec::new();
            if acc.ece() >= 0.15 {
                flags.push("ece_at_or_above_0.15");
            }
            if acc.nll() > prior_nll {
                flags.push("nll_worse_than_prior");
            }
            if acc.accuracy() < prior_accuracy {
                flags.push("accuracy_below_prior");
            }
            if backtest.trades == 0 {
                flags.push("no_backtest_trades");
            } else if backtest.net_return_sum <= 0.0 {
                flags.push("backtest_net_return_non_positive");
            }
            let flags_json = flags
                .iter()
                .map(|flag| format!("\"{flag}\""))
                .collect::<Vec<_>>()
                .join(", ");
            regime_blocks.push(format!(
                "        \"{year}\": {{\"logistic\": {}, \"prior\": {{\"brier\": {prior_brier:.6}, \"nll\": {prior_nll:.6}, \"accuracy\": {prior_accuracy:.6}}}, \"backtest\": {}, \"failure_flags\": [{flags_json}]}}",
                metric_json(acc),
                stats_json(&backtest)
            ));
        }

        let (overall_prior_brier, overall_prior_nll, overall_prior_accuracy) =
            prior_metrics(&test_acc.class_counts, &prior);
        let test_start = splits[4].start;
        let test_bars = splits[4].len() as f64;
        let exposure_fraction = base_stats.exposure_bars as f64 / test_bars.max(1.0);

        let validation_grid_json = validation_grid
            .iter()
            .map(|(threshold, stats)| {
                format!(
                    "{{\"threshold\": {threshold:.2}, \"stats\": {}}}",
                    stats_json(stats)
                )
            })
            .collect::<Vec<_>>()
            .join(",\n        ");

        let block = format!(
            "    {{\n      \"minutes\": {horizon},\n      \"thresholds\": {{\"q33\": {q33:.12}, \"q67\": {q67:.12}}},\n      \"train_class_counts\": {{\"down\": {}, \"flat\": {}, \"up\": {}}},\n      \"train_rows\": {train_rows},\n      \"train_rows_skipped\": {train_skipped},\n      \"fit_sample\": {{\"rows\": {}, \"stride\": {stride}}},\n      \"normalization\": {{\"mean\": [{:.9}, {:.9}, {:.9}, {:.9}], \"std\": [{:.9}, {:.9}, {:.9}, {:.9}]}},\n      \"validation_threshold_selection\": {{\"selected\": {chosen:.2}, \"reason\": \"highest validation net_return_sum among thresholds with at least {MIN_VALIDATION_TRADES} trades; fallback is highest net_return_sum with any trade\", \"grid\": [\n        {validation_grid_json}\n      ]}},\n      \"test\": {{\n        \"logistic\": {},\n        \"prior\": {{\"probabilities\": [{:.6}, {:.6}, {:.6}], \"brier\": {overall_prior_brier:.6}, \"nll\": {overall_prior_nll:.6}, \"accuracy\": {overall_prior_accuracy:.6}}},\n        \"backtest\": {{\"strategy\": {}, \"exposure_fraction\": {exposure_fraction:.6}, \"test_bars\": {{\"start\": {test_start}, \"end\": {}}}}},\n        \"by_regime\": {{\n{}\n        }}\n      }},\n      \"sensitivities\": [\n{}\n      ]\n    }}",
            class_counts[0],
            class_counts[1],
            class_counts[2],
            sampled.len(),
            mean[0],
            mean[1],
            mean[2],
            mean[3],
            std[0],
            std[1],
            std[2],
            std[3],
            metric_json(&test_acc),
            prior[0],
            prior[1],
            prior[2],
            stats_json(&base_stats),
            splits[4].end,
            regime_blocks.join(",\n"),
            sensitivity_blocks.join(",\n")
        );
        horizon_blocks.push(block);
    }
    json.push_str(&horizon_blocks.join(",\n"));
    json.push_str("\n  ],\n");
    json.push_str("  \"limits\": [\n");
    json.push_str(
        "    \"single exchange (Bitstamp), single pair (BTC/USD), one pinned 1-minute file\",\n",
    );
    json.push_str("    \"backtest uses fixed 1-unit stake and additive returns; overlapping positions are not allowed; no funding or borrow cost is modelled\",\n");
    json.push_str("    \"threshold is selected once per horizon on validation with the base cost model; test is not used for tuning\",\n");
    json.push_str("    \"fee 0.20% per side is the Bitstamp taker tier above $100k 30-day volume; retail taker tiers are in the sensitivity table\",\n");
    json.push_str("    \"coverage, prediction-set size, abstain, temperature scaling, and risk gate are not in this run; Gate 5 remains open\",\n");
    json.push_str(
        "    \"no live execution and no automatic order: this is an offline backtest only\"\n",
    );
    json.push_str("  ]\n");
    json.push_str("}\n");

    fs::create_dir_all(&out_dir).map_err(|error| format!("cannot create out dir: {error}"))?;
    let path = out_dir.join("metrics.json");
    fs::write(&path, json).map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    println!("wrote {}", path.display());
    Ok(())
}
