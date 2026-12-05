//! Axum HTTP API and static Svelte SPA server.

use std::path::PathBuf;
use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};
use ts_rs::TS;

use crate::dcf::{
    Assumptions, CompanyBaseline, DcfError, SensitivityGrid, Valuation, default_sensitivity,
    evaluate,
};
use crate::edgar::{CompanySnapshot, EdgarError, fetch_snapshot};
use crate::store::{DriverNotes, Store, StoreError, TickerAnalysis, TickerSummary, TickerWorkspace};

const DEFAULT_HORIZON: usize = 5;

#[derive(Clone)]
pub struct AppState {
    store: Arc<Store>,
    sec_user_agent: String,
}

impl AppState {
    pub fn new(store: Store, sec_user_agent: String) -> Self {
        Self {
            store: Arc::new(store),
            sec_user_agent,
        }
    }
}

#[derive(Debug, Deserialize, Serialize, TS)]
#[ts(export)]
pub struct EvaluateRequest {
    pub baseline: CompanyBaseline,
    pub assumptions: Assumptions,
}

#[derive(Debug, Deserialize, Serialize, TS)]
#[ts(export)]
pub struct EvaluateResponse {
    pub valuation: Valuation,
    pub sensitivity: SensitivityGrid,
}

#[derive(Debug, Deserialize, Serialize, TS)]
#[ts(export)]
pub struct UpdateAnalysisRequest {
    pub source: String,
    pub assumptions: Assumptions,
    pub prefilled_assumptions: Option<Assumptions>,
    pub sales_growth_notes: DriverNotes,
    pub npm_notes: DriverNotes,
    pub exit_multiple_notes: DriverNotes,
    pub market_pricing_summary: String,
}

#[derive(Debug, Serialize)]
struct ErrorBody {
    error: String,
}

#[derive(Debug)]
enum ApiError {
    BadRequest(String),
    NotFound(String),
    Upstream(String),
    Internal(String),
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, msg) = match self {
            Self::BadRequest(m) => (StatusCode::BAD_REQUEST, m),
            Self::NotFound(m) => (StatusCode::NOT_FOUND, m),
            Self::Upstream(m) => (StatusCode::BAD_GATEWAY, m),
            Self::Internal(m) => (StatusCode::INTERNAL_SERVER_ERROR, m),
        };
        (status, Json(ErrorBody { error: msg })).into_response()
    }
}

impl From<DcfError> for ApiError {
    fn from(err: DcfError) -> Self {
        Self::BadRequest(err.to_string())
    }
}

impl From<StoreError> for ApiError {
    fn from(err: StoreError) -> Self {
        Self::Internal(err.to_string())
    }
}

impl From<EdgarError> for ApiError {
    fn from(err: EdgarError) -> Self {
        match err {
            EdgarError::InvalidTicker(_) | EdgarError::MissingUserAgent => {
                Self::BadRequest(err.to_string())
            }
            EdgarError::TickerNotFound(_) => Self::NotFound(err.to_string()),
            other => Self::Upstream(other.to_string()),
        }
    }
}

/// Build the Axum router serving `/api/*` endpoints and optional static Svelte assets.
pub fn build_router(state: AppState, static_dir: Option<PathBuf>) -> Router {
    let api = Router::new()
        .route("/api/tickers", get(list_tickers))
        .route("/api/tickers/{ticker}/fetch", post(fetch_ticker))
        .route("/api/tickers/{ticker}", get(get_ticker).delete(delete_ticker))
        .route("/api/tickers/{ticker}/analysis", put(update_analysis))
        .route("/api/dcf/evaluate", post(evaluate_dcf))
        .layer(CorsLayer::permissive())
        .with_state(state);

    match static_dir {
        Some(dir) if dir.is_dir() => {
            let index = dir.join("index.html");
            api.fallback_service(ServeDir::new(dir).fallback(ServeFile::new(index)))
        }
        _ => api,
    }
}

async fn list_tickers(State(state): State<AppState>) -> Result<Json<Vec<TickerSummary>>, ApiError> {
    Ok(Json(state.store.list_tickers()?))
}

async fn fetch_ticker(
    State(state): State<AppState>,
    Path(ticker): Path<String>,
) -> Result<Json<TickerWorkspace>, ApiError> {
    let snapshot = fetch_snapshot(&ticker, &state.sec_user_agent).await?;
    state.store.save_snapshot(&snapshot)?;
    let analysis = match state.store.get_analysis(&snapshot.ticker)? {
        Some(existing) => existing,
        None => {
            let default = TickerAnalysis::default_from_snapshot(&snapshot, DEFAULT_HORIZON);
            state.store.save_analysis(&default)?;
            default
        }
    };
    Ok(Json(hydrate_workspace(snapshot, analysis)?))
}

async fn get_ticker(
    State(state): State<AppState>,
    Path(ticker): Path<String>,
) -> Result<Json<TickerWorkspace>, ApiError> {
    let key = ticker.trim().to_uppercase();
    let snapshot = state
        .store
        .get_snapshot(&key)?
        .ok_or_else(|| ApiError::NotFound(format!("ticker `{key}` has not been fetched yet")))?;
    let analysis = match state.store.get_analysis(&key)? {
        Some(existing) => existing,
        None => {
            let default = TickerAnalysis::default_from_snapshot(&snapshot, DEFAULT_HORIZON);
            state.store.save_analysis(&default)?;
            default
        }
    };
    Ok(Json(hydrate_workspace(snapshot, analysis)?))
}

