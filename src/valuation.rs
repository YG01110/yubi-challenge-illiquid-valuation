//! Kernel-weighted comparable-bond spread inference and fixed-income pricing.

use crate::models::{BondInstrument, MarketComparable};

/// Hyperparameters for the comparable-bond kernel estimator.
#[derive(Debug, Clone, Copy)]
pub struct ValuationConfig {
    pub bandwidth: f64,
    pub rating_weight: f64,
    pub tenor_weight: f64,
    pub seniority_weight: f64,
    pub sector_mismatch_penalty: f64,
    pub staleness_decay: f64,
    pub base_dispersion_bps: f64,
}

impl Default for ValuationConfig {
    fn default() -> Self {
        Self {
            bandwidth: 1.25,
            rating_weight: 1.2,
            tenor_weight: 1.0,
            seniority_weight: 0.8,
            sector_mismatch_penalty: 1.1,
            staleness_decay: 0.015,
            base_dispersion_bps: 12.0,
        }
    }
}

/// Raw (uncalibrated) inference output from the kernel estimator.
#[derive(Debug, Clone, Copy)]
pub struct RawSpreadEstimate {
    pub point_spread_bps: f64,
    pub local_std_bps: f64,
    pub effective_sample_size: f64,
    pub difficulty_scale_bps: f64,
}

/// Computes the feature-space distance between a target bond and a comparable.
pub fn feature_distance(
    target: &BondInstrument,
    comp: &BondInstrument,
    cfg: &ValuationConfig,
) -> f64 {
    let d_rating = (target.rating.notch() - comp.rating.notch()) * cfg.rating_weight;
    let t1 = target.tenor_years.max(0.05);
    let t2 = comp.tenor_years.max(0.05);
    let d_tenor = (t1.ln() - t2.ln()) * cfg.tenor_weight;
    let d_seniority = (target.seniority.rank() - comp.seniority.rank()) * cfg.seniority_weight;
    let d_sector = if target.sector == comp.sector {
        0.0
    } else {
        cfg.sector_mismatch_penalty
    };

    (d_rating * d_rating + d_tenor * d_tenor + d_seniority * d_seniority + d_sector * d_sector)
        .sqrt()
}

/// Estimates credit spread (bps) and local uncertainty scale using Nadaraya-Watson
/// kernel regression over market comparables.
pub fn estimate_raw_spread(
    target: &BondInstrument,
    comparables: &[MarketComparable],
    cfg: &ValuationConfig,
) -> RawSpreadEstimate {
    if comparables.is_empty() {
        let prior = prior_spread_bps(target);
        let diff = difficulty_heuristic(target, cfg.base_dispersion_bps * 3.0, 1.0, cfg);
        return RawSpreadEstimate {
            point_spread_bps: prior,
            local_std_bps: cfg.base_dispersion_bps * 3.0,
            effective_sample_size: 0.0,
            difficulty_scale_bps: diff,
        };
    }

    let two_h2 = 2.0 * cfg.bandwidth * cfg.bandwidth;
    let mut weights = Vec::with_capacity(comparables.len());
    let mut sum_w = 0.0;
    let mut sum_w2 = 0.0;
    let mut weighted_spread = 0.0;

    for c in comparables {
        let dist = feature_distance(target, &c.bond, cfg);
        let stale_factor = (-cfg.staleness_decay * c.bond.staleness_days.max(0.0)).exp();
        let w = (-(dist * dist) / two_h2).exp() * stale_factor;
        weights.push(w);
        sum_w += w;
        sum_w2 += w * w;
        weighted_spread += w * c.observed_spread_bps;
    }

    if sum_w <= 1e-12 {
        let prior = prior_spread_bps(target);
        let diff = difficulty_heuristic(target, cfg.base_dispersion_bps * 3.0, 1.0, cfg);
        return RawSpreadEstimate {
            point_spread_bps: prior,
            local_std_bps: cfg.base_dispersion_bps * 3.0,
            effective_sample_size: 0.0,
            difficulty_scale_bps: diff,
        };
    }

    let point_spread = (weighted_spread / sum_w).max(0.0);
    let ess = (sum_w * sum_w) / sum_w2.max(1e-18);

    let mut weighted_var = 0.0;
    for (c, &w) in comparables.iter().zip(weights.iter()) {
        let diff = c.observed_spread_bps - point_spread;
        weighted_var += w * diff * diff;
    }
    let local_std = (weighted_var / sum_w).sqrt().max(cfg.base_dispersion_bps);
    let difficulty = difficulty_heuristic(target, local_std, ess, cfg);

    RawSpreadEstimate {
        point_spread_bps: point_spread,
        local_std_bps: local_std,
        effective_sample_size: ess,
        difficulty_scale_bps: difficulty,
    }
}

/// Heteroscedastic difficulty estimator: increases monotonically with
/// local dispersion, bond staleness, bid-ask width, and low ESS.
fn difficulty_heuristic(
    target: &BondInstrument,
    local_std_bps: f64,
    ess: f64,
    cfg: &ValuationConfig,
) -> f64 {
    let ess_penalty = 1.0 / ess.max(1.0).sqrt();
    let staleness_penalty = 1.0 + 0.02 * target.staleness_days.max(0.0);
    let liquidity_penalty = 0.25 * target.bid_ask_bps.max(0.0);
    (local_std_bps * (1.0 + ess_penalty) * staleness_penalty + liquidity_penalty)
        .max(cfg.base_dispersion_bps)
}

/// Structural credit-spread prior (bps) when no comparable liquidity exists.
fn prior_spread_bps(target: &BondInstrument) -> f64 {
    let notch = target.rating.notch();
    25.0 * (1.55_f64).powf(notch - 1.0)
}

/// Computes clean bond price per 100 par using semi-annual compounding.
/// Clamps yield at -0.99 to prevent division-by-zero singularities.
pub fn price_from_yield(coupon_rate: f64, yield_to_maturity: f64, tenor_years: f64) -> f64 {
    let y = yield_to_maturity.max(-0.99);
    let periods = (tenor_years.max(0.01) * 2.0).round().max(1.0) as usize;
    let semi_coupon = 100.0 * coupon_rate.max(0.0) / 2.0;
    let r = y / 2.0;

    let mut pv = 0.0;
    let mut discount = 1.0;
    let step = 1.0 + r;
    for _ in 0..periods {
        discount *= step;
        pv += semi_coupon / discount;
    }
    pv += 100.0 / discount;
    pv.max(0.0)
}
