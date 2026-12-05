//! SQLite persistence for snapshots, assumptions, and driver notes.
//! Thread-safe (`Send + Sync`) so callers never manage locks.

use std::path::Path;
use std::sync::Mutex;

use chrono::Utc;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use ts_rs::TS;

use crate::dcf::{Assumptions, DEFAULT_DISCOUNT_RATE, SensitivityGrid, Valuation, evaluate};
use crate::edgar::CompanySnapshot;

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
    pub market_pricing_summary: String,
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
    pub fn from_input(ticker: String, input: AnalysisInput) -> Self {
        Self {
            ticker,
            updated_at: Utc::now().to_rfc3339(),
            input,
        }
    }

    pub fn default_from_snapshot(snapshot: &CompanySnapshot, horizon: usize) -> Self {
        let growth = round_to(snapshot.historical_sales_cagr.unwrap_or(0.08).clamp(-0.10, 0.25), 3);
        let npm = round_to(snapshot.latest_npm.clamp(-0.50, 0.70), 3);
        let exit_multiple = round_to(snapshot.current_pe.map(|pe| pe.clamp(10.0, 28.0)).unwrap_or(18.0), 1);
        let fcf_conv = round_to(snapshot.median_fcf_conversion.clamp(0.25, 1.50), 2);

        let assumptions = Assumptions::uniform(horizon.max(1), growth, npm, exit_multiple)
            .with_discount_rate(DEFAULT_DISCOUNT_RATE)
            .with_fcf_conversion(fcf_conv);

        Self::from_input(
            snapshot.ticker.clone(),
            AnalysisInput {
                source: "default".to_string(),
                prefilled_assumptions: Some(assumptions.clone()),
                assumptions,
                sales_growth_notes: DriverNotes::default(),
                npm_notes: DriverNotes::default(),
                exit_multiple_notes: DriverNotes::default(),
                market_pricing_summary: String::new(),
            },
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TickerSummary {
    pub ticker: String,
    pub company_name: String,
    pub current_price: f64,
    pub fair_value_per_share: Option<f64>,
    pub upside_pct: Option<f64>,
    pub market_implied_sales_cagr: Option<f64>,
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

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("database directory error: {0}")]
    Io(#[from] std::io::Error),
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("database lock poisoned")]
    LockPoisoned,
}

pub struct Store {
    conn: Mutex<Connection>,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        Self::init(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Self, StoreError> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self, StoreError> {
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             CREATE TABLE IF NOT EXISTS snapshots (
                 ticker TEXT PRIMARY KEY,
                 payload_json TEXT NOT NULL,
                 fetched_at TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS analyses (
                 ticker TEXT PRIMARY KEY,
                 payload_json TEXT NOT NULL,
                 updated_at TEXT NOT NULL,
                 FOREIGN KEY (ticker) REFERENCES snapshots(ticker) ON DELETE CASCADE
             );",
        )?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>, StoreError> {
        self.conn.lock().map_err(|_| StoreError::LockPoisoned)
    }

    pub fn save_snapshot(&self, snapshot: &CompanySnapshot) -> Result<(), StoreError> {
        let key = normalize_ticker(&snapshot.ticker);
        let json = serde_json::to_string(snapshot)?;
        self.lock()?.execute(
            "INSERT INTO snapshots (ticker, payload_json, fetched_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(ticker) DO UPDATE SET payload_json = excluded.payload_json, fetched_at = excluded.fetched_at",
            params![key, json, snapshot.fetched_at],
        )?;
        Ok(())
    }

    pub fn get_snapshot(&self, ticker: &str) -> Result<Option<CompanySnapshot>, StoreError> {
        let raw: Option<String> = self
            .lock()?
            .query_row(
                "SELECT payload_json FROM snapshots WHERE ticker = ?1",
                params![normalize_ticker(ticker)],
                |r| r.get(0),
            )
            .optional()?;
        raw.map(|s| serde_json::from_str(&s)).transpose().map_err(Into::into)
    }

    pub fn save_analysis(&self, analysis: &TickerAnalysis) -> Result<(), StoreError> {
        let key = normalize_ticker(&analysis.ticker);
        let json = serde_json::to_string(analysis)?;
        self.lock()?.execute(
            "INSERT INTO analyses (ticker, payload_json, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(ticker) DO UPDATE SET payload_json = excluded.payload_json, updated_at = excluded.updated_at",
            params![key, json, analysis.updated_at],
        )?;
        Ok(())
    }

    pub fn get_analysis(&self, ticker: &str) -> Result<Option<TickerAnalysis>, StoreError> {
        let raw: Option<String> = self
            .lock()?
            .query_row(
                "SELECT payload_json FROM analyses WHERE ticker = ?1",
                params![normalize_ticker(ticker)],
                |r| r.get(0),
            )
            .optional()?;
        raw.map(|s| serde_json::from_str(&s)).transpose().map_err(Into::into)
    }

    pub fn delete_ticker(&self, ticker: &str) -> Result<bool, StoreError> {
        let rows = self
            .lock()?
            .execute("DELETE FROM snapshots WHERE ticker = ?1", params![normalize_ticker(ticker)])?;
        Ok(rows > 0)
    }

    pub fn list_tickers(&self) -> Result<Vec<TickerSummary>, StoreError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT s.payload_json, a.payload_json, COALESCE(a.updated_at, s.fetched_at) AS ts
             FROM snapshots s LEFT JOIN analyses a ON a.ticker = s.ticker ORDER BY ts DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, String>(2)?))
        })?;

        let mut out = Vec::new();
        for row in rows {
            let (snap_raw, analysis_raw, updated_at) = row?;
            let snap: CompanySnapshot = serde_json::from_str(&snap_raw)?;
            let analysis: Option<TickerAnalysis> =
                analysis_raw.map(|s| serde_json::from_str(&s)).transpose()?;

            let (fv, upside, cagr, source) = match analysis {
                Some(a) => match evaluate(&snap.baseline(), &a.input.assumptions) {
                    Ok(v) => (Some(v.fair_value_per_share), Some(v.upside_pct), v.market_implied_sales_cagr, a.input.source),
                    Err(_) => (None, None, None, a.input.source),
                },
                None => (None, None, None, "snapshot".to_string()),
            };

            out.push(TickerSummary {
                ticker: snap.ticker,
                company_name: snap.company_name,
                current_price: snap.current_price,
                fair_value_per_share: fv,
                upside_pct: upside,
                market_implied_sales_cagr: cagr,
                source,
                updated_at,
            });
        }
        Ok(out)
    }
}

