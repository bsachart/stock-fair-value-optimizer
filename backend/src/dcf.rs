//! Deterministic levered-equity Discounted Cash Flow (DCF) valuation engine.
//!
//! `discount_rate` is cost of equity (not WACC), `fcf_margin` is levered FCF / Sales,
//! and `fair_equity_value` values equity directly (excluding current balance-sheet
//! cash and debt, which are shown separately in Enterprise Value).
//! `current_sales` and `diluted_shares` must share the same scale (for example,
//! both in millions). `current_price` is always per share. Rates are decimals (`0.08` = 8%).

use serde::{Deserialize, Serialize};
use thiserror::Error;
use ts_rs::TS;

pub const DEFAULT_HORIZON: usize = 5;
pub const DEFAULT_DISCOUNT_RATE: f64 = 0.10;
pub const MAX_HORIZON: usize = 100;

const SOLVER_ITERATIONS: usize = 100;
const BRACKET_TOLERANCE: f64 = 1e-12;
const ROOT_TOLERANCE_RATIO: f64 = 1e-10;

/// `current_sales` and `diluted_shares` must share the same scale.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CompanyBaseline {
    pub current_sales: f64,
    pub diluted_shares: f64,
    pub current_price: f64,
}

/// Paired per-year decimal rates so growth, NPM, and FCF margin schedules always match in length.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct YearAssumption {
    pub sales_growth: f64,
    pub net_profit_margin: f64,
    /// Free Cash Flow divided by sales (`FCF / Sales`), independent of net profit margin.
    pub fcf_margin: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Assumptions {
    /// Length defines forecast horizon `N` (`1..=MAX_HORIZON`).
    pub years: Vec<YearAssumption>,
    /// Year-`N` P/E multiple applied to projected Year-`N` Net Income.
    pub exit_multiple: f64,
    pub discount_rate: f64,
}

impl Assumptions {
    pub fn uniform(
        horizon: usize,
        sales_growth: f64,
        net_profit_margin: f64,
        fcf_margin: f64,
        exit_multiple: f64,
    ) -> Self {
        Self {
            years: vec![
                YearAssumption {
                    sales_growth,
                    net_profit_margin,
                    fcf_margin,
                };
                horizon
            ],
            exit_multiple,
            discount_rate: DEFAULT_DISCOUNT_RATE,
        }
    }

