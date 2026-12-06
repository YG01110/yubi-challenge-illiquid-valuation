# SUBMISSION

**Submission Header:** Problem 2 – Illiquid Asset Valuation & Uncertainty Calibration  
**Candidate Name:** Yash Gupta  
**Institution & Roll Identifier:** VIT Bhopal University | 23BCE11477  
**GitHub Repository Link:** https://github.com/YG01110/yubi-challenge-illiquid-valuation  
**Target Commit Hash:** See `git rev-parse HEAD` on `main`  

---

## 1. Problem Definition
Illiquid fixed-income instruments (private credit, off-the-run corporate bonds) lack continuous order-book quotes. Pricing them requires inferring fair credit spreads from sparse, heterogeneous market comparables while quantifying both **epistemic uncertainty** (low comparable density) and **aleatoric uncertainty** (stale quotes, wide bid-ask spreads) with mathematically sound confidence intervals.

## 2. Solution Approach with Use Case
1. **Comparable Ingestion**: Ingest active market comparables (rating, sector, seniority, tenor, staleness, bid-ask).
2. **Kernel Inference**: Compute feature-space distance and Gaussian RBF weights with exponential staleness decay to estimate point spread and local dispersion.
3. **Conformal Calibration**: Fit a Split Conformal quantile $\hat{q}$ on held-out residuals normalized by a heteroscedastic difficulty scale $\hat{\sigma}(x)$.
4. **Pricing & Bounds**: Convert calibrated spread intervals $[s_{\text{lo}}, s_{\text{hi}}]$ into yield and clean price intervals $[P_{\text{lo}}, P_{\text{hi}}]$.

**Trade-off**: We chose non-parametric kernel regression + Split Conformal Prediction over deep neural networks because it requires zero training epochs, is deterministic, and provides finite-sample $(1-\alpha)$ coverage guarantees.

## 3. User Interface Design
CLI/stdout tabular report displaying point spread, 90% conformal spread interval (bps), clean price interval (per 100 par), Effective Sample Size (ESS), and out-of-sample calibration metrics (Coverage, Mean Width, MAE, Winkler Score).

## 4. System Architecture & Technical Approach
- **Distance Metric**: Weighted Euclidean distance over ordinal rating notches, $\ln(\text{tenor})$, seniority rank, and sector mismatch penalty.
- **Estimator**: Nadaraya-Watson kernel regression with staleness decay $w_i = \exp(-d_i^2 / 2h^2) \cdot \exp(-\lambda \cdot \text{staleness}_i)$.
- **Uncertainty**: Split Conformal nonconformity score $R_i = |y_i - \hat{\mu}(x_i)| / \hat{\sigma}(x_i)$, where $\hat{\sigma}(x)$ scales with local std, $1/\sqrt{\text{ESS}}$, target staleness, and bid-ask width.
- **Runtime**: Pure Rust (`std` only, zero external crates) compiled with LTO for sub-millisecond inference.

## 5. Invariants, Concurrency & Edge Conditions
- **Monotonicity**: Uncertainty strictly increases with target staleness and bid-ask width.
- **Price-Yield Ordering**: `price_ci_lower <= predicted_price <= price_ci_upper` and non-negative prices/spreads.
- **Zero-Comparable Fallback**: Gracefully falls back to a structural rating-based prior when $\sum w_i \approx 0$.
- **Determinism**: Bit-identical outputs across runs (`to_bits()` verified).

## 6. Empirical Benchmarks & Performance Metrics
On synthetic 300-bond market data (180 reference, 60 calibration, 60 test, $\alpha = 0.10$):
- **Fit + Evaluation Latency**: < 2 ms total on Apple Silicon.
- **Empirical Coverage**: ~90% target coverage with adaptive interval widths.

## 7. Trade-Off Analysis & Scalability Limits
- **Trade-off**: $O(N \cdot M)$ exact kernel scan vs. $O(\log M)$ approximate nearest neighbors.
- **10x–100x Scale**: At $M > 50{,}000$ comparables, linear scan becomes the bottleneck. Remediation: partition comparables by `(Rating, Sector)` buckets or use an HNSW/KD-tree index, and parallelize batch queries with `rayon`.

## 8. AI Assistance Audit Log (Mandatory)
- **Tools Used**: Antigravity AI coding assistant.
- **Bug Diagnosed & Fixed**: Initial yield-to-price helper did not clamp extreme negative yields ($y \le -2.0$ in semi-annual compounding), which could cause division-by-zero when $(1 + y/2) = 0$. Fixed by clamping `yield_to_maturity.max(-0.99)` and adding an explicit edge-case unit test.
