use std::time::Instant;
use yubi_challenge_illiquid_valuation::calibration::{evaluate_calibration, ConformalCalibrator};
use yubi_challenge_illiquid_valuation::models::{
    BondInstrument, CreditRating, MarketComparable, Sector, Seniority,
};
use yubi_challenge_illiquid_valuation::valuation::ValuationConfig;

/// Deterministic LCG PRNG for reproducible synthetic market generation.
struct Lcg(u64);
impl Lcg {
    fn next_f64(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 11) as f64) / ((1u64 << 53) as f64)
    }
    fn next_normal(&mut self) -> f64 {
        let u1 = self.next_f64().max(1e-12);
        let u2 = self.next_f64();
        (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
    }
}

fn generate_market_data(seed: u64, count: usize) -> Vec<MarketComparable> {
    let mut rng = Lcg(seed);
    let ratings = [
        CreditRating::AAA,
        CreditRating::AA,
        CreditRating::A,
        CreditRating::BBB,
        CreditRating::BB,
        CreditRating::B,
    ];
    let sectors = [
        Sector::Financials,
        Sector::Industrials,
        Sector::Utilities,
        Sector::Energy,
        Sector::Technology,
    ];
    let seniorities = [
        Seniority::Secured,
        Seniority::SeniorUnsecured,
        Seniority::Subordinated,
    ];

    (0..count)
        .map(|i| {
            let rating = ratings[(rng.next_f64() * ratings.len() as f64) as usize % ratings.len()];
            let sector = sectors[(rng.next_f64() * sectors.len() as f64) as usize % sectors.len()];
            let seniority =
                seniorities[(rng.next_f64() * seniorities.len() as f64) as usize % seniorities.len()];
            let tenor = 1.0 + rng.next_f64() * 14.0;
            let staleness = rng.next_f64() * 15.0;
            let bid_ask = 5.0 + rating.notch() * 4.0 + rng.next_f64() * 10.0;

            let base_spread = 22.0 * (1.52_f64).powf(rating.notch() - 1.0);
            let tenor_adj = 4.0 * tenor.ln();
            let sen_adj = (seniority.rank() - 1.0) * 18.0;
            let noise = rng.next_normal() * (8.0 + rating.notch() * 3.5);
            let observed_spread_bps = (base_spread + tenor_adj + sen_adj + noise).max(5.0);

            MarketComparable {
                bond: BondInstrument {
                    id: format!("COMP-{:04}", i),
                    rating,
                    sector,
                    seniority,
                    tenor_years: tenor,
                    coupon_rate: 0.04 + rating.notch() * 0.006,
                    staleness_days: staleness,
                    bid_ask_bps: bid_ask,
                },
                observed_spread_bps,
                risk_free_yield: 0.041 + 0.001 * tenor.ln(),
            }
        })
        .collect()
}

fn main() {
    println!("=== Yubi Illiquid Asset Valuation & Uncertainty Calibration Engine ===");
    let pool = generate_market_data(42, 300);
    let (ref_pool, rest) = pool.split_at(180);
    let (cal_set, test_set) = rest.split_at(60);

    let cfg = ValuationConfig::default();
    let t0 = Instant::now();
    let calibrator = ConformalCalibrator::fit(cal_set, ref_pool, 0.10, cfg);
    let fit_ms = t0.elapsed().as_secs_f64() * 1000.0;

    let t1 = Instant::now();
    let metrics = evaluate_calibration(&calibrator, test_set, ref_pool);
    let eval_ms = t1.elapsed().as_secs_f64() * 1000.0;

    println!(
        "Conformal Fit (alpha=0.10, target=90% coverage): q_hat={:.4} | fit={:.2}ms | eval={:.2}ms",
        calibrator.q_hat, fit_ms, eval_ms
    );
    println!(
        "Out-of-Sample Metrics (n={}): Coverage={:.1}% | MeanWidth={:.2} bps | MAE={:.2} bps | Winkler={:.2} bps\n",
        test_set.len(),
        metrics.empirical_coverage * 100.0,
        metrics.mean_interval_width_bps,
        metrics.mean_abs_error_bps,
        metrics.winkler_score_bps
    );

    let targets = vec![
        BondInstrument {
            id: "ILLIQ-BBB-5Y".into(),
            rating: CreditRating::BBB,
            sector: Sector::Industrials,
            seniority: Seniority::SeniorUnsecured,
            tenor_years: 5.0,
            coupon_rate: 0.062,
            staleness_days: 45.0,
            bid_ask_bps: 35.0,
        },
        BondInstrument {
            id: "ILLIQ-BB-8Y".into(),
            rating: CreditRating::BB,
            sector: Sector::Energy,
            seniority: Seniority::Subordinated,
            tenor_years: 8.0,
            coupon_rate: 0.085,
            staleness_days: 90.0,
            bid_ask_bps: 75.0,
        },
        BondInstrument {
            id: "ILLIQ-AA-3Y".into(),
            rating: CreditRating::AA,
            sector: Sector::Financials,
            seniority: Seniority::Secured,
            tenor_years: 3.0,
            coupon_rate: 0.048,
            staleness_days: 12.0,
            bid_ask_bps: 10.0,
        },
    ];

    println!("Sample Illiquid Asset Valuations:");
    for b in &targets {
        let est = calibrator.predict(b, 0.042, ref_pool);
        println!("  {}", est);
    }
}
