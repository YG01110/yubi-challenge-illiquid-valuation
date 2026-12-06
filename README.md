# Yubi Engineering Campus Challenge — Problem 2: Illiquid Asset Valuation & Uncertainty Calibration

A deterministic, zero-dependency Rust inference engine that prices non-actively traded fixed-income instruments using **Nadaraya-Watson kernel-weighted comparable-bond regression** and **Split Conformal Prediction** for finite-sample, distribution-free confidence intervals.

## One-Command Execution

```bash
make run
```

Or via Docker:

```bash
make docker-run
```

Or run the automated invariant & edge-case test suite:

```bash
make test
```

## Architecture

1. **`src/models.rs`**: Domain types (`BondInstrument`, `MarketComparable`, `ValuationEstimate`, `CreditRating`, `Sector`, `Seniority`).
2. **`src/valuation.rs`**: Feature-space distance metric, Gaussian RBF kernel with staleness decay, Kish's Effective Sample Size (ESS), heteroscedastic difficulty estimator, and semi-annual bond pricing.
3. **`src/calibration.rs`**: Split Conformal Prediction (`ConformalCalibrator`) computing finite-sample quantiles $\hat{q}$ over normalized nonconformity residuals, plus empirical coverage and Winkler interval score evaluation.
4. **`tests/invariant_tests.rs`**: Automated verification of monotonicity, price-yield ordering, non-negativity, zero-comparable fallback, and deterministic reproducibility.
