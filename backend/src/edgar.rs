//! SEC EDGAR fundamentals and Yahoo Finance market quote fetcher.
//!
//! Hides CIK lookup, XBRL tag fallbacks, 10-K duration filtering, restatement
//! deduplication, and unit scaling behind [`fetch_snapshot`]. All monetary
//! figures and share counts are normalized to millions (`$M` and `M shares`),
//! while `current_price` is per share.

use std::collections::{BTreeMap, HashMap};

use chrono::{NaiveDate, Utc};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;
use ts_rs::TS;

use crate::dcf::CompanyBaseline;

const SEC_TICKERS_URL: &str = "https://www.sec.gov/files/company_tickers.json";
const MIN_ANNUAL_DAYS: i64 = 300;
const MAX_ANNUAL_DAYS: i64 = 400;
const MAX_HISTORY_YEARS: usize = 5;

const REVENUE_TAGS: &[&str] = &[
    "RevenueFromContractWithCustomerExcludingAssessedTax",
    "Revenues",
    "RevenueFromContractWithCustomerIncludingAssessedTax",
    "SalesRevenueNet",
    "SalesRevenueGoodsNet",
];

const NET_INCOME_TAGS: &[&str] = &["NetIncomeLoss", "ProfitLoss"];

const OCF_TAGS: &[&str] = &[
    "NetCashProvidedByUsedInOperatingActivities",
    "NetCashProvidedByUsedInOperatingActivitiesContinuingOperations",
];

const CAPEX_TAGS: &[&str] = &[
    "PaymentsToAcquirePropertyPlantAndEquipment",
    "PaymentsToAcquireProductiveAssets",
    "PaymentsToAcquirePropertyPlantAndEquipmentAndIntangibleAssets",
];

const DILUTED_SHARES_TAGS: &[&str] = &[
    "WeightedAverageNumberOfDilutedSharesOutstanding",
    "WeightedAverageNumberOfSharesOutstandingBasic",
];

const INSTANT_SHARES_TAGS: &[(&str, &str)] = &[
    ("dei", "EntityCommonStockSharesOutstanding"),
    ("us-gaap", "CommonStockSharesOutstanding"),
];

const CASH_TAGS: &[&str] = &[
    "CashAndCashEquivalentsAtCarryingValue",
    "CashCashEquivalentsAndShortTermInvestments",
    "CashCashEquivalentsRestrictedCashAndRestrictedCashEquivalents",
];

const LONG_TERM_DEBT_TAGS: &[&str] = &[
    "LongTermDebtAndCapitalLeaseObligations",
    "LongTermDebtNoncurrent",
    "LongTermDebt",
];

const SHORT_TERM_DEBT_TAGS: &[&str] = &[
    "ShortTermBorrowings",
    "DebtCurrent",
    "LongTermDebtCurrent",
    "CommercialPaper",
];

/// One fiscal year of normalized 10-K financial metrics (values in millions).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AnnualFinancials {
    pub fiscal_year: i32,
    pub period_end: String,
    pub sales_m: f64,
    pub net_income_m: f64,
    pub net_profit_margin: f64,
    pub operating_cash_flow_m: Option<f64>,
    pub capex_m: Option<f64>,
    pub fcf_m: Option<f64>,
    pub fcf_conversion: Option<f64>,
    pub diluted_shares_m: Option<f64>,
}

/// Verified company fundamentals and live market quote used to anchor DCF runs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CompanySnapshot {
    pub ticker: String,
    pub company_name: String,
    pub cik: String,
    pub currency: String,
    pub fetched_at: String,
    pub current_price: f64,
    pub diluted_shares_m: f64,
    pub market_cap_m: f64,
    pub current_sales_m: f64,
    pub latest_net_income_m: f64,
    pub latest_npm: f64,
    pub median_fcf_conversion: f64,
    pub historical_sales_cagr: Option<f64>,
    pub current_pe: Option<f64>,
    pub cash_m: Option<f64>,
    pub total_debt_m: Option<f64>,
    pub net_cash_m: Option<f64>,
    pub latest_10k: Option<FilingMeta>,
    pub annual_history: Vec<AnnualFinancials>,
}

