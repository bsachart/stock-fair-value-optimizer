//! Axum HTTP API, shared workspace validation, and static Svelte SPA serving.

use std::path::PathBuf;
use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};
use ts_rs::TS;

use crate::dcf::{
    DEFAULT_HORIZON, DcfError, EvaluateRequest, EvaluateResponse, SensitivityGrid, Valuation,
    default_sensitivity, evaluate,
};
use crate::edgar::{CompanySnapshot, EdgarError, fetch_snapshot, normalize_ticker};
use crate::portfolio::{
    PortfolioError, PortfolioOptimizeRequest, PortfolioOptimizeResponse, optimize as optimize_portfolio_fn,
};
use crate::store::{AnalysisInput, Store, StoreError, TickerAnalysis};

#[derive(Clone)]
pub struct AppState {
    store: Arc<Store>,
    sec_user_agent: Option<String>,
}

impl AppState {
    pub fn new(store: Store, sec_user_agent: Option<String>) -> Self {
        Self {
            store: Arc::new(store),
            sec_user_agent,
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

impl From<StoreError> for ApiError {
    fn from(e: StoreError) -> Self {
        eprintln!("store error: {e}");
        Self::Internal("internal database error".to_string())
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

/// Validate active assumptions (and optional prefilled assumptions on write paths).
pub fn validate_workspace(
    snapshot: CompanySnapshot,
    analysis: TickerAnalysis,
    validate_prefill: bool,
) -> Result<TickerWorkspace, DcfError> {
    let baseline = snapshot.baseline();
    if validate_prefill
        && let Some(prefilled) = &analysis.input.prefilled_assumptions
    {
        evaluate(&baseline, prefilled)?;
        default_sensitivity(&baseline, prefilled)?;
    }
    let valuation = evaluate(&baseline, &analysis.input.assumptions)?;
    let sensitivity = default_sensitivity(&baseline, &analysis.input.assumptions)?;
    Ok(TickerWorkspace {
        snapshot,
        analysis,
        valuation,
        sensitivity,
    })
}

pub fn build_router(state: AppState, static_dir: Option<PathBuf>) -> Router {
    let cors = CorsLayer::new()
        .allow_origin([
            HeaderValue::from_static("http://localhost:5173"),
            HeaderValue::from_static("http://127.0.0.1:5173"),
        ])
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE])
        .allow_headers([header::CONTENT_TYPE]);

    let api = Router::new()
        .route("/api/tickers", get(list_tickers))
        .route("/api/tickers/{ticker}/fetch", post(fetch_ticker))
        .route("/api/tickers/{ticker}", get(get_ticker).delete(delete_ticker))
        .route("/api/tickers/{ticker}/analysis", put(update_analysis))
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

async fn run_blocking<T, F>(f: F) -> Result<T, ApiError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, ApiError> + Send + 'static,
{
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| {
            eprintln!("blocking task join error: {e}");
            ApiError::Internal("internal server error".to_string())
        })?
}

async fn list_tickers(State(state): State<AppState>) -> Result<Json<Vec<TickerSummary>>, ApiError> {
    let store = Arc::clone(&state.store);
    let summaries = run_blocking(move || {
        let records = store.list_records()?;
        let mut out = Vec::with_capacity(records.len());
        for rec in records {
            let (fair_eq, fv, upside, horizon, discount_rate, source) = match rec.analysis {
                Some(a) => match evaluate(&rec.snapshot.baseline(), &a.input.assumptions) {
                    Ok(v) => (
                        Some(v.fair_equity_value),
                        Some(v.fair_value_per_share),
                        Some(v.upside_pct),
                        Some(v.horizon),
                        Some(v.discount_rate),
                        a.input.source,
                    ),
                    Err(err) => {
                        eprintln!("saved analysis DCF error for {}: {err}", rec.snapshot.ticker);
                        (None, None, None, None, None, a.input.source)
                    }
                },
                None => (None, None, None, None, None, "snapshot".to_string()),
            };
            out.push(TickerSummary {
                ticker: rec.snapshot.ticker,
                company_name: rec.snapshot.company_name,
                current_price: rec.snapshot.current_price,
                market_cap_m: rec.snapshot.market_cap_m,
                fair_equity_value: fair_eq,
                fair_value_per_share: fv,
                upside_pct: upside,
                horizon,
                discount_rate,
                source,
                updated_at: rec.updated_at,
            });
        }
        Ok(out)
    })
    .await?;
    Ok(Json(summaries))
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
    let store = Arc::clone(&state.store);
    let ws = run_blocking(move || {
        store.save_snapshot(&snapshot)?;
        let default = TickerAnalysis::default_from_snapshot(&snapshot, DEFAULT_HORIZON);
        store.insert_analysis_if_absent(&default)?;
        let analysis = store.get_analysis(&snapshot.ticker)?.unwrap_or(default);
        validate_workspace(snapshot, analysis, false).map_err(|e| {
            eprintln!("stored analysis valuation failed after fetch: {e}");
            ApiError::Internal("stored analysis failed valuation".to_string())
        })
    })
    .await?;
    Ok(Json(ws))
}

async fn get_ticker(
    State(state): State<AppState>,
    Path(ticker): Path<String>,
) -> Result<Json<TickerWorkspace>, ApiError> {
    let sym = normalize_ticker(&ticker)?;
    let store = Arc::clone(&state.store);
    let ws = run_blocking(move || {
        let snapshot = store
            .get_snapshot(&sym)?
            .ok_or_else(|| ApiError::NotFound(format!("ticker `{sym}` has not been fetched yet")))?;
        let analysis = store
            .get_analysis(&sym)?
            .unwrap_or_else(|| TickerAnalysis::default_from_snapshot(&snapshot, DEFAULT_HORIZON));
        validate_workspace(snapshot, analysis, false).map_err(|e| {
            eprintln!("corrupt stored analysis for {sym}: {e}");
            ApiError::Internal("stored analysis failed valuation".to_string())
        })
    })
    .await?;
    Ok(Json(ws))
}

async fn update_analysis(
    State(state): State<AppState>,
    Path(ticker): Path<String>,
    Json(input): Json<AnalysisInput>,
) -> Result<Json<TickerWorkspace>, ApiError> {
    if input.source.trim().is_empty() {
        return Err(ApiError::BadRequest("source must be non-empty".into()));
    }
    let sym = normalize_ticker(&ticker)?;
    let store = Arc::clone(&state.store);
    let ws = run_blocking(move || {
        let snapshot = store
            .get_snapshot(&sym)?
            .ok_or_else(|| ApiError::NotFound(format!("ticker `{sym}` has not been fetched yet")))?;
        let analysis = TickerAnalysis::from_input(snapshot.ticker.clone(), input);
        let workspace = validate_workspace(snapshot, analysis, true)?;
        store.save_analysis(&workspace.analysis)?;
        Ok(workspace)
    })
    .await?;
    Ok(Json(ws))
}

async fn delete_ticker(
    State(state): State<AppState>,
    Path(ticker): Path<String>,
) -> Result<StatusCode, ApiError> {
    let sym = normalize_ticker(&ticker)?;
    let store = Arc::clone(&state.store);
    let key = sym.clone();
    let deleted = run_blocking(move || Ok(store.delete_ticker(&key)?)).await?;
    if deleted {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::NotFound(format!("ticker `{sym}` not found")))
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dcf::Assumptions;
    use crate::store::DriverNotes;

    #[tokio::test]
    async fn workspace_and_update_round_trip() {
        let store = Store::open_in_memory().unwrap();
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
        store.save_snapshot(&snap).unwrap();

        let state = AppState::new(store, Some("FairValueTest test@example.com".into()));
        let ws = get_ticker(State(state.clone()), Path("aapl".into())).await.unwrap().0;
        assert_eq!(ws.analysis.input.assumptions.horizon(), 5);
        assert!(state.store.get_analysis("AAPL").unwrap().is_none());

        let bad_prefill = update_analysis(
            State(state.clone()),
            Path("AAPL".into()),
            Json(AnalysisInput {
                source: "human".into(),
                assumptions: Assumptions::uniform(5, 0.08, 0.26, 0.25, 22.0),
                prefilled_assumptions: Some(Assumptions::uniform(0, 0.08, 0.26, 0.25, 22.0)),
                sales_growth_notes: DriverNotes::default(),
                npm_notes: DriverNotes::default(),
                exit_multiple_notes: DriverNotes::default(),
            }),
        )
        .await;
        assert!(matches!(bad_prefill, Err(ApiError::BadRequest(_))));

        let updated = update_analysis(
            State(state.clone()),
            Path("AAPL".into()),
            Json(AnalysisInput {
                source: "gemini-antigravity".into(),
                assumptions: Assumptions::uniform(5, 0.08, 0.26, 0.247, 22.0),
                prefilled_assumptions: None,
                sales_growth_notes: DriverNotes::default(),
                npm_notes: DriverNotes::default(),
                exit_multiple_notes: DriverNotes::default(),
            }),
        )
        .await
        .unwrap()
        .0;
        assert!((updated.valuation.fair_value_per_share - 162.18).abs() < 0.05);
        assert_eq!(
            delete_ticker(State(state), Path("AAPL".into())).await.unwrap(),
            StatusCode::NO_CONTENT
        );
    }
}
