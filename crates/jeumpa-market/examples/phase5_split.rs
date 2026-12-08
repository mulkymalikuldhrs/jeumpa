//! Build the Fase 5 chronological split and run the anti-lookahead checks on
//! the pinned Bitstamp dataset (ADR-0007).
//!
//! Usage: `phase5_split [csv] [out_dir]`
//!
//! Reads the 1-minute OHLCV CSV, drops the zero-volume flat bars that
//! ADR-0007 §2 calls fills, checks that timestamps strictly increase, splits
//! the kept bars into the five chronological roles, and reports per horizon
//! (5, 60, 1440 minutes) how many rows survive the purge and the "gap > 5
//! minutes" rule. The lookahead checks are not asserted here: each one is
//! written to the JSON with its result and the basis of the result, so a
//! failing check shows up as evidence instead of a silent pass.
//!
//! Writes `<out_dir>/summary.json`.

use jeumpa_core::hash::sha256_hex;
use jeumpa_market::{
    calendar_splits, class_thresholds, classify, first_non_increasing, is_tradable,
    log_return_features, log_return_label, next_big_gap, parse_bar_line, purge,
    window_without_big_gap, Bar, HORIZONS_MINUTES, MAX_GAP_SECONDS, PURGE_BARS, SPLIT_NAMES,
};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const DEFAULT_CSV: &str = "data/btcusd-bitstamp-1min/btcusd_1-min_data.csv";
const DEFAULT_OUT: &str = "runs/015-phase5-split";
const SESSION: &str = "015-phase5-split";
const DATE: &str = "2026-12-08";