impl CompanySnapshot {
    /// Extract the numeric baseline required by [`crate::dcf::evaluate`].
    pub fn baseline(&self) -> CompanyBaseline {
        CompanyBaseline {
            current_sales: self.current_sales_m,
            diluted_shares: self.diluted_shares_m,
            current_price: self.current_price,
        }
    }
}

/// Market price quote fetched from Yahoo Finance.
#[derive(Debug, Clone, PartialEq)]
pub struct MarketQuote {
    pub price: f64,
    pub currency: String,
    pub company_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FilingMeta {
    pub filing_date: String,
    pub url: String,
}

#[derive(Debug, Error)]
pub enum EdgarError {
    #[error("SEC_USER_AGENT must be set to a non-empty contact string")]
    MissingUserAgent,
    #[error("invalid ticker `{0}`: expected 1-10 ASCII letters, digits, `.`, or `-`")]
    InvalidTicker(String),
    #[error("ticker `{0}` not found in SEC EDGAR registry")]
    TickerNotFound(String),
    #[error("HTTP request to {url} failed: {source}")]
    Http {
        url: String,
        #[source]
        source: reqwest::Error,
    },
    #[error("HTTP {status} from {url}")]
    HttpStatus { url: String, status: u16 },
    #[error("missing required financial data for `{ticker}`: {detail}")]
    MissingData { ticker: String, detail: String },
    #[error("failed to parse payload from {source_name}: {detail}")]
    Parse {
        source_name: &'static str,
        detail: String,
    },
}

/// Fetch verified SEC EDGAR fundamentals and latest Yahoo Finance price for `ticker`.
pub async fn fetch_snapshot(ticker: &str, user_agent: &str) -> Result<CompanySnapshot, EdgarError> {
    let ticker = ticker.trim().to_uppercase();
    if ticker.is_empty()
        || ticker.len() > 10
        || !ticker
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
    {
        return Err(EdgarError::InvalidTicker(ticker));
    }
    if user_agent.trim().is_empty() {
        return Err(EdgarError::MissingUserAgent);
    }

    let sec_client = Client::builder()
        .user_agent(user_agent.trim())
        .build()
        .map_err(|source| EdgarError::Http {
            url: SEC_TICKERS_URL.to_string(),
            source,
        })?;

    let yahoo_client = Client::builder()
        .user_agent("Mozilla/5.0 (X11; Linux x86_64) fairvalue/0.1")
        .build()
        .map_err(|source| EdgarError::Http {
            url: "https://query1.finance.yahoo.com".to_string(),
            source,
        })?;

    let (cik_num, sec_title) = lookup_cik(&sec_client, &ticker).await?;
    let cik_padded = format!("{cik_num:010}");

    let facts_url = format!("https://data.sec.gov/api/xbrl/companyfacts/CIK{cik_padded}.json");
    let submissions_url = format!("https://data.sec.gov/submissions/CIK{cik_padded}.json");

    let (facts, submissions_res, quote) = tokio::join!(
        get_json(&sec_client, &facts_url),
        get_json(&sec_client, &submissions_url),
        fetch_yahoo_quote(&yahoo_client, &ticker),
    );

    let facts = facts?;
    let quote = quote?;
    let latest_10k = submissions_res
        .ok()
        .and_then(|sub| extract_latest_10k(&sub, cik_num));

    parse_company_facts(
        &ticker,
        &sec_title,
        &cik_padded,
        &facts,
        &quote,
        latest_10k.as_ref(),
    )
}

async fn get_json(client: &Client, url: &str) -> Result<Value, EdgarError> {
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|source| EdgarError::Http {
            url: url.to_string(),
            source,
        })?;
    let status = resp.status();
    if !status.is_success() {
        return Err(EdgarError::HttpStatus {
            url: url.to_string(),
            status: status.as_u16(),
        });
    }
    resp.json::<Value>().await.map_err(|source| EdgarError::Http {
        url: url.to_string(),
        source,
    })
}

