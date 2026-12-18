//! Risk gate Fase 5: pemeriksaan batas murni antara sinyal model dan
//! tindakan lanjutan.
//!
//! Modul ini tidak melakukan I/O, tidak menyimpan status, dan tidak pernah
//! mengirim order. Pemanggil memberi batas, keadaan saat ini, dan ukuran
//! posisi yang diusulkan; modul menjawab `Ok(stake)` atau alasan penolakan.
//! Semua angka harus finite; batas negatif dan `max_stake > max_total_exposure`
//! ditolak saat dibuat.

/// Batas keras untuk satu keputusan posisi.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiskLimits {
    /// Ukuran maksimum satu posisi, dalam satuan stake tetap.
    pub max_stake: f64,
    /// Total eksposur terbuka maksimum setelah posisi baru, dalam satuan stake.
    pub max_total_exposure: f64,
    /// Rugi harian maksimum (nilai positif). Bila terlampaui, posisi baru ditolak.
    pub max_daily_loss: f64,
}

impl RiskLimits {
    /// Membuat batas baru; menolak angka non-finite atau negatif, serta
    /// `max_stake` yang lebih besar dari `max_total_exposure`.
    pub fn new(max_stake: f64, max_total_exposure: f64, max_daily_loss: f64) -> Option<Self> {
        let values = [max_stake, max_total_exposure, max_daily_loss];
        if values
            .iter()
            .any(|value| !value.is_finite() || *value < 0.0)
        {
            return None;
        }
        if max_stake > max_total_exposure {
            return None;
        }
        Some(Self {
            max_stake,
            max_total_exposure,
            max_daily_loss,
        })
    }
}

/// Keadaan risiko saat ini.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RiskState {
    /// Total eksposur terbuka sebelum posisi baru.
    pub open_exposure: f64,
    /// Laba/rugi terealisasi hari ini (negatif berarti rugi).
    pub realized_pnl_today: f64,
}

/// Alasan posisi ditolak.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RiskReject {
    /// Nilai stake atau keadaan bukan bilangan finite.
    NotFinite,
    /// Stake nol atau negatif.
    NonPositiveStake,
    /// Stake melewati batas satu posisi.
    AboveMaxStake,
    /// Eksposur terbuka ditambah stake melewati batas total.
    AboveExposureLimit,
    /// Rugi harian sudah mencapai atau melewati batas.
    DailyLossLimitReached,
}

/// Memeriksa satu usulan posisi terhadap batas dan keadaan.
///
/// Mengembalikan `Ok(stake)` bila diizinkan, atau `Err(reason)` bila ditolak.
/// Posisi yang ditolak tidak mengubah keadaan apa pun.
pub fn check_stake(limits: &RiskLimits, state: &RiskState, stake: f64) -> Result<f64, RiskReject> {
    if !stake.is_finite()
        || !state.open_exposure.is_finite()
        || !state.realized_pnl_today.is_finite()
    {
        return Err(RiskReject::NotFinite);
    }
    if stake <= 0.0 {
        return Err(RiskReject::NonPositiveStake);
    }
    if state.realized_pnl_today < 0.0 && -state.realized_pnl_today >= limits.max_daily_loss {
        return Err(RiskReject::DailyLossLimitReached);
    }
    if stake > limits.max_stake {
        return Err(RiskReject::AboveMaxStake);
    }
    if state.open_exposure + stake > limits.max_total_exposure {
        return Err(RiskReject::AboveExposureLimit);
    }
    Ok(stake)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits() -> RiskLimits {
        RiskLimits::new(1.0, 3.0, 0.5).expect("valid limits")
    }

    #[test]
    fn limits_reject_invalid_values_and_inconsistent_caps() {
        assert!(RiskLimits::new(1.0, 3.0, 0.5).is_some());
        assert!(RiskLimits::new(-1.0, 3.0, 0.5).is_none());
        assert!(RiskLimits::new(1.0, f64::NAN, 0.5).is_none());
        assert!(RiskLimits::new(1.0, 3.0, f64::INFINITY).is_none());
        assert!(RiskLimits::new(2.0, 1.0, 0.5).is_none());
    }

    #[test]
    fn a_stake_inside_all_limits_is_allowed() {
        let state = RiskState {
            open_exposure: 1.5,
            realized_pnl_today: 0.2,
        };
        assert_eq!(check_stake(&limits(), &state, 1.0), Ok(1.0));
    }

    #[test]
    fn a_stake_above_the_single_position_cap_is_rejected() {
        let state = RiskState::default();
        assert_eq!(
            check_stake(&limits(), &state, 1.01),
            Err(RiskReject::AboveMaxStake)
        );
    }

    #[test]
    fn a_stake_that_exceeds_total_exposure_is_rejected() {
        let state = RiskState {
            open_exposure: 2.5,
            realized_pnl_today: 0.0,
        };
        assert_eq!(
            check_stake(&limits(), &state, 0.6),
            Err(RiskReject::AboveExposureLimit)
        );
        // Tepat di batas masih diizinkan.
        assert_eq!(check_stake(&limits(), &state, 0.5), Ok(0.5));
    }

    #[test]
    fn daily_loss_limit_blocks_new_positions_at_the_boundary() {
        let blocked = RiskState {
            open_exposure: 0.0,
            realized_pnl_today: -0.5,
        };
        assert_eq!(
            check_stake(&limits(), &blocked, 0.1),
            Err(RiskReject::DailyLossLimitReached)
        );
        let allowed = RiskState {
            open_exposure: 0.0,
            realized_pnl_today: -0.49,
        };
        assert_eq!(check_stake(&limits(), &allowed, 0.1), Ok(0.1));
    }

    #[test]
    fn non_positive_and_non_finite_values_are_rejected() {
        let state = RiskState::default();
        assert_eq!(
            check_stake(&limits(), &state, 0.0),
            Err(RiskReject::NonPositiveStake)
        );
        assert_eq!(
            check_stake(&limits(), &state, -1.0),
            Err(RiskReject::NonPositiveStake)
        );
        assert_eq!(
            check_stake(&limits(), &state, f64::NAN),
            Err(RiskReject::NotFinite)
        );
        let bad_state = RiskState {
            open_exposure: f64::INFINITY,
            realized_pnl_today: 0.0,
        };
        assert_eq!(
            check_stake(&limits(), &bad_state, 0.1),
            Err(RiskReject::NotFinite)
        );
    }
}
