//! Backtest helpers for Fase 5: explicit cost model, directional signal, and
//! trade return accounting.
//!
//! The backtest is offline and never executes an order. Costs are explicit
//! assumptions (fee, spread, slippage per side) and latency is counted in
//! whole 1-minute bars. Positive `direction` means long and negative means
//! short. Returns are simple returns on a fixed 1-unit stake; no funding or
//! borrow cost is modelled.

/// Per-side trading costs in basis points (1 bp = 0.01 %).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CostModel {
    pub fee_bps_per_side: f64,
    pub spread_bps_per_side: f64,
    pub slippage_bps_per_side: f64,
}

impl CostModel {
    /// Build a cost model, rejecting negative or non-finite components.
    pub fn new(
        fee_bps_per_side: f64,
        spread_bps_per_side: f64,
        slippage_bps_per_side: f64,
    ) -> Option<Self> {
        let values = [fee_bps_per_side, spread_bps_per_side, slippage_bps_per_side];
        if values
            .iter()
            .any(|value| !value.is_finite() || *value < 0.0)
        {
            return None;
        }
        Some(Self {
            fee_bps_per_side,
            spread_bps_per_side,
            slippage_bps_per_side,
        })
    }

    /// Total cost paid on one side, as a decimal fraction of notional.
    pub fn per_side_cost(&self) -> f64 {
        (self.fee_bps_per_side + self.spread_bps_per_side + self.slippage_bps_per_side) / 10_000.0
    }

    /// Round-trip cost (entry and exit), as a decimal fraction of notional.
    pub fn round_trip_cost(&self) -> f64 {
        2.0 * self.per_side_cost()
    }
}

/// Direction from class probabilities: `1` long, `-1` short, `0` flat.
///
/// A position is opened only when the directional class probability reaches
/// `threshold` and is strictly larger than the opposite class. With a
/// threshold of at least 0.5 the two classes cannot both pass.
pub fn directional_signal(p_down: f32, p_up: f32, threshold: f32) -> i8 {
    if !p_down.is_finite() || !p_up.is_finite() || !threshold.is_finite() || threshold < 0.0 {
        return 0;
    }
    if p_up >= threshold && p_up > p_down {
        1
    } else if p_down >= threshold && p_down > p_up {
        -1
    } else {
        0
    }
}

/// Gross simple return of one trade before costs.
///
/// Long: `exit / entry - 1`; short: `-(exit / entry - 1)`. Returns `None`
/// for a flat or invalid direction, invalid trigger, or invalid prices.
pub fn gross_trade_return(direction: i8, entry_price: f64, exit_price: f64) -> Option<f64> {
    if direction != 1 && direction != -1 {
        return None;
    }
    if !entry_price.is_finite()
        || !exit_price.is_finite()
        || entry_price <= 0.0
        || exit_price <= 0.0
    {
        return None;
    }
    let move_return = exit_price / entry_price - 1.0;
    Some(f64::from(direction) * move_return)
}

/// Net simple return after paying round-trip costs.
pub fn net_trade_return(
    direction: i8,
    entry_price: f64,
    exit_price: f64,
    costs: &CostModel,
) -> Option<(f64, f64)> {
    let gross = gross_trade_return(direction, entry_price, exit_price)?;
    let net = gross - costs.round_trip_cost();
    if !net.is_finite() {
        return None;
    }
    Some((gross, net))
}

/// Accumulated trade results on a fixed 1-unit stake (additive, not compounded).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TradeStats {
    pub trades: usize,
    pub long_trades: usize,
    pub short_trades: usize,
    pub wins: usize,
    pub gross_return_sum: f64,
    pub net_return_sum: f64,
    pub exposure_bars: usize,
}

impl TradeStats {
    pub fn record(&mut self, direction: i8, gross: f64, net: f64, exposure_bars: usize) {
        self.trades += 1;
        if direction > 0 {
            self.long_trades += 1;
        } else if direction < 0 {
            self.short_trades += 1;
        }
        if net > 0.0 {
            self.wins += 1;
        }
        self.gross_return_sum += gross;
        self.net_return_sum += net;
        self.exposure_bars += exposure_bars;
    }

    pub fn mean_net_return(&self) -> f64 {
        if self.trades == 0 {
            0.0
        } else {
            self.net_return_sum / self.trades as f64
        }
    }

    pub fn win_rate(&self) -> f64 {
        if self.trades == 0 {
            0.0
        } else {
            self.wins as f64 / self.trades as f64
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn costs_add_both_sides() {
        let costs = CostModel::new(20.0, 1.0, 5.0).expect("valid costs");
        assert!((costs.per_side_cost() - 0.0026).abs() < 1e-15);
        assert!((costs.round_trip_cost() - 0.0052).abs() < 1e-15);
        assert!(CostModel::new(-1.0, 0.0, 0.0).is_none());
        assert!(CostModel::new(0.0, f64::NAN, 0.0).is_none());
    }

    #[test]
    fn signal_needs_threshold_and_a_strict_leader() {
        assert_eq!(directional_signal(0.1, 0.7, 0.6), 1);
        assert_eq!(directional_signal(0.7, 0.1, 0.6), -1);
        assert_eq!(directional_signal(0.1, 0.5, 0.6), 0);
        assert_eq!(directional_signal(0.4, 0.4, 0.6), 0);
        assert_eq!(directional_signal(0.4, 0.4, 0.4), 0);
        assert_eq!(directional_signal(f32::NAN, 0.9, 0.6), 0);
    }

    #[test]
    fn net_return_is_direction_times_move_minus_costs() {
        let costs = CostModel::new(20.0, 1.0, 5.0).expect("valid costs");
        let (gross, net) = net_trade_return(1, 100.0, 101.0, &costs).expect("long return");
        assert!((gross - 0.01).abs() < 1e-12);
        assert!((net - (0.01 - 0.0052)).abs() < 1e-12);

        let (gross, net) = net_trade_return(-1, 100.0, 99.0, &costs).expect("short return");
        assert!((gross - 0.01).abs() < 1e-12);
        assert!((net - (0.01 - 0.0052)).abs() < 1e-12);

        assert!(net_trade_return(0, 100.0, 101.0, &costs).is_none());
        assert!(net_trade_return(1, 0.0, 101.0, &costs).is_none());
    }

    #[test]
    fn trade_stats_count_wins_and_exposure() {
        let mut stats = TradeStats::default();
        stats.record(1, 0.02, 0.015, 60);
        stats.record(-1, -0.01, -0.015, 60);
        assert_eq!(stats.trades, 2);
        assert_eq!(stats.long_trades, 1);
        assert_eq!(stats.short_trades, 1);
        assert_eq!(stats.wins, 1);
        assert_eq!(stats.exposure_bars, 120);
        assert!((stats.mean_net_return() - 0.0).abs() < 1e-12);
        assert!((stats.win_rate() - 0.5).abs() < 1e-12);
    }
}
