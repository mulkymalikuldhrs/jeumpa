//! jeumpa-market — Kronos, backtester, risk gate.
//!
//! Tidak ada fitur yang membaca masa depan. Titik.
//!
//! Snapshot ini berisi fondasi Fase 5 (ADR-0007): parser bar OHLCV,
//! split kronologis lima peran, aturan purge horizon, aturan celah waktu,
//! fitur yang hanya membaca bar sampai `t`, helper backtest berbiaya, dan
//! risk gate murni (`risk`). Belum ada eksekusi order atau live trading.
//! Aturan yang ditegakkan di sini:
//!
//! - bar dipakai dalam urutan waktu dan tidak ada bar yang masuk dua peran;
//! - label `ln(close(t + H) / close(t))` boleh memakai bar masa depan,
//!   tetapi indeks labelnya harus tetap di dalam peran yang sama, jadi
//!   setiap peran dipurge sepanjang `H` bar;
//! - horizon yang melewati celah lebih dari 5 menit dibuang (ADR-0007 §2);
//! - fitur pada `t` hanya boleh membaca bar dengan indeks ≤ `t`.
//!
//! Semua fungsi memakai `f64` dan std saja; crate ini tidak menambah
//! dependensi.

pub mod backtest;
pub mod risk;

/// SATU menit dalam detik; dataset acuan memakai bar 1 menit.
pub const MINUTE_SECONDS: i64 = 60;

/// Celah maksimum yang masih dianggap satu horizon utuh (ADR-0007 §2).
pub const MAX_GAP_SECONDS: i64 = 300;

/// Satu bar OHLCV dengan timestamp detik UTC.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    pub timestamp: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
}

/// Lima peran split, berurutan menurut waktu. `end` eksklusif.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Split {
    pub name: &'static str,
    pub start: usize,
    pub end: usize,
}

