//! Two-stage Quantamental Portfolio Optimizer (pure Rust, native + WASM).
//!
//! Stage 1 (Tangency Portfolio): maximizes Sharpe ratio `(w^T mu - r_f) / sqrt(w^T Sigma w)`
//! subject to `sum(w_i) = 1` and `w_min <= w_i <= w_max`.
//!
//! Stage 2 (Target Volatility Cash Mixing): scales the Tangency Portfolio by
//! `w_risky = min(target_vol / tangency_vol, 1.0)` and places `1 - w_risky` in cash at `r_f`
//! (leverage capped at 1.0).

use serde::{Deserialize, Serialize};
use thiserror::Error;
#[cfg(feature = "server")]
use ts_rs::TS;

const MAX_ITERATIONS: usize = 400;
const FRONTIER_POINTS: usize = 25;
const GRAD_TOL: f64 = 1e-9;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "server", derive(TS), ts(export))]
pub struct PortfolioAssetInput {
    pub ticker: String,
    /// Annualized expected return as a decimal (e.g. `0.14` = 14%).
    pub expected_return: f64,
    /// Annualized volatility as a decimal (e.g. `0.30` = 30%, > 0).
    pub volatility: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "server", derive(TS), ts(export))]
pub struct PortfolioOptimizeRequest {
    pub assets: Vec<PortfolioAssetInput>,
    /// Symmetric `n x n` correlation matrix (`1.0` diagonal, `[-1, 1]` off-diagonal).
    pub correlations: Vec<Vec<f64>>,
    pub risk_free_rate: f64,
    /// Borrowing spread above `risk_free_rate` (`R_b = R_f + borrowing_spread`, e.g. `0.04` = 4%).
    pub borrowing_spread: f64,
    pub target_volatility: f64,
    pub min_weight: f64,
    pub max_weight: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "server", derive(TS), ts(export))]
pub struct PortfolioAllocation {
    pub ticker: String,
    pub expected_return: f64,
    pub volatility: f64,
    pub tangency_weight: f64,
    pub target_weight: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "server", derive(TS), ts(export))]
pub struct FrontierPoint {
    pub volatility: f64,
    pub expected_return: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "server", derive(TS), ts(export))]
pub struct PortfolioMetrics {
    pub expected_return: f64,
    pub volatility: f64,
    pub sharpe_ratio: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "server", derive(TS), ts(export))]
pub struct CmlPoint {
    pub volatility: f64,
    pub leverage: f64,
    pub arithmetic_return: f64,
    pub kelly_growth: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "server", derive(TS), ts(export))]
pub struct PortfolioOptimizeResponse {
    pub allocations: Vec<PortfolioAllocation>,
    pub tangency: PortfolioMetrics,
    pub target: PortfolioMetrics,
    pub risky_weight: f64,
    pub cash_weight: f64,
    pub borrowing_rate: f64,
    pub kelly_peak: Option<CmlPoint>,
    pub cml_curve: Vec<CmlPoint>,
    pub all_cash_reason: Option<String>,
    pub frontier: Vec<FrontierPoint>,
}

#[derive(Debug, Error, Clone, PartialEq)]
pub enum PortfolioError {
    #[error("select at least 1 asset to optimize")]
    EmptyAssets,
    #[error("invalid {field}: expected {constraint}, got {value}")]
    InvalidValue {
        field: &'static str,
        constraint: &'static str,
        value: f64,
    },
    #[error("correlation matrix must be {expected}x{expected}")]
    InvalidCorrelationShape { expected: usize },
    #[error("correlation matrix must be symmetric with 1.0 diagonal and values in [-1, 1]")]
    InvalidCorrelationValues,
    #[error("correlation matrix is not positive semidefinite (inconsistent pairwise correlations)")]
    NonPsdMatrix,
    #[error("weight bounds [{min_w}, {max_w}] cannot sum to 1.0 across {n} assets")]
    InfeasibleBounds { min_w: f64, max_w: f64, n: usize },
}

