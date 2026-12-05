//! SQLite persistence for fetched company snapshots, driver notes, and valuation assumptions.

use std::path::Path;
use std::sync::Mutex;

use chrono::Utc;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use ts_rs::TS;

use crate::dcf::{
    Assumptions, DEFAULT_DISCOUNT_RATE, SensitivityGrid, Valuation, evaluate,
};
use crate::edgar::CompanySnapshot;

/// Qualitative tailwinds, headwinds, and rationale for one valuation driver.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DriverNotes {
    pub tailwinds: Vec<String>,
    pub headwinds: Vec<String>,
    pub rationale: String,
}

/// Saved assumptions and qualitative driver analysis for one ticker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TickerAnalysis {
    pub ticker: String,
    pub updated_at: String,
    /// Origin of the current assumptions (for example, `"default"`, `"gemini-antigravity"`, `"human"`).
    pub source: String,
    pub assumptions: Assumptions,
    /// Optional prefilled assumptions preserved so the user can reset edits back to the prefill.
    pub prefilled_assumptions: Option<Assumptions>,
    pub sales_growth_notes: DriverNotes,
    pub npm_notes: DriverNotes,
    pub exit_multiple_notes: DriverNotes,
    pub market_pricing_summary: String,
}

impl TickerAnalysis {
    /// Build baseline assumptions from a company's verified historical filings so a newly
    /// fetched ticker can be inspected and adjusted immediately.
    pub fn default_from_snapshot(snapshot: &CompanySnapshot, horizon: usize) -> Self {
        let horizon = horizon.max(1);
        let growth = round_to(
            snapshot.historical_sales_cagr.unwrap_or(0.08).clamp(-0.10, 0.25),
            3,
        );
        let npm = round_to(snapshot.latest_npm.clamp(-0.50, 0.70), 3);
        let exit_multiple = round_to(
            snapshot
                .current_pe
                .map(|pe| pe.clamp(10.0, 28.0))
                .unwrap_or(18.0),
            1,
        );
        let fcf_conversion = round_to(snapshot.median_fcf_conversion.clamp(0.25, 1.50), 2);

        let assumptions = Assumptions::uniform(horizon, growth, npm, exit_multiple)
            .with_discount_rate(DEFAULT_DISCOUNT_RATE)
            .with_fcf_conversion(fcf_conversion);

        Self {
            ticker: snapshot.ticker.clone(),
            updated_at: Utc::now().to_rfc3339(),
            source: "default".to_string(),
            prefilled_assumptions: Some(assumptions.clone()),
            assumptions,
            sales_growth_notes: DriverNotes::default(),
            npm_notes: DriverNotes::default(),
            exit_multiple_notes: DriverNotes::default(),
            market_pricing_summary: String::new(),
        }
    }
}

/// Summary row shown in the saved-tickers sidebar.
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

/// Complete hydrated payload returned to the Svelte UI for a single ticker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TickerWorkspace {
    pub snapshot: CompanySnapshot,
    pub analysis: TickerAnalysis,
    pub valuation: Valuation,
    pub sensitivity: SensitivityGrid,
}

/// Persistence errors returned by [`Store`].
#[derive(Debug, Error)]
pub enum StoreError {
    #[error("failed to prepare database directory: {0}")]
    Io(#[from] std::io::Error),
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("internal store lock poisoned")]
    LockPoisoned,
}

/// Thread-safe SQLite repository for company snapshots and analyses.
pub struct Store {
    conn: Mutex<Connection>,
}

