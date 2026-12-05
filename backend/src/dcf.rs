//! Deterministic equity-level Discounted Cash Flow (DCF) valuation engine.
//!
//! # Model
//! Given baseline annual sales (`current_sales`), diluted shares (`diluted_shares`),
//! and `N` annual `(sales_growth, net_profit_margin)` pairs:
//!
//! - `sales[t] = sales[t - 1] * (1 + sales_growth[t])`
//! - `net_income[t] = sales[t] * net_profit_margin[t]`
//! - `fcf[t] = net_income[t] * fcf_conversion`
//! - `terminal_value = net_income[N] * exit_multiple`
//! - `fair_equity_value = sum(fcf[t] / (1 + r)^t) + terminal_value / (1 + r)^N`
//! - `fair_value_per_share = fair_equity_value / diluted_shares`
//!
//! `current_sales` and `diluted_shares` must share the same scale (for example,
//! both in raw units or both in millions). `current_price` is always per share.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Default annual discount rate (10%).
pub const DEFAULT_DISCOUNT_RATE: f64 = 0.10;

/// Default Free Cash Flow to Net Income conversion ratio (100%).
pub const DEFAULT_FCF_CONVERSION: f64 = 1.0;

/// Maximum bisection iterations for numerical solvers (~1e-15 relative precision on `f64`).
const SOLVER_ITERATIONS: usize = 100;

/// Root-finding tolerance relative to current market capitalization.
const ROOT_TOLERANCE_RATIO: f64 = 1e-10;

/// Baseline company financials needed to anchor a valuation.
///
/// `current_sales` and `diluted_shares` must share the same scale.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompanyBaseline {
    pub current_sales: f64,
    pub diluted_shares: f64,
    pub current_price: f64,
}

/// Forecast assumptions for a single projected year.
///
/// Pairing growth and margin in one struct guarantees both schedules always have
/// the same length `N`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct YearAssumption {
    /// Annual sales growth rate as a decimal (for example, `0.08` for 8%).
    pub sales_growth: f64,
    /// Net income divided by sales as a decimal (for example, `0.25` for 25%).
    pub net_profit_margin: f64,
}

/// Complete set of valuation assumptions over an `N`-year horizon.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Assumptions {
    /// Per-year growth and margin schedule. Length defines the forecast horizon `N`.
    pub years: Vec<YearAssumption>,
    /// Year-`N` P/E multiple applied to projected Year-`N` Net Income.
    pub exit_multiple: f64,
    /// Annual discount rate as a decimal (defaults to `0.10`).
    pub discount_rate: f64,
    /// Ratio `FCF / Net Income` applied to projected Net Income (defaults to `1.0`).
    pub fcf_conversion: f64,
}

impl Assumptions {
    /// Build assumptions with constant annual sales growth and net profit margin
    /// across `horizon` years, using default discount rate (`0.10`) and FCF conversion (`1.0`).
    pub fn uniform(
        horizon: usize,
        sales_growth: f64,
        net_profit_margin: f64,
        exit_multiple: f64,
    ) -> Self {
        Self {
            years: vec![
                YearAssumption {
                    sales_growth,
                    net_profit_margin,
                };
                horizon
            ],
            exit_multiple,
            discount_rate: DEFAULT_DISCOUNT_RATE,
            fcf_conversion: DEFAULT_FCF_CONVERSION,
        }
    }

    /// Return a copy with the specified annual discount rate.
    pub fn with_discount_rate(mut self, discount_rate: f64) -> Self {
        self.discount_rate = discount_rate;
        self
    }

    /// Return a copy with the specified `FCF / Net Income` conversion ratio.
    pub fn with_fcf_conversion(mut self, fcf_conversion: f64) -> Self {
        self.fcf_conversion = fcf_conversion;
        self
    }

    /// Number of forecast years `N`.
    pub fn horizon(&self) -> usize {
        self.years.len()
    }
}

/// Projected financials for one forecast year.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct YearProjection {
    pub year: usize,
    pub sales: f64,
    pub sales_growth: f64,
    pub net_profit_margin: f64,
    pub net_income: f64,
    pub fcf: f64,
    pub pv_fcf: f64,
}