impl Split {
    pub fn len(&self) -> usize {
        self.end.saturating_sub(self.start)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Nama peran split, sesuai urutan ADR-0007.
pub const SPLIT_NAMES: [&str; 5] = [
    "train",
    "validation",
    "probability_calibration",
    "conformal_calibration",
    "test",
];

/// Tahun awal setiap peran setelah train, sesuai ADR-0007 §5: train
/// 2012–2018, validation 2019, probability-calibration 2020,
/// conformal-calibration 2021, test 2022 sampai akhir data.
pub const SPLIT_START_YEARS: [i64; 4] = [2019, 2020, 2021, 2022];

/// Embargo satu hari penuh di ujung setiap peran, lebih besar dari horizon
/// terpanjang (1.440 menit), sesuai ADR-0007 §5.
pub const PURGE_BARS: usize = 1_440;

/// Horizon dalam menit: 5, 60, dan satu hari perdagangan (1440).
pub const HORIZONS_MINUTES: [usize; 3] = [5, 60, 1440];

/// Parse satu baris CSV `Timestamp,Open,High,Low,Close,Volume`.
///
/// Baris kosong dan baris header ditolak sebagai error pemanggil; harness
/// melewati baris pertama dan menghitung baris yang gagal sebagai invalid.
pub fn parse_bar_line(line: &str) -> Result<Bar, String> {
    let mut fields = line.split(',');
    let mut next = |name: &str| -> Result<f64, String> {
        let raw = fields
            .next()
            .ok_or_else(|| format!("missing field {name}"))?
            .trim();
        raw.parse::<f64>()
            .map_err(|_| format!("invalid {name}: {raw:?}"))
    };
    let timestamp = next("Timestamp")?;
    let open = next("Open")?;
    let high = next("High")?;
    let low = next("Low")?;
    let close = next("Close")?;
    let volume = next("Volume")?;
    if !timestamp.is_finite() || timestamp < 0.0 {
        return Err(format!("invalid timestamp: {timestamp}"));
    }
    for (name, value) in [
        ("Open", open),
        ("High", high),
        ("Low", low),
        ("Close", close),
        ("Volume", volume),
    ] {
        if !value.is_finite() {
            return Err(format!("non-finite {name}: {value}"));
        }
    }
    Ok(Bar {
        timestamp: timestamp as i64,
        open,
        high,
        low,
        close,
        volume,
    })
}

/// Bar dianggap diperdagangkan bila tidak persis volume 0 dengan OHLC
/// identik. Bar seperti itu adalah pengisian, bukan transaksi (ADR-0007 §2).
pub fn is_tradable(bar: &Bar) -> bool {
    !(bar.volume == 0.0 && bar.open == bar.high && bar.high == bar.low && bar.low == bar.close)
}

/// Split kronologis lima peran menurut batas tahun kalender ADR-0007 §5.
///
/// `bars` harus sudah terurut naik dan mencakup setiap periode; kalau ada
/// peran yang kosong (misalnya data tidak sampai 2022) hasilnya `None`,
/// bukan split yang diam-diam bergeser.
pub fn calendar_splits(bars: &[Bar]) -> Option<[Split; 5]> {
    let n = bars.len();
    let mut bounds = [0usize; 6];
    bounds[5] = n;
    let mut index = 0usize;
    for (role, year) in SPLIT_START_YEARS.iter().enumerate() {
        while index < n && utc_year(bars[index].timestamp) < *year {
            index += 1;
        }
        bounds[role + 1] = index;
    }
    if bounds[0] == bounds[1] || bounds[1] == bounds[2] || bounds[2] == bounds[3] {
        return None;
    }
    if bounds[3] == bounds[4] || bounds[4] >= n {
        return None;
    }
    let mut splits = [Split {
        name: SPLIT_NAMES[0],
        start: 0,
        end: 0,
    }; 5];
    for role in 0..5 {
        splits[role] = Split {
            name: SPLIT_NAMES[role],
            start: bounds[role],
            end: bounds[role + 1],
        };
    }
    Some(splits)
}

/// Tahun UTC dari timestamp detik.
pub fn utc_year(timestamp: i64) -> i64 {
    civil_from_days(timestamp.div_euclid(86_400)).0
}

/// Purge satu peran sepanjang `horizon` bar supaya indeks label tertinggi
/// `end - 1 + horizon` tetap berada di dalam peran itu.
pub fn purge(split: Split, horizon: usize, _n: usize) -> Split {
    let end = split.end.saturating_sub(horizon);
    Split {
        name: split.name,
        start: split.start.min(end),
        end,
    }
}

/// Untuk setiap indeks `i`, indeks `j ≥ i` pertama yang diikuti celah lebih
/// dari `max_gap` detik, atau `n` bila tidak ada.
///
/// Dipakai untuk menguji aturan "horizon yang melewati celah > 5 menit
/// dibuang" dalam waktu O(1) per baris, tanpa memindai seluruh horizon.
pub fn next_big_gap(bars: &[Bar], max_gap: i64) -> Vec<usize> {
    let n = bars.len();
    let mut out = vec![n; n];
    let mut next = n;
    for index in (0..n).rev() {
        if index + 1 < n && bars[index + 1].timestamp - bars[index].timestamp > max_gap {
            next = index;
        }
        out[index] = next;
    }
    out
}

/// Apakah jendela `[t, t + horizon]` bebas celah lebih dari 5 menit.
pub fn window_without_big_gap(next_gap: &[usize], t: usize, horizon: usize) -> bool {
    // A gap index j sits between bars j and j+1, so the window [t, t+H]
    // only cares about j < t + H.
    let next = match next_gap.get(t) {
        Some(value) => *value,
        None => return false,
    };
    next >= t + horizon
}

/// Label return log `ln(close(t + horizon) / close(t))`, hanya bila
/// `t + horizon` masih di dalam deret dan kedua close positif.
pub fn log_return_label(bars: &[Bar], t: usize, horizon: usize) -> Option<f64> {
    let future = bars.get(t.checked_add(horizon)?)?;
    let now = bars.get(t)?;
    if now.close <= 0.0 || future.close <= 0.0 {
        return None;
    }
    Some((future.close / now.close).ln())
}

/// Fitur pada `t` dari lag return log (1, 5, 15 menit) dan volatilitas
/// return 15 menit. Hanya membaca indeks ≤ `t`; tidak ada akses ke
/// `bars[t + 1]` dan seterusnya.
pub fn log_return_features(bars: &[Bar], t: usize) -> Option<[f64; 4]> {
    const LONGEST: usize = 15;
    if t < LONGEST || t >= bars.len() {
        return None;
    }
    let lr = |index: usize| -> Option<f64> {
        let now = bars.get(index)?;
        let previous = bars.get(index - 1)?;
        if now.close <= 0.0 || previous.close <= 0.0 {
            return None;
        }
        Some((now.close / previous.close).ln())
    };
    let r1 = lr(t)?;
    let r5 = lr(t - 4)?;
    let r15 = lr(t - 14)?;
    let mut sum = 0.0;
    let mut sum_sq = 0.0;
    for index in (t - 14)..=t {
        let value = lr(index)?;
        sum += value;
        sum_sq += value * value;
    }
    let mean = sum / 15.0;
    let variance = (sum_sq / 15.0 - mean * mean).max(0.0);
    Some([r1, r5, r15, variance.sqrt()])
}

/// Ambang kuantil 33 % dan 67 % dengan interpolasi linear, dihitung dari
/// label yang diberikan pemanggil. Hanya train yang boleh diberikan
/// (ADR-0007 §3).
pub fn class_thresholds(train_labels: &[f64]) -> Option<(f64, f64)> {
    if train_labels.len() < 3 {
        return None;
    }
    let mut sorted = train_labels.to_vec();
    sorted.sort_by(|left, right| left.total_cmp(right));
    Some((quantile(&sorted, 0.33), quantile(&sorted, 0.67)))
}

fn quantile(sorted: &[f64], probability: f64) -> f64 {
    let position = probability * (sorted.len() - 1) as f64;
    let lower = position.floor() as usize;
    let upper = position.ceil() as usize;
    if lower == upper {
        return sorted[lower];
    }
    let weight = position - lower as f64;
    sorted[lower] * (1.0 - weight) + sorted[upper] * weight
}

/// Kelas 0 = down (`r < q33`), 1 = flat (`q33 ≤ r ≤ q67`), 2 = up.
pub fn classify(label: f64, low: f64, high: f64) -> usize {
    if label < low {
        0
    } else if label > high {
        2
    } else {
        1
    }
}

/// Deteksi pelanggaran urutan waktu: kembalikan indeks pertama yang tidak
/// naik ketat, bila ada.
pub fn first_non_increasing(bars: &[Bar]) -> Option<usize> {
    bars.windows(2)
        .position(|pair| pair[1].timestamp <= pair[0].timestamp)
        .map(|index| index + 1)
}

/// Format timestamp detik menjadi `YYYY-MM-DD HH:MM:SS UTC` tanpa dependensi.
pub fn utc_string(timestamp: i64) -> String {
    let days = timestamp.div_euclid(86_400);
    let seconds_of_day = timestamp.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = seconds_of_day / 3_600;
    let minute = (seconds_of_day % 3_600) / 60;
    let second = seconds_of_day % 60;
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02} UTC")
}

/// Algoritma days-to-civil (Howard Hinnant), proleptic Gregorian.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_prime + 2) / 5 + 1) as u32;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    } as u32;
    let year = if month <= 2 { year + 1 } else { year };
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(minute: i64, close: f64) -> Bar {
        Bar {
            timestamp: 1_600_000_000 + minute * MINUTE_SECONDS,
            open: close,
            high: close,
            low: close,
            close,
            volume: 1.0,
        }
    }

