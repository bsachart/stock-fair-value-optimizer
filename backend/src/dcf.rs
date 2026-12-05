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
    /// `(fair_equity_value - market_cap) / market_cap`.
    pub upside_pct: f64,
}

/// 5x5 sensitivity matrix of Present Equity Value across uniform Sales Growth (rows)
/// and Year-`N` Exit P/E (columns).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "server", derive(TS), ts(export))]
pub struct SensitivityGrid {
    pub growth_values: Vec<f64>,
    pub multiple_values: Vec<f64>,
    /// Row-major matrix of Present Equity Value (`fair_equity_values[row_idx][col_idx]`).
    pub fair_equity_values: Vec<Vec<f64>>,
}

#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(feature = "server", derive(TS), ts(export))]
pub struct EvaluateRequest {
    pub baseline: CompanyBaseline,
    pub assumptions: Assumptions,
}

#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(feature = "server", derive(TS), ts(export))]
pub struct EvaluateResponse {
    pub valuation: Valuation,
    pub sensitivity: SensitivityGrid,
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
    let market_cap = check_finite("market_cap", company.current_price * company.diluted_shares)?;
    let upside_pct = check_finite("upside_pct", (fair_equity_value - market_cap) / market_cap)?;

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
    })
}

/// Standard 5x5 Present Equity Value matrix centered on average sales growth (+/- 2% steps,
/// uniform override across `N` years) and exit P/E (+/- ~15% steps).
pub fn default_sensitivity(
    company: &CompanyBaseline,
    assumptions: &Assumptions,
) -> Result<SensitivityGrid, DcfError> {
    validate_company(company)?;
    validate_assumptions(assumptions)?;

    let avg_growth = assumptions.years.iter().map(|y| y.sales_growth).sum::<f64>()
        / assumptions.years.len() as f64;
    let mult_step = (assumptions.exit_multiple * 0.15).max(1.0).round();

    let growth_values = shifted_window_5(avg_growth, 0.02, -0.90);
    let multiple_values = shifted_window_5(assumptions.exit_multiple, mult_step, 0.0);

    let mut fair_equity_values = Vec::with_capacity(growth_values.len());
    for &growth in &growth_values {
        let mut row = Vec::with_capacity(multiple_values.len());
        for &mult in &multiple_values {
            let mut candidate = assumptions.clone();
            candidate.years.iter_mut().for_each(|y| y.sales_growth = growth);
            candidate.exit_multiple = mult;
            validate_assumptions(&candidate)?;
            let (_, _, pv_fcf, pv_tv) = project(company.current_sales, &candidate)?;
            row.push(check_finite("sensitivity", pv_fcf + pv_tv)?);
        }
        fair_equity_values.push(row);
    }

    Ok(SensitivityGrid {
        growth_values,
        multiple_values,
        fair_equity_values,
    })
}

fn shifted_window_5(center: f64, step: f64, min_bound: f64) -> Vec<f64> {
    let start = (center - 2.0 * step).max(min_bound);
    (0..5).map(|i| start + i as f64 * step).collect()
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
        //   Fair Equity Value = 3800, Fair Value / Share = 38.0
        let val = evaluate(&sample(), &Assumptions::uniform(5, 0.10, 0.20, 0.16, 15.0)).unwrap();
        approx(val.pv_fcf_total, 800.0, 1e-9);
        approx(val.pv_terminal_value, 3_000.0, 1e-9);
        approx(val.fair_equity_value, 3_800.0, 1e-9);
        approx(val.fair_value_per_share, 38.0, 1e-9);
        approx(val.upside_pct, (3_800.0 - 5_000.0) / 5_000.0, 1e-9);
    }

    #[test]
    fn per_year_schedule_and_overflow_guard() {
        let assumptions = Assumptions {
            years: vec![
                YearAssumption { sales_growth: 0.20, net_profit_margin: 0.10, fcf_margin: 0.05 },
                YearAssumption { sales_growth: 0.10, net_profit_margin: 0.20, fcf_margin: 0.15 },
            ],
            exit_multiple: 15.0,
            discount_rate: 0.10,
        };
        let val = evaluate(&sample(), &assumptions).unwrap();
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
    fn rejects_invalid_and_equity_sensitivity_works() {
        let co = sample();
        assert_eq!(
            evaluate(&co, &Assumptions::uniform(0, 0.1, 0.2, 0.2, 15.0)),
            Err(DcfError::InvalidHorizon(0))
        );
        let grid = default_sensitivity(&co, &Assumptions::uniform(5, 0.10, 0.20, 0.20, 15.0)).unwrap();
        // Center cell: PV(FCF)=1000 + PV(TV)=3000 = 4000 equity value
        approx(grid.fair_equity_values[2][2], 4_000.0, 1e-9);
    }
}