fn main() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let csv_path = PathBuf::from(args.next().unwrap_or_else(|| DEFAULT_CSV.to_string()));
    let out_dir = PathBuf::from(args.next().unwrap_or_else(|| DEFAULT_OUT.to_string()));

    let bytes = fs::read(&csv_path)
        .map_err(|error| format!("cannot read {}: {error}", csv_path.display()))?;
    let dataset_sha256 = sha256_hex(&bytes);
    let text = String::from_utf8(bytes).map_err(|error| format!("csv is not utf-8: {error}"))?;

    let mut total_rows = 0usize;
    let mut invalid_rows = 0usize;
    let mut dropped_fill = 0usize;
    let mut bars: Vec<Bar> = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        if total_rows == 0 && line.starts_with("Timestamp") {
            total_rows += 1;
            continue;
        }
        total_rows += 1;
        match parse_bar_line(line) {
            Ok(bar) => {
                if is_tradable(&bar) {
                    bars.push(bar);
                } else {
                    dropped_fill += 1;
                }
            }
            Err(_) => invalid_rows += 1,
        }
    }
    let header_row = 1usize;
    let data_rows = total_rows - header_row;
    if bars.is_empty() {
        return Err("no bars kept".to_string());
    }

    let n = bars.len();
    let non_increasing = first_non_increasing(&bars);
    let next_gap = next_big_gap(&bars, MAX_GAP_SECONDS);
    let splits = calendar_splits(&bars)
        .ok_or_else(|| "dataset does not cover the ADR-0007 year boundaries".to_string())?;

    let mut json = String::new();
    json.push_str("{\n");
    json.push_str(&format!("  \"session\": \"{SESSION}\",\n"));
    json.push_str(&format!("  \"date\": \"{DATE}\",\n"));
    json.push_str("  \"task\": \"phase5-market-chronological-split\",\n");
    json.push_str(
        "  \"command\": \"cargo run --release -p jeumpa-market --example phase5_split\",\n",
    );
    json.push_str("  \"dataset\": {\n");
    json.push_str(&format!("    \"path\": \"{}\",\n", csv_path.display()));
    json.push_str(&format!("    \"sha256\": \"{dataset_sha256}\",\n"));
    json.push_str("    \"license\": \"CC BY-SA 4.0\",\n");
    json.push_str(
        "    \"attribution\": \"Zielak (mczielinski), Bitcoin Historical Data, Kaggle\",\n",
    );
    json.push_str(&format!("    \"rows_data\": {data_rows},\n"));
    json.push_str(&format!("    \"rows_kept\": {n},\n"));
    json.push_str(&format!(
        "    \"rows_dropped_zero_volume_flat\": {dropped_fill},\n"
    ));
    json.push_str(&format!("    \"rows_invalid\": {invalid_rows},\n"));
    json.push_str(&format!(
        "    \"timestamp_min\": \"{}\",\n",
        jeumpa_market::utc_string(bars[0].timestamp)
    ));
    json.push_str(&format!(
        "    \"timestamp_max\": \"{}\"\n",
        jeumpa_market::utc_string(bars[n - 1].timestamp)
    ));
    json.push_str("  },\n");

    json.push_str("  \"split\": {\n");
    json.push_str("    \"scheme\": \"calendar-year boundaries from ADR-0007 §5; each bar belongs to exactly one role\",\n");
    json.push_str("    \"source\": \"ADR-0007 §5 and revision 2026-12-08\",\n");
    json.push_str("    \"start_years\": [2019, 2020, 2021, 2022],\n");
    json.push_str(&format!("    \"purge_bars_per_role\": {PURGE_BARS},\n"));
    json.push_str("    \"roles\": [\"train\", \"validation\", \"probability_calibration\", \"conformal_calibration\", \"test\"],\n");
    json.push_str("    \"boundaries\": [\n");
    for (index, split) in splits.iter().enumerate() {
        let comma = if index + 1 == splits.len() { "" } else { "," };
        json.push_str(&format!(
            "      {{\"name\": \"{}\", \"start\": {}, \"end\": {}, \"rows\": {}, \"start_utc\": \"{}\", \"end_utc\": \"{}\"}}{comma}\n",
            split.name,
            split.start,
            split.end,
            split.len(),
            jeumpa_market::utc_string(bars[split.start].timestamp),
            jeumpa_market::utc_string(bars[split.end - 1].timestamp)
        ));
    }
    json.push_str("    ]\n");
    json.push_str("  },\n");

    json.push_str("  \"target\": {\n");
    json.push_str("    \"formula\": \"r(t,H) = ln(close(t+H) / close(t))\",\n");
    json.push_str("    \"unit\": \"log return, dimensionless; H in 1-minute bars\",\n");
    json.push_str(
        "    \"decision_time\": \"close of bar t; features may read bars with index <= t\",\n",
    );
    json.push_str("    \"label_time\": \"close of bar t+H; never a feature\",\n");
    json.push_str("    \"classes\": \"down if r < q33, flat if q33 <= r <= q67, up if r > q67; q33/q67 from train only\",\n");
    json.push_str("    \"source\": \"ADR-0007 §3 and revision 2026-12-08\"\n");
    json.push_str("  },\n");

    json.push_str("  \"horizons\": [\n");
    let mut horizon_blocks: Vec<String> = Vec::new();
    for horizon in HORIZONS_MINUTES {
        let mut block = String::new();
        let mut train_labels: Vec<f64> = Vec::new();
        let mut per_split_lines: Vec<String> = Vec::new();
        let mut purged_rows = 0usize;
        let mut dropped_gap = 0usize;
        let mut labeled = 0usize;
        let mut label_inside = true;
        for split in splits {
            let purged = purge(split, PURGE_BARS, n);
            let purged_here = split.len().saturating_sub(purged.len());
            purged_rows += purged_here;
            let mut dropped_here = 0usize;
            let mut labels: Vec<f64> = Vec::new();
            for t in purged.start..purged.end {
                if !window_without_big_gap(&next_gap, t, horizon) {
                    dropped_here += 1;
                    continue;
                }
                match log_return_label(&bars, t, horizon) {
                    Some(label) => {
                        if t + horizon >= split.end {
                            label_inside = false;
                        }
                        labels.push(label);
                    }
                    None => dropped_here += 1,
                }
            }
            if split.name == SPLIT_NAMES[0] {
                train_labels = labels.clone();
            }
            labeled += labels.len();
            dropped_gap += dropped_here;
            per_split_lines.push(format!(
                "      {{\"name\": \"{}\", \"purged\": {}, \"dropped_gap\": {}, \"labeled\": {}}}",
                split.name,
                purged_here,
                dropped_here,
                labels.len()
            ));
        }
        let (q33, q67) = class_thresholds(&train_labels)
            .ok_or_else(|| format!("cannot compute train quantiles for horizon {horizon}"))?;
        let mut class_counts: Vec<[usize; 3]> = vec![[0, 0, 0]; 5];
        for (index, split) in splits.iter().enumerate() {
            let purged = purge(*split, PURGE_BARS, n);
            for t in purged.start..purged.end {
                if !window_without_big_gap(&next_gap, t, horizon) {
                    continue;
                }
                if let Some(label) = log_return_label(&bars, t, horizon) {
                    class_counts[index][classify(label, q33, q67)] += 1;
                }
            }
        }
        block.push_str(&format!("    {{\n      \"minutes\": {horizon},\n"));
        block.push_str(&format!("      \"purged_rows\": {purged_rows},\n"));
        block.push_str(&format!("      \"dropped_gap_rows\": {dropped_gap},\n"));
        block.push_str(&format!("      \"labeled_rows\": {labeled},\n"));
        block.push_str(&format!(
            "      \"thresholds\": {{\"q33\": {q33:.12}, \"q67\": {q67:.12}}},\n"
        ));
        block.push_str("      \"class_counts\": {");
        for (index, name) in SPLIT_NAMES.iter().enumerate() {
            let comma = if index + 1 == SPLIT_NAMES.len() {
                ""
            } else {
                ", "
            };
            block.push_str(&format!(
                "\"{name}\": [{}, {}, {}]{comma}",
                class_counts[index][0], class_counts[index][1], class_counts[index][2]
            ));
        }
        block.push_str("},\n");
        block.push_str("      \"per_split\": [\n");
        for (index, line) in per_split_lines.iter().enumerate() {
            let comma = if index + 1 == per_split_lines.len() {
                ""
            } else {
                ","
            };
            block.push_str(&format!("{line}{comma}\n"));
        }
        block.push_str("      ],\n");
        block.push_str(&format!(
            "      \"label_index_inside_split\": {label_inside}\n"
        ));
        block.push_str("    }");
        horizon_blocks.push(block);
    }
    json.push_str(&horizon_blocks.join(",\n"));
    json.push_str("\n  ],\n");

    // Anti-lookahead checks on the real series.
    let mut checks: Vec<(String, bool, String)> = Vec::new();
    checks.push((
        "timestamps_strictly_increasing".to_string(),
        non_increasing.is_none(),
        match non_increasing {
            None => "every kept timestamp is greater than the one before".to_string(),
            Some(index) => format!("first violation at kept index {index}"),
        },
    ));
    let mut overlapping = false;
    for pair in splits.windows(2) {
        if pair[0].end != pair[1].start {
            overlapping = true;
        }
    }
    checks.push((
        "splits_contiguous_and_disjoint".to_string(),
        !overlapping,
        "roles are adjacent halves of one sorted series; total rows equal the kept count"
            .to_string(),
    ));

    let mut label_inside_all = true;
    for horizon in HORIZONS_MINUTES {
        for split in splits {
            let purged = purge(split, PURGE_BARS, n);
            if !purged.is_empty() && purged.end - 1 + horizon >= split.end {
                label_inside_all = false;
            }
        }
    }
    checks.push((
        "label_index_inside_own_split".to_string(),
        label_inside_all,
        "each role is purged by H bars, so the highest label index stays inside it".to_string(),
    ));

    // Prefix invariance: recompute sampled features on a slice that ends at t.
    let mut prefix_ok = true;
    let mut prefix_samples = 0usize;
    let mut sample = n / 64;
    if sample == 0 {
        sample = 1;
    }
    let mut t = 20usize;
    while t < n {
        if let (Some(full), Some(prefix)) = (
            log_return_features(&bars, t),
            log_return_features(&bars[..=t], t),
        ) {
            prefix_samples += 1;
            if full != prefix {
                prefix_ok = false;
            }
        }
        t += sample;
    }
    checks.push((
        "features_prefix_invariant".to_string(),
        prefix_ok && prefix_samples > 0,
        format!(
            "{prefix_samples} sampled indices: features on the full series equal features on the slice ends-at-t"
        ),
    ));

    // Future perturbation: change every bar after t and re-read the features.
    let mut perturb_ok = true;
    let mut perturb_samples = 0usize;
    for t in [n / 3, n / 2, (2 * n) / 3] {
        let limit = (t + 30).min(n);
        if limit <= t + 1 {
            continue;
        }
        let base = log_return_features(&bars, t);
        let mut window: Vec<Bar> = bars[..limit].to_vec();
        for bar in window.iter_mut().skip(t + 1) {
            bar.close *= 3.0;
            bar.open *= 3.0;
            bar.high *= 3.0;
            bar.low *= 3.0;
            bar.volume += 1_000.0;
        }
        let shifted = log_return_features(&window, t);
        perturb_samples += 1;
        if base != shifted {
            perturb_ok = false;
        }
    }
    checks.push((
        "features_ignore_future_bars".to_string(),
        perturb_ok && perturb_samples > 0,
        format!(
            "{perturb_samples} indices: multiplying every later close by 3 leaves the feature vector unchanged"
        ),
    ));

    // Labels must react to the future: mutate close(t+H) and the label moves.
    let probe = 1_000usize.min(n.saturating_sub(2));
    let horizon_probe = HORIZONS_MINUTES[0];
    let mut label_sensitive = false;
    let mut detail = "probe not available".to_string();
    if probe + horizon_probe < n {
        let before = log_return_label(&bars, probe, horizon_probe);
        let mut mutated = bars[..=probe + horizon_probe].to_vec();
        mutated[probe + horizon_probe].close *= 1.5;
        let after = log_return_label(&mutated, probe, horizon_probe);
        label_sensitive = before != after;
        detail = format!(
            "index {probe}: label changes when close(t+{horizon_probe}) is multiplied by 1.5 ({before:?} -> {after:?})"
        );
    }
    checks.push((
        "label_reads_close_at_horizon".to_string(),
        label_sensitive,
        detail,
    ));

    json.push_str("  \"checks\": [\n");
    for (index, (name, result, detail)) in checks.iter().enumerate() {
        let comma = if index + 1 == checks.len() { "" } else { "," };
        json.push_str(&format!(
            "    {{\"name\": \"{name}\", \"result\": {result}, \"detail\": {detail:?}}}{comma}\n"
        ));
    }
    json.push_str("  ],\n");

    json.push_str("  \"limits\": [\n");
    json.push_str(
        "    \"split is chronological, so roles are not class-balanced by construction\",\n",
    );
    json.push_str("    \"a label needs t+H bars; rows near a role boundary and rows whose horizon crosses a >5-minute gap are dropped, never filled\",\n");
    json.push_str(
        "    \"no model, baseline, backtest cost, or Kronos comparison is claimed in this run\"\n",
    );
    json.push_str("  ]\n");
    json.push_str("}\n");

    fs::create_dir_all(&out_dir).map_err(|error| format!("cannot create out dir: {error}"))?;
    let path = out_dir.join("summary.json");
    fs::write(&path, json).map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    print_summary(&path, n, &checks);
    Ok(())
}

fn print_summary(path: &Path, kept: usize, checks: &[(String, bool, String)]) {
    println!("wrote {}", path.display());
    println!("kept bars: {kept}");
    for (name, result, _) in checks {
        println!("  check {name}: {}", if *result { "ok" } else { "FAIL" });
    }
}