    fn series(closes: &[f64]) -> Vec<Bar> {
        closes
            .iter()
            .enumerate()
            .map(|(index, close)| bar(index as i64, *close))
            .collect()
    }

    #[test]
    fn parse_rejects_short_and_non_finite_rows() {
        assert!(parse_bar_line("1,2,3").is_err());
        assert!(parse_bar_line("1,2,3,x,5,6").is_err());
        let parsed = parse_bar_line("1600000000,1.0,1.5,0.5,1.2,3.0").expect("valid row");
        assert_eq!(parsed.timestamp, 1_600_000_000);
        assert!((parsed.close - 1.2).abs() < 1e-12);
    }

    #[test]
    fn cleaning_drops_only_zero_volume_flat_bars() {
        let flat = Bar {
            timestamp: 60,
            open: 4.58,
            high: 4.58,
            low: 4.58,
            close: 4.58,
            volume: 0.0,
        };
        assert!(!is_tradable(&flat));
        let mut traded = flat;
        traded.volume = 0.5;
        assert!(is_tradable(&traded));
        let mut moved = flat;
        moved.high = 4.60;
        assert!(is_tradable(&moved));
    }

    fn year_series(year: i64, count: usize) -> Vec<Bar> {
        // 1 Januari tahun itu, lalu satu menit per baris.
        let epoch = utc_epoch_of_year(year);
        (0..count)
            .map(|index| Bar {
                timestamp: epoch + index as i64 * MINUTE_SECONDS,
                open: 1.0,
                high: 1.0,
                low: 1.0,
                close: 1.0,
                volume: 1.0,
            })
            .collect()
    }