pub fn optimize(req: &PortfolioOptimizeRequest) -> Result<PortfolioOptimizeResponse, PortfolioError> {
    let n = req.assets.len();
    if n == 0 {
        return Err(PortfolioError::EmptyAssets);
    }
    validate_request(req)?;

    let mu: Vec<f64> = req.assets.iter().map(|a| a.expected_return).collect();
    let sigma = build_covariance(&req.assets, &req.correlations)?;

    let frontier = build_frontier(&mu, &sigma, req.min_weight, req.max_weight);

    // Check if any feasible portfolio can beat the risk-free rate.
    let best_return_w = maximize_linear(&mu, req.min_weight, req.max_weight);
    let max_feasible_return = dot(&best_return_w, &mu);
    if max_feasible_return <= req.risk_free_rate + 1e-12 {
        let allocations = req
            .assets
            .iter()
            .map(|a| PortfolioAllocation {
                ticker: a.ticker.clone(),
                expected_return: a.expected_return,
                volatility: a.volatility,
                tangency_weight: 0.0,
                target_weight: 0.0,
            })
            .collect();
        let cash_metrics = PortfolioMetrics {
            expected_return: req.risk_free_rate,
            volatility: 0.0,
            sharpe_ratio: 0.0,
        };
        return Ok(PortfolioOptimizeResponse {
            allocations,
            tangency: cash_metrics.clone(),
            target: cash_metrics,
            risky_weight: 0.0,
            cash_weight: 1.0,
            borrowing_rate: req.risk_free_rate + req.borrowing_spread,
            kelly_peak: None,
            cml_curve: Vec::new(),
            all_cash_reason: Some(
                "No selected stock beats the risk-free rate; optimal allocation is 100% cash."
                    .to_string(),
            ),
            frontier,
        });
    }

    // Stage 1: Maximum Sharpe Ratio (Tangency Portfolio).
    let w_tan = solve_tangency(
        &mu,
        &sigma,
        req.risk_free_rate,
        req.min_weight,
        req.max_weight,
        &best_return_w,
    );
    let tan_ret = dot(&w_tan, &mu);
    let tan_vol = portfolio_vol(&w_tan, &sigma);
    let tan_sharpe = if tan_vol > 1e-12 {
        (tan_ret - req.risk_free_rate) / tan_vol
    } else {
        0.0
    };

    // Stage 2: Target Volatility Cash Mixing (no leverage: risky_weight <= 1.0).
    let risky_weight = if tan_vol > 1e-12 {
        (req.target_volatility / tan_vol).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let cash_weight = (1.0 - risky_weight).max(0.0);

    let target_ret = risky_weight * tan_ret + cash_weight * req.risk_free_rate;
    let target_vol = risky_weight * tan_vol;
    let target_sharpe = if target_vol > 1e-12 {
        (target_ret - req.risk_free_rate) / target_vol
    } else {
        0.0
    };

    let allocations = req
        .assets
        .iter()
        .enumerate()
        .map(|(i, a)| PortfolioAllocation {
            ticker: a.ticker.clone(),
            expected_return: a.expected_return,
            volatility: a.volatility,
            tangency_weight: w_tan[i],
            target_weight: w_tan[i] * risky_weight,
        })
        .collect();

    let borrowing_rate = req.risk_free_rate + req.borrowing_spread;
    let max_asset_vol = req
        .assets
        .iter()
        .map(|a| a.volatility)
        .fold(0.0_f64, f64::max);
    let (kelly_peak, cml_curve) = build_cml_and_kelly(
        tan_ret,
        tan_vol,
        req.risk_free_rate,
        borrowing_rate,
        req.target_volatility.max(max_asset_vol),
    );

    Ok(PortfolioOptimizeResponse {
        allocations,
        tangency: PortfolioMetrics {
            expected_return: tan_ret,
            volatility: tan_vol,
            sharpe_ratio: tan_sharpe,
        },
        target: PortfolioMetrics {
            expected_return: target_ret,
            volatility: target_vol,
            sharpe_ratio: target_sharpe,
        },
        risky_weight,
        cash_weight,
        borrowing_rate,
        kelly_peak,
        cml_curve,
        all_cash_reason: None,
        frontier,
    })
}

fn cml_point(f: f64, rm: f64, sm: f64, rf: f64, rb: f64) -> CmlPoint {
    let volatility = f * sm;
    let arithmetic_return = if f <= 1.0 {
        rf + f * (rm - rf)
    } else {
        f * rm - (f - 1.0) * rb
    };
    let kelly_growth = arithmetic_return - 0.5 * volatility * volatility;
    CmlPoint {
        volatility,
        leverage: f,
        arithmetic_return,
        kelly_growth,
    }
}

fn build_cml_and_kelly(
    rm: f64,
    sm: f64,
    rf: f64,
    rb: f64,
    min_x_span: f64,
) -> (Option<CmlPoint>, Vec<CmlPoint>) {
    if sm <= 1e-12 {
        return (None, Vec::new());
    }
    let var_m = sm * sm;
    let f_lend = ((rm - rf) / var_m).clamp(0.0, 1.0);
    let f_borrow = ((rm - rb) / var_m).clamp(1.0, 4.0);
    let p_lend = cml_point(f_lend, rm, sm, rf, rb);
    let p_borrow = cml_point(f_borrow, rm, sm, rf, rb);
    let peak = if p_borrow.kelly_growth > p_lend.kelly_growth {
        p_borrow
    } else {
        p_lend
    };

    let x_max = (sm * 2.2).max(peak.volatility * 1.25).max(min_x_span * 1.1);
    let f_max = (x_max / sm).clamp(1.2, 4.5);

    let mut curve = Vec::with_capacity(62);
    // Lending segment: f in [0, 1]
    for i in 0..=25 {
        let f = i as f64 / 25.0;
        curve.push(cml_point(f, rm, sm, rf, rb));
    }
    // Borrowing segment: f in (1, f_max]
    for i in 1..=35 {
        let f = 1.0 + (f_max - 1.0) * (i as f64 / 35.0);
        curve.push(cml_point(f, rm, sm, rf, rb));
    }
    (Some(peak), curve)
}

fn validate_request(req: &PortfolioOptimizeRequest) -> Result<(), PortfolioError> {
    let n = req.assets.len();
    check("risk_free_rate", req.risk_free_rate, req.risk_free_rate > -1.0, "> -1.0")?;
    check("borrowing_spread", req.borrowing_spread, req.borrowing_spread >= 0.0, ">= 0")?;
    check("target_volatility", req.target_volatility, req.target_volatility >= 0.0, ">= 0")?;
    check("min_weight", req.min_weight, (0.0..=1.0).contains(&req.min_weight), "in [0, 1]")?;
    check("max_weight", req.max_weight, (0.0..=1.0).contains(&req.max_weight), "in [0, 1]")?;

    let nf = n as f64;
    if req.min_weight > req.max_weight
        || req.min_weight * nf > 1.0 + 1e-9
        || req.max_weight * nf < 1.0 - 1e-9
    {
        return Err(PortfolioError::InfeasibleBounds {
            min_w: req.min_weight,
            max_w: req.max_weight,
            n,
        });
    }

    for a in &req.assets {
        check("expected_return", a.expected_return, true, "finite")?;
        check("volatility", a.volatility, a.volatility > 0.0, "> 0")?;
    }

    if req.correlations.len() != n || req.correlations.iter().any(|r| r.len() != n) {
        return Err(PortfolioError::InvalidCorrelationShape { expected: n });
    }
    for i in 0..n {
        if !req.correlations[i][i].is_finite() || (req.correlations[i][i] - 1.0).abs() > 1e-6 {
            return Err(PortfolioError::InvalidCorrelationValues);
        }
        for j in (i + 1)..n {
            let a = req.correlations[i][j];
            let b = req.correlations[j][i];
            if !a.is_finite() || !b.is_finite() || !(-1.0..=1.0).contains(&a) || (a - b).abs() > 1e-6
            {
                return Err(PortfolioError::InvalidCorrelationValues);
            }
        }
    }
    Ok(())
}

fn check(
    field: &'static str,
    value: f64,
    ok: bool,
    constraint: &'static str,
) -> Result<(), PortfolioError> {
    if value.is_finite() && ok {
        Ok(())
    } else {
        Err(PortfolioError::InvalidValue {
            field,
            constraint,
            value,
        })
    }
}

fn build_covariance(
    assets: &[PortfolioAssetInput],
    corr: &[Vec<f64>],
) -> Result<Vec<Vec<f64>>, PortfolioError> {
    let n = assets.len();
    // Verify PSD via Cholesky decomposition with tiny tolerance on correlation matrix.
    if !is_psd(corr) {
        return Err(PortfolioError::NonPsdMatrix);
    }
    let mut sigma = vec![vec![0.0; n]; n];
    for i in 0..n {
        for j in 0..n {
            sigma[i][j] = corr[i][j] * assets[i].volatility * assets[j].volatility;
        }
    }
    Ok(sigma)
}

fn is_psd(mat: &[Vec<f64>]) -> bool {
    let n = mat.len();
    let mut l = vec![vec![0.0; n]; n];
    for i in 0..n {
        for j in 0..=i {
            let mut sum = mat[i][j];
            for k in 0..j {
                sum -= l[i][k] * l[j][k];
            }
            if i == j {
                if sum < -1e-7 {
                    return false;
                }
                l[i][j] = sum.max(0.0).sqrt();
            } else if l[j][j] > 1e-12 {
                l[i][j] = sum / l[j][j];
            } else if sum.abs() > 1e-7 {
                return false;
            }
        }
    }
    true
}

/// Maximize linear `w^T mu` on the bounded simplex (greedy highest-return allocation).
fn maximize_linear(mu: &[f64], lo: f64, hi: f64) -> Vec<f64> {
    let n = mu.len();
    let mut w = vec![lo; n];
    let mut rem = (1.0 - lo * n as f64).max(0.0);
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| mu[b].total_cmp(&mu[a]));
    for idx in order {
        if rem <= 1e-12 {
            break;
        }
        let add = rem.min(hi - w[idx]);
        w[idx] += add;
        rem -= add;
    }
    w
}

