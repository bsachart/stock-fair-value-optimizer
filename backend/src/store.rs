//! SQLite persistence for snapshots, assumptions, and driver notes.
//!
//! All methods execute synchronous SQLite I/O; async callers should run them inside
//! `tokio::task::spawn_blocking`.

use std::path::Path;
use std::sync::Mutex;

use chrono::Utc;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use ts_rs::TS;

use crate::dcf::{Assumptions, DEFAULT_DISCOUNT_RATE};
use crate::edgar::{CompanySnapshot, normalize_ticker};

const SCHEMA_VERSION: i32 = 3;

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
            ticker: ticker.trim().to_uppercase(),
            updated_at: Utc::now().to_rfc3339(),
            input,
        }
    }

    pub fn default_from_snapshot(snapshot: &CompanySnapshot, horizon: usize) -> Self {
        let growth = 0.0;
        let latest_q_npm = snapshot
            .quarterly_history
            .last()
            .map(|q| q.net_profit_margin)
            .unwrap_or(snapshot.latest_npm);
        let npm = round_to(latest_q_npm.clamp(-0.50, 0.70), 3);
        let fcf_margin = round_to(npm / 4.0, 3);
        let exit_multiple = 15.0;

        let assumptions = Assumptions::uniform(horizon.max(1), growth, npm, fcf_margin, exit_multiple)
            .with_discount_rate(DEFAULT_DISCOUNT_RATE);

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

pub struct StoredTickerRecord {
    pub snapshot: CompanySnapshot,
    pub analysis: Option<TickerAnalysis>,
    pub updated_at: String,
}

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("database directory error: {0}")]
    Io(#[from] std::io::Error),
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("JSON error for `{ticker}`: {source}")]
    Json {
        ticker: String,
        #[source]
        source: serde_json::Error,
    },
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
             PRAGMA synchronous = NORMAL;
             PRAGMA busy_timeout = 5000;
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
        let version: i32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version < SCHEMA_VERSION {
            conn.execute_batch(&format!(
                "DELETE FROM analyses; DELETE FROM snapshots; PRAGMA user_version = {SCHEMA_VERSION};"
            ))?;
        }
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>, StoreError> {
        self.conn.lock().map_err(|_| StoreError::LockPoisoned)
    }

    pub fn save_snapshot(&self, snapshot: &CompanySnapshot) -> Result<(), StoreError> {
        let mut normalized = snapshot.clone();
        normalized.ticker = key(&snapshot.ticker);
        let json = serde_json::to_string(&normalized).map_err(|source| StoreError::Json {
            ticker: normalized.ticker.clone(),
            source,
        })?;
        self.lock()?.execute(
            "INSERT INTO snapshots (ticker, payload_json, fetched_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(ticker) DO UPDATE SET payload_json = excluded.payload_json, fetched_at = excluded.fetched_at",
            params![normalized.ticker, json, normalized.fetched_at],
        )?;
        Ok(())
    }

    pub fn get_snapshot(&self, ticker: &str) -> Result<Option<CompanySnapshot>, StoreError> {
        let k = key(ticker);
        let raw: Option<String> = self
            .lock()?
            .query_row(
                "SELECT payload_json FROM snapshots WHERE ticker = ?1",
                params![k],
                |r| r.get(0),
            )
            .optional()?;
        raw.map(|s| {
            serde_json::from_str::<CompanySnapshot>(&s)
                .map(hydrate_snapshot)
                .map_err(|source| StoreError::Json { ticker: k, source })
        })
        .transpose()
    }

    pub fn save_analysis(&self, analysis: &TickerAnalysis) -> Result<(), StoreError> {
        let mut normalized = analysis.clone();
        normalized.ticker = key(&analysis.ticker);
        let json = serde_json::to_string(&normalized).map_err(|source| StoreError::Json {
            ticker: normalized.ticker.clone(),
            source,
        })?;
        self.lock()?.execute(
            "INSERT INTO analyses (ticker, payload_json, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(ticker) DO UPDATE SET payload_json = excluded.payload_json, updated_at = excluded.updated_at",
            params![normalized.ticker, json, normalized.updated_at],
        )?;
        Ok(())
    }

    pub fn insert_analysis_if_absent(&self, analysis: &TickerAnalysis) -> Result<(), StoreError> {
        let mut normalized = analysis.clone();
        normalized.ticker = key(&analysis.ticker);
        let json = serde_json::to_string(&normalized).map_err(|source| StoreError::Json {
            ticker: normalized.ticker.clone(),
            source,
        })?;
        self.lock()?.execute(
            "INSERT OR IGNORE INTO analyses (ticker, payload_json, updated_at) VALUES (?1, ?2, ?3)",
            params![normalized.ticker, json, normalized.updated_at],
        )?;
        Ok(())
    }

    pub fn get_analysis(&self, ticker: &str) -> Result<Option<TickerAnalysis>, StoreError> {
        let k = key(ticker);
        let raw: Option<String> = self
            .lock()?
            .query_row(
                "SELECT payload_json FROM analyses WHERE ticker = ?1",
                params![k],
                |r| r.get(0),
            )
            .optional()?;
        raw.map(|s| serde_json::from_str(&s).map_err(|source| StoreError::Json { ticker: k, source }))
            .transpose()
    }

    pub fn delete_ticker(&self, ticker: &str) -> Result<bool, StoreError> {
        let rows = self
            .lock()?
            .execute("DELETE FROM snapshots WHERE ticker = ?1", params![key(ticker)])?;
        Ok(rows > 0)
    }

    pub fn list_records(&self) -> Result<Vec<StoredTickerRecord>, StoreError> {
        let raw_rows: Vec<(String, String, Option<String>, String)> = {
            let conn = self.lock()?;
            let mut stmt = conn.prepare(
                "SELECT s.ticker, s.payload_json, a.payload_json, COALESCE(a.updated_at, s.fetched_at) AS ts
                 FROM snapshots s LEFT JOIN analyses a ON a.ticker = s.ticker ORDER BY ts DESC",
            )?;
            let mapped = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })?;
            mapped.collect::<Result<Vec<_>, _>>()?
        };

        let mut out = Vec::with_capacity(raw_rows.len());
        for (ticker, snap_raw, analysis_raw, updated_at) in raw_rows {
            let snapshot: CompanySnapshot = serde_json::from_str::<CompanySnapshot>(&snap_raw)
                .map(hydrate_snapshot)
                .map_err(|source| StoreError::Json {
                    ticker: ticker.clone(),
                    source,
                })?;
            let analysis = analysis_raw
                .map(|s| {
                    serde_json::from_str::<TickerAnalysis>(&s).map_err(|source| StoreError::Json {
                        ticker: ticker.clone(),
                        source,
                    })
                })
                .transpose()?;
            out.push(StoredTickerRecord {
                snapshot,
                analysis,
                updated_at,
            });
        }
        Ok(out)
    }
}