fn normalize_ticker(ticker: &str) -> String {
    ticker.trim().to_uppercase()
}

fn round_to(value: f64, decimals: i32) -> f64 {
    let factor = 10_f64.powi(decimals);
    (value * factor).round() / factor
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edgar::AnnualFinancials;

    #[test]
    fn round_trip_and_cascade_delete() {
        let store = Store::open_in_memory().unwrap();
        let snap = CompanySnapshot {
            ticker: "MSFT".into(),
            company_name: "Microsoft Corp".into(),
            cik: "0000789019".into(),
            currency: "USD".into(),
            fetched_at: "2026-12-05T12:00:00Z".into(),
            current_price: 420.0,
            diluted_shares_m: 7_450.0,
            market_cap_m: 420.0 * 7_450.0,
            current_sales_m: 245_000.0,
            latest_net_income_m: 88_000.0,
            latest_npm: 88_000.0 / 245_000.0,
            median_fcf_conversion: 0.88,
            historical_sales_cagr: Some(0.14),
            current_pe: Some(35.5),
            cash_m: Some(75_000.0),
            total_debt_m: Some(47_000.0),
            net_cash_m: Some(28_000.0),
            latest_10k: None,
            annual_history: vec![AnnualFinancials {
                fiscal_year: 2025,
                period_end: "2025-06-30".into(),
                sales_m: 245_000.0,
                net_income_m: 88_000.0,
                net_profit_margin: 88_000.0 / 245_000.0,
                operating_cash_flow_m: Some(118_000.0),
                capex_m: Some(44_000.0),
                fcf_m: Some(74_000.0),
                fcf_conversion: Some(74_000.0 / 88_000.0),
                diluted_shares_m: Some(7_450.0),
            }],
        };

        store.save_snapshot(&snap).unwrap();
        store.save_analysis(&TickerAnalysis::default_from_snapshot(&snap, 5)).unwrap();

        assert_eq!(store.get_snapshot("msft").unwrap().unwrap().ticker, "MSFT");
        assert_eq!(store.get_analysis("MSFT").unwrap().unwrap().input.assumptions.exit_multiple, 28.0);
        assert_eq!(store.list_tickers().unwrap().len(), 1);

        assert!(store.delete_ticker("MSFT").unwrap());
        assert!(store.get_analysis("MSFT").unwrap().is_none());
    }
}
