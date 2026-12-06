//! Domain models for illiquid fixed-income instruments, market comparables,
//! and calibrated valuation outputs.

use std::fmt;

/// Credit rating bucket mapped to ordinal numeric notches (1 = AAA, 10 = C/D).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CreditRating {
    AAA = 1,
    AA = 2,
    A = 3,
    BBB = 4,
    BB = 5,
    B = 6,
    CCC = 7,
    CC = 8,
    C = 9,
    D = 10,
}

impl CreditRating {
    pub fn notch(self) -> f64 {
        (self as u8) as f64
    }
}

/// Industry sector classification for comparable-bond matching.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sector {
    Financials,
    Industrials,
    Utilities,
    Energy,
    Technology,
    Sovereign,
}

/// Debt seniority in the capital structure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Seniority {
    Secured = 1,
    SeniorUnsecured = 2,
    Subordinated = 3,
}

impl Seniority {
    pub fn rank(self) -> f64 {
        (self as u8) as f64
    }
}

/// Fixed-income instrument (either an observed comparable or a target illiquid asset).
#[derive(Debug, Clone)]
pub struct BondInstrument {
    pub id: String,
    pub rating: CreditRating,
    pub sector: Sector,
    pub seniority: Seniority,
    /// Remaining time to maturity in years (must be > 0).
    pub tenor_years: f64,
    /// Annual coupon rate in decimal (e.g., 0.065 for 6.5%).
    pub coupon_rate: f64,
    /// Days since last observed trade (0.0 for actively traded comparables).
    pub staleness_days: f64,
    /// Bid-ask spread in basis points (proxy for market illiquidity).
    pub bid_ask_bps: f64,
}

/// Observed market quote for a comparable bond.
#[derive(Debug, Clone)]
pub struct MarketComparable {
    pub bond: BondInstrument,
    /// Observed credit spread over risk-free benchmark in basis points.
    pub observed_spread_bps: f64,
    /// Risk-free benchmark yield for this tenor in decimal (e.g., 0.042 for 4.2%).
    pub risk_free_yield: f64,
}

/// Calibrated valuation output with point estimate and conformal confidence interval.
#[derive(Debug, Clone)]
pub struct ValuationEstimate {
    pub bond_id: String,
    /// Point estimate of credit spread in basis points.
    pub predicted_spread_bps: f64,
    /// Point estimate of yield-to-maturity in decimal.
    pub predicted_yield: f64,
    /// Point estimate of clean price per 100 par.
    pub predicted_price: f64,
    /// Lower bound of (1 - alpha) conformal spread interval (bps).
    pub spread_ci_lower_bps: f64,
    /// Upper bound of (1 - alpha) conformal spread interval (bps).
    pub spread_ci_upper_bps: f64,
    /// Lower bound of (1 - alpha) conformal price interval (per 100 par).
    pub price_ci_lower: f64,
    /// Upper bound of (1 - alpha) conformal price interval (per 100 par).
    pub price_ci_upper: f64,
    /// Effective sample size (Kish's ESS) of comparable weights.
    pub effective_sample_size: f64,
    /// Epistemic + aleatoric uncertainty score (half-width in bps).
    pub uncertainty_bps: f64,
}

impl fmt::Display for ValuationEstimate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:<12} | Spread: {:7.2} bps [{:7.2}, {:7.2}] | Price: {:6.2} [{:6.2}, {:6.2}] | ESS: {:5.2}",
            self.bond_id,
            self.predicted_spread_bps,
            self.spread_ci_lower_bps,
            self.spread_ci_upper_bps,
            self.predicted_price,
            self.price_ci_lower,
            self.price_ci_upper,
            self.effective_sample_size
        )
    }
}