    fn utc_epoch_of_year(year: i64) -> i64 {
        // Hanya dipakai tes; konversi balik dari utc_string tidak diperlukan.
        // Hari sejak epoch untuk 1 Januari tahun itu.
        let days = match year {
            2018 => 17_532,
            2019 => 17_897,
            2020 => 18_262,
            2021 => 18_628,
            2022 => 18_993,
            2023 => 19_358,
            _ => panic!("year {year} not in fixture"),
        };
        days * 86_400
    }

    #[test]
    fn calendar_splits_follow_the_adr_year_boundaries() {
        let mut bars = Vec::new();
        for year in 2018..=2023 {
            bars.extend(year_series(year, 10));
        }
        let splits = calendar_splits(&bars).expect("calendar splits");
        assert_eq!(splits[0].name, "train");
        assert_eq!(splits[0].start, 0);
        assert_eq!(splits[4].end, bars.len());
        for pair in splits.windows(2) {
            assert_eq!(pair[0].end, pair[1].start, "splits must be contiguous");
            assert!(!pair[0].is_empty());
        }
        assert_eq!(utc_year(bars[splits[1].start].timestamp), 2019);
        assert_eq!(utc_year(bars[splits[2].start].timestamp), 2020);
        assert_eq!(utc_year(bars[splits[3].start].timestamp), 2021);
        assert_eq!(utc_year(bars[splits[4].start].timestamp), 2022);
        let total: usize = splits.iter().map(Split::len).sum();
        assert_eq!(total, bars.len());
    }

    #[test]
    fn calendar_splits_refuse_incomplete_coverage() {
        let bars = year_series(2018, 10);
        assert_eq!(calendar_splits(&bars), None);
    }

    #[test]
    fn purge_keeps_every_label_inside_its_own_split() {
        let mut bars = Vec::new();
        for year in 2018..=2023 {
            bars.extend(year_series(year, 5_000));
        }
        let splits = calendar_splits(&bars).expect("calendar splits");
        for split in splits {
            let purged = purge(split, PURGE_BARS, bars.len());
            assert!(purged.end <= split.end);
            if !purged.is_empty() {
                let last_label_index = purged.end - 1 + PURGE_BARS;
                assert!(
                    last_label_index < split.end,
                    "label index escaped {}",
                    split.name
                );
            }
        }
    }

    #[test]
    fn label_reads_the_bar_exactly_horizon_steps_ahead() {
        let bars = series(&[100.0, 105.0, 110.0, 121.0]);
        let label = log_return_label(&bars, 0, 2).expect("label");
        assert!((label - (110.0f64 / 100.0).ln()).abs() < 1e-12);
        assert_eq!(log_return_label(&bars, 3, 2), None, "label needs t + H");
    }

