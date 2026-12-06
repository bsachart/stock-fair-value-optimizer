//! Stateless Axum HTTP API (SEC EDGAR/Yahoo proxy + DCF/portfolio math) and Svelte SPA serving.

use std::path::PathBuf;

use axum::extract::{Path, State};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};
use ts_rs::TS;

use crate::dcf::{
    Assumptions, DEFAULT_DISCOUNT_RATE, DEFAULT_HORIZON, DcfError, EvaluateRequest,
    EvaluateResponse, SensitivityGrid, Valuation, default_sensitivity, evaluate,
};
use crate::edgar::{CompanySnapshot, EdgarError, fetch_snapshot};
use crate::portfolio::{
    PortfolioError, PortfolioOptimizeRequest, PortfolioOptimizeResponse,
    optimize as optimize_portfolio_fn,
};

#[derive(Clone)]
pub struct AppState {
    sec_user_agent: Option<String>,
}

impl AppState {
    pub fn new(sec_user_agent: Option<String>) -> Self {
        Self { sec_user_agent }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DriverNotes {
    pub tailwinds: Vec<String>,
    pub headwinds: Vec<String>,
    pub rationale: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AnalysisInput {
    pub source: String,
    pub assumptions: Assumptions,
    pub prefilled_assumptions: Option<Assumptions>,
    pub sales_growth_notes: DriverNotes,
    pub npm_notes: DriverNotes,
    pub exit_multiple_notes: DriverNotes,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TickerAnalysis {
    pub ticker: String,
    pub updated_at: String,
    #[serde(flatten)]
    pub input: AnalysisInput,
}

impl TickerAnalysis {
    pub fn default_from_snapshot(snapshot: &CompanySnapshot, horizon: usize) -> Self {
        let latest_q_npm = snapshot
            .quarterly_history
            .last()
            .map(|q| q.net_profit_margin)
            .unwrap_or(snapshot.latest_npm);
        let npm = round_to(latest_q_npm.clamp(-0.50, 0.70), 3);
        let fcf_margin = round_to(npm / 4.0, 3);
        let assumptions = Assumptions::uniform(horizon.max(1), 0.0, npm, fcf_margin, 15.0)
            .with_discount_rate(DEFAULT_DISCOUNT_RATE);

        Self {
            ticker: snapshot.ticker.trim().to_uppercase(),
            updated_at: Utc::now().to_rfc3339(),
            input: AnalysisInput {
                source: "default".to_string(),
                prefilled_assumptions: Some(assumptions.clone()),
                assumptions,
                sales_growth_notes: DriverNotes::default(),
                npm_notes: DriverNotes::default(),
                exit_multiple_notes: DriverNotes::default(),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TickerSummary {
    pub ticker: String,
    pub company_name: String,
    pub current_price: f64,
    pub market_cap_m: f64,
    pub fair_equity_value: Option<f64>,
    pub fair_value_per_share: Option<f64>,
    pub upside_pct: Option<f64>,
    pub horizon: Option<usize>,
    pub discount_rate: Option<f64>,
    pub source: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TickerWorkspace {
    pub snapshot: CompanySnapshot,
    pub analysis: TickerAnalysis,
    pub valuation: Valuation,
    pub sensitivity: SensitivityGrid,
}

impl TickerWorkspace {
    pub fn from_snapshot(snapshot: CompanySnapshot) -> Result<Self, DcfError> {
        let analysis = TickerAnalysis::default_from_snapshot(&snapshot, DEFAULT_HORIZON);
        let baseline = snapshot.baseline();
        let valuation = evaluate(&baseline, &analysis.input.assumptions)?;
        let sensitivity = default_sensitivity(&baseline, &analysis.input.assumptions)?;
        Ok(Self {
            snapshot,
            analysis,
            valuation,
            sensitivity,
        })
    }

    pub fn summary(&self) -> TickerSummary {
        TickerSummary {
            ticker: self.snapshot.ticker.clone(),
            company_name: self.snapshot.company_name.clone(),
            current_price: self.snapshot.current_price,
            market_cap_m: self.snapshot.market_cap_m,
            fair_equity_value: Some(self.valuation.fair_equity_value),
            fair_value_per_share: Some(self.valuation.fair_value_per_share),
            upside_pct: Some(self.valuation.upside_pct),
            horizon: Some(self.valuation.horizon),
            discount_rate: Some(self.valuation.discount_rate),
            source: self.analysis.input.source.clone(),
            updated_at: self.analysis.updated_at.clone(),
        }
    }
}

#[derive(Debug)]
enum ApiError {
    BadRequest(String),
    NotFound(String),
    Unprocessable(String),
    Upstream(String),
    Internal(String),
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, error) = match self {
            Self::BadRequest(m) => (StatusCode::BAD_REQUEST, m),
            Self::NotFound(m) => (StatusCode::NOT_FOUND, m),
            Self::Unprocessable(m) => (StatusCode::UNPROCESSABLE_ENTITY, m),
            Self::Upstream(m) => (StatusCode::BAD_GATEWAY, m),
            Self::Internal(m) => (StatusCode::INTERNAL_SERVER_ERROR, m),
        };
        (status, Json(serde_json::json!({ "error": error }))).into_response()
    }
}

impl From<DcfError> for ApiError {
    fn from(e: DcfError) -> Self {
        Self::BadRequest(e.to_string())
    }
}

impl From<PortfolioError> for ApiError {
    fn from(e: PortfolioError) -> Self {
        Self::BadRequest(e.to_string())
    }
}

impl From<EdgarError> for ApiError {
    fn from(e: EdgarError) -> Self {
        match e {
            EdgarError::InvalidTicker(_) => Self::BadRequest(e.to_string()),
            EdgarError::TickerNotFound(_) => Self::NotFound(e.to_string()),
            EdgarError::MissingData { .. } | EdgarError::UnsupportedCurrency { .. } => {
                Self::Unprocessable(e.to_string())
            }
            EdgarError::MissingUserAgent => Self::Internal(e.to_string()),
            other => Self::Upstream(other.to_string()),
        }
    }
}

pub fn build_router(state: AppState, static_dir: Option<PathBuf>) -> Router {
    let cors = CorsLayer::new()
        .allow_origin([
            HeaderValue::from_static("http://localhost:5173"),
            HeaderValue::from_static("http://127.0.0.1:5173"),
        ])
        .allow_methods([Method::POST])
        .allow_headers([header::CONTENT_TYPE]);

    let api = Router::new()
        .route("/api/fetch/{ticker}", post(fetch_ticker))
        .route("/api/dcf/evaluate", post(evaluate_dcf))
        .route("/api/portfolio/optimize", post(optimize_portfolio))
        .layer(cors)
        .with_state(state);

    match static_dir {
        Some(dir) if dir.is_dir() => {
            let index = dir.join("index.html");
            api.fallback_service(ServeDir::new(dir).fallback(ServeFile::new(index)))
        }
        _ => api,
    }
}

async fn fetch_ticker(
    State(state): State<AppState>,
    Path(ticker): Path<String>,
) -> Result<Json<TickerWorkspace>, ApiError> {
    let ua = state
        .sec_user_agent
        .as_deref()
        .ok_or(EdgarError::MissingUserAgent)?;
    let snapshot = fetch_snapshot(&ticker, ua).await?;
    Ok(Json(TickerWorkspace::from_snapshot(snapshot)?))
}

async fn evaluate_dcf(Json(req): Json<EvaluateRequest>) -> Result<Json<EvaluateResponse>, ApiError> {
    let valuation = evaluate(&req.baseline, &req.assumptions)?;
    let sensitivity = default_sensitivity(&req.baseline, &req.assumptions)?;
    Ok(Json(EvaluateResponse { valuation, sensitivity }))
}

async fn optimize_portfolio(
    Json(req): Json<PortfolioOptimizeRequest>,
) -> Result<Json<PortfolioOptimizeResponse>, ApiError> {
    Ok(Json(optimize_portfolio_fn(&req)?))
}

fn round_to(value: f64, decimals: i32) -> f64 {
    let factor = 10_f64.powi(decimals);
    (value * factor).round() / factor
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_workspace_applies_expected_defaults() {
        let snap = CompanySnapshot {
            ticker: "AAPL".into(),
            company_name: "Apple Inc.".into(),
            cik: "0000320193".into(),
            currency: "USD".into(),
            fetched_at: "2026-12-05T12:00:00Z".into(),
            baseline_period: "TTM".into(),
            base_year: 2025,
            current_price: 225.0,
            diluted_shares_m: 15_400.0,
            market_cap_m: 225.0 * 15_400.0,
            current_sales_m: 391_000.0,
            latest_net_income_m: 93_736.0,
            latest_npm: 93_736.0 / 391_000.0,
            latest_fcf_m: Some(108_807.0),
            latest_fcf_margin: Some(108_807.0 / 391_000.0),
            historical_sales_cagr: Some(0.06),
            current_pe: Some(36.9),
            cash_m: None,
            total_debt_m: None,
            net_cash_m: None,
            enterprise_value_m: None,
            balance_sheet_date: None,
            latest_filing: None,
            latest_10k: None,
            annual_history: vec![],
            quarterly_history: vec![],
        };

        let ws = TickerWorkspace::from_snapshot(snap).unwrap();
        let yr0 = ws.analysis.input.assumptions.years[0];
        assert_eq!(ws.analysis.input.assumptions.horizon(), 5);
        assert_eq!(yr0.sales_growth, 0.0);
        assert!((yr0.net_profit_margin - 0.240).abs() < 1e-9);
        assert!((yr0.fcf_margin - 0.060).abs() < 1e-9);
        assert_eq!(ws.analysis.input.assumptions.exit_multiple, 15.0);
        assert_eq!(ws.summary().discount_rate, Some(0.10));
    }
}