/// Euclidean projection onto `{w : sum(w_i) = 1, lo <= w_i <= hi}` via bisection on multiplier.
fn project_bounded_simplex(v: &[f64], lo: f64, hi: f64) -> Vec<f64> {
    let n = v.len();
    if n == 1 {
        return vec![1.0];
    }
    let mut min_l = f64::INFINITY;
    let mut max_l = f64::NEG_INFINITY;
    for &x in v {
        min_l = min_l.min(x - hi);
        max_l = max_l.max(x - lo);
    }
    for _ in 0..80 {
        let mid = 0.5 * (min_l + max_l);
        let sum: f64 = v.iter().map(|&x| (x - mid).clamp(lo, hi)).sum();
        if (sum - 1.0).abs() <= 1e-13 {
            min_l = mid;
            max_l = mid;
            break;
        }
        if sum > 1.0 {
            min_l = mid;
        } else {
            max_l = mid;
        }
    }
    let lambda = 0.5 * (min_l + max_l);
    v.iter().map(|&x| (x - lambda).clamp(lo, hi)).collect()
}

/// Projected gradient ascent with Armijo backtracking on the strictly pseudoconcave Sharpe ratio.
fn solve_tangency(
    mu: &[f64],
    sigma: &[Vec<f64>],
    rf: f64,
    lo: f64,
    hi: f64,
    init_w: &[f64],
) -> Vec<f64> {
    let n = mu.len();
    if n == 1 {
        return vec![1.0];
    }
    let mut w = init_w.to_vec();
    let sharpe = |x: &[f64]| -> f64 {
        let vol = portfolio_vol(x, sigma);
        if vol <= 1e-12 {
            f64::NEG_INFINITY
        } else {
            (dot(x, mu) - rf) / vol
        }
    };

    for _ in 0..MAX_ITERATIONS {
        let cur_s = sharpe(&w);
        let sw = mat_vec(sigma, &w);
        let var = dot(&w, &sw).max(1e-16);
        let vol = var.sqrt();
        let excess = dot(&w, mu) - rf;

        // grad(S) = (mu - rf) / vol - (excess / vol^3) * (Sigma * w)
        let grad: Vec<f64> = (0..n)
            .map(|i| (mu[i] - rf) / vol - (excess / (var * vol)) * sw[i])
            .collect();

        let mut step = 1.0;
        let mut improved = false;
        while step > 1e-12 {
            let cand_raw: Vec<f64> = (0..n).map(|i| w[i] + step * grad[i]).collect();
            let cand = project_bounded_simplex(&cand_raw, lo, hi);
            let diff_norm_sq: f64 = (0..n).map(|i| (cand[i] - w[i]).powi(2)).sum();
            if diff_norm_sq <= GRAD_TOL * GRAD_TOL {
                return cand;
            }
            let cand_s = sharpe(&cand);
            let dir_deriv: f64 = (0..n).map(|i| grad[i] * (cand[i] - w[i])).sum();
            if cand_s >= cur_s + 1e-4 * dir_deriv {
                w = cand;
                improved = true;
                break;
            }
            step *= 0.5;
        }
        if !improved {
            break;
        }
    }
    w
}

