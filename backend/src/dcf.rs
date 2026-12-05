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
use ts_rs::TS;

pub const DEFAULT_DISCOUNT_RATE: f64 = 0.10;
pub const DEFAULT_FCF_CONVERSION: f64 = 1.0;
pub const MAX_HORIZON: usize = 100;

/// Bisection stops after 100 iterations or once bracket width <= `BRACKET_TOLERANCE`
/// or `|f(mid)| <= target_equity_value * ROOT_TOLERANCE_RATIO`.
const SOLVER_ITERATIONS: usize = 100;
const BRACKET_TOLERANCE: f64 = 1e-12;
const ROOT_TOLERANCE_RATIO: f64 = 1e-10;

/// `current_sales` and `diluted_shares` must share the same scale.
/// `current_price` is always per share.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CompanyBaseline {
    pub current_sales: f64,
    pub diluted_shares: f64,
    pub current_price: f64,
}

/// Paired per-year rates so growth and margin schedules can never differ in length.
/// Values are decimals (for example, `0.08` for 8%).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct YearAssumption {
    pub sales_growth: f64,
    pub net_profit_margin: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Assumptions {
    /// Length defines the forecast horizon `N` (`1..=MAX_HORIZON`).
    pub years: Vec<YearAssumption>,
    /// Year-`N` P/E multiple applied to projected Year-`N` Net Income.
    pub exit_multiple: f64,
    pub discount_rate: f64,
    /// `FCF / Net Income` ratio applied to projected annual Net Income.
    pub fcf_conversion: f64,
}

impl Assumptions {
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

    pub fn with_discount_rate(mut self, discount_rate: f64) -> Self {
        self.discount_rate = discount_rate;
        self
    }

    pub fn with_fcf_conversion(mut self, fcf_conversion: f64) -> Self {
        self.fcf_conversion = fcf_conversion;
        self
    }

