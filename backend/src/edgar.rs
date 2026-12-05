//! SEC EDGAR fundamentals and Yahoo Finance market quote fetcher.
//! All monetary values and share counts are normalized to millions (`$M`, `M shares`).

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
const CASH_TAGS: &[(&str, &str)] = &[
    ("us-gaap", "CashAndCashEquivalentsAtCarryingValue"),
    ("us-gaap", "CashCashEquivalentsAndShortTermInvestments"),
    ("us-gaap", "CashCashEquivalentsRestrictedCashAndRestrictedCashEquivalents"),
];
const LT_DEBT_TAGS: &[(&str, &str)] = &[
    ("us-gaap", "LongTermDebtAndCapitalLeaseObligations"),
    ("us-gaap", "LongTermDebtNoncurrent"),
    ("us-gaap", "LongTermDebt"),
];
const ST_DEBT_TAGS: &[(&str, &str)] = &[
    ("us-gaap", "ShortTermBorrowings"),
    ("us-gaap", "DebtCurrent"),
    ("us-gaap", "LongTermDebtCurrent"),
    ("us-gaap", "CommercialPaper"),
];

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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FilingMeta {
    pub filing_date: String,
    pub url: String,
}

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
    pub fn baseline(&self) -> CompanyBaseline {
        CompanyBaseline {
            current_sales: self.current_sales_m,
            diluted_shares: self.diluted_shares_m,
            current_price: self.current_price,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MarketQuote {
    pub price: f64,
    pub currency: String,
    pub company_name: Option<String>,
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
    #[error("failed to parse {source_name}: {detail}")]
    Parse {
        source_name: &'static str,
        detail: String,
    },
}

pub async fn fetch_snapshot(ticker: &str, user_agent: &str) -> Result<CompanySnapshot, EdgarError> {
    let ticker = ticker.trim().to_uppercase();
    if ticker.is_empty()
        || ticker.len() > 10
        || !ticker.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
    {
        return Err(EdgarError::InvalidTicker(ticker));
    }
    if user_agent.trim().is_empty() {
        return Err(EdgarError::MissingUserAgent);
    }

    let sec = build_client(user_agent.trim())?;
    let yahoo = build_client("Mozilla/5.0 (X11; Linux x86_64) fairvalue/0.1")?;

    let (cik_num, sec_title) = lookup_cik(&sec, &ticker).await?;
    let cik_padded = format!("{cik_num:010}");

    let facts_url = format!("https://data.sec.gov/api/xbrl/companyfacts/CIK{cik_padded}.json");
    let sub_url = format!("https://data.sec.gov/submissions/CIK{cik_padded}.json");

    let (facts, sub_res, quote) = tokio::join!(
        get_json(&sec, &facts_url),
        get_json(&sec, &sub_url),
        fetch_yahoo_quote(&yahoo, &ticker),
    );

    let latest_10k = sub_res.ok().and_then(|s| extract_latest_10k(&s, cik_num));
    parse_company_facts(&ticker, &sec_title, &cik_padded, &facts?, &quote?, latest_10k.as_ref())
}

fn build_client(ua: &str) -> Result<Client, EdgarError> {
    Client::builder().user_agent(ua).build().map_err(|source| EdgarError::Http {
        url: SEC_TICKERS_URL.into(),
        source,
    })
}

async fn get_json(client: &Client, url: &str) -> Result<Value, EdgarError> {
    let resp = client.get(url).send().await.map_err(|source| EdgarError::Http {
        url: url.into(),
        source,
    })?;
    if !resp.status().is_success() {
        return Err(EdgarError::HttpStatus {
            url: url.into(),
            status: resp.status().as_u16(),
        });
    }
    resp.json().await.map_err(|source| EdgarError::Http {
        url: url.into(),
        source,
    })
}

async fn lookup_cik(client: &Client, ticker: &str) -> Result<(u64, String), EdgarError> {
    let body = get_json(client, SEC_TICKERS_URL).await?;
    let entries = body.as_object().ok_or_else(|| EdgarError::Parse {
        source_name: "sec_tickers",
        detail: "expected JSON object".into(),
    })?;

    for entry in entries.values() {
        if entry.get("ticker").and_then(Value::as_str).is_some_and(|t| t.eq_ignore_ascii_case(ticker)) {
            let cik = entry.get("cik_str").and_then(Value::as_u64).ok_or_else(|| EdgarError::Parse {
                source_name: "sec_tickers",
                detail: format!("missing cik_str for {ticker}"),
            })?;
            let title = entry.get("title").and_then(Value::as_str).unwrap_or(ticker).to_string();
            return Ok((cik, title));
        }
    }
    Err(EdgarError::TickerNotFound(ticker.into()))
}

async fn fetch_yahoo_quote(client: &Client, ticker: &str) -> Result<MarketQuote, EdgarError> {
    let url = format!("https://query1.finance.yahoo.com/v8/finance/chart/{ticker}?interval=1d&range=5d");
    let body = get_json(client, &url).await?;
    let meta = body.pointer("/chart/result/0/meta").ok_or_else(|| EdgarError::MissingData {
        ticker: ticker.into(),
        detail: "Yahoo Finance chart metadata missing".into(),
    })?;

    let price = meta
        .get("regularMarketPrice")
        .and_then(Value::as_f64)
        .filter(|p| p.is_finite() && *p > 0.0)
        .ok_or_else(|| EdgarError::MissingData {
            ticker: ticker.into(),
            detail: "Yahoo regularMarketPrice missing or non-positive".into(),
        })?;

    Ok(MarketQuote {
        price,
        currency: meta.get("currency").and_then(Value::as_str).unwrap_or("USD").into(),
        company_name: meta
            .get("longName")
            .or_else(|| meta.get("shortName"))
            .and_then(Value::as_str)
            .map(str::to_string),
    })
}

fn extract_latest_10k(submissions: &Value, cik_num: u64) -> Option<FilingMeta> {
    let recent = submissions.pointer("/filings/recent")?;
    let forms = recent.get("form")?.as_array()?;
    let idx = forms.iter().position(|f| f.as_str() == Some("10-K"))?;
    let filing_date = recent.get("filingDate")?.get(idx)?.as_str()?.to_string();
    let accession = recent.get("accessionNumber")?.get(idx)?.as_str()?.replace('-', "");
    let doc = recent.get("primaryDocument")?.get(idx)?.as_str()?;
    Some(FilingMeta {
        filing_date,
        url: format!("https://www.sec.gov/Archives/edgar/data/{cik_num}/{accession}/{doc}"),
    })
}

/// Pure XBRL parser kept free of network I/O for deterministic fixture testing.
pub fn parse_company_facts(
    ticker: &str,
    sec_title: &str,
    cik_padded: &str,
    facts: &Value,
    quote: &MarketQuote,
    latest_10k: Option<&FilingMeta>,
) -> Result<CompanySnapshot, EdgarError> {
    let sales_map = collect_annual_series(facts, REVENUE_TAGS, "USD");
    let ni_map = collect_annual_series(facts, NET_INCOME_TAGS, "USD");
    let ocf_map = collect_annual_series(facts, OCF_TAGS, "USD");
    let capex_map = collect_annual_series(facts, CAPEX_TAGS, "USD");
    let shares_map = collect_annual_series(facts, DILUTED_SHARES_TAGS, "shares");

    let mut history: Vec<AnnualFinancials> = sales_map
        .iter()
        .filter_map(|(end_date, &sales_raw)| {
            if sales_raw <= 0.0 {
                return None;
            }
            let ni_raw = *ni_map.get(end_date)?;
            let fiscal_year = end_date.get(..4)?.parse::<i32>().ok()?;
            let sales_m = sales_raw / 1e6;
            let net_income_m = ni_raw / 1e6;
            let ocf_m = ocf_map.get(end_date).map(|v| v / 1e6);
            let capex_m = capex_map.get(end_date).map(|v| v.abs() / 1e6);
            let fcf_m = ocf_m.zip(capex_m).map(|(o, c)| o - c);
            let fcf_conversion = fcf_m.filter(|_| net_income_m > 0.0).map(|f| f / net_income_m);

            Some(AnnualFinancials {
                fiscal_year,
                period_end: end_date.clone(),
                sales_m,
                net_income_m,
                net_profit_margin: net_income_m / sales_m,
                operating_cash_flow_m: ocf_m,
                capex_m,
                fcf_m,
                fcf_conversion,
                diluted_shares_m: shares_map.get(end_date).filter(|s| **s > 0.0).map(|s| s / 1e6),
            })
        })
        .collect();

    if history.is_empty() {
        return Err(EdgarError::MissingData {
            ticker: ticker.into(),
            detail: "no matching annual 10-K revenue and net income records".into(),
        });
    }
    if history.len() > MAX_HISTORY_YEARS {
        history.drain(0..history.len() - MAX_HISTORY_YEARS);
    }

    let latest = history.last().expect("non-empty");
    let diluted_shares_m = history
        .iter()
        .rev()
        .find_map(|y| y.diluted_shares_m)
        .or_else(|| latest_instant(facts, INSTANT_SHARES_TAGS, "shares").filter(|s| *s > 0.0).map(|s| s / 1e6))
        .ok_or_else(|| EdgarError::MissingData {
            ticker: ticker.into(),
            detail: "diluted share count missing".into(),
        })?;

    let market_cap_m = quote.price * diluted_shares_m;
    let cash_m = latest_instant(facts, CASH_TAGS, "USD").map(|v| v / 1e6);
    let lt_debt = latest_instant(facts, LT_DEBT_TAGS, "USD").map(|v| v / 1e6);
    let st_debt = latest_instant(facts, ST_DEBT_TAGS, "USD").map(|v| v / 1e6);
    let total_debt_m = match (lt_debt, st_debt) {
        (Some(l), Some(s)) => Some(l + s),
        (l, s) => l.or(s),
    };

    Ok(CompanySnapshot {
        ticker: ticker.into(),
        company_name: quote.company_name.clone().unwrap_or_else(|| sec_title.into()),
        cik: cik_padded.into(),
        currency: quote.currency.clone(),
        fetched_at: Utc::now().to_rfc3339(),
        current_price: quote.price,
        diluted_shares_m,
        market_cap_m,
        current_sales_m: latest.sales_m,
        latest_net_income_m: latest.net_income_m,
        latest_npm: latest.net_profit_margin,
        median_fcf_conversion: median_fcf_conversion(&history),
        historical_sales_cagr: sales_cagr(&history),
        current_pe: (latest.net_income_m > 0.0).then(|| market_cap_m / latest.net_income_m),
        cash_m,
        total_debt_m,
        net_cash_m: cash_m.zip(total_debt_m).map(|(c, d)| c - d),
        latest_10k: latest_10k.cloned(),
        annual_history: history,
    })
}

fn collect_annual_series(facts: &Value, tags: &[&str], unit: &str) -> BTreeMap<String, f64> {
    let mut merged = BTreeMap::new();
    for &tag in tags {
        let Some(items) = facts.pointer(&format!("/facts/us-gaap/{tag}/units/{unit}")).and_then(Value::as_array) else {
            continue;
        };
        let mut per_end: HashMap<String, (String, f64)> = HashMap::new();
        for item in items {
            let form = item.get("form").and_then(Value::as_str).unwrap_or("");
            if form != "10-K" && form != "10-K/A" {
                continue;
            }
            let (Some(start_s), Some(end_s), Some(val)) = (
                item.get("start").and_then(Value::as_str),
                item.get("end").and_then(Value::as_str),
                item.get("val").and_then(Value::as_f64),
            ) else {
                continue;
            };
            let (Ok(start), Ok(end)) = (
                NaiveDate::parse_from_str(start_s, "%Y-%m-%d"),
                NaiveDate::parse_from_str(end_s, "%Y-%m-%d"),
            ) else {
                continue;
            };
            if !val.is_finite() || !(MIN_ANNUAL_DAYS..=MAX_ANNUAL_DAYS).contains(&(end - start).num_days()) {
                continue;
            }
            let filed = item.get("filed").and_then(Value::as_str).unwrap_or("").to_string();
            per_end
                .entry(end_s.to_string())
                .and_modify(|e| {
                    if filed >= e.0 {
                        *e = (filed.clone(), val);
                    }
                })
                .or_insert((filed, val));
        }
        for (end, (_, val)) in per_end {
            merged.entry(end).or_insert(val);
        }
    }
    merged
}

fn latest_instant(facts: &Value, tags: &[(&str, &str)], unit: &str) -> Option<f64> {
    for &(tax, tag) in tags {
        let Some(items) = facts.pointer(&format!("/facts/{tax}/{tag}/units/{unit}")).and_then(Value::as_array) else {
            continue;
        };
        if let Some((_, _, val)) = items
            .iter()
            .filter_map(|item| {
                let form = item.get("form").and_then(Value::as_str)?;
                if !matches!(form, "10-K" | "10-K/A" | "10-Q" | "10-Q/A") {
                    return None;
                }
                let val = item.get("val").and_then(Value::as_f64).filter(|v| v.is_finite())?;
                Some((item.get("end")?.as_str()?, item.get("filed").and_then(Value::as_str).unwrap_or(""), val))
            })
            .max_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)))
        {
            return Some(val);
        }
    }
    None
}