    pub fn with_discount_rate(mut self, discount_rate: f64) -> Self {
        self.discount_rate = discount_rate;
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
    pub fcf_margin: f64,
    pub net_income: f64,
    pub fcf: f64,
    pub pv_fcf: f64,
}

/// Smooth intra-year quarterly breakdown whose 4 quarters sum identically to each annual projection.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct QuarterProjection {
    pub index: usize,
    pub year: usize,
    pub quarter: u8,
    pub label: String,
    pub sales: f64,
    pub net_income: f64,
    pub fcf: f64,
    pub pv_fcf: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Valuation {
    pub horizon: usize,
    pub discount_rate: f64,
    pub exit_multiple: f64,
    pub projections: Vec<YearProjection>,
    pub quarterly_projections: Vec<QuarterProjection>,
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
    /// Unique annualized return when buying at `current_price` (requires single sign change).
    pub implied_irr: Option<f64>,
    /// Unique constant annual sales growth over `N` years that sets fair value equal to `current_price`.
    pub market_implied_sales_cagr: Option<f64>,
    /// Average annual projected FCF over `N` years divided by current market cap (shareholder FCF yield on today's price).
    pub avg_fcf_yield_on_price: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SensitivityAxis {
    /// Overrides all `N` forecast years uniformly.
    SalesGrowth,
    /// Overrides all `N` forecast years uniformly.
    NetProfitMargin,
    /// Overrides all `N` forecast years uniformly.
    FcfMargin,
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
    #[error("numerical overflow while computing {context}")]
    NumericalOverflow { context: &'static str },
}

pub fn evaluate(
    company: &CompanyBaseline,
    assumptions: &Assumptions,
) -> Result<Valuation, DcfError> {
    validate_company(company)?;
    validate_assumptions(assumptions)?;

    let (projections, terminal_value, pv_fcf_total, pv_terminal_value) =
        project(company.current_sales, assumptions)?;
    let quarterly_projections = expand_quarterly(&projections)?;

    let fair_equity_value = check_finite("fair_equity_value", pv_fcf_total + pv_terminal_value)?;
    let fair_value_per_share =
        check_finite("fair_value_per_share", fair_equity_value / company.diluted_shares)?;
    let upside_pct = check_finite(
        "upside_pct",
        (fair_value_per_share - company.current_price) / company.current_price,
    )?;
    let margin_of_safety_pct = (fair_value_per_share > 0.0)
        .then(|| (fair_value_per_share - company.current_price) / fair_value_per_share)
        .filter(|v| v.is_finite());

    let market_cap = check_finite("market_cap", company.current_price * company.diluted_shares)?;
    let fcfs: Vec<f64> = projections.iter().map(|p| p.fcf).collect();
    let avg_annual_fcf = fcfs.iter().sum::<f64>() / projections.len() as f64;
    let avg_fcf_yield_on_price = check_finite("avg_fcf_yield_on_price", avg_annual_fcf / market_cap)?;
    let implied_irr = solve_implied_irr(&fcfs, terminal_value, market_cap);
    let market_implied_sales_cagr =
        solve_market_implied_sales_cagr(company.current_sales, market_cap, assumptions);

    Ok(Valuation {
        horizon: assumptions.horizon(),
        discount_rate: assumptions.discount_rate,
        exit_multiple: assumptions.exit_multiple,
        projections,
        quarterly_projections,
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
        avg_fcf_yield_on_price,
    })
}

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
            apply_axis(&mut candidate, row_axis, row_val);
            apply_axis(&mut candidate, col_axis, col_val);
            validate_assumptions(&candidate)?;

            let (_, _, pv_fcf, pv_tv) = project(company.current_sales, &candidate)?;
            let per_share = check_finite("sensitivity", (pv_fcf + pv_tv) / company.diluted_shares)?;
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

/// Standard 5x5 grid centered on average sales growth (+/- 2% steps, uniform override across `N`
/// years) and exit P/E (+/- ~15% steps).
pub fn default_sensitivity(
    company: &CompanyBaseline,
    assumptions: &Assumptions,
) -> Result<SensitivityGrid, DcfError> {
    if assumptions.years.is_empty() {
        return Err(DcfError::InvalidHorizon(0));
    }
    let avg_growth = assumptions.years.iter().map(|y| y.sales_growth).sum::<f64>()
        / assumptions.years.len() as f64;
    let mult_step = (assumptions.exit_multiple * 0.15).max(1.0).round();

    let growth_steps = shifted_window_5(avg_growth, 0.02, -0.90);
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

fn shifted_window_5(center: f64, step: f64, min_bound: f64) -> Vec<f64> {
    let start = (center - 2.0 * step).max(min_bound);
    (0..5).map(|i| start + i as f64 * step).collect()
}

fn apply_axis(assumptions: &mut Assumptions, axis: SensitivityAxis, value: f64) {
    match axis {
        SensitivityAxis::SalesGrowth => {
            assumptions.years.iter_mut().for_each(|y| y.sales_growth = value);
        }
        SensitivityAxis::NetProfitMargin => {
            assumptions
                .years
                .iter_mut()
                .for_each(|y| y.net_profit_margin = value);
        }
        SensitivityAxis::FcfMargin => {
            assumptions.years.iter_mut().for_each(|y| y.fcf_margin = value);
        }
        SensitivityAxis::ExitMultiple => assumptions.exit_multiple = value,
        SensitivityAxis::DiscountRate => assumptions.discount_rate = value,
    }
}

fn validate_company(c: &CompanyBaseline) -> Result<(), DcfError> {
    check("current_sales", c.current_sales, c.current_sales > 0.0, "> 0")?;
    check("diluted_shares", c.diluted_shares, c.diluted_shares > 0.0, "> 0")?;
    check("current_price", c.current_price, c.current_price > 0.0, "> 0")
}

fn validate_assumptions(a: &Assumptions) -> Result<(), DcfError> {
    let n = a.years.len();
    if n == 0 || n > MAX_HORIZON {
        return Err(DcfError::InvalidHorizon(n));
    }
    for yr in &a.years {
        check("sales_growth", yr.sales_growth, yr.sales_growth > -1.0, "> -1.0")?;
        check("net_profit_margin", yr.net_profit_margin, true, "finite")?;
        check("fcf_margin", yr.fcf_margin, true, "finite")?;
    }
    check("exit_multiple", a.exit_multiple, a.exit_multiple >= 0.0, ">= 0")?;
    check("discount_rate", a.discount_rate, a.discount_rate > -1.0, "> -1.0")
}

fn check(field: &'static str, value: f64, ok: bool, constraint: &'static str) -> Result<(), DcfError> {
    if value.is_finite() && ok {
        Ok(())
    } else {
        Err(DcfError::InvalidValue {
            field,
            constraint,
            value,
        })
    }
}

fn check_finite(context: &'static str, value: f64) -> Result<f64, DcfError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(DcfError::NumericalOverflow { context })
    }
}

fn project(
    current_sales: f64,
    assumptions: &Assumptions,
) -> Result<(Vec<YearProjection>, f64, f64, f64), DcfError> {
    let mut projections = Vec::with_capacity(assumptions.years.len());
    let mut sales = current_sales;
    let mut pv_fcf_total = 0.0;
    let mut discount_factor = 1.0;
    let mut last_net_income = 0.0;

    for (idx, yr) in assumptions.years.iter().enumerate() {
        sales = check_finite("sales", sales * (1.0 + yr.sales_growth))?;
        let net_income = check_finite("net_income", sales * yr.net_profit_margin)?;
        let fcf = check_finite("fcf", sales * yr.fcf_margin)?;
        discount_factor =
            check_finite("discount_factor", discount_factor * (1.0 + assumptions.discount_rate))?;
        let pv_fcf = check_finite("pv_fcf", fcf / discount_factor)?;

        pv_fcf_total = check_finite("pv_fcf_total", pv_fcf_total + pv_fcf)?;
        last_net_income = net_income;

        projections.push(YearProjection {
            year: idx + 1,
            sales,
            sales_growth: yr.sales_growth,
            net_profit_margin: yr.net_profit_margin,
            fcf_margin: yr.fcf_margin,
            net_income,
            fcf,
            pv_fcf,
        });
    }

    let terminal_value = check_finite("terminal_value", last_net_income * assumptions.exit_multiple)?;
    let pv_terminal_value = check_finite("pv_terminal_value", terminal_value / discount_factor)?;
    Ok((projections, terminal_value, pv_fcf_total, pv_terminal_value))
}

/// Distribute each projected year across 4 smoothly compounding quarters whose sales,
/// net income, FCF, and PV(FCF) sum identically to the annual projection.
fn expand_quarterly(annual: &[YearProjection]) -> Result<Vec<QuarterProjection>, DcfError> {
    let mut out = Vec::with_capacity(annual.len() * 4);
    for p in annual {
        let q_step = (1.0 + p.sales_growth).powf(0.25);
        let weights = [q_step, q_step.powi(2), q_step.powi(3), q_step.powi(4)];
        let w_sum: f64 = weights.iter().sum();

        for (q_idx, &w) in weights.iter().enumerate() {
            let share = if w_sum > 0.0 && w_sum.is_finite() { w / w_sum } else { 0.25 };
            let q_num = (q_idx + 1) as u8;
            let index = (p.year - 1) * 4 + (q_idx + 1);

            out.push(QuarterProjection {
                index,
                year: p.year,
                quarter: q_num,
                label: format!("Y+{} Q{}", p.year, q_num),
                sales: check_finite("quarterly_sales", p.sales * share)?,
                net_income: check_finite("quarterly_net_income", p.net_income * share)?,
                fcf: check_finite("quarterly_fcf", p.fcf * share)?,
                pv_fcf: check_finite("quarterly_pv_fcf", p.pv_fcf * share)?,
            });
        }
    }
    Ok(out)
}

/// Unique `r > -1` where `PV(fcfs, terminal_value, r) == target`.
/// Uses Descartes' rule of signs to reject multi-root cash-flow streams.
fn solve_implied_irr(fcfs: &[f64], terminal_value: f64, target: f64) -> Option<f64> {
    let n = fcfs.len();
    let mut flows = Vec::with_capacity(n + 1);
    flows.push(-target);
    for (idx, &fcf) in fcfs.iter().enumerate() {
        flows.push(if idx + 1 == n { fcf + terminal_value } else { fcf });
    }
    if count_sign_changes(&flows) != 1 {
        return None;
    }

    let npv = |rate: f64| -> f64 {
        let mut factor = 1.0;
        let mut total = -target;
        for &cf in &flows[1..] {
            factor *= 1.0 + rate;
            total += cf / factor;
        }
        total
    };

    let mut low = 0.0;
    let mut f_low = npv(low);
    for k in 1..=250 {
        if f_low >= 0.0 {
            break;
        }
        low = 10_f64.powf(-(k as f64) / n as f64) - 1.0;
        f_low = npv(low);
        if !f_low.is_finite() {
            return None;
        }
    }
    if f_low < 0.0 {
        return None;
    }

    let mut high = low.max(0.0);
    let mut step = 0.5;
    loop {
        let f_high = npv(high);
        if !f_high.is_finite() {
            return None;
        }
        if f_high <= 0.0 {
            break;
        }
        high += step;
        step *= 2.0;
        if high > 1e6 {
            return None;
        }
    }

    bisect_root(low, high, target * ROOT_TOLERANCE_RATIO, npv)
}

fn count_sign_changes(series: &[f64]) -> usize {
    let mut prev = 0_i8;
    let mut changes = 0;
    for &val in series {
        let sign = if val > 0.0 { 1 } else if val < 0.0 { -1 } else { 0 };
        if sign != 0 {
            if prev != 0 && prev != sign {
                changes += 1;
            }
            prev = sign;
        }
    }
    changes
}

/// Unique constant annual sales growth `g > -1` where `fair_equity_value(g) == target`.
fn solve_market_implied_sales_cagr(
    current_sales: f64,
    target: f64,
    assumptions: &Assumptions,
) -> Option<f64> {
    let n = assumptions.years.len();
    let mut coeffs = Vec::with_capacity(n + 1);
    coeffs.push(-target);
    let mut discount = 1.0;
    for (idx, yr) in assumptions.years.iter().enumerate() {
        discount *= 1.0 + assumptions.discount_rate;
        let terminal_contrib = if idx + 1 == n {
            yr.net_profit_margin * assumptions.exit_multiple
        } else {
            0.0
        };
        let c = current_sales * (yr.fcf_margin + terminal_contrib) / discount;
        if !c.is_finite() {
            return None;
        }
        coeffs.push(c);
    }
    if count_sign_changes(&coeffs) != 1 {
        return None;
    }

    let mut probe = assumptions.clone();
    let mut equity_err = |growth: f64| -> f64 {
        probe.years.iter_mut().for_each(|y| y.sales_growth = growth);
        match project(current_sales, &probe) {
            Ok((_, _, pv_fcf, pv_tv)) => (pv_fcf + pv_tv) - target,
            Err(_) => f64::NAN,
        }
    };

    let low = -1.0;
    let f_low = equity_err(low);
    if !f_low.is_finite() || f_low >= 0.0 {
        return None;
    }

    let mut high = 0.5;
    loop {
        let f_high = equity_err(high);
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

    bisect_root(low, high, target * ROOT_TOLERANCE_RATIO, equity_err).filter(|&g| g > -1.0)
}

fn bisect_root(mut low: f64, mut high: f64, tol: f64, mut f: impl FnMut(f64) -> f64) -> Option<f64> {
    let mut f_low = f(low);
    let f_high = f(high);
    if !f_low.is_finite() || !f_high.is_finite() {
        return None;
    }
    if f_low.abs() <= tol {
        return Some(low);
    }
    if f_high.abs() <= tol {
        return Some(high);
    }
    if f_low.signum() == f_high.signum() {
        return None;
    }

    for _ in 0..SOLVER_ITERATIONS {
        let mid = 0.5 * (low + high);
        let f_mid = f(mid);
        if !f_mid.is_finite() {
            return None;
        }
        if f_mid.abs() <= tol || (high - low).abs() <= BRACKET_TOLERANCE {
            return Some(mid);
        }
        if f_low.signum() == f_mid.signum() {
            low = mid;
            f_low = f_mid;
        } else {
            high = mid;
        }
    }

    let mid = 0.5 * (low + high);
    let f_mid = f(mid);
    (f_mid.is_finite() && (f_mid.abs() <= tol || (high - low).abs() <= BRACKET_TOLERANCE))
        .then_some(mid)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f64, b: f64, eps: f64) {
        assert!((a - b).abs() <= eps, "{a} != {b} (eps={eps})");
    }

    fn sample() -> CompanyBaseline {
        CompanyBaseline {
            current_sales: 1_000.0,
            diluted_shares: 100.0,
            current_price: 50.0,
        }
    }

    #[test]
    fn hand_calculated_uniform_decoupled_fcf_margin_and_quarterly_sum() {
        // 10% growth == 10% discount rate:
        //   NPM = 20% -> Yr-5 Terminal = 200 * 1.1^5 * 15 -> PV(TV) = 3000
        //   FCF Margin = 16% -> PV(FCF_t) = 160/yr -> PV(FCF_total) = 800
        //   Fair Value / Share = (800 + 3000) / 100 = 38.0
        let val = evaluate(&sample(), &Assumptions::uniform(5, 0.10, 0.20, 0.16, 15.0)).unwrap();
        approx(val.pv_fcf_total, 800.0, 1e-9);
        approx(val.pv_terminal_value, 3_000.0, 1e-9);
        approx(val.fair_value_per_share, 38.0, 1e-9);
        assert_eq!(val.quarterly_projections.len(), 20);

        // Year 1 quarters sum identically to Year 1 annual figures (including PV(FCF)).
        let y1_q_sales: f64 = val.quarterly_projections[0..4].iter().map(|q| q.sales).sum();
        let y1_q_fcf: f64 = val.quarterly_projections[0..4].iter().map(|q| q.fcf).sum();
        let y1_q_pv: f64 = val.quarterly_projections[0..4].iter().map(|q| q.pv_fcf).sum();
        approx(y1_q_sales, val.projections[0].sales, 1e-9);
        approx(y1_q_fcf, val.projections[0].fcf, 1e-9);
        approx(y1_q_pv, val.projections[0].pv_fcf, 1e-9);
    }

    #[test]
    fn irr_and_market_implied_cagr_round_trip() {
        let co = CompanyBaseline {
            current_sales: 391_000.0,
            diluted_shares: 15_400.0,
            current_price: 225.0,
        };
        let assumptions = Assumptions {
            years: vec![
                YearAssumption { sales_growth: 0.10, net_profit_margin: 0.24, fcf_margin: 0.22 },
                YearAssumption { sales_growth: 0.08, net_profit_margin: 0.25, fcf_margin: 0.23 },
                YearAssumption { sales_growth: 0.07, net_profit_margin: 0.26, fcf_margin: 0.24 },
                YearAssumption { sales_growth: 0.06, net_profit_margin: 0.26, fcf_margin: 0.25 },
                YearAssumption { sales_growth: 0.05, net_profit_margin: 0.27, fcf_margin: 0.26 },
            ],
            exit_multiple: 22.0,
            discount_rate: 0.10,
        };

        let val = evaluate(&co, &assumptions).unwrap();
        let irr = val.implied_irr.unwrap();
        approx(
            evaluate(&co, &assumptions.clone().with_discount_rate(irr))
                .unwrap()
                .fair_value_per_share,
            co.current_price,
            1e-6,
        );

        let cagr = val.market_implied_sales_cagr.unwrap();
        let mut probe = assumptions;
        probe.years.iter_mut().for_each(|y| y.sales_growth = cagr);
        approx(
            evaluate(&co, &probe).unwrap().fair_value_per_share,
            co.current_price,
            1e-6,
        );
    }

    #[test]
    fn negative_irr_non_monotonic_cagr_and_overflow() {
        let expensive = CompanyBaseline {
            current_sales: 1_000.0,
            diluted_shares: 100.0,
            current_price: 200.0,
        };
        let neg_irr = evaluate(&expensive, &Assumptions::uniform(5, 0.05, 0.10, 0.08, 10.0))
            .unwrap()
            .implied_irr
            .unwrap();
        assert!(neg_irr < 0.0);

        let non_monotonic = Assumptions {
            years: vec![
                YearAssumption { sales_growth: 0.1, net_profit_margin: 0.25, fcf_margin: 0.20 },
                YearAssumption { sales_growth: 0.1, net_profit_margin: -0.10, fcf_margin: -0.10 },
            ],
            exit_multiple: 10.0,
            discount_rate: 0.10,
        };
        let res = evaluate(&sample(), &non_monotonic).unwrap();
        assert_eq!(res.implied_irr, None);
        assert_eq!(res.market_implied_sales_cagr, None);

        assert!(matches!(
            evaluate(&sample(), &Assumptions::uniform(MAX_HORIZON, 1e4, 0.2, 0.2, 15.0)),
            Err(DcfError::NumericalOverflow { .. })
        ));
    }

    #[test]
    fn rejects_invalid_and_sensitivity_works() {
        let co = sample();
        assert_eq!(
            evaluate(&co, &Assumptions::uniform(0, 0.1, 0.2, 0.2, 15.0)),
            Err(DcfError::InvalidHorizon(0))
        );
        let grid = default_sensitivity(&co, &Assumptions::uniform(5, 0.10, 0.20, 0.20, 15.0)).unwrap();
        approx(grid.fair_values[2][2], 40.0, 1e-9);
    }
}