    pub fn horizon(&self) -> usize {
        self.years.len()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct YearProjection {
    pub year: usize,
    pub sales: f64,
    pub sales_growth: f64,
    pub net_profit_margin: f64,
    pub net_income: f64,
    pub fcf: f64,
    pub pv_fcf: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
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
    /// Unique annualized return when buying at `current_price` for single-sign-change cash flows.
    pub implied_irr: Option<f64>,
    /// Constant annual sales growth over `N` years that equates fair value to `current_price`,
    /// holding net profit margins, exit multiple, discount rate, and FCF conversion fixed.
    pub market_implied_sales_cagr: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SensitivityAxis {
    /// Overrides all `N` forecast years uniformly.
    SalesGrowth,
    /// Overrides all `N` forecast years uniformly.
    NetProfitMargin,
    ExitMultiple,
    DiscountRate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SensitivityGrid {
    pub row_axis: SensitivityAxis,
    pub row_values: Vec<f64>,
    pub col_axis: SensitivityAxis,
    pub col_values: Vec<f64>,
    /// Row-major matrix: `fair_values[row_idx][col_idx]`.
    pub fair_values: Vec<Vec<f64>>,
}

#[derive(Debug, Error, Clone, PartialEq)]
pub enum DcfError {
    #[error("invalid {field}: expected {constraint}, got {value}")]
    InvalidValue {
        field: &'static str,
        constraint: &'static str,
        value: f64,
    },
    #[error("forecast horizon must be between 1 and {MAX_HORIZON} years, got {0}")]
    InvalidHorizon(usize),
    #[error("sensitivity axis `{axis}` values must be non-empty")]
    EmptySensitivityAxis { axis: &'static str },
    #[error("sensitivity row and column axes must differ")]
    DuplicateSensitivityAxis,
    #[error("numerical overflow or non-finite result while computing {context}")]
    NumericalOverflow { context: &'static str },
}

struct ProjectionSummary {
    projections: Vec<YearProjection>,
    terminal_value: f64,
    pv_fcf_total: f64,
    pv_terminal_value: f64,
}

pub fn evaluate(
    company: &CompanyBaseline,
    assumptions: &Assumptions,
) -> Result<Valuation, DcfError> {
    validate_company(company)?;
    validate_assumptions(assumptions)?;

    let current_market_cap = company.current_price * company.diluted_shares;
    ensure_finite("current_market_cap", current_market_cap)?;

    let summary = project(company.current_sales, assumptions)?;
    let fair_equity_value = summary.pv_fcf_total + summary.pv_terminal_value;
    let fair_value_per_share = fair_equity_value / company.diluted_shares;
    let upside_pct = (fair_value_per_share - company.current_price) / company.current_price;

    ensure_finite("fair_equity_value", fair_equity_value)?;
    ensure_finite("fair_value_per_share", fair_value_per_share)?;
    ensure_finite("upside_pct", upside_pct)?;

    let margin_of_safety_pct = if fair_value_per_share > 0.0 {
        let mos = (fair_value_per_share - company.current_price) / fair_value_per_share;
        ensure_finite("margin_of_safety_pct", mos)?;
        Some(mos)
    } else {
        None
    };

    let fcfs: Vec<f64> = summary.projections.iter().map(|p| p.fcf).collect();
    let implied_irr = solve_implied_irr(&fcfs, summary.terminal_value, current_market_cap);
    let market_implied_sales_cagr =
        solve_market_implied_sales_cagr(company.current_sales, current_market_cap, assumptions);

    Ok(Valuation {
        horizon: assumptions.horizon(),
        discount_rate: assumptions.discount_rate,
        fcf_conversion: assumptions.fcf_conversion,
        exit_multiple: assumptions.exit_multiple,
        projections: summary.projections,
        terminal_value: summary.terminal_value,
        pv_terminal_value: summary.pv_terminal_value,
        pv_fcf_total: summary.pv_fcf_total,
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

    for &val in row_values {
        validate_axis_value(row_axis, val)?;
    }
    for &val in col_values {
        validate_axis_value(col_axis, val)?;
    }

    let mut candidate = base.clone();
    let mut fair_values = Vec::with_capacity(row_values.len());
    for &row_val in row_values {
        apply_axis_override(&mut candidate, row_axis, row_val);
        let mut row = Vec::with_capacity(col_values.len());
        for &col_val in col_values {
            apply_axis_override(&mut candidate, col_axis, col_val);
            let equity_value = fair_equity_value_only(company.current_sales, &candidate)?;
            let per_share = equity_value / company.diluted_shares;
            ensure_finite("sensitivity_grid cell", per_share)?;
            row.push(per_share);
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

/// Build a 5x5 sensitivity grid across sales growth (+/- 2% steps) and exit P/E multiple
/// (+/- 15% rounded steps, minimum 1x). Windows shift upward near lower domain bounds so
/// axis labels stay strictly increasing and include the base value.
pub fn default_sensitivity(
    company: &CompanyBaseline,
    assumptions: &Assumptions,
) -> Result<SensitivityGrid, DcfError> {
    validate_assumptions(assumptions)?;

    let avg_growth = assumptions.years.iter().map(|y| y.sales_growth).sum::<f64>()
        / assumptions.years.len() as f64;
    let growth_steps = shifted_window_5(avg_growth, 0.02, -0.95);

    let mult_step = (assumptions.exit_multiple * 0.15).max(1.0).round();
    let multiple_steps = shifted_window_5(assumptions.exit_multiple, mult_step, 0.0);

    sensitivity_grid(
        company,
        assumptions,
        SensitivityAxis::SalesGrowth,
        &growth_steps,
        SensitivityAxis::ExitMultiple,
        &multiple_steps,
    )
}

/// Construct 5 evenly spaced values centered on `center` with spacing `step`, shifting
/// the window right if the lowest point would fall below `min_bound`.
fn shifted_window_5(center: f64, step: f64, min_bound: f64) -> Vec<f64> {
    let start = (center - 2.0 * step).max(min_bound);
    (0..5).map(|i| start + i as f64 * step).collect()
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

fn validate_axis_value(axis: SensitivityAxis, value: f64) -> Result<(), DcfError> {
    match axis {
        SensitivityAxis::SalesGrowth => {
            require_greater_than("sales_growth", value, -1.0, "a finite value > -1.0")
        }
        SensitivityAxis::NetProfitMargin => require_finite("net_profit_margin", value),
        SensitivityAxis::ExitMultiple => {
            if !value.is_finite() || value < 0.0 {
                return Err(DcfError::InvalidValue {
                    field: "exit_multiple",
                    constraint: "a finite value >= 0",
                    value,
                });
            }
            Ok(())
        }
        SensitivityAxis::DiscountRate => {
            require_greater_than("discount_rate", value, -1.0, "a finite value > -1.0")
        }
    }
}

fn validate_company(company: &CompanyBaseline) -> Result<(), DcfError> {
    require_greater_than("current_sales", company.current_sales, 0.0, "a finite value > 0")?;
    require_greater_than("diluted_shares", company.diluted_shares, 0.0, "a finite value > 0")?;
    require_greater_than("current_price", company.current_price, 0.0, "a finite value > 0")?;
    Ok(())
}

fn validate_assumptions(assumptions: &Assumptions) -> Result<(), DcfError> {
    let n = assumptions.years.len();
    if n == 0 || n > MAX_HORIZON {
        return Err(DcfError::InvalidHorizon(n));
    }
    for year in &assumptions.years {
        require_greater_than(
            "sales_growth",
            year.sales_growth,
            -1.0,
            "a finite value > -1.0",
        )?;
        require_finite("net_profit_margin", year.net_profit_margin)?;
    }
    validate_axis_value(SensitivityAxis::ExitMultiple, assumptions.exit_multiple)?;
    require_greater_than(
        "discount_rate",
        assumptions.discount_rate,
        -1.0,
        "a finite value > -1.0",
    )?;
    require_finite("fcf_conversion", assumptions.fcf_conversion)?;
    Ok(())
}

fn require_finite(field: &'static str, value: f64) -> Result<(), DcfError> {
    if !value.is_finite() {
        return Err(DcfError::InvalidValue {
            field,
            constraint: "a finite value",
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

fn ensure_finite(context: &'static str, value: f64) -> Result<(), DcfError> {
    if !value.is_finite() {
        return Err(DcfError::NumericalOverflow { context });
    }
    Ok(())
}

fn project(
    current_sales: f64,
    assumptions: &Assumptions,
) -> Result<ProjectionSummary, DcfError> {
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

        ensure_finite("projected sales", sales)?;
        ensure_finite("projected net_income", net_income)?;
        ensure_finite("projected fcf", fcf)?;
        ensure_finite("projected pv_fcf", pv_fcf)?;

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
    ensure_finite("terminal_value", terminal_value)?;
    ensure_finite("pv_terminal_value", pv_terminal_value)?;
    ensure_finite("pv_fcf_total", pv_fcf_total)?;

    Ok(ProjectionSummary {
        projections,
        terminal_value,
        pv_fcf_total,
        pv_terminal_value,
    })
}

/// Allocation-free valuation kernel shared by `sensitivity_grid` and `solve_market_implied_sales_cagr`.
fn fair_equity_value_only(current_sales: f64, assumptions: &Assumptions) -> Result<f64, DcfError> {
    let n = assumptions.years.len();
    let mut sales = current_sales;
    let mut pv_fcf_total = 0.0;
    let mut last_net_income = 0.0;

    for (idx, yr) in assumptions.years.iter().enumerate() {
        sales *= 1.0 + yr.sales_growth;
        let net_income = sales * yr.net_profit_margin;
        let fcf = net_income * assumptions.fcf_conversion;
        let discount_factor = (1.0 + assumptions.discount_rate).powi((idx + 1) as i32);
        pv_fcf_total += fcf / discount_factor;
        last_net_income = net_income;
    }

    let pv_terminal = (last_net_income * assumptions.exit_multiple)
        / (1.0 + assumptions.discount_rate).powi(n as i32);
    let total = pv_fcf_total + pv_terminal;
    ensure_finite("fair_equity_value", total)?;
    Ok(total)
}

/// Solve for the unique `r > -1` where `PV(fcfs, terminal_value, r) == target_equity_value`.
///
/// By Descartes' rule of signs, a stream `[-target, cf_1, ..., cf_N + terminal_value]`
/// with exactly one sign change has at most one real root `r > -1`. Streams with 0 or
/// multiple sign changes return `None` to avoid returning an ambiguous root.
fn solve_implied_irr(fcfs: &[f64], terminal_value: f64, target_equity_value: f64) -> Option<f64> {
    let n = fcfs.len();
    if n == 0 || !target_equity_value.is_finite() || target_equity_value <= 0.0 {
        return None;
    }

    let mut cash_flows = Vec::with_capacity(n + 1);
    cash_flows.push(-target_equity_value);
    for (idx, &fcf) in fcfs.iter().enumerate() {
        let cf = if idx + 1 == n {
            fcf + terminal_value
        } else {
            fcf
        };
        if !cf.is_finite() {
            return None;
        }
        cash_flows.push(cf);
    }

    if count_sign_changes(&cash_flows) != 1 {
        return None;
    }

    let npv = |rate: f64| -> f64 {
        let factor = 1.0 + rate;
        if !factor.is_finite() || factor <= 0.0 {
            return f64::NAN;
        }
        let mut total = -target_equity_value;
        for (idx, &cf) in cash_flows.iter().enumerate().skip(1) {
            total += cf / factor.powi(idx as i32);
        }
        total
    };

    // Search lower bound with horizon-scaled steps (`1 + r = 10^(-k / n)`) to avoid underflow.
    let mut low = 0.0;
    let mut k = 1;
    while !npv(low).is_finite() || npv(low) < 0.0 {
        let factor = 10_f64.powf(-(k as f64) / (n as f64));
        let candidate = factor - 1.0;
        let val = npv(candidate);
        if !val.is_finite() {
            return None;
        }
        low = candidate;
        if val >= 0.0 {
            break;
        }
        k += 1;
        if k > 250 {
            return None;
        }
    }

    let mut high = low.max(0.0);
    let mut step = 0.5;
    loop {
        let val = npv(high);
        if !val.is_finite() {
            return None;
        }
        if val <= 0.0 {
            break;
        }
        high += step;
        step *= 2.0;
        if high > 1e6 {
            return None;
        }
    }

    let tol = target_equity_value * ROOT_TOLERANCE_RATIO;
    bisect_root(low, high, tol, npv)
}

fn count_sign_changes(series: &[f64]) -> usize {
    let mut prev_sign: Option<i8> = None;
    let mut changes = 0;
    for &val in series {
        if val == 0.0 {
            continue;
        }
        let sign = if val > 0.0 { 1 } else { -1 };
        if let Some(prev) = prev_sign
            && prev != sign
        {
            changes += 1;
        }
        prev_sign = Some(sign);
    }
    changes
}

/// Solve for the unique constant annual sales growth `g > -1` where
/// `fair_equity_value(g) == target_equity_value` (single-sign-change streams only).
fn solve_market_implied_sales_cagr(
    current_sales: f64,
    target_equity_value: f64,
    assumptions: &Assumptions,
) -> Option<f64> {
    let n = assumptions.years.len();
    if n == 0 || !target_equity_value.is_finite() || target_equity_value <= 0.0 {
        return None;
    }

    // Coefficients of `P(x) = -target + sum_{t=1..N} c_t * x^t` where `x = 1 + g > 0`.
    let mut coeffs = Vec::with_capacity(n + 1);
    coeffs.push(-target_equity_value);
    for (idx, yr) in assumptions.years.iter().enumerate() {
        let mut weight = yr.net_profit_margin * assumptions.fcf_conversion;
        if idx + 1 == n {
            weight += yr.net_profit_margin * assumptions.exit_multiple;
        }
        let coeff = current_sales * weight / (1.0 + assumptions.discount_rate).powi((idx + 1) as i32);
        if !coeff.is_finite() {
            return None;
        }
        coeffs.push(coeff);
    }

    // By Descartes' rule of signs, exactly one sign change guarantees a unique root x > 0.
    if count_sign_changes(&coeffs) != 1 {
        return None;
    }

    let equity_error = |growth: f64| -> f64 {
        let x = 1.0 + growth;
        let mut total = coeffs[0];
        let mut power = 1.0;
        for &c in coeffs.iter().skip(1) {
            power *= x;
            total += c * power;
        }
        total
    };

    // At g = -1.0 (x = 0), P(0) = -target_equity_value < 0.
    let low = -1.0;
    let mut high = 0.5;
    loop {
        let f_high = equity_error(high);
        if !f_high.is_finite() {
            return None;
        }
        if f_high >= 0.0 {
            break;
        }
        high = high * 2.0 + 0.5;
        if high > 100.0 {
            return None;
        }
    }

    let tol = target_equity_value * ROOT_TOLERANCE_RATIO;
    bisect_root(low, high, tol, equity_error).filter(|&g| g > -1.0)
}

/// Bisect a root on `[low, high]`, rejecting non-finite evaluations and verifying convergence.
fn bisect_root(
    mut low: f64,
    mut high: f64,
    value_tol: f64,
    mut f: impl FnMut(f64) -> f64,
) -> Option<f64> {
    if !low.is_finite() || !high.is_finite() || !value_tol.is_finite() || low > high {
        return None;
    }
    let mut f_low = f(low);
    let f_high = f(high);
    if !f_low.is_finite() || !f_high.is_finite() {
        return None;
    }
    if f_low.abs() <= value_tol {
        return Some(low);
    }
    if f_high.abs() <= value_tol {
        return Some(high);
    }
    if (f_low > 0.0 && f_high > 0.0) || (f_low < 0.0 && f_high < 0.0) {
        return None;
    }

    for _ in 0..SOLVER_ITERATIONS {
        let mid = 0.5 * (low + high);
        let f_mid = f(mid);
        if !f_mid.is_finite() {
            return None;
        }
        if f_mid.abs() <= value_tol || (high - low).abs() <= BRACKET_TOLERANCE {
            return Some(mid);
        }
        if (f_low > 0.0 && f_mid > 0.0) || (f_low < 0.0 && f_mid < 0.0) {
            low = mid;
            f_low = f_mid;
        } else {
            high = mid;
        }
    }

    let mid = 0.5 * (low + high);
    let f_mid = f(mid);
    if f_mid.is_finite() && (f_mid.abs() <= value_tol || (high - low).abs() <= BRACKET_TOLERANCE) {
        Some(mid)
    } else {
        None
    }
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
        // Because growth == discount_rate == 10%:
        //   PV(FCF_t) = 200 each year -> 1000 total; PV(Terminal_5) = 200 * 15 = 3000.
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
    fn zero_margin_never_returns_bogus_cagr_or_irr() {
        let company = CompanyBaseline {
            current_sales: 1e100,
            diluted_shares: 100.0,
            current_price: 50.0,
        };
        let assumptions = Assumptions::uniform(5, 0.10, 0.0, 20.0);
        let val = evaluate(&company, &assumptions).unwrap();
        assert_eq!(val.market_implied_sales_cagr, None);
        assert_eq!(val.implied_irr, None);
        assert_eq!(val.margin_of_safety_pct, None);
    }

    #[test]
    fn deep_negative_one_year_irr_and_cagr_solve_accurately() {
        // Year 1 FCF = 1.0, exit_multiple = 0, target market cap = 100_000 -> IRR = -0.99999.
        let company = CompanyBaseline {
            current_sales: 10.0,
            diluted_shares: 1_000.0,
            current_price: 100.0,
        };
        let assumptions = Assumptions::uniform(1, 0.0, 0.10, 0.0);
        let val = evaluate(&company, &assumptions).unwrap();
        let irr = val.implied_irr.expect("should solve deep-negative 1y IRR");
        approx_eq(irr, -0.99999, 1e-7);
    }

    #[test]
    fn multiple_sign_change_stream_returns_none_for_ambiguous_irr() {
        // Outflow at t=0, positive inflows in years 1-2, negative cash flow + terminal in year 3 -> 2 sign changes.
        let company = CompanyBaseline {
            current_sales: 10_000.0,
            diluted_shares: 100.0,
            current_price: 50.0,
        };
        let assumptions = Assumptions {
            years: vec![
                YearAssumption {
                    sales_growth: 0.0,
                    net_profit_margin: 0.40,
                },
                YearAssumption {
                    sales_growth: 0.0,
                    net_profit_margin: 0.40,
                },
                YearAssumption {
                    sales_growth: 0.0,
                    net_profit_margin: -0.01,
                },
            ],
            exit_multiple: 15.0,
            discount_rate: 0.10,
            fcf_conversion: 1.0,
        };
        let val = evaluate(&company, &assumptions).unwrap();
        assert_eq!(val.implied_irr, None);
    }

    #[test]
    fn handles_turnaround_and_zero_fcf_conversion() {
        let company = sample_company();

        // Turnaround: negative margins in years 1-2, profitable in years 3-5 (1 sign change after t=0).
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

        // Zero FCF conversion still values terminal P/E properly.
        let terminal_only = Assumptions::uniform(5, 0.10, 0.20, 15.0).with_fcf_conversion(0.0);
        let term_val = evaluate(&company, &terminal_only).unwrap();
        approx_eq(term_val.pv_fcf_total, 0.0, 1e-9);
        approx_eq(term_val.fair_value_per_share, 30.0, 1e-9);
    }

    #[test]
    fn rejects_invalid_inputs_and_overflow() {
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

        assert_eq!(
            evaluate(&valid_company, &Assumptions::uniform(0, 0.10, 0.20, 15.0)),
            Err(DcfError::InvalidHorizon(0))
        );
        assert_eq!(
            evaluate(
                &valid_company,
                &Assumptions::uniform(MAX_HORIZON + 1, 0.10, 0.20, 15.0)
            ),
            Err(DcfError::InvalidHorizon(MAX_HORIZON + 1))
        );

        let huge_company = CompanyBaseline {
            current_sales: 1_000.0,
            diluted_shares: 1e200,
            current_price: 1e200,
        };
        assert!(matches!(
            evaluate(&huge_company, &valid_assumptions),
            Err(DcfError::NumericalOverflow { .. })
        ));

        let underflow_discount = Assumptions::uniform(85, 0.10, 0.20, 15.0)
            .with_discount_rate(-0.9999);
        assert!(matches!(
            evaluate(&valid_company, &underflow_discount),
            Err(DcfError::NumericalOverflow { .. })
        ));

        let nan_margin = Assumptions::uniform(5, 0.10, f64::NAN, 15.0);
        let err = evaluate(&valid_company, &nan_margin).unwrap_err();
        assert_eq!(
            err.to_string(),
            "invalid net_profit_margin: expected a finite value, got NaN"
        );
    }

    #[test]
    fn default_sensitivity_shifts_window_near_bounds_without_duplicates() {
        let company = sample_company();
        let zero_mult = Assumptions::uniform(5, 0.10, 0.20, 0.0);
        let grid = default_sensitivity(&company, &zero_mult).unwrap();
        assert_eq!(grid.col_values, vec![0.0, 1.0, 2.0, 3.0, 4.0]);

        let deep_neg_growth = Assumptions::uniform(5, -0.94, 0.20, 15.0);
        let grid2 = default_sensitivity(&company, &deep_neg_growth).unwrap();
        for w in grid2.row_values.windows(2) {
            assert!(w[1] > w[0], "row values must strictly increase");
        }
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
        approx_eq(grid.fair_values[1][1], 40.0, 1e-9);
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