async fn lookup_cik(client: &Client, ticker: &str) -> Result<(u64, String), EdgarError> {
    let body = get_json(client, SEC_TICKERS_URL).await?;
    let entries = body.as_object().ok_or_else(|| EdgarError::Parse {
        source_name: "sec_tickers",
        detail: "expected top-level JSON object".to_string(),
    })?;

    for entry in entries.values() {
        let entry_ticker = entry.get("ticker").and_then(Value::as_str).unwrap_or("");
        if entry_ticker.eq_ignore_ascii_case(ticker) {
            let cik = entry
                .get("cik_str")
                .and_then(Value::as_u64)
                .ok_or_else(|| EdgarError::Parse {
                    source_name: "sec_tickers",
                    detail: format!("missing numeric cik_str for {ticker}"),
                })?;
            let title = entry
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or(ticker)
                .to_string();
            return Ok((cik, title));
        }
    }

    Err(EdgarError::TickerNotFound(ticker.to_string()))
}

async fn fetch_yahoo_quote(client: &Client, ticker: &str) -> Result<MarketQuote, EdgarError> {
    let url =
        format!("https://query1.finance.yahoo.com/v8/finance/chart/{ticker}?interval=1d&range=5d");
    let body = get_json(client, &url).await?;

    let meta = body
        .pointer("/chart/result/0/meta")
        .ok_or_else(|| EdgarError::MissingData {
            ticker: ticker.to_string(),
            detail: "Yahoo Finance chart metadata missing".to_string(),
        })?;

    let price = meta
        .get("regularMarketPrice")
        .and_then(Value::as_f64)
        .filter(|p| p.is_finite() && *p > 0.0)
        .ok_or_else(|| EdgarError::MissingData {
            ticker: ticker.to_string(),
            detail: "Yahoo Finance regularMarketPrice missing or non-positive".to_string(),
        })?;

    let currency = meta
        .get("currency")
        .and_then(Value::as_str)
        .unwrap_or("USD")
        .to_string();
    let company_name = meta
        .get("longName")
        .or_else(|| meta.get("shortName"))
        .and_then(Value::as_str)
        .map(str::to_string);

    Ok(MarketQuote {
        price,
        currency,
        company_name,
    })
}

fn extract_latest_10k(submissions: &Value, cik_num: u64) -> Option<FilingMeta> {
    let recent = submissions.pointer("/filings/recent")?;
    let forms = recent.get("form")?.as_array()?;
    let dates = recent.get("filingDate")?.as_array()?;
    let accessions = recent.get("accessionNumber")?.as_array()?;
    let primary_docs = recent.get("primaryDocument")?.as_array()?;

    for (idx, form) in forms.iter().enumerate() {
        if form.as_str() == Some("10-K") {
            let filing_date = dates.get(idx)?.as_str()?.to_string();
            let accession = accessions.get(idx)?.as_str()?.replace('-', "");
            let doc = primary_docs.get(idx)?.as_str()?;
            let url = format!("https://www.sec.gov/Archives/edgar/data/{cik_num}/{accession}/{doc}");
            return Some(FilingMeta { filing_date, url });
        }
    }
    None
}