fn median_fcf_conversion(history: &[AnnualFinancials]) -> f64 {
    let mut vals: Vec<f64> = history
        .iter()
        .rev()
        .take(3)
        .filter_map(|y| y.fcf_conversion.filter(|v| v.is_finite()))
        .collect();
    if vals.is_empty() {
        return 1.0;
    }
    vals.sort_by(f64::total_cmp);
    let mid = vals.len() / 2;
    if vals.len() % 2 == 1 { vals[mid] } else { 0.5 * (vals[mid - 1] + vals[mid]) }
}

fn sales_cagr(history: &[AnnualFinancials]) -> Option<f64> {
    if history.len() < 2 {
        return None;
    }
    let (first, last) = (history.first()?.sales_m, history.last()?.sales_m);
    (first > 0.0 && last > 0.0).then(|| (last / first).powf(1.0 / (history.len() - 1) as f64) - 1.0)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn parses_xbrl_with_restatement_and_fallback() {
        let facts = json!({
            "facts": {
                "us-gaap": {
                    "RevenueFromContractWithCustomerExcludingAssessedTax": { "units": { "USD": [
                        { "form": "10-K", "start": "2024-07-01", "end": "2024-09-28", "filed": "2024-11-01", "val": 95e9 },
                        { "form": "10-K", "start": "2022-09-25", "end": "2023-09-30", "filed": "2023-11-03", "val": 380e9 },
                        { "form": "10-K", "start": "2022-09-25", "end": "2023-09-30", "filed": "2024-11-01", "val": 383_285e6 },
                        { "form": "10-K", "start": "2023-10-01", "end": "2024-09-28", "filed": "2024-11-01", "val": 391_035e6 }
                    ]}},
                    "Revenues": { "units": { "USD": [
                        { "form": "10-K", "start": "2021-09-26", "end": "2022-09-24", "filed": "2022-10-28", "val": 394_328e6 }
                    ]}},
                    "NetIncomeLoss": { "units": { "USD": [
                        { "form": "10-K", "start": "2021-09-26", "end": "2022-09-24", "filed": "2022-10-28", "val": 99_803e6 },
                        { "form": "10-K", "start": "2022-09-25", "end": "2023-09-30", "filed": "2024-11-01", "val": 96_995e6 },
                        { "form": "10-K", "start": "2023-10-01", "end": "2024-09-28", "filed": "2024-11-01", "val": 93_736e6 }
                    ]}},
                    "NetCashProvidedByUsedInOperatingActivities": { "units": { "USD": [
                        { "form": "10-K", "start": "2021-09-26", "end": "2022-09-24", "filed": "2022-10-28", "val": 122_151e6 },
                        { "form": "10-K", "start": "2022-09-25", "end": "2023-09-30", "filed": "2024-11-01", "val": 110_543e6 },
                        { "form": "10-K", "start": "2023-10-01", "end": "2024-09-28", "filed": "2024-11-01", "val": 118_254e6 }
                    ]}},
                    "PaymentsToAcquirePropertyPlantAndEquipment": { "units": { "USD": [
                        { "form": "10-K", "start": "2021-09-26", "end": "2022-09-24", "filed": "2022-10-28", "val": 10_708e6 },
                        { "form": "10-K", "start": "2022-09-25", "end": "2023-09-30", "filed": "2024-11-01", "val": 10_959e6 },
                        { "form": "10-K", "start": "2023-10-01", "end": "2024-09-28", "filed": "2024-11-01", "val": 9_447e6 }
                    ]}},
                    "WeightedAverageNumberOfDilutedSharesOutstanding": { "units": { "shares": [
                        { "form": "10-K", "start": "2023-10-01", "end": "2024-09-28", "filed": "2024-11-01", "val": 15_408_095_000.0 }
                    ]}},
                    "CashAndCashEquivalentsAtCarryingValue": { "units": { "USD": [
                        { "form": "10-K", "end": "2024-09-28", "filed": "2024-11-01", "val": 29_943e6 }
                    ]}},
                    "LongTermDebtNoncurrent": { "units": { "USD": [
                        { "form": "10-K", "end": "2024-09-28", "filed": "2024-11-01", "val": 85_750e6 }
                    ]}},
                    "LongTermDebtCurrent": { "units": { "USD": [
                        { "form": "10-K", "end": "2024-09-28", "filed": "2024-11-01", "val": 10_912e6 }
                    ]}}
                }
            }
        });
        let quote = MarketQuote { price: 225.0, currency: "USD".into(), company_name: Some("Apple Inc.".into()) };
        let snap = parse_company_facts("AAPL", "APPLE INC", "0000320193", &facts, &quote, None).unwrap();

        assert_eq!(snap.annual_history.len(), 3);
        assert!((snap.annual_history[0].sales_m - 394_328.0).abs() < 1e-6);
        assert!((snap.annual_history[1].sales_m - 383_285.0).abs() < 1e-6);
        assert!((snap.current_sales_m - 391_035.0).abs() < 1e-6);
        assert!((snap.net_cash_m.unwrap() - (29_943.0 - 96_662.0)).abs() < 1e-6);
        assert!((snap.median_fcf_conversion - (111_443.0 / 99_803.0)).abs() < 1e-6);
    }
}