/// Trace the Efficient Frontier via risk-aversion sweep `max w^T mu - (gamma / 2) w^T Sigma w`.
fn build_frontier(mu: &[f64], sigma: &[Vec<f64>], lo: f64, hi: f64) -> Vec<FrontierPoint> {
    let n = mu.len();
    if n == 1 {
        return vec![FrontierPoint {
            volatility: sigma[0][0].max(0.0).sqrt(),
            expected_return: mu[0],
        }];
    }

    let mut w = vec![1.0 / n as f64; n];
    w = project_bounded_simplex(&w, lo, hi);
    let mut pts = Vec::with_capacity(FRONTIER_POINTS);

    // Sweep gamma logarithmically from high risk aversion (min-variance) down to ~0 (max-return).
    for k in 0..FRONTIER_POINTS {
        let t = k as f64 / (FRONTIER_POINTS - 1) as f64;
        let gamma = 10_f64.powf(2.5 - 4.0 * t); // ~316 down to ~0.03
        w = solve_mean_variance(mu, sigma, gamma, lo, hi, &w);
        pts.push(FrontierPoint {
            volatility: portfolio_vol(&w, sigma),
            expected_return: dot(&w, mu),
        });
    }
    let w_max = maximize_linear(mu, lo, hi);
    pts.push(FrontierPoint {
        volatility: portfolio_vol(&w_max, sigma),
        expected_return: dot(&w_max, mu),
    });

    // Deduplicate near-identical endpoints and sort by volatility ascending.
    pts.sort_by(|a, b| a.volatility.total_cmp(&b.volatility));
    let mut dedup: Vec<FrontierPoint> = Vec::with_capacity(pts.len());
    for pt in pts {
        if dedup.last().is_none_or(|prev| {
            (pt.volatility - prev.volatility).abs() > 1e-5
                || (pt.expected_return - prev.expected_return).abs() > 1e-5
        }) {
            dedup.push(pt);
        }
    }
    dedup
}