/// Pure parser converting SEC `companyfacts` JSON + a market quote into [`CompanySnapshot`].
///
/// Kept pure so XBRL tag fallback, duration filtering, and restatement deduplication
/// are unit-tested without network access.
pub fn parse_company_facts(
    ticker: &str,
    sec_title: &str,
    cik_padded: &str,
    facts: &Value,
    quote: &MarketQuote,
    latest_10k: Option<&FilingMeta>,
) -> Result<CompanySnapshot, EdgarError> {
    let sales_by_end = collect_annual_series(facts, "us-gaap", REVENUE_TAGS, "USD");
    let net_income_by_end = collect_annual_series(facts, "us-gaap", NET_INCOME_TAGS, "USD");
    let ocf_by_end = collect_annual_series(facts, "us-gaap", OCF_TAGS, "USD");
    let capex_by_end = collect_annual_series(facts, "us-gaap", CAPEX_TAGS, "USD");
    let shares_by_end = collect_annual_series(facts, "us-gaap", DILUTED_SHARES_TAGS, "shares");

    let mut annual_history = Vec::new();
    for (end_date, sales_raw) in &sales_by_end {
        if *sales_raw <= 0.0 {
            continue;
        }
        let Some(&ni_raw) = net_income_by_end.get(end_date) else {
            continue;
        };
        let Ok(parsed_end) = NaiveDate::parse_from_str(end_date, "%Y-%m-%d") else {
            continue;
        };

        let sales_m = sales_raw / 1e6;
        let net_income_m = ni_raw / 1e6;
        let net_profit_margin = net_income_m / sales_m;

        let operating_cash_flow_m = ocf_by_end.get(end_date).map(|v| v / 1e6);
        let capex_m = capex_by_end.get(end_date).map(|v| v.abs() / 1e6);
        let fcf_m = match (operating_cash_flow_m, capex_m) {
            (Some(ocf), Some(capex)) => Some(ocf - capex),
            _ => None,
        };
        let fcf_conversion = match fcf_m {
            Some(fcf) if net_income_m > 0.0 => Some(fcf / net_income_m),
            _ => None,
        };
        let diluted_shares_m = shares_by_end
            .get(end_date)
            .filter(|s| **s > 0.0)
            .map(|s| s / 1e6);

        annual_history.push(AnnualFinancials {
            fiscal_year: parsed_end.format("%Y").to_string().parse().unwrap_or(0),
            period_end: end_date.clone(),
            sales_m,
            net_income_m,
            net_profit_margin,
            operating_cash_flow_m,
            capex_m,
            fcf_m,
            fcf_conversion,
            diluted_shares_m,
        });
    }

    if annual_history.is_empty() {
        return Err(EdgarError::MissingData {
            ticker: ticker.to_string(),
            detail: "no matching annual 10-K revenue and net income records in SEC companyfacts"
                .to_string(),
        });
    }

    // Keep up to the 5 most recent annual periods, sorted oldest -> newest.
    if annual_history.len() > MAX_HISTORY_YEARS {
        let start = annual_history.len() - MAX_HISTORY_YEARS;
        annual_history.drain(0..start);
    }

    let latest = annual_history.last().expect("non-empty history");
    let diluted_shares_m = latest
        .diluted_shares_m
        .or_else(|| {
            annual_history
                .iter()
                .rev()
                .find_map(|yr| yr.diluted_shares_m)
        })
        .or_else(|| {
            latest_instant_value(facts, INSTANT_SHARES_TAGS, "shares")
                .filter(|s| *s > 0.0)
                .map(|s| s / 1e6)
        })
        .ok_or_else(|| EdgarError::MissingData {
            ticker: ticker.to_string(),
            detail: "diluted share count missing from SEC companyfacts".to_string(),
        })?;

    let median_fcf_conversion = compute_median_fcf_conversion(&annual_history);
    let historical_sales_cagr = compute_sales_cagr(&annual_history);
    let market_cap_m = quote.price * diluted_shares_m;
    let current_pe = if latest.net_income_m > 0.0 {
        Some(market_cap_m / latest.net_income_m)
    } else {
        None
    };

    let cash_pairs: Vec<(&str, &str)> = CASH_TAGS.iter().map(|t| ("us-gaap", *t)).collect();
    let cash_m = latest_instant_value(facts, &cash_pairs, "USD").map(|v| v / 1e6);

    let lt_debt_pairs: Vec<(&str, &str)> = LONG_TERM_DEBT_TAGS
        .iter()
        .map(|t| ("us-gaap", *t))
        .collect();
    let st_debt_pairs: Vec<(&str, &str)> = SHORT_TERM_DEBT_TAGS
        .iter()
        .map(|t| ("us-gaap", *t))
        .collect();
    let lt_debt_m = latest_instant_value(facts, &lt_debt_pairs, "USD").map(|v| v / 1e6);
    let st_debt_m = latest_instant_value(facts, &st_debt_pairs, "USD").map(|v| v / 1e6);
    let total_debt_m = match (lt_debt_m, st_debt_m) {
        (Some(lt), Some(st)) => Some(lt + st),
        (Some(lt), None) => Some(lt),
        (None, Some(st)) => Some(st),
        (None, None) => None,
    };
    let net_cash_m = match (cash_m, total_debt_m) {
        (Some(c), Some(d)) => Some(c - d),
        _ => None,
    };

    let company_name = quote
        .company_name
        .clone()
        .unwrap_or_else(|| sec_title.to_string());

    Ok(CompanySnapshot {
        ticker: ticker.to_string(),
        company_name,
        cik: cik_padded.to_string(),
        currency: quote.currency.clone(),
        fetched_at: Utc::now().to_rfc3339(),
        current_price: quote.price,
        diluted_shares_m,
        market_cap_m,
        current_sales_m: latest.sales_m,
        latest_net_income_m: latest.net_income_m,
        latest_npm: latest.net_profit_margin,
        median_fcf_conversion,
        historical_sales_cagr,
        current_pe,
        cash_m,
        total_debt_m,
        net_cash_m,
        latest_10k: latest_10k.cloned(),
        annual_history,
    })
}

