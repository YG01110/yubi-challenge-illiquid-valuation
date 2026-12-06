//! Split Conformal Prediction for distribution-free, finite-sample
//! uncertainty calibration of illiquid fixed-income valuations.

use crate::models::{BondInstrument, MarketComparable, ValuationEstimate};
use crate::valuation::{estimate_raw_spread, price_from_yield, ValuationConfig};

/// Calibrated conformal predictor wrapping the kernel valuation engine.
#[derive(Debug, Clone)]
pub struct ConformalCalibrator {
    pub config: ValuationConfig,
    /// Target miscoverage rate (e.g., 0.10 for 90% confidence intervals).
    pub alpha: f64,
    /// Calibrated conformal quantile q_hat over normalized nonconformity scores.
    pub q_hat: f64,
}

impl ConformalCalibrator {
    /// Fits the conformal quantile on a held-out calibration set of market comparables
    /// using leave-one-out cross-evaluation against the remaining comparables.
    pub fn fit(
        calibration_set: &[MarketComparable],
        reference_pool: &[MarketComparable],
        alpha: f64,
        config: ValuationConfig,
    ) -> Self {
        let clamped_alpha = alpha.clamp(0.01, 0.50);
        if calibration_set.is_empty() {
            return Self {
                config,
                alpha: clamped_alpha,
                q_hat: 1.96,
            };
        }

        let mut scores = Vec::with_capacity(calibration_set.len());
        for cal in calibration_set {
            // Exclude exact self-match if present in reference_pool
            let filtered: Vec<MarketComparable> = reference_pool
                .iter()
                .filter(|r| r.bond.id != cal.bond.id)
                .cloned()
                .collect();
            let raw = estimate_raw_spread(&cal.bond, &filtered, &config);
            let residual = (cal.observed_spread_bps - raw.point_spread_bps).abs();
            let normalized = residual / raw.difficulty_scale_bps.max(1e-6);
            scores.push(normalized);
        }

        scores.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let n = scores.len();
        // Finite-sample conformal quantile: ceil((n + 1) * (1 - alpha)) / n
        let rank = (((n + 1) as f64) * (1.0 - clamped_alpha)).ceil() as usize;
        let idx = rank.saturating_sub(1).min(n - 1);
        let q_hat = scores[idx].max(0.5);

        Self {
            config,
            alpha: clamped_alpha,
            q_hat,
        }
    }

    /// Produces a point estimate and calibrated (1 - alpha) confidence interval
    /// for a target illiquid bond.
    pub fn predict(
        &self,
        target: &BondInstrument,
        risk_free_yield: f64,
        comparables: &[MarketComparable],
    ) -> ValuationEstimate {
        let raw = estimate_raw_spread(target, comparables, &self.config);
        let half_width_bps = (self.q_hat * raw.difficulty_scale_bps).max(1.0);

        let spread_lower = (raw.point_spread_bps - half_width_bps).max(0.0);
        let spread_upper = raw.point_spread_bps + half_width_bps;

        let predicted_yield = risk_free_yield + raw.point_spread_bps / 10_000.0;
        let yield_lower = risk_free_yield + spread_lower / 10_000.0;
        let yield_upper = risk_free_yield + spread_upper / 10_000.0;

        let predicted_price = price_from_yield(target.coupon_rate, predicted_yield, target.tenor_years);
        // Price moves inversely to yield
        let price_ci_lower = price_from_yield(target.coupon_rate, yield_upper, target.tenor_years);
        let price_ci_upper = price_from_yield(target.coupon_rate, yield_lower, target.tenor_years);

        ValuationEstimate {
            bond_id: target.id.clone(),
            predicted_spread_bps: raw.point_spread_bps,
            predicted_yield,
            predicted_price,
            spread_ci_lower_bps: spread_lower,
            spread_ci_upper_bps: spread_upper,
            price_ci_lower,
            price_ci_upper,
            effective_sample_size: raw.effective_sample_size,
            uncertainty_bps: half_width_bps,
        }
    }
}

/// Summary metrics for evaluating calibration quality on out-of-sample data.
#[derive(Debug, Clone, Copy)]
pub struct CalibrationMetrics {
    pub empirical_coverage: f64,
    pub mean_interval_width_bps: f64,
    pub mean_abs_error_bps: f64,
    pub winkler_score_bps: f64,
}

/// Evaluates empirical coverage, sharpness, MAE, and Winkler interval score.
pub fn evaluate_calibration(
    calibrator: &ConformalCalibrator,
    test_set: &[MarketComparable],
    reference_pool: &[MarketComparable],
) -> CalibrationMetrics {
    if test_set.is_empty() {
        return CalibrationMetrics {
            empirical_coverage: 0.0,
            mean_interval_width_bps: 0.0,
            mean_abs_error_bps: 0.0,
            winkler_score_bps: 0.0,
        };
    }

    let mut covered = 0usize;
    let mut total_width = 0.0;
    let mut total_abs_err = 0.0;
    let mut total_winkler = 0.0;
    let two_over_alpha = 2.0 / calibrator.alpha;

    for item in test_set {
        let est = calibrator.predict(&item.bond, item.risk_free_yield, reference_pool);
        let y = item.observed_spread_bps;
        let width = est.spread_ci_upper_bps - est.spread_ci_lower_bps;
        total_width += width;
        total_abs_err += (y - est.predicted_spread_bps).abs();

        if y >= est.spread_ci_lower_bps && y <= est.spread_ci_upper_bps {
            covered += 1;
            total_winkler += width;
        } else if y < est.spread_ci_lower_bps {
            total_winkler += width + two_over_alpha * (est.spread_ci_lower_bps - y);
        } else {
            total_winkler += width + two_over_alpha * (y - est.spread_ci_upper_bps);
        }
    }

    let n = test_set.len() as f64;
    CalibrationMetrics {
        empirical_coverage: (covered as f64) / n,
        mean_interval_width_bps: total_width / n,
        mean_abs_error_bps: total_abs_err / n,
        winkler_score_bps: total_winkler / n,
    }
}