/// Complete deterministic output of a DCF valuation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Valuation {
    pub horizon: usize,
    pub discount_rate: f64,
    pub fcf_conversion: f64,
    pub exit_multiple: f64,
    pub projections: Vec<YearProjection>,
    pub terminal_value: f64,
    pub pv_terminal_value: f64,
    pub pv_fcf_total: f64,
    pub fair_equity_value: f64,
    pub fair_value_per_share: f64,
    pub current_price: f64,
    /// `(fair_value_per_share - current_price) / current_price`.
    pub upside_pct: f64,
    /// `(fair_value_per_share - current_price) / fair_value_per_share`, or `None` if fair value <= 0.
    pub margin_of_safety_pct: Option<f64>,
    /// Annualized return earned when buying at `current_price` under these projections.
    pub implied_irr: Option<f64>,
    /// Constant annual sales growth over `N` years that equates fair value to `current_price`,
    /// holding net profit margins, exit multiple, discount rate, and FCF conversion fixed.
    pub market_implied_sales_cagr: Option<f64>,
}

/// Parameter varied along an axis of a 2D sensitivity grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SensitivityAxis {
    /// Sets a uniform annual sales growth rate across all `N` forecast years.
    SalesGrowth,
    /// Sets a uniform net profit margin across all `N` forecast years.
    NetProfitMargin,
    /// Sets the Year-`N` P/E exit multiple.
    ExitMultiple,
    /// Sets the annual discount rate.
    DiscountRate,
}

/// Matrix of `fair_value_per_share` across two varied parameters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SensitivityGrid {
    pub row_axis: SensitivityAxis,
    pub row_values: Vec<f64>,
    pub col_axis: SensitivityAxis,
    pub col_values: Vec<f64>,
    /// `fair_values[row_idx][col_idx]` is the fair value per share at `(row_values[row_idx], col_values[col_idx])`.
    pub fair_values: Vec<Vec<f64>>,
}

