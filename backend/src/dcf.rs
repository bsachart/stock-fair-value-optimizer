//! Deterministic levered-equity Discounted Cash Flow (DCF) valuation engine.
//!
//! `discount_rate` is cost of equity (not WACC), `fcf_margin` is levered FCF / Sales,
//! and `fair_equity_value` values equity directly (excluding current balance-sheet
//! cash and debt, which are shown separately in Enterprise Value).
//! `current_sales` and `diluted_shares` must share the same scale (for example,
//! both in millions). `current_price` is always per share. Rates are decimals (`0.08` = 8%).

use serde::{Deserialize, Serialize};
use thiserror::Error;
#[cfg(feature = "server")]
use ts_rs::TS;

pub const DEFAULT_HORIZON: usize = 5;
pub const DEFAULT_DISCOUNT_RATE: f64 = 0.10;
pub const MAX_HORIZON: usize = 100;

/// `current_sales` and `diluted_shares` must share the same scale.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "server", derive(TS), ts(export))]
pub struct CompanyBaseline {
    pub current_sales: f64,
    pub diluted_shares: f64,
    pub current_price: f64,
}

/// Paired per-year decimal rates so growth, NPM, and FCF margin schedules always match in length.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "server", derive(TS), ts(export))]
pub struct YearAssumption {
    pub sales_growth: f64,
    pub net_profit_margin: f64,
    /// Free Cash Flow divided by sales (`FCF / Sales`), independent of net profit margin.
    pub fcf_margin: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "server", derive(TS), ts(export))]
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "server", derive(TS), ts(export))]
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "server", derive(TS), ts(export))]
pub struct Valuation {
    pub horizon: usize,
    pub discount_rate: f64,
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
    /// Average annual projected FCF over `N` years divided by current market cap.
    pub avg_fcf_yield_on_price: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "server", derive(TS), ts(export))]
#[serde(rename_all = "snake_case")]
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "server", derive(TS), ts(export))]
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
    let avg_annual_fcf = projections.iter().map(|p| p.fcf).sum::<f64>() / projections.len() as f64;
    let avg_fcf_yield_on_price = check_finite("avg_fcf_yield_on_price", avg_annual_fcf / market_cap)?;

    Ok(Valuation {
        horizon: assumptions.horizon(),
        discount_rate: assumptions.discount_rate,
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
    fn hand_calculated_uniform_present_value_and_decoupled_fcf_margin() {
        // 10% growth == 10% discount rate:
        //   NPM = 20% -> Yr-5 Terminal = 200 * 1.1^5 * 15 -> PV(TV) = 3000
        //   FCF Margin = 16% -> PV(FCF_t) = 160/yr -> PV(FCF_total) = 800
        //   Fair Value / Share = (800 + 3000) / 100 = 38.0
        let val = evaluate(&sample(), &Assumptions::uniform(5, 0.10, 0.20, 0.16, 15.0)).unwrap();
        approx(val.pv_fcf_total, 800.0, 1e-9);
        approx(val.pv_terminal_value, 3_000.0, 1e-9);
        approx(val.fair_equity_value, 3_800.0, 1e-9);
        approx(val.fair_value_per_share, 38.0, 1e-9);
    }

    #[test]
    fn per_year_schedule_and_overflow_guard() {
        let co = CompanyBaseline {
            current_sales: 1_000.0,
            diluted_shares: 100.0,
            current_price: 50.0,
        };
        let assumptions = Assumptions {
            years: vec![
                YearAssumption { sales_growth: 0.20, net_profit_margin: 0.10, fcf_margin: 0.05 },
                YearAssumption { sales_growth: 0.10, net_profit_margin: 0.20, fcf_margin: 0.15 },
            ],
            exit_multiple: 15.0,
            discount_rate: 0.10,
        };
        // Yr 1: sales = 1200, fcf = 60, pv_fcf = 60 / 1.1
        // Yr 2: sales = 1320, ni = 264, fcf = 198, pv_fcf = 198 / 1.21, tv = 264 * 15 = 3960, pv_tv = 3960 / 1.21
        let val = evaluate(&co, &assumptions).unwrap();
        approx(val.projections[0].sales, 1_200.0, 1e-9);
        approx(val.projections[1].sales, 1_320.0, 1e-9);
        approx(val.pv_fcf_total, 60.0 / 1.1 + 198.0 / 1.21, 1e-9);
        approx(val.pv_terminal_value, 3_960.0 / 1.21, 1e-9);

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