async fn update_analysis(
    State(state): State<AppState>,
    Path(ticker): Path<String>,
    Json(req): Json<UpdateAnalysisRequest>,
) -> Result<Json<TickerWorkspace>, ApiError> {
    let key = ticker.trim().to_uppercase();
    let snapshot = state
        .store
        .get_snapshot(&key)?
        .ok_or_else(|| ApiError::NotFound(format!("ticker `{key}` has not been fetched yet")))?;

    // Validate assumptions through the DCF engine before persisting.
    let valuation = evaluate(&snapshot.baseline(), &req.assumptions)?;
    let sensitivity = default_sensitivity(&snapshot.baseline(), &req.assumptions)?;

    let analysis = TickerAnalysis {
        ticker: snapshot.ticker.clone(),
        updated_at: Utc::now().to_rfc3339(),
        source: req.source,
        assumptions: req.assumptions,
        prefilled_assumptions: req.prefilled_assumptions,
        sales_growth_notes: req.sales_growth_notes,
        npm_notes: req.npm_notes,
        exit_multiple_notes: req.exit_multiple_notes,
        market_pricing_summary: req.market_pricing_summary,
    };
    state.store.save_analysis(&analysis)?;

    Ok(Json(TickerWorkspace {
        snapshot,
        analysis,
        valuation,
        sensitivity,
    }))
}

async fn delete_ticker(
    State(state): State<AppState>,
    Path(ticker): Path<String>,
) -> Result<StatusCode, ApiError> {
    let key = ticker.trim().to_uppercase();
    if state.store.delete_ticker(&key)? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::NotFound(format!("ticker `{key}` not found")))
    }
}

async fn evaluate_dcf(
    Json(req): Json<EvaluateRequest>,
) -> Result<Json<EvaluateResponse>, ApiError> {
    let valuation = evaluate(&req.baseline, &req.assumptions)?;
    let sensitivity = default_sensitivity(&req.baseline, &req.assumptions)?;
    Ok(Json(EvaluateResponse {
        valuation,
        sensitivity,
    }))
}

fn hydrate_workspace(
    snapshot: CompanySnapshot,
    analysis: TickerAnalysis,
) -> Result<TickerWorkspace, ApiError> {
    let valuation = evaluate(&snapshot.baseline(), &analysis.assumptions)?;
    let sensitivity = default_sensitivity(&snapshot.baseline(), &analysis.assumptions)?;
    Ok(TickerWorkspace {
        snapshot,
        analysis,
        valuation,
        sensitivity,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dcf::Assumptions;
    use crate::edgar::AnnualFinancials;

    #[tokio::test]
    async fn evaluate_endpoint_and_workspace_round_trip() {
        let store = Store::open_in_memory().unwrap();
        let snap = CompanySnapshot {
            ticker: "AAPL".to_string(),
            company_name: "Apple Inc.".to_string(),
            cik: "0000320193".to_string(),
            currency: "USD".to_string(),
            fetched_at: "2026-12-05T12:00:00Z".to_string(),
            current_price: 225.0,
            diluted_shares_m: 15_400.0,
            market_cap_m: 225.0 * 15_400.0,
            current_sales_m: 391_000.0,
            latest_net_income_m: 93_736.0,
            latest_npm: 93_736.0 / 391_000.0,
            median_fcf_conversion: 1.05,
            historical_sales_cagr: Some(0.06),
            current_pe: Some(36.9),
            cash_m: Some(29_943.0),
            total_debt_m: Some(96_662.0),
            net_cash_m: Some(-66_719.0),
            latest_10k: None,
            annual_history: vec![AnnualFinancials {
                fiscal_year: 2024,
                period_end: "2024-09-28".to_string(),
                sales_m: 391_000.0,
                net_income_m: 93_736.0,
                net_profit_margin: 93_736.0 / 391_000.0,
                operating_cash_flow_m: Some(118_254.0),
                capex_m: Some(9_447.0),
                fcf_m: Some(108_807.0),
                fcf_conversion: Some(108_807.0 / 93_736.0),
                diluted_shares_m: Some(15_400.0),
            }],
        };
        store.save_snapshot(&snap).unwrap();

        let state = AppState::new(store, "FairValueTest test@example.com".to_string());
        let workspace = get_ticker(State(state.clone()), Path("aapl".to_string()))
            .await
            .unwrap()
            .0;
        assert_eq!(workspace.snapshot.ticker, "AAPL");
        assert_eq!(workspace.analysis.assumptions.horizon(), 5);

        let updated = update_analysis(
            State(state.clone()),
            Path("AAPL".to_string()),
            Json(UpdateAnalysisRequest {
                source: "gemini-antigravity".to_string(),
                assumptions: Assumptions::uniform(5, 0.08, 0.26, 22.0).with_fcf_conversion(0.95),
                prefilled_assumptions: Some(
                    Assumptions::uniform(5, 0.08, 0.26, 22.0).with_fcf_conversion(0.95),
                ),
                sales_growth_notes: DriverNotes {
                    tailwinds: vec!["Services mix expansion".to_string()],
                    headwinds: vec!["Mature smartphone replacement cycle".to_string()],
                    rationale: "Mid-single-digit hardware plus low-double-digit services.".to_string(),
                },
                npm_notes: DriverNotes::default(),
                exit_multiple_notes: DriverNotes::default(),
                market_pricing_summary: "Market prices ~16% annual sales growth at 22x exit P/E."
                    .to_string(),
            }),
        )
        .await
        .unwrap()
        .0;

        assert_eq!(updated.analysis.source, "gemini-antigravity");
        assert!((updated.valuation.fair_value_per_share - 162.18).abs() < 0.05);

        let listed = list_tickers(State(state.clone())).await.unwrap().0;
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].source, "gemini-antigravity");

        let status = delete_ticker(State(state), Path("AAPL".to_string()))
            .await
            .unwrap();
        assert_eq!(status, StatusCode::NO_CONTENT);
    }
}