/// Collect annual 10-K duration entries across fallback tags in priority order.
/// Returns a `BTreeMap<period_end, raw_value>` sorted chronologically by `period_end`.
fn collect_annual_series(
    facts: &Value,
    taxonomy: &str,
    tags: &[&str],
    unit: &str,
) -> BTreeMap<String, f64> {
    let mut merged: BTreeMap<String, f64> = BTreeMap::new();

    for &tag in tags {
        let Some(items) = facts
            .pointer(&format!("/facts/{taxonomy}/{tag}/units/{unit}"))
            .and_then(Value::as_array)
        else {
            continue;
        };

        // Deduplicate per period_end within this tag by keeping the most recently filed value.
        let mut per_end: HashMap<String, (String, f64)> = HashMap::new();
        for item in items {
            let form = item.get("form").and_then(Value::as_str).unwrap_or("");
            if form != "10-K" && form != "10-K/A" {
                continue;
            }
            let (Some(start_str), Some(end_str), Some(val)) = (
                item.get("start").and_then(Value::as_str),
                item.get("end").and_then(Value::as_str),
                item.get("val").and_then(Value::as_f64),
            ) else {
                continue;
            };
            if !val.is_finite() {
                continue;
            }
            let (Ok(start), Ok(end)) = (
                NaiveDate::parse_from_str(start_str, "%Y-%m-%d"),
                NaiveDate::parse_from_str(end_str, "%Y-%m-%d"),
            ) else {
                continue;
            };
            let days = (end - start).num_days();
            if !(MIN_ANNUAL_DAYS..=MAX_ANNUAL_DAYS).contains(&days) {
                continue;
            }

            let filed = item
                .get("filed")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            per_end
                .entry(end_str.to_string())
                .and_modify(|existing| {
                    if filed >= existing.0 {
                        *existing = (filed.clone(), val);
                    }
                })
                .or_insert((filed, val));
        }

        // Fill only missing period_end keys so higher-priority tags win.
        for (end_str, (_filed, val)) in per_end {
            merged.entry(end_str).or_insert(val);
        }
    }

    merged
}

/// Find the most recent instant balance-sheet or share-count value across fallback tags.
fn latest_instant_value(facts: &Value, tags: &[(&str, &str)], unit: &str) -> Option<f64> {
    for &(taxonomy, tag) in tags {
        let Some(items) = facts
            .pointer(&format!("/facts/{taxonomy}/{tag}/units/{unit}"))
            .and_then(Value::as_array)
        else {
            continue;
        };

        let best = items
            .iter()
            .filter_map(|item| {
                let form = item.get("form").and_then(Value::as_str).unwrap_or("");
                if !matches!(form, "10-K" | "10-K/A" | "10-Q" | "10-Q/A") {
                    return None;
                }
                let end = item.get("end").and_then(Value::as_str)?;
                let filed = item.get("filed").and_then(Value::as_str).unwrap_or("");
                let val = item.get("val").and_then(Value::as_f64)?;
                if !val.is_finite() {
                    return None;
                }
                Some((end, filed, val))
            })
            .max_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));

        if let Some((_end, _filed, val)) = best {
            return Some(val);
        }
    }
    None
}