impl Store {
    /// Open or create a SQLite database at `path` and initialize its schema.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        let store = Self {
            conn: Mutex::new(conn),
        };
        store.init_schema()?;
        Ok(store)
    }

    /// Create an ephemeral in-memory SQLite store for tests.
    pub fn open_in_memory() -> Result<Self, StoreError> {
        let conn = Connection::open_in_memory()?;
        let store = Self {
            conn: Mutex::new(conn),
        };
        store.init_schema()?;
        Ok(store)
    }

    fn conn(&self) -> Result<std::sync::MutexGuard<'_, Connection>, StoreError> {
        self.conn.lock().map_err(|_| StoreError::LockPoisoned)
    }

    fn init_schema(&self) -> Result<(), StoreError> {
        self.conn()?.execute_batch(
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
        Ok(())
    }

    pub fn save_snapshot(&self, snapshot: &CompanySnapshot) -> Result<(), StoreError> {
        let ticker = snapshot.ticker.trim().to_uppercase();
        let json = serde_json::to_string(snapshot)?;
        self.conn()?.execute(
            "INSERT INTO snapshots (ticker, payload_json, fetched_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(ticker) DO UPDATE SET
                 payload_json = excluded.payload_json,
                 fetched_at = excluded.fetched_at",
            params![ticker, json, snapshot.fetched_at],
        )?;
        Ok(())
    }

    pub fn get_snapshot(&self, ticker: &str) -> Result<Option<CompanySnapshot>, StoreError> {
        let key = ticker.trim().to_uppercase();
        let json: Option<String> = self
            .conn()?
            .query_row(
                "SELECT payload_json FROM snapshots WHERE ticker = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()?;
        match json {
            Some(raw) => Ok(Some(serde_json::from_str(&raw)?)),
            None => Ok(None),
        }
    }

    pub fn save_analysis(&self, analysis: &TickerAnalysis) -> Result<(), StoreError> {
        let ticker = analysis.ticker.trim().to_uppercase();
        let json = serde_json::to_string(analysis)?;
        self.conn()?.execute(
            "INSERT INTO analyses (ticker, payload_json, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(ticker) DO UPDATE SET
                 payload_json = excluded.payload_json,
                 updated_at = excluded.updated_at",
            params![ticker, json, analysis.updated_at],
        )?;
        Ok(())
    }

    pub fn get_analysis(&self, ticker: &str) -> Result<Option<TickerAnalysis>, StoreError> {
        let key = ticker.trim().to_uppercase();
        let json: Option<String> = self
            .conn()?
            .query_row(
                "SELECT payload_json FROM analyses WHERE ticker = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()?;
        match json {
            Some(raw) => Ok(Some(serde_json::from_str(&raw)?)),
            None => Ok(None),
        }
    }

    /// Delete a ticker's snapshot and cascaded analysis. Returns `true` if a row existed.
    pub fn delete_ticker(&self, ticker: &str) -> Result<bool, StoreError> {
        let key = ticker.trim().to_uppercase();
        let deleted = self
            .conn()?
            .execute("DELETE FROM snapshots WHERE ticker = ?1", params![key])?;
        Ok(deleted > 0)
    }

    /// List all stored tickers ordered by most recently updated.
    pub fn list_tickers(&self) -> Result<Vec<TickerSummary>, StoreError> {
        let conn = self.conn()?;
        let mut stmt = conn.prepare(
            "SELECT s.payload_json, a.payload_json, COALESCE(a.updated_at, s.fetched_at) AS ts
             FROM snapshots s
             LEFT JOIN analyses a ON a.ticker = s.ticker
             ORDER BY ts DESC",
        )?;

        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;

        let mut summaries = Vec::new();
        for row in rows {
            let (snap_json, analysis_json, updated_at) = row?;
            let snapshot: CompanySnapshot = serde_json::from_str(&snap_json)?;
            let analysis: Option<TickerAnalysis> = match analysis_json {
                Some(raw) => Some(serde_json::from_str(&raw)?),
                None => None,
            };

            let (fair_value_per_share, upside_pct, market_implied_sales_cagr, source) =
                match analysis {
                    Some(a) => match evaluate(&snapshot.baseline(), &a.assumptions) {
                        Ok(v) => (
                            Some(v.fair_value_per_share),
                            Some(v.upside_pct),
                            v.market_implied_sales_cagr,
                            a.source,
                        ),
                        Err(_) => (None, None, None, a.source),
                    },
                    None => (None, None, None, "snapshot".to_string()),
                };

            summaries.push(TickerSummary {
                ticker: snapshot.ticker,
                company_name: snapshot.company_name,
                current_price: snapshot.current_price,
                fair_value_per_share,
                upside_pct,
                market_implied_sales_cagr,
                source,
                updated_at,
            });
        }

        Ok(summaries)
    }
}

fn round_to(value: f64, decimals: i32) -> f64 {
    let factor = 10_f64.powi(decimals);
    (value * factor).round() / factor
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edgar::AnnualFinancials;

    fn sample_snapshot() -> CompanySnapshot {
        CompanySnapshot {
            ticker: "MSFT".to_string(),
            company_name: "Microsoft Corp".to_string(),
            cik: "0000789019".to_string(),
            currency: "USD".to_string(),
            fetched_at: "2026-12-05T12:00:00Z".to_string(),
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
                period_end: "2025-06-30".to_string(),
                sales_m: 245_000.0,
                net_income_m: 88_000.0,
                net_profit_margin: 88_000.0 / 245_000.0,
                operating_cash_flow_m: Some(118_000.0),
                capex_m: Some(44_000.0),
                fcf_m: Some(74_000.0),
                fcf_conversion: Some(74_000.0 / 88_000.0),
                diluted_shares_m: Some(7_450.0),
            }],
        }
    }

    #[test]
    fn round_trip_snapshot_analysis_and_cascade_delete() {
        let store = Store::open_in_memory().unwrap();
        let snap = sample_snapshot();
        store.save_snapshot(&snap).unwrap();

        let analysis = TickerAnalysis::default_from_snapshot(&snap, 5);
        store.save_analysis(&analysis).unwrap();

        let loaded_snap = store.get_snapshot("msft").unwrap().unwrap();
        assert_eq!(loaded_snap.ticker, "MSFT");

        let loaded_analysis = store.get_analysis("MSFT").unwrap().unwrap();
        assert_eq!(loaded_analysis.assumptions.horizon(), 5);
        assert_eq!(loaded_analysis.assumptions.exit_multiple, 28.0); // clamped from 35.5

        let list = store.list_tickers().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].ticker, "MSFT");
        assert!(list[0].fair_value_per_share.is_some());

        assert!(store.delete_ticker("MSFT").unwrap());
        assert!(store.get_snapshot("MSFT").unwrap().is_none());
        assert!(store.get_analysis("MSFT").unwrap().is_none());
        assert!(!store.delete_ticker("MSFT").unwrap());
    }
}