fn solve_mean_variance(
    mu: &[f64],
    sigma: &[Vec<f64>],
    gamma: f64,
    lo: f64,
    hi: f64,
    init_w: &[f64],
) -> Vec<f64> {
    let n = mu.len();
    let mut w = init_w.to_vec();
    let obj = |x: &[f64]| -> f64 {
        let sx = mat_vec(sigma, x);
        dot(x, mu) - 0.5 * gamma * dot(x, &sx)
    };
    for _ in 0..200 {
        let cur = obj(&w);
        let sw = mat_vec(sigma, &w);
        let grad: Vec<f64> = (0..n).map(|i| mu[i] - gamma * sw[i]).collect();
        let mut step = 1.0 / gamma.max(1.0);
        let mut improved = false;
        while step > 1e-12 {
            let cand_raw: Vec<f64> = (0..n).map(|i| w[i] + step * grad[i]).collect();
            let cand = project_bounded_simplex(&cand_raw, lo, hi);
            let diff_sq: f64 = (0..n).map(|i| (cand[i] - w[i]).powi(2)).sum();
            if diff_sq <= 1e-16 {
                return cand;
            }
            if obj(&cand) >= cur - 1e-14 {
                w = cand;
                improved = true;
                break;
            }
            step *= 0.5;
        }
        if !improved {
            break;
        }
    }
    w
}

