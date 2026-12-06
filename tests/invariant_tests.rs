use yubi_challenge_illiquid_valuation::calibration::{evaluate_calibration, ConformalCalibrator};
use yubi_challenge_illiquid_valuation::models::{
    BondInstrument, CreditRating, MarketComparable, Sector, Seniority,
};
use yubi_challenge_illiquid_valuation::valuation::{price_from_yield, ValuationConfig};

fn sample_comparables() -> Vec<MarketComparable> {
    vec![
        MarketComparable {
            bond: BondInstrument {
                id: "C1".into(),
                rating: CreditRating::BBB,
                sector: Sector::Industrials,
                seniority: Seniority::SeniorUnsecured,
                tenor_years: 5.0,
                coupon_rate: 0.06,
                staleness_days: 1.0,
                bid_ask_bps: 10.0,
            },
            observed_spread_bps: 140.0,
            risk_free_yield: 0.04,
        },
        MarketComparable {
            bond: BondInstrument {
                id: "C2".into(),
                rating: CreditRating::BBB,
                sector: Sector::Industrials,
                seniority: Seniority::SeniorUnsecured,
                tenor_years: 6.0,
                coupon_rate: 0.062,
                staleness_days: 2.0,
                bid_ask_bps: 12.0,
            },
            observed_spread_bps: 155.0,
            risk_free_yield: 0.041,
        },
        MarketComparable {
            bond: BondInstrument {
                id: "C3".into(),
                rating: CreditRating::BB,
                sector: Sector::Industrials,
                seniority: Seniority::Subordinated,
                tenor_years: 5.0,
                coupon_rate: 0.08,
                staleness_days: 3.0,
                bid_ask_bps: 25.0,
            },
            observed_spread_bps: 280.0,
            risk_free_yield: 0.04,
        },
    ]
}

#[test]
fn invariant_uncertainty_monotonic_in_staleness_and_bid_ask() {
    let comps = sample_comparables();
    let cal = ConformalCalibrator::fit(&comps, &comps, 0.10, ValuationConfig::default());

    let fresh = BondInstrument {
        id: "FRESH".into(),
        rating: CreditRating::BBB,
        sector: Sector::Industrials,
        seniority: Seniority::SeniorUnsecured,
        tenor_years: 5.0,
        coupon_rate: 0.06,
        staleness_days: 0.0,
        bid_ask_bps: 5.0,
    };
    let stale = BondInstrument {
        id: "STALE".into(),
        staleness_days: 60.0,
        bid_ask_bps: 5.0,
        ..fresh.clone()
    };
    let illiquid = BondInstrument {
        id: "ILLIQ".into(),
        staleness_days: 60.0,
        bid_ask_bps: 80.0,
        ..fresh.clone()
    };

    let e_fresh = cal.predict(&fresh, 0.04, &comps);
    let e_stale = cal.predict(&stale, 0.04, &comps);
    let e_illiq = cal.predict(&illiquid, 0.04, &comps);

    assert!(e_stale.uncertainty_bps > e_fresh.uncertainty_bps);
    assert!(e_illiq.uncertainty_bps > e_stale.uncertainty_bps);
}

#[test]
fn invariant_price_yield_ordering_and_non_negativity() {
    let comps = sample_comparables();
    let cal = ConformalCalibrator::fit(&comps, &comps, 0.10, ValuationConfig::default());

    let target = BondInstrument {
        id: "TARGET".into(),
        rating: CreditRating::BBB,
        sector: Sector::Utilities,
        seniority: Seniority::SeniorUnsecured,
        tenor_years: 7.0,
        coupon_rate: 0.065,
        staleness_days: 20.0,
        bid_ask_bps: 20.0,
    };

    let est = cal.predict(&target, 0.042, &comps);
    assert!(est.predicted_spread_bps >= 0.0);
    assert!(est.spread_ci_lower_bps <= est.predicted_spread_bps);
    assert!(est.predicted_spread_bps <= est.spread_ci_upper_bps);
    assert!(est.price_ci_lower <= est.predicted_price);
    assert!(est.predicted_price <= est.price_ci_upper);
    assert!(est.price_ci_lower >= 0.0);
}

#[test]
fn edge_case_empty_comparables_falls_back_to_prior() {
    let empty: Vec<MarketComparable> = vec![];
    let cal = ConformalCalibrator::fit(&empty, &empty, 0.10, ValuationConfig::default());

    let distressed = BondInstrument {
        id: "DISTRESSED".into(),
        rating: CreditRating::CCC,
        sector: Sector::Energy,
        seniority: Seniority::Subordinated,
        tenor_years: 2.0,
        coupon_rate: 0.12,
        staleness_days: 120.0,
        bid_ask_bps: 200.0,
    };

    let est = cal.predict(&distressed, 0.04, &empty);
    assert!(est.predicted_spread_bps > 100.0);
    assert!(est.effective_sample_size == 0.0);
    assert!(est.predicted_price > 0.0);
    assert!(price_from_yield(0.0, -1.5, 1.0) >= 0.0);
}

#[test]
fn invariant_deterministic_reproducibility() {
    let comps = sample_comparables();
    let cal1 = ConformalCalibrator::fit(&comps, &comps, 0.10, ValuationConfig::default());
    let cal2 = ConformalCalibrator::fit(&comps, &comps, 0.10, ValuationConfig::default());

    let target = &comps[0].bond;
    let e1 = cal1.predict(target, 0.04, &comps);
    let e2 = cal2.predict(target, 0.04, &comps);

    assert_eq!(e1.predicted_spread_bps.to_bits(), e2.predicted_spread_bps.to_bits());
    assert_eq!(e1.uncertainty_bps.to_bits(), e2.uncertainty_bps.to_bits());
    assert_eq!(e1.predicted_price.to_bits(), e2.predicted_price.to_bits());
}

#[test]
fn invariant_conformal_coverage_above_target_minus_slack() {
    // Generate 100 exchangeable comparables
    let mut pool = Vec::new();
    for i in 0..100 {
        let spread = 120.0 + ((i % 10) as f64) * 5.0;
        pool.push(MarketComparable {
            bond: BondInstrument {
                id: format!("B-{}", i),
                rating: CreditRating::BBB,
                sector: Sector::Industrials,
                seniority: Seniority::SeniorUnsecured,
                tenor_years: 5.0,
                coupon_rate: 0.06,
                staleness_days: 2.0,
                bid_ask_bps: 10.0,
            },
            observed_spread_bps: spread,
            risk_free_yield: 0.04,
        });
    }
    let (ref_pool, rest) = pool.split_at(50);
    let (cal_set, test_set) = rest.split_at(25);
    let cal = ConformalCalibrator::fit(cal_set, ref_pool, 0.10, ValuationConfig::default());
    let metrics = evaluate_calibration(&cal, test_set, ref_pool);
    assert!(
        metrics.empirical_coverage >= 0.80,
        "Expected empirical coverage >= 0.80, got {}",
        metrics.empirical_coverage
    );
}