fn key(ticker: &str) -> String {
    normalize_ticker(ticker).unwrap_or_else(|_| ticker.trim().to_uppercase().replace('.', "-"))
}

fn hydrate_snapshot(mut s: CompanySnapshot) -> CompanySnapshot {
    if s.base_year <= 1900 {
        s.base_year = s
            .quarterly_history
            .last()
            .map(|q| q.fiscal_year)
            .or_else(|| s.annual_history.last().map(|a| a.fiscal_year))
            .unwrap_or_else(|| Utc::now().format("%Y").to_string().parse().unwrap_or(2026));
    }
    s
}

fn round_to(value: f64, decimals: i32) -> f64 {
    let factor = 10_f64.powi(decimals);
    (value * factor).round() / factor
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_insert_if_absent_and_cascade_delete() {
        let store = Store::open_in_memory().unwrap();
        let snap = CompanySnapshot {
            ticker: " msft ".into(),
            company_name: "Microsoft Corp".into(),
            cik: "0000789019".into(),
            currency: "USD".into(),
            fetched_at: "2026-12-05T12:00:00Z".into(),
            baseline_period: "TTM".into(),
            base_year: 2025,
            current_price: 420.0,
            diluted_shares_m: 7_450.0,
            market_cap_m: 420.0 * 7_450.0,
            current_sales_m: 245_000.0,
            latest_net_income_m: 88_000.0,
            latest_npm: 88_000.0 / 245_000.0,
            latest_sbc_m: Some(10_000.0),
            latest_fcf_m: Some(74_000.0),
            latest_adj_fcf_m: Some(64_000.0),
            latest_fcf_margin: Some(74_000.0 / 245_000.0),
            latest_adj_fcf_margin: Some(64_000.0 / 245_000.0),
            trailing_adj_fcf_yield: Some(64_000.0 / (420.0 * 7_450.0)),
            median_fcf_margin: 0.26,
            historical_sales_cagr: Some(0.14),
            current_pe: Some(35.5),
            cash_m: Some(75_000.0),
            total_debt_m: Some(47_000.0),
            net_cash_m: Some(28_000.0),
            enterprise_value_m: Some(420.0 * 7_450.0 - 28_000.0),
            balance_sheet_date: Some("2025-06-30".into()),
            latest_filing: None,
            latest_10k: None,
            annual_history: vec![],
            quarterly_history: vec![],
        };

        store.save_snapshot(&snap).unwrap();
        let default = TickerAnalysis::default_from_snapshot(&snap, 5);
        assert_eq!(default.input.assumptions.years[0].sales_growth, 0.0);
        assert!((default.input.assumptions.years[0].net_profit_margin - 0.359).abs() < 1e-9);
        assert!((default.input.assumptions.years[0].fcf_margin - 0.090).abs() < 1e-9);
        assert_eq!(default.input.assumptions.exit_multiple, 15.0);
        store.insert_analysis_if_absent(&default).unwrap();

        let mut custom = default.clone();
        custom.input.source = "human".into();
        store.save_analysis(&custom).unwrap();
        store.insert_analysis_if_absent(&default).unwrap();
        assert_eq!(store.get_analysis("MSFT").unwrap().unwrap().input.source, "human");
        assert_eq!(store.get_snapshot("msft").unwrap().unwrap().ticker, "MSFT");

        assert!(store.delete_ticker("MSFT").unwrap());
        assert!(store.get_analysis("MSFT").unwrap().is_none());
    }
}