/// Input validation errors returned at the DCF boundary.
#[derive(Debug, Error, Clone, PartialEq)]
pub enum DcfError {
    #[error("invalid {field}: expected finite value {constraint}, got {value}")]
    InvalidValue {
        field: &'static str,
        constraint: &'static str,
        value: f64,
    },
    #[error("forecast horizon must be at least 1 year")]
    EmptyHorizon,
    #[error("sensitivity axis `{axis}` values must be non-empty")]
    EmptySensitivityAxis { axis: &'static str },
    #[error("sensitivity row and column axes must differ")]
    DuplicateSensitivityAxis,
}

/// Compute a full DCF valuation, implied IRR, and market-implied sales CAGR.
pub fn evaluate(
    company: &CompanyBaseline,
    assumptions: &Assumptions,
) -> Result<Valuation, DcfError> {
    validate_company(company)?;
    validate_assumptions(assumptions)?;

    let (projections, terminal_value, pv_fcf_total, pv_terminal_value) =
        project(company.current_sales, assumptions);

    let fair_equity_value = pv_fcf_total + pv_terminal_value;
    let fair_value_per_share = fair_equity_value / company.diluted_shares;
    let upside_pct = (fair_value_per_share - company.current_price) / company.current_price;
    let margin_of_safety_pct = if fair_value_per_share > 0.0 {
        Some((fair_value_per_share - company.current_price) / fair_value_per_share)
    } else {
        None
    };

    let current_market_cap = company.current_price * company.diluted_shares;
    let fcfs: Vec<f64> = projections.iter().map(|p| p.fcf).collect();
    let implied_irr = solve_implied_irr(&fcfs, terminal_value, current_market_cap);
    let market_implied_sales_cagr =
        solve_market_implied_sales_cagr(company.current_sales, current_market_cap, assumptions);

    Ok(Valuation {
        horizon: assumptions.horizon(),
        discount_rate: assumptions.discount_rate,
        fcf_conversion: assumptions.fcf_conversion,
        exit_multiple: assumptions.exit_multiple,
        projections,
        terminal_value,
        pv_terminal_value,
        pv_fcf_total,
        fair_equity_value,
        fair_value_per_share,
        current_price: company.current_price,
        upside_pct,
        margin_of_safety_pct,
        implied_irr,
        market_implied_sales_cagr,
    })
}

/// Build a 2D sensitivity matrix of `fair_value_per_share` across any two distinct axes.
///
/// When `SalesGrowth` or `NetProfitMargin` is selected, each grid value overrides all
/// `N` years uniformly.
pub fn sensitivity_grid(
    company: &CompanyBaseline,
    base: &Assumptions,
    row_axis: SensitivityAxis,
    row_values: &[f64],
    col_axis: SensitivityAxis,
    col_values: &[f64],
) -> Result<SensitivityGrid, DcfError> {
    validate_company(company)?;
    validate_assumptions(base)?;

    if row_axis == col_axis {
        return Err(DcfError::DuplicateSensitivityAxis);
    }
    if row_values.is_empty() {
        return Err(DcfError::EmptySensitivityAxis { axis: "row" });
    }
    if col_values.is_empty() {
        return Err(DcfError::EmptySensitivityAxis { axis: "column" });
    }

    let mut fair_values = Vec::with_capacity(row_values.len());
    for &row_val in row_values {
        let mut row = Vec::with_capacity(col_values.len());
        for &col_val in col_values {
            let mut candidate = base.clone();
            apply_axis_override(&mut candidate, row_axis, row_val);
            apply_axis_override(&mut candidate, col_axis, col_val);
            validate_assumptions(&candidate)?;

            let (_, _, pv_fcf_total, pv_terminal_value) =
                project(company.current_sales, &candidate);
            let fair_per_share = (pv_fcf_total + pv_terminal_value) / company.diluted_shares;
            row.push(fair_per_share);
        }
        fair_values.push(row);
    }

    Ok(SensitivityGrid {
        row_axis,
        row_values: row_values.to_vec(),
        col_axis,
        col_values: col_values.to_vec(),
        fair_values,
    })
}

fn apply_axis_override(assumptions: &mut Assumptions, axis: SensitivityAxis, value: f64) {
    match axis {
        SensitivityAxis::SalesGrowth => {
            for year in &mut assumptions.years {
                year.sales_growth = value;
            }
        }
        SensitivityAxis::NetProfitMargin => {
            for year in &mut assumptions.years {
                year.net_profit_margin = value;
            }
        }
        SensitivityAxis::ExitMultiple => {
            assumptions.exit_multiple = value;
        }
        SensitivityAxis::DiscountRate => {
            assumptions.discount_rate = value;
        }
    }
}

fn validate_company(company: &CompanyBaseline) -> Result<(), DcfError> {
    require_positive("current_sales", company.current_sales)?;
    require_positive("diluted_shares", company.diluted_shares)?;
    require_positive("current_price", company.current_price)?;
    Ok(())
}

fn validate_assumptions(assumptions: &Assumptions) -> Result<(), DcfError> {
    if assumptions.years.is_empty() {
        return Err(DcfError::EmptyHorizon);
    }
    for year in &assumptions.years {
        require_greater_than("sales_growth", year.sales_growth, -1.0, "> -1.0")?;
        require_finite("net_profit_margin", year.net_profit_margin)?;
    }
    require_non_negative("exit_multiple", assumptions.exit_multiple)?;
    require_greater_than("discount_rate", assumptions.discount_rate, -1.0, "> -1.0")?;
    require_finite("fcf_conversion", assumptions.fcf_conversion)?;
    Ok(())
}

fn require_finite(field: &'static str, value: f64) -> Result<(), DcfError> {
    if !value.is_finite() {
        return Err(DcfError::InvalidValue {
            field,
            constraint: "finite",
            value,
        });
    }
    Ok(())
}

fn require_positive(field: &'static str, value: f64) -> Result<(), DcfError> {
    if !value.is_finite() || value <= 0.0 {
        return Err(DcfError::InvalidValue {
            field,
            constraint: "> 0",
            value,
        });
    }
    Ok(())
}

fn require_non_negative(field: &'static str, value: f64) -> Result<(), DcfError> {
    if !value.is_finite() || value < 0.0 {
        return Err(DcfError::InvalidValue {
            field,
            constraint: ">= 0",
            value,
        });
    }
    Ok(())
}

fn require_greater_than(
    field: &'static str,
    value: f64,
    bound: f64,
    constraint: &'static str,
) -> Result<(), DcfError> {
    if !value.is_finite() || value <= bound {
        return Err(DcfError::InvalidValue {
            field,
            constraint,
            value,
        });
    }
    Ok(())
}

/// Core forward projection. Assumes inputs were already validated.
fn project(current_sales: f64, assumptions: &Assumptions) -> (Vec<YearProjection>, f64, f64, f64) {
    let n = assumptions.years.len();
    let mut projections = Vec::with_capacity(n);
    let mut sales = current_sales;
    let mut pv_fcf_total = 0.0;
    let mut last_net_income = 0.0;

    for (idx, yr) in assumptions.years.iter().enumerate() {
        let year = idx + 1;
        sales *= 1.0 + yr.sales_growth;
        let net_income = sales * yr.net_profit_margin;
        let fcf = net_income * assumptions.fcf_conversion;
        let discount_factor = (1.0 + assumptions.discount_rate).powi(year as i32);
        let pv_fcf = fcf / discount_factor;

        pv_fcf_total += pv_fcf;
        last_net_income = net_income;

        projections.push(YearProjection {
            year,
            sales,
            sales_growth: yr.sales_growth,
            net_profit_margin: yr.net_profit_margin,
            net_income,
            fcf,
            pv_fcf,
        });
    }

    let terminal_value = last_net_income * assumptions.exit_multiple;
    let pv_terminal_value = terminal_value / (1.0 + assumptions.discount_rate).powi(n as i32);

    (projections, terminal_value, pv_fcf_total, pv_terminal_value)
}

/// Solve for `r > -1` where `PV(fcfs, terminal_value, r) == target_equity_value`.
fn solve_implied_irr(fcfs: &[f64], terminal_value: f64, target_equity_value: f64) -> Option<f64> {
    let n = fcfs.len();
    let npv_error = |rate: f64| -> f64 {
        let mut pv = 0.0;
        for (idx, &fcf) in fcfs.iter().enumerate() {
            pv += fcf / (1.0 + rate).powi((idx + 1) as i32);
        }
        pv += terminal_value / (1.0 + rate).powi(n as i32);
        pv - target_equity_value
    };

    // Total undiscounted inflows must be positive for any real return above -100%.
    let total_inflows: f64 = fcfs.iter().sum::<f64>() + terminal_value;
    if total_inflows <= 0.0 {
        return None;
    }

    // Find a lower bound where NPV > 0 (rate close to -1) and an upper bound where NPV < 0.
    let mut low = -0.99;
    if npv_error(low) <= 0.0 {
        low = -0.9999;
        if npv_error(low) <= 0.0 {
            return None;
        }
    }

    let mut high = 1.0;
    while npv_error(high) > 0.0 {
        high *= 2.0;
        if high > 1000.0 {
            return None;
        }
    }

    let tol = target_equity_value * ROOT_TOLERANCE_RATIO;
    Some(bisect_root(low, high, tol, npv_error))
}

/// Solve for constant annual sales growth `g > -1` that makes `fair_equity_value == target_equity_value`.
fn solve_market_implied_sales_cagr(
    current_sales: f64,
    target_equity_value: f64,
    assumptions: &Assumptions,
) -> Option<f64> {
    let n = assumptions.years.len();
    let equity_error = |growth: f64| -> f64 {
        let mut sales = current_sales;
        let mut pv_fcf_total = 0.0;
        let mut last_net_income = 0.0;
        for (idx, yr) in assumptions.years.iter().enumerate() {
            let year = (idx + 1) as i32;
            sales *= 1.0 + growth;
            let net_income = sales * yr.net_profit_margin;
            let fcf = net_income * assumptions.fcf_conversion;
            pv_fcf_total += fcf / (1.0 + assumptions.discount_rate).powi(year);
            last_net_income = net_income;
        }
        let pv_terminal =
            (last_net_income * assumptions.exit_multiple) / (1.0 + assumptions.discount_rate).powi(n as i32);
        (pv_fcf_total + pv_terminal) - target_equity_value
    };

    // At growth -> -100%, future sales -> 0, so equity value -> 0 < target_equity_value.
    let low = -0.9999;
    if equity_error(low) >= 0.0 {
        return None;
    }

    // Expand upper bound until fair equity value exceeds target market cap.
    let mut high = 0.5;
    while equity_error(high) < 0.0 {
        high = high * 2.0 + 0.5;
        if high > 100.0 {
            return None;
        }
    }

    let tol = target_equity_value * ROOT_TOLERANCE_RATIO;
    Some(bisect_root(low, high, tol, equity_error))
}

/// Bisect a root on `[low, high]` assuming `f(low)` and `f(high)` have opposite signs.
fn bisect_root(mut low: f64, mut high: f64, value_tol: f64, f: impl Fn(f64) -> f64) -> f64 {
    let f_low = f(low);
    for _ in 0..SOLVER_ITERATIONS {
        let mid = 0.5 * (low + high);
        let f_mid = f(mid);
        if f_mid.abs() <= value_tol || (high - low).abs() <= 1e-12 {
            return mid;
        }
        if (f_low > 0.0 && f_mid > 0.0) || (f_low < 0.0 && f_mid < 0.0) {
            low = mid;
        } else {
            high = mid;
        }
    }
    0.5 * (low + high)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx_eq(a: f64, b: f64, eps: f64) {
        assert!(
            (a - b).abs() <= eps,
            "expected {a} to equal {b} within {eps} (diff = {})",
            (a - b).abs()
        );
    }

    fn sample_company() -> CompanyBaseline {
        CompanyBaseline {
            current_sales: 1_000.0,
            diluted_shares: 100.0,
            current_price: 50.0,
        }
    }

    #[test]
    fn hand_calculated_5_year_uniform_dcf() {
        let company = sample_company();
        // 10% sales growth, 20% NPM, 15x exit P/E, 10% discount rate, 100% FCF conversion.
        // Because growth == discount_rate == 10%:
        //   Sales_t = 1000 * 1.1^t
        //   FCF_t   = 200 * 1.1^t
        //   PV(FCF_t) = 200 for every year t = 1..5 -> sum = 1000.
        //   Terminal_5 = 200 * 1.1^5 * 15
        //   PV(Terminal_5) = 200 * 15 = 3000.
        //   Fair Equity Value = 4000 -> Fair Value / Share = 40.0.
        let assumptions = Assumptions::uniform(5, 0.10, 0.20, 15.0);
        let val = evaluate(&company, &assumptions).unwrap();

        assert_eq!(val.horizon, 5);
        assert_eq!(val.projections.len(), 5);
        approx_eq(val.pv_fcf_total, 1_000.0, 1e-9);
        approx_eq(val.pv_terminal_value, 3_000.0, 1e-9);
        approx_eq(val.fair_equity_value, 4_000.0, 1e-9);
        approx_eq(val.fair_value_per_share, 40.0, 1e-9);
        approx_eq(val.upside_pct, -0.20, 1e-9);
        approx_eq(val.margin_of_safety_pct.unwrap(), -0.25, 1e-9);
    }

    #[test]
    fn fcf_conversion_scales_only_annual_fcfs_not_terminal_pe() {
        let company = sample_company();
        // Same setup as above, but FCF conversion = 0.80:
        //   PV(FCF_total) = 800, PV(Terminal_5) = 3000 -> Fair Value / Share = 38.0.
        let assumptions = Assumptions::uniform(5, 0.10, 0.20, 15.0).with_fcf_conversion(0.80);
        let val = evaluate(&company, &assumptions).unwrap();

        approx_eq(val.pv_fcf_total, 800.0, 1e-9);
        approx_eq(val.pv_terminal_value, 3_000.0, 1e-9);
        approx_eq(val.fair_value_per_share, 38.0, 1e-9);
    }

    #[test]
    fn non_uniform_n_year_schedule_supported() {
        let company = sample_company();
        let assumptions = Assumptions {
            years: vec![
                YearAssumption {
                    sales_growth: 0.20,
                    net_profit_margin: 0.10,
                },
                YearAssumption {
                    sales_growth: 0.15,
                    net_profit_margin: 0.15,
                },
                YearAssumption {
                    sales_growth: 0.10,
                    net_profit_margin: 0.20,
                },
            ],
            exit_multiple: 18.0,
            discount_rate: 0.10,
            fcf_conversion: 0.90,
        };

        let val = evaluate(&company, &assumptions).unwrap();
        assert_eq!(val.horizon, 3);
        approx_eq(val.projections[0].sales, 1_200.0, 1e-9);
        approx_eq(val.projections[1].sales, 1_380.0, 1e-9);
        approx_eq(val.projections[2].sales, 1_518.0, 1e-9);
        approx_eq(val.projections[2].net_income, 303.6, 1e-9);
        approx_eq(val.terminal_value, 303.6 * 18.0, 1e-9);
    }

    #[test]
    fn market_implied_sales_cagr_round_trips_to_current_price() {
        let company = CompanyBaseline {
            current_sales: 391_000.0,
            diluted_shares: 15_400.0,
            current_price: 225.0,
        };
        let assumptions = Assumptions {
            years: vec![
                YearAssumption {
                    sales_growth: 0.08,
                    net_profit_margin: 0.24,
                },
                YearAssumption {
                    sales_growth: 0.08,
                    net_profit_margin: 0.25,
                },
                YearAssumption {
                    sales_growth: 0.07,
                    net_profit_margin: 0.26,
                },
                YearAssumption {
                    sales_growth: 0.06,
                    net_profit_margin: 0.26,
                },
                YearAssumption {
                    sales_growth: 0.05,
                    net_profit_margin: 0.27,
                },
            ],
            exit_multiple: 22.0,
            discount_rate: 0.10,
            fcf_conversion: 0.95,
        };

        let val = evaluate(&company, &assumptions).unwrap();
        let implied_cagr = val.market_implied_sales_cagr.expect("should solve CAGR");

        let mut recheck_assumptions = assumptions.clone();
        for yr in &mut recheck_assumptions.years {
            yr.sales_growth = implied_cagr;
        }
        let recheck = evaluate(&company, &recheck_assumptions).unwrap();
        approx_eq(recheck.fair_value_per_share, company.current_price, 1e-6);
    }

    #[test]
    fn implied_irr_round_trips_to_current_price() {
        let company = sample_company();
        let assumptions = Assumptions::uniform(7, 0.12, 0.22, 18.0).with_fcf_conversion(0.90);

        let val = evaluate(&company, &assumptions).unwrap();
        let irr = val.implied_irr.expect("should solve IRR");

        let recheck = evaluate(&company, &assumptions.with_discount_rate(irr)).unwrap();
        approx_eq(recheck.fair_value_per_share, company.current_price, 1e-6);
    }

    #[test]
    fn monotonicity_invariants_hold() {
        let company = sample_company();
        let base = evaluate(&company, &Assumptions::uniform(5, 0.10, 0.20, 15.0)).unwrap();
        let higher_growth =
            evaluate(&company, &Assumptions::uniform(5, 0.15, 0.20, 15.0)).unwrap();
        let higher_margin =
            evaluate(&company, &Assumptions::uniform(5, 0.10, 0.25, 15.0)).unwrap();
        let higher_multiple =
            evaluate(&company, &Assumptions::uniform(5, 0.10, 0.20, 20.0)).unwrap();
        let higher_discount = evaluate(
            &company,
            &Assumptions::uniform(5, 0.10, 0.20, 15.0).with_discount_rate(0.12),
        )
        .unwrap();

        assert!(higher_growth.fair_value_per_share > base.fair_value_per_share);
        assert!(higher_margin.fair_value_per_share > base.fair_value_per_share);
        assert!(higher_multiple.fair_value_per_share > base.fair_value_per_share);
        assert!(higher_discount.fair_value_per_share < base.fair_value_per_share);
    }

    #[test]
    fn handles_turnaround_and_all_negative_margins() {
        let company = sample_company();

        // Turnaround: negative margins in years 1-2, profitable in years 3-5.
        let turnaround = Assumptions {
            years: vec![
                YearAssumption {
                    sales_growth: 0.25,
                    net_profit_margin: -0.10,
                },
                YearAssumption {
                    sales_growth: 0.20,
                    net_profit_margin: -0.02,
                },
                YearAssumption {
                    sales_growth: 0.18,
                    net_profit_margin: 0.08,
                },
                YearAssumption {
                    sales_growth: 0.15,
                    net_profit_margin: 0.15,
                },
                YearAssumption {
                    sales_growth: 0.12,
                    net_profit_margin: 0.20,
                },
            ],
            exit_multiple: 20.0,
            discount_rate: 0.10,
            fcf_conversion: 1.0,
        };
        let val = evaluate(&company, &turnaround).unwrap();
        assert!(val.fair_value_per_share > 0.0);
        assert!(val.implied_irr.is_some());
        assert!(val.market_implied_sales_cagr.is_some());

        // Permanently unprofitable: no valid IRR, CAGR, or margin of safety.
        let unprofitable = Assumptions::uniform(5, 0.10, -0.10, 15.0);
        let loss_val = evaluate(&company, &unprofitable).unwrap();
        assert!(loss_val.fair_value_per_share < 0.0);
        assert_eq!(loss_val.margin_of_safety_pct, None);
        assert_eq!(loss_val.implied_irr, None);
        assert_eq!(loss_val.market_implied_sales_cagr, None);
    }

    #[test]
    fn rejects_invalid_inputs() {
        let valid_company = sample_company();
        let valid_assumptions = Assumptions::uniform(5, 0.10, 0.20, 15.0);

        let bad_sales = CompanyBaseline {
            current_sales: 0.0,
            ..valid_company
        };
        assert!(matches!(
            evaluate(&bad_sales, &valid_assumptions),
            Err(DcfError::InvalidValue {
                field: "current_sales",
                ..
            })
        ));

        let empty = Assumptions::uniform(0, 0.10, 0.20, 15.0);
        assert_eq!(
            evaluate(&valid_company, &empty),
            Err(DcfError::EmptyHorizon)
        );

        let bad_growth = Assumptions::uniform(5, -1.0, 0.20, 15.0);
        assert!(matches!(
            evaluate(&valid_company, &bad_growth),
            Err(DcfError::InvalidValue {
                field: "sales_growth",
                ..
            })
        ));

        let bad_multiple = Assumptions::uniform(5, 0.10, 0.20, -1.0);
        assert!(matches!(
            evaluate(&valid_company, &bad_multiple),
            Err(DcfError::InvalidValue {
                field: "exit_multiple",
                ..
            })
        ));

        let nan_discount = valid_assumptions.with_discount_rate(f64::NAN);
        assert!(matches!(
            evaluate(&valid_company, &nan_discount),
            Err(DcfError::InvalidValue {
                field: "discount_rate",
                ..
            })
        ));
    }

    #[test]
    fn sensitivity_grid_matches_individual_evaluations() {
        let company = sample_company();
        let base = Assumptions::uniform(5, 0.10, 0.20, 15.0);
        let growths = [0.05, 0.10, 0.15];
        let multiples = [12.0, 15.0, 18.0];

        let grid = sensitivity_grid(
            &company,
            &base,
            SensitivityAxis::SalesGrowth,
            &growths,
            SensitivityAxis::ExitMultiple,
            &multiples,
        )
        .unwrap();

        assert_eq!(grid.fair_values.len(), 3);
        assert_eq!(grid.fair_values[0].len(), 3);
        // Center cell (10% growth, 15x multiple) must equal exact hand-calculated 40.0.
        approx_eq(grid.fair_values[1][1], 40.0, 1e-9);
        // Values increase down rows (higher growth) and across columns (higher multiple).
        assert!(grid.fair_values[2][1] > grid.fair_values[1][1]);
        assert!(grid.fair_values[1][2] > grid.fair_values[1][1]);
    }

    #[test]
    fn sensitivity_grid_rejects_duplicate_or_empty_axes() {
        let company = sample_company();
        let base = Assumptions::uniform(5, 0.10, 0.20, 15.0);

        assert_eq!(
            sensitivity_grid(
                &company,
                &base,
                SensitivityAxis::ExitMultiple,
                &[12.0, 15.0],
                SensitivityAxis::ExitMultiple,
                &[15.0, 18.0],
            ),
            Err(DcfError::DuplicateSensitivityAxis)
        );

        assert_eq!(
            sensitivity_grid(
                &company,
                &base,
                SensitivityAxis::SalesGrowth,
                &[],
                SensitivityAxis::ExitMultiple,
                &[15.0],
            ),
            Err(DcfError::EmptySensitivityAxis { axis: "row" })
        );
    }
}