fn mat_vec(m: &[Vec<f64>], v: &[f64]) -> Vec<f64> {
    m.iter().map(|row| dot(row, v)).collect()
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn portfolio_vol(w: &[f64], sigma: &[Vec<f64>]) -> f64 {
    let sw = mat_vec(sigma, w);
    dot(w, &sw).max(0.0).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f64, b: f64, eps: f64) {
        assert!((a - b).abs() <= eps, "{a} != {b} (eps={eps})");
    }

    #[test]
    fn analytical_two_asset_tangency_and_cash_mixing() {
        // Two uncorrelated assets:
        //   A: mu=14%, vol=20% -> excess=10%, var=0.04 -> y_A = 0.10 / 0.04 = 2.5
        //   B: mu=10%, vol=20% -> excess=6%,  var=0.04 -> y_B = 0.06 / 0.04 = 1.5
        // Analytical unconstrained tangency weights: w_A = 2.5 / 4.0 = 0.625, w_B = 0.375
        let req = PortfolioOptimizeRequest {
            assets: vec![
                PortfolioAssetInput { ticker: "A".into(), expected_return: 0.14, volatility: 0.20 },
                PortfolioAssetInput { ticker: "B".into(), expected_return: 0.10, volatility: 0.20 },
            ],
            correlations: vec![vec![1.0, 0.0], vec![0.0, 1.0]],
            risk_free_rate: 0.04,
            borrowing_spread: 0.04,
            target_volatility: 0.10,
            min_weight: 0.0,
            max_weight: 1.0,
        };
        let res = optimize(&req).unwrap();
        approx(res.allocations[0].tangency_weight, 0.625, 1e-4);
        approx(res.allocations[1].tangency_weight, 0.375, 1e-4);

        // Tangency vol = sqrt((0.625*0.2)^2 + (0.375*0.2)^2) = sqrt(0.015625 + 0.005625) = 0.1457738
        let expected_tan_vol = (0.625_f64.powi(2) * 0.04 + 0.375_f64.powi(2) * 0.04).sqrt();
        approx(res.tangency.volatility, expected_tan_vol, 1e-5);
        approx(res.risky_weight, 0.10 / expected_tan_vol, 1e-4);
        approx(res.target.volatility, 0.10, 1e-4);
        approx(res.risky_weight + res.cash_weight, 1.0, 1e-9);
        assert!(res.all_cash_reason.is_none());
        assert!(!res.frontier.is_empty());
    }

    #[test]
    fn caps_leverage_at_one_and_handles_all_below_rf_and_non_psd() {
        let high_target = PortfolioOptimizeRequest {
            assets: vec![
                PortfolioAssetInput { ticker: "A".into(), expected_return: 0.12, volatility: 0.20 },
                PortfolioAssetInput { ticker: "B".into(), expected_return: 0.08, volatility: 0.20 },
            ],
            correlations: vec![vec![1.0, 0.3], vec![0.3, 1.0]],
            risk_free_rate: 0.04,
            borrowing_spread: 0.04,
            target_volatility: 0.50,
            min_weight: 0.0,
            max_weight: 1.0,
        };
        let res = optimize(&high_target).unwrap();
        approx(res.risky_weight, 1.0, 1e-9);
        approx(res.cash_weight, 0.0, 1e-9);

        let all_neg = PortfolioOptimizeRequest {
            assets: vec![
                PortfolioAssetInput { ticker: "A".into(), expected_return: 0.01, volatility: 0.25 },
                PortfolioAssetInput { ticker: "B".into(), expected_return: -0.05, volatility: 0.30 },
            ],
            correlations: vec![vec![1.0, 0.2], vec![0.2, 1.0]],
            risk_free_rate: 0.04,
            borrowing_spread: 0.04,
            target_volatility: 0.15,
            min_weight: 0.0,
            max_weight: 1.0,
        };
        let cash = optimize(&all_neg).unwrap();
        approx(cash.cash_weight, 1.0, 1e-9);
        assert!(cash.all_cash_reason.is_some());

        // Impossible correlation triple: corr(0,1)=0.9, corr(1,2)=0.9, corr(0,2)=-0.9
        let bad_psd = PortfolioOptimizeRequest {
            assets: vec![
                PortfolioAssetInput { ticker: "A".into(), expected_return: 0.10, volatility: 0.2 },
                PortfolioAssetInput { ticker: "B".into(), expected_return: 0.10, volatility: 0.2 },
                PortfolioAssetInput { ticker: "C".into(), expected_return: 0.10, volatility: 0.2 },
            ],
            correlations: vec![
                vec![1.0, 0.9, -0.9],
                vec![0.9, 1.0, 0.9],
                vec![-0.9, 0.9, 1.0],
            ],
            risk_free_rate: 0.04,
            borrowing_spread: 0.04,
            target_volatility: 0.15,
            min_weight: 0.0,
            max_weight: 1.0,
        };
        assert_eq!(optimize(&bad_psd), Err(PortfolioError::NonPsdMatrix));
    }
}