/// Compute the 3-year median `FCF / Net Income` ratio (falling back to `1.0` if unavailable).
fn compute_median_fcf_conversion(history: &[AnnualFinancials]) -> f64 {
    let mut ratios: Vec<f64> = history
        .iter()
        .rev()
        .take(3)
        .filter_map(|yr| yr.fcf_conversion)
        .filter(|r| r.is_finite())
        .collect();
    if ratios.is_empty() {
        return 1.0;
    }
    ratios.sort_by(|a, b| a.total_cmp(b));
    let mid = ratios.len() / 2;
    if ratios.len() % 2 == 1 {
        ratios[mid]
    } else {
        0.5 * (ratios[mid - 1] + ratios[mid])
    }
}

fn compute_sales_cagr(history: &[AnnualFinancials]) -> Option<f64> {
    if history.len() < 2 {
        return None;
    }
    let first = history.first()?.sales_m;
    let last = history.last()?.sales_m;
    if first <= 0.0 || last <= 0.0 {
        return None;
    }
    let periods = (history.len() - 1) as f64;
    Some((last / first).powf(1.0 / periods) - 1.0)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn fixture_facts() -> Value {
        json!({
            "facts": {
                "us-gaap": {
                    "RevenueFromContractWithCustomerExcludingAssessedTax": {
                        "units": {
                            "USD": [
                                // Quarterly row inside 10-K must be ignored (91 days)
                                { "form": "10-K", "start": "2024-07-01", "end": "2024-09-28", "filed": "2024-11-01", "val": 95_000_000_000.0 },
                                // Restated 2023 row: newer filed date (2024-11-01) must win over 2023-11-03
                                { "form": "10-K", "start": "2022-09-25", "end": "2023-09-30", "filed": "2023-11-03", "val": 380_000_000_000.0 },
                                { "form": "10-K", "start": "2022-09-25", "end": "2023-09-30", "filed": "2024-11-01", "val": 383_285_000_000.0 },
                                { "form": "10-K", "start": "2023-10-01", "end": "2024-09-28", "filed": "2024-11-01", "val": 391_035_000_000.0 }
                            ]
                        }
                    },
                    // Older fiscal year using fallback tag
                    "Revenues": {
                        "units": {
                            "USD": [
                                { "form": "10-K", "start": "2021-09-26", "end": "2022-09-24", "filed": "2022-10-28", "val": 394_328_000_000.0 }
                            ]
                        }
                    },
                    "NetIncomeLoss": {
                        "units": {
                            "USD": [
                                { "form": "10-K", "start": "2021-09-26", "end": "2022-09-24", "filed": "2022-10-28", "val": 99_803_000_000.0 },
                                { "form": "10-K", "start": "2022-09-25", "end": "2023-09-30", "filed": "2024-11-01", "val": 96_995_000_000.0 },
                                { "form": "10-K", "start": "2023-10-01", "end": "2024-09-28", "filed": "2024-11-01", "val": 93_736_000_000.0 }
                            ]
                        }
                    },
                    "NetCashProvidedByUsedInOperatingActivities": {
                        "units": {
                            "USD": [
                                { "form": "10-K", "start": "2021-09-26", "end": "2022-09-24", "filed": "2022-10-28", "val": 122_151_000_000.0 },
                                { "form": "10-K", "start": "2022-09-25", "end": "2023-09-30", "filed": "2024-11-01", "val": 110_543_000_000.0 },
                                { "form": "10-K", "start": "2023-10-01", "end": "2024-09-28", "filed": "2024-11-01", "val": 118_254_000_000.0 }
                            ]
                        }
                    },
                    "PaymentsToAcquirePropertyPlantAndEquipment": {
                        "units": {
                            "USD": [
                                { "form": "10-K", "start": "2021-09-26", "end": "2022-09-24", "filed": "2022-10-28", "val": 10_708_000_000.0 },
                                { "form": "10-K", "start": "2022-09-25", "end": "2023-09-30", "filed": "2024-11-01", "val": 10_959_000_000.0 },
                                { "form": "10-K", "start": "2023-10-01", "end": "2024-09-28", "filed": "2024-11-01", "val": 9_447_000_000.0 }
                            ]
                        }
                    },
                    "WeightedAverageNumberOfDilutedSharesOutstanding": {
                        "units": {
                            "shares": [
                                { "form": "10-K", "start": "2023-10-01", "end": "2024-09-28", "filed": "2024-11-01", "val": 15_408_095_000.0 }
                            ]
                        }
                    },
                    "CashAndCashEquivalentsAtCarryingValue": {
                        "units": {
                            "USD": [
                                { "form": "10-K", "end": "2024-09-28", "filed": "2024-11-01", "val": 29_943_000_000.0 }
                            ]
                        }
                    },
                    "LongTermDebtNoncurrent": {
                        "units": {
                            "USD": [
                                { "form": "10-K", "end": "2024-09-28", "filed": "2024-11-01", "val": 85_750_000_000.0 }
                            ]
                        }
                    },
                    "LongTermDebtCurrent": {
                        "units": {
                            "USD": [
                                { "form": "10-K", "end": "2024-09-28", "filed": "2024-11-01", "val": 10_912_000_000.0 }
                            ]
                        }
                    }
                }
            }
        })
    }

    #[test]
    fn parses_xbrl_facts_with_restatement_and_tag_fallback() {
        let quote = MarketQuote {
            price: 225.0,
            currency: "USD".to_string(),
            company_name: Some("Apple Inc.".to_string()),
        };
        let filing = FilingMeta {
            filing_date: "2024-11-01".to_string(),
            url: "https://www.sec.gov/Archives/edgar/data/320193/test/aapl.htm".to_string(),
        };

        let snap = parse_company_facts(
            "AAPL",
            "APPLE INC",
            "0000320193",
            &fixture_facts(),
            &quote,
            Some(&filing),
        )
        .unwrap();

        assert_eq!(snap.annual_history.len(), 3);
        // 2022 came from fallback tag `Revenues`
        assert!((snap.annual_history[0].sales_m - 394_328.0).abs() < 1e-6);
        // 2023 picked the restated 2024 filing (383,285M over 380,000M)
        assert!((snap.annual_history[1].sales_m - 383_285.0).abs() < 1e-6);
        // 2024 ignored the 91-day quarterly entry and kept 391,035M
        assert!((snap.current_sales_m - 391_035.0).abs() < 1e-6);
        assert!((snap.diluted_shares_m - 15_408.095).abs() < 1e-6);

        // Cash and total debt summed correctly (in $M)
        assert!((snap.cash_m.unwrap() - 29_943.0).abs() < 1e-6);
        assert!((snap.total_debt_m.unwrap() - 96_662.0).abs() < 1e-6);
        assert!((snap.net_cash_m.unwrap() - (29_943.0 - 96_662.0)).abs() < 1e-6);

        // 3-year median FCF conversion:
        // 2022: 111443/99803 = 1.1166, 2023: 99584/96995 = 1.0267, 2024: 108807/93736 = 1.1608
        // Median = 1.116629...
        assert!((snap.median_fcf_conversion - (111_443.0 / 99_803.0)).abs() < 1e-6);
        assert!(snap.current_pe.unwrap() > 30.0);
        assert_eq!(
            snap.latest_10k.as_ref().map(|f| f.filing_date.as_str()),
            Some("2024-11-01")
        );
    }

    #[test]
    fn rejects_facts_without_annual_revenue() {
        let quote = MarketQuote {
            price: 100.0,
            currency: "USD".to_string(),
            company_name: None,
        };
        let empty = json!({ "facts": { "us-gaap": {} } });
        let err = parse_company_facts("EMPTY", "Empty Co", "0000000001", &empty, &quote, None)
            .unwrap_err();
        assert!(matches!(err, EdgarError::MissingData { .. }));
    }
}