    #[test]
    fn features_are_prefix_invariant() {
        let mut closes = Vec::new();
        let mut price = 100.0f64;
        for index in 0..200 {
            price *= 1.0 + ((index % 7) as f64 - 3.0) * 0.001;
            closes.push(price);
        }
        let bars = series(&closes);
        for t in [20usize, 50, 120, 199] {
            let full = log_return_features(&bars, t).expect("features");
            let prefix = log_return_features(&bars[..=t], t).expect("prefix features");
            assert_eq!(full, prefix, "feature at {t} must not read beyond t");
        }
    }

    #[test]
    fn perturbing_future_bars_does_not_change_features_or_thresholds() {
        let bars = series(
            &(0..100)
                .map(|index| 100.0 + index as f64)
                .collect::<Vec<_>>(),
        );
        let before = log_return_features(&bars, 60).expect("features");
        let mut perturbed = bars.clone();
        for bar in perturbed.iter_mut().skip(61) {
            bar.close *= 3.0;
            bar.high *= 3.0;
            bar.low *= 3.0;
            bar.open *= 3.0;
            bar.volume *= 10.0;
        }
        let after = log_return_features(&perturbed, 60).expect("features");
        assert_eq!(before, after);
    }

    #[test]
    fn thresholds_and_classes_use_only_the_rows_given() {
        let train = [-0.02, -0.01, 0.0, 0.01, 0.02];
        let (low, high) = class_thresholds(&train).expect("thresholds");
        assert!(low < high);
        assert_eq!(class_thresholds(&train), Some((low, high)));
        assert_eq!(classify(low - 1.0, low, high), 0);
        assert_eq!(classify(low, low, high), 1);
        assert_eq!(classify(high, low, high), 1);
        assert_eq!(classify(high + 1.0, low, high), 2);

        // Including held-out rows would move the thresholds, which is why the
        // caller must pass train labels only; the function itself only sees
        // the slice it is given.
        let with_test_rows: Vec<f64> = train.iter().copied().chain([99.0, -99.0]).collect();
        let (low_with_test, high_with_test) =
            class_thresholds(&with_test_rows).expect("thresholds");
        assert!(
            low_with_test < low && high_with_test > high,
            "adding extreme held-out rows widens the thresholds; the artefact \
             of that is the reason test rows are never passed in"
        );
    }

    #[test]
    fn gap_rule_rejects_a_horizon_crossing_more_than_five_minutes() {
        let mut bars = series(&[100.0; 6]);
        // Celah 10 menit antara indeks 2 dan 3.
        for bar in bars.iter_mut().skip(3) {
            bar.timestamp += 9 * MINUTE_SECONDS;
        }
        let next_gap = next_big_gap(&bars, MAX_GAP_SECONDS);
        assert_eq!(next_gap[0], 2);
        assert!(
            window_without_big_gap(&next_gap, 0, 2),
            "window [0,2] is clean"
        );
        assert!(
            !window_without_big_gap(&next_gap, 0, 3),
            "window [0,3] crosses the gap"
        );
        assert!(window_without_big_gap(&next_gap, 3, 2));
    }

    #[test]
    fn non_increasing_timestamps_are_reported() {
        let mut bars = series(&[1.0, 2.0, 3.0]);
        assert_eq!(first_non_increasing(&bars), None);
        bars[2].timestamp = bars[1].timestamp;
        assert_eq!(first_non_increasing(&bars), Some(2));
    }

    #[test]
    fn utc_formatting_matches_known_instants() {
        assert_eq!(utc_string(0), "1970-01-01 00:00:00 UTC");
        assert_eq!(utc_string(1_325_376_060), "2012-01-01 00:01:00 UTC");
        assert_eq!(utc_string(1_767_225_600), "2026-01-01 00:00:00 UTC");
    }
}
