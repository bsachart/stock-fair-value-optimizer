//! SEC EDGAR quarterly/annual fundamentals and Yahoo Finance market quote fetcher.
//! All monetary values and share counts are normalized to millions (`$M`, `M shares`).

use std::collections::{BTreeMap, HashSet};
use std::time::Duration;

use chrono::{NaiveDate, Utc};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;
use ts_rs::TS;

use crate::dcf::CompanyBaseline;

const SEC_TICKERS_URL: &str = "https://www.sec.gov/files/company_tickers.json";
const MAX_HISTORY_YEARS: usize = 5;
const MAX_HISTORY_QUARTERS: usize = 20;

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
const SBC_TAGS: &[&str] = &[
    "ShareBasedCompensation",
    "AllocatedShareBasedCompensationExpense",
];
const DILUTED_SHARES_TAGS: &[&str] = &[
    "WeightedAverageNumberOfDilutedSharesOutstanding",
    "WeightedAverageNumberOfSharesOutstandingBasic",
];
const INSTANT_SHARES_TAGS: &[(&str, &str)] = &[
    ("dei", "EntityCommonStockSharesOutstanding"),
    ("us-gaap", "CommonStockSharesOutstanding"),
];
const COMBINED_CASH_TAGS: &[(&str, &str)] = &[
    ("us-gaap", "CashCashEquivalentsAndShortTermInvestments"),
];
const CASH_ONLY_TAGS: &[(&str, &str)] = &[
    ("us-gaap", "CashAndCashEquivalentsAtCarryingValue"),
    ("us-gaap", "CashCashEquivalentsRestrictedCashAndRestrictedCashEquivalents"),
];
const SHORT_TERM_INVESTMENT_TAGS: &[(&str, &str)] = &[
    ("us-gaap", "MarketableSecuritiesCurrent"),
    ("us-gaap", "ShortTermInvestments"),
    ("us-gaap", "AvailableForSaleSecuritiesDebtSecuritiesCurrent"),
    ("us-gaap", "OtherShortTermInvestments"),
];
const ALL_CASH_ANCHOR_TAGS: &[(&str, &str)] = &[
    ("us-gaap", "CashCashEquivalentsAndShortTermInvestments"),
    ("us-gaap", "CashAndCashEquivalentsAtCarryingValue"),
    ("us-gaap", "CashCashEquivalentsRestrictedCashAndRestrictedCashEquivalents"),
];
const LT_DEBT_TAGS: &[(&str, &str)] = &[
    ("us-gaap", "LongTermDebtAndCapitalLeaseObligations"),
    ("us-gaap", "LongTermDebtNoncurrent"),
    ("us-gaap", "LongTermDebt"),
];
const DEBT_CURRENT_TAGS: &[(&str, &str)] = &[
    ("us-gaap", "DebtCurrent"),
    ("us-gaap", "ShortTermBorrowings"),
];
const LT_DEBT_CURRENT_TAGS: &[(&str, &str)] = &[("us-gaap", "LongTermDebtCurrent")];
const COMMERCIAL_PAPER_TAGS: &[(&str, &str)] = &[("us-gaap", "CommercialPaper")];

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
    pub sbc_m: Option<f64>,
    pub fcf_m: Option<f64>,
    /// SBC-adjusted Free Cash Flow (`OCF - CapEx - SBC`).
    pub adj_fcf_m: Option<f64>,
    pub fcf_margin: Option<f64>,
    pub adj_fcf_margin: Option<f64>,
    pub diluted_shares_m: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct QuarterlyFinancials {
    pub label: String,
    pub fiscal_year: i32,
    pub quarter: u8,
    pub period_start: String,
    pub period_end: String,
    pub sales_m: f64,
    pub net_income_m: f64,
    pub net_profit_margin: f64,
    pub operating_cash_flow_m: Option<f64>,
    pub capex_m: Option<f64>,
    pub sbc_m: Option<f64>,
    pub fcf_m: Option<f64>,
    /// SBC-adjusted Free Cash Flow (`OCF - CapEx - SBC`).
    pub adj_fcf_m: Option<f64>,
    pub fcf_margin: Option<f64>,
    pub adj_fcf_margin: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FilingMeta {
    pub form: String,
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
    /// `"TTM"` when derived from the latest 4 contiguous quarters, else `"FY"`.
    pub baseline_period: String,
    /// Calendar year of the latest reported period (forecast year 1 is `base_year + 1`).
    pub base_year: i32,
    pub current_price: f64,
    pub diluted_shares_m: f64,
    pub market_cap_m: f64,
    pub current_sales_m: f64,
    pub latest_net_income_m: f64,
    pub latest_npm: f64,
    pub latest_sbc_m: Option<f64>,
    pub latest_fcf_m: Option<f64>,
    pub latest_adj_fcf_m: Option<f64>,
    pub latest_fcf_margin: Option<f64>,
    pub latest_adj_fcf_margin: Option<f64>,
    /// Trailing SBC-adjusted FCF divided by current market cap.
    pub trailing_adj_fcf_yield: Option<f64>,
    pub median_fcf_margin: f64,
    pub historical_sales_cagr: Option<f64>,
    pub current_pe: Option<f64>,
    pub cash_m: Option<f64>,
    pub total_debt_m: Option<f64>,
    pub net_cash_m: Option<f64>,
    pub enterprise_value_m: Option<f64>,
    pub balance_sheet_date: Option<String>,
    pub latest_filing: Option<FilingMeta>,
    pub latest_10k: Option<FilingMeta>,
    pub annual_history: Vec<AnnualFinancials>,
    pub quarterly_history: Vec<QuarterlyFinancials>,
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
    #[error("SEC_USER_AGENT must be set to a contact string (e.g. `FairValueApp you@example.com`)")]
    MissingUserAgent,
    #[error("invalid ticker `{0}`: expected 1-10 ASCII chars containing a letter or digit")]
    InvalidTicker(String),
    #[error("ticker `{0}` not found in SEC EDGAR registry")]
    TickerNotFound(String),
    #[error("unsupported quote currency `{currency}` for `{ticker}`: only USD equities are supported")]
    UnsupportedCurrency { ticker: String, currency: String },
    #[error("HTTP client init failed: {0}")]
    ClientInit(#[source] reqwest::Error),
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

/// Normalize user ticker input to canonical SEC/Yahoo form (`BRK.B` -> `BRK-B`).
pub fn normalize_ticker(raw: &str) -> Result<String, EdgarError> {
    let ticker = raw.trim().to_uppercase().replace('.', "-");
    let valid = !ticker.is_empty()
        && ticker.len() <= 10
        && ticker.chars().any(|c| c.is_ascii_alphanumeric())
        && ticker.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if valid {
        Ok(ticker)
    } else {
        Err(EdgarError::InvalidTicker(ticker))
    }
}

pub async fn fetch_snapshot(ticker: &str, user_agent: &str) -> Result<CompanySnapshot, EdgarError> {
    let ticker = normalize_ticker(ticker)?;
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

    let (latest_filing, latest_10k) = match sub_res.ok() {
        Some(sub) => (
            extract_latest_filing(&sub, cik_num, &["10-Q", "10-K"]),
            extract_latest_filing(&sub, cik_num, &["10-K"]),
        ),
        None => (None, None),
    };
    parse_company_facts(
        &ticker,
        &sec_title,
        &cik_padded,
        &facts?,
        &quote?,
        latest_filing.as_ref(),
        latest_10k.as_ref(),
        Utc::now().to_rfc3339(),
    )
}

fn build_client(ua: &str) -> Result<Client, EdgarError> {
    Client::builder()
        .user_agent(ua)
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(EdgarError::ClientInit)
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
        if entry
            .get("ticker")
            .and_then(Value::as_str)
            .is_some_and(|t| t.eq_ignore_ascii_case(ticker))
        {
            let cik = entry
                .get("cik_str")
                .and_then(Value::as_u64)
                .ok_or_else(|| EdgarError::Parse {
                    source_name: "sec_tickers",
                    detail: format!("missing cik_str for {ticker}"),
                })?;
            let title = entry
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or(ticker)
                .to_string();
            return Ok((cik, title));
        }
    }
    Err(EdgarError::TickerNotFound(ticker.into()))
}

async fn fetch_yahoo_quote(client: &Client, ticker: &str) -> Result<MarketQuote, EdgarError> {
    let url =
        format!("https://query1.finance.yahoo.com/v8/finance/chart/{ticker}?interval=1d&range=5d");
    let body = get_json(client, &url).await?;
    let meta = body
        .pointer("/chart/result/0/meta")
        .ok_or_else(|| EdgarError::MissingData {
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
        currency: meta
            .get("currency")
            .and_then(Value::as_str)
            .unwrap_or("USD")
            .into(),
        company_name: meta
            .get("longName")
            .or_else(|| meta.get("shortName"))
            .and_then(Value::as_str)
            .map(str::to_string),
    })
}

fn extract_latest_filing(
    submissions: &Value,
    cik_num: u64,
    allowed_forms: &[&str],
) -> Option<FilingMeta> {
    let recent = submissions.pointer("/filings/recent")?;
    let forms = recent.get("form")?.as_array()?;
    let idx = forms
        .iter()
        .position(|f| f.as_str().is_some_and(|s| allowed_forms.contains(&s)))?;
    let form = forms.get(idx)?.as_str()?.to_string();
    let filing_date = recent.get("filingDate")?.get(idx)?.as_str()?.to_string();
    let accession = recent.get("accessionNumber")?.get(idx)?.as_str()?.replace('-', "");
    let doc = recent.get("primaryDocument")?.get(idx)?.as_str()?;
    Some(FilingMeta {
        form,
        filing_date,
        url: format!("https://www.sec.gov/Archives/edgar/data/{cik_num}/{accession}/{doc}"),
    })
}

/// Pure XBRL parser extracting annual 10-K history, standalone quarterly history
/// (Q1-Q4 via direct 3M facts and same-tag YTD differencing), TTM baseline, and EV.
#[allow(clippy::too_many_arguments)]
pub fn parse_company_facts(
    ticker: &str,
    sec_title: &str,
    cik_padded: &str,
    facts: &Value,
    quote: &MarketQuote,
    latest_filing: Option<&FilingMeta>,
    latest_10k: Option<&FilingMeta>,
    fetched_at: String,
) -> Result<CompanySnapshot, EdgarError> {
    if !quote.currency.eq_ignore_ascii_case("USD") {
        return Err(EdgarError::UnsupportedCurrency {
            ticker: ticker.into(),
            currency: quote.currency.clone(),
        });
    }

    let rev_facts = collect_duration_facts(facts, REVENUE_TAGS, "USD", false);
    let ni_facts = collect_duration_facts(facts, NET_INCOME_TAGS, "USD", false);
    let ocf_facts = collect_duration_facts(facts, OCF_TAGS, "USD", false);
    // Normalize CapEx outflows to positive magnitudes before YTD differencing.
    let capex_facts = collect_duration_facts(facts, CAPEX_TAGS, "USD", true);
    let sbc_facts = collect_duration_facts(facts, SBC_TAGS, "USD", false);
    let shares_facts = collect_duration_facts(facts, DILUTED_SHARES_TAGS, "shares", false);

    let annual_history = build_annual_history(
        &rev_facts,
        &ni_facts,
        &ocf_facts,
        &capex_facts,
        &sbc_facts,
        &shares_facts,
    );
    let quarterly_history =
        build_quarterly_history(&rev_facts, &ni_facts, &ocf_facts, &capex_facts, &sbc_facts);

    let (baseline_period, base_year, current_sales_m, latest_net_income_m, latest_sbc_m, latest_fcf_m, latest_adj_fcf_m) =
        match (compute_ttm(&quarterly_history), annual_history.last()) {
            (Some(ttm), _) => ttm,
            (None, Some(fy)) => (
                "FY".to_string(),
                fy.fiscal_year,
                fy.sales_m,
                fy.net_income_m,
                fy.sbc_m,
                fy.fcf_m,
                fy.adj_fcf_m,
            ),
            (None, None) => {
                return Err(EdgarError::MissingData {
                    ticker: ticker.into(),
                    detail: "no usable annual 10-K or contiguous 4-quarter TTM records".into(),
                });
            }
        };

    // Prefer latest weighted-average diluted shares (quarterly or annual) over cover-page basic shares
    // so multi-class issuers (GOOGL, META, BRK-B) do not collapse to one share class.
    let diluted_shares_m = latest_diluted_shares(&shares_facts)
        .or_else(|| {
            latest_instant(facts, INSTANT_SHARES_TAGS, "shares")
                .filter(|i| i.val > 0.0)
                .map(|i| i.val / 1e6)
        })
        .ok_or_else(|| EdgarError::MissingData {
            ticker: ticker.into(),
            detail: "diluted share count missing".into(),
        })?;

    let latest_npm = latest_net_income_m / current_sales_m;
    let latest_fcf_margin = latest_fcf_m.map(|f| f / current_sales_m);
    let latest_adj_fcf_margin = latest_adj_fcf_m.map(|f| f / current_sales_m);
    let median_fcf_margin = compute_median_fcf_margin(
        &annual_history,
        latest_adj_fcf_margin.or(latest_fcf_margin),
        latest_npm,
    );

    let market_cap_m = quote.price * diluted_shares_m;
    let trailing_adj_fcf_yield = latest_adj_fcf_m
        .or(latest_fcf_m)
        .filter(|_| market_cap_m > 0.0)
        .map(|f| f / market_cap_m);
    let bs = extract_balance_sheet(facts, market_cap_m);
    let (cash_m, total_debt_m, net_cash_m, enterprise_value_m, balance_sheet_date) = (
        bs.cash_m,
        bs.total_debt_m,
        bs.net_cash_m,
        bs.enterprise_value_m,
        bs.date,
    );

    Ok(CompanySnapshot {
        ticker: ticker.into(),
        company_name: quote.company_name.clone().unwrap_or_else(|| sec_title.into()),
        cik: cik_padded.into(),
        currency: quote.currency.clone(),
        fetched_at,
        baseline_period,
        base_year,
        current_price: quote.price,
        diluted_shares_m,
        market_cap_m,
        current_sales_m,
        latest_net_income_m,
        latest_npm,
        latest_sbc_m,
        latest_fcf_m,
        latest_adj_fcf_m,
        latest_fcf_margin,
        latest_adj_fcf_margin,
        trailing_adj_fcf_yield,
        median_fcf_margin,
        historical_sales_cagr: sales_cagr(&annual_history),
        current_pe: (latest_net_income_m > 0.0).then(|| market_cap_m / latest_net_income_m),
        cash_m,
        total_debt_m,
        net_cash_m,
        enterprise_value_m,
        balance_sheet_date,
        latest_filing: latest_filing.cloned(),
        latest_10k: latest_10k.cloned(),
        annual_history,
        quarterly_history,
    })
}

#[derive(Debug, Clone)]
struct DurationFact {
    start: NaiveDate,
    end: NaiveDate,
    days: i64,
    is_annual_form: bool,
    fp: Option<String>,
    tag: &'static str,
    filed: String,
    is_amended: bool,
    priority: usize,
    val: f64,
}

impl DurationFact {
    fn rank(&self) -> (&str, bool, usize) {
        (&self.filed, self.is_amended, self.priority)
    }
}

fn collect_duration_facts(
    facts: &Value,
    tags: &[&'static str],
    unit: &str,
    abs_val: bool,
) -> Vec<DurationFact> {
    let mut best: BTreeMap<(NaiveDate, NaiveDate), DurationFact> = BTreeMap::new();
    for (tag_idx, &tag) in tags.iter().enumerate() {
        let Some(items) = facts
            .pointer(&format!("/facts/us-gaap/{tag}/units/{unit}"))
            .and_then(Value::as_array)
        else {
            continue;
        };
        let priority = tags.len() - tag_idx;
        for item in items {
            let form = item.get("form").and_then(Value::as_str).unwrap_or("");
            let is_annual_form = form == "10-K" || form == "10-K/A";
            if !is_annual_form && form != "10-Q" && form != "10-Q/A" {
                continue;
            }
            let (Some(start_s), Some(end_s), Some(raw_val)) = (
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
            if !raw_val.is_finite() || end <= start {
                continue;
            }
            let val = if abs_val { raw_val.abs() } else { raw_val };
            let cand = DurationFact {
                start,
                end,
                days: (end - start).num_days(),
                is_annual_form,
                fp: item.get("fp").and_then(Value::as_str).map(str::to_string),
                tag,
                filed: item.get("filed").and_then(Value::as_str).unwrap_or("").to_string(),
                is_amended: form.ends_with("/A"),
                priority,
                val,
            };

            best.entry((start, end))
                .and_modify(|cur| {
                    if cand.rank() > cur.rank() {
                        *cur = cand.clone();
                    }
                })
                .or_insert(cand);
        }
    }
    best.into_values().collect()
}

fn latest_diluted_shares(shares_facts: &[DurationFact]) -> Option<f64> {
    shares_facts
        .iter()
        .filter(|f| f.val > 0.0 && ((70..=110).contains(&f.days) || (300..=400).contains(&f.days)))
        .max_by(|a, b| (a.end, a.priority, &a.filed).cmp(&(b.end, b.priority, &b.filed)))
        .map(|f| f.val / 1e6)
}

fn annual_map(facts: &[DurationFact]) -> BTreeMap<String, &DurationFact> {
    let mut best: BTreeMap<String, &DurationFact> = BTreeMap::new();
    for f in facts.iter().filter(|f| f.is_annual_form && (300..=400).contains(&f.days)) {
        let key = f.end.format("%Y-%m-%d").to_string();
        best.entry(key)
            .and_modify(|cur| {
                if f.rank() > cur.rank() {
                    *cur = f;
                }
            })
            .or_insert(f);
    }
    best
}

fn fiscal_year_for_period(start: NaiveDate, end: NaiveDate) -> i32 {
    // Midpoint + 6 months avoids duplicate FY years on 52/53-week Dec/Jan boundaries.
    let mid = start + chrono::Duration::days((end - start).num_days() / 2);
    let approx_end = mid + chrono::Duration::days(180);
    approx_end.format("%Y").to_string().parse().unwrap_or(0)
}

fn build_annual_history(
    rev: &[DurationFact],
    ni: &[DurationFact],
    ocf: &[DurationFact],
    capex: &[DurationFact],
    sbc: &[DurationFact],
    shares: &[DurationFact],
) -> Vec<AnnualFinancials> {
    let sales_m_map = annual_map(rev);
    let ni_m_map = annual_map(ni);
    let ocf_m_map = annual_map(ocf);
    let capex_m_map = annual_map(capex);
    let sbc_m_map = annual_map(sbc);
    let shares_m_map = annual_map(shares);

    let mut out: Vec<AnnualFinancials> = sales_m_map
        .iter()
        .filter_map(|(end_date, sales_f)| {
            if sales_f.val <= 0.0 {
                return None;
            }
            let ni_f = ni_m_map.get(end_date)?;
            let sales_m = sales_f.val / 1e6;
            let net_income_m = ni_f.val / 1e6;
            let ocf_m = ocf_m_map.get(end_date).map(|f| f.val / 1e6);
            let capex_m = capex_m_map.get(end_date).map(|f| f.val / 1e6);
            let sbc_m = sbc_m_map.get(end_date).map(|f| f.val / 1e6);
            let fcf_m = ocf_m.zip(capex_m).map(|(o, c)| o - c);
            let adj_fcf_m = fcf_m.map(|f| f - sbc_m.unwrap_or(0.0));

            Some(AnnualFinancials {
                fiscal_year: fiscal_year_for_period(sales_f.start, sales_f.end),
                period_end: end_date.clone(),
                sales_m,
                net_income_m,
                net_profit_margin: net_income_m / sales_m,
                operating_cash_flow_m: ocf_m,
                capex_m,
                sbc_m,
                fcf_m,
                adj_fcf_m,
                fcf_margin: fcf_m.map(|f| f / sales_m),
                adj_fcf_margin: adj_fcf_m.map(|f| f / sales_m),
                diluted_shares_m: shares_m_map
                    .get(end_date)
                    .filter(|f| f.val > 0.0)
                    .map(|f| f.val / 1e6),
            })
        })
        .collect();

    if out.len() > MAX_HISTORY_YEARS {
        out.drain(0..out.len() - MAX_HISTORY_YEARS);
    }
    out
}

/// Extract standalone Q1..Q4 series from direct 3M facts and same-tag YTD differences.
fn extract_standalone_quarters(facts: &[DurationFact]) -> BTreeMap<NaiveDate, (NaiveDate, u8, i32, f64)> {
    let mut direct_q: BTreeMap<NaiveDate, &DurationFact> = BTreeMap::new();
    let mut ytd_by_start: BTreeMap<NaiveDate, Vec<&DurationFact>> = BTreeMap::new();
    let mut annual_ends: HashSet<NaiveDate> = HashSet::new();

    for f in facts {
        if (70..=110).contains(&f.days) {
            direct_q
                .entry(f.end)
                .and_modify(|cur| {
                    if f.rank() > cur.rank() {
                        *cur = f;
                    }
                })
                .or_insert(f);
        }
        if f.is_annual_form && (330..=400).contains(&f.days) {
            annual_ends.insert(f.end);
        }
        if (70..=110).contains(&f.days)
            || (155..=205).contains(&f.days)
            || (245..=295).contains(&f.days)
            || (f.is_annual_form && (330..=400).contains(&f.days))
        {
            ytd_by_start.entry(f.start).or_default().push(f);
        }
    }

    let mut quarters: BTreeMap<NaiveDate, (NaiveDate, u8, i32, f64)> = BTreeMap::new();

    for (fy_start, group) in ytd_by_start {
        let best_in = |min_d: i64, max_d: i64, require_annual: bool| -> Option<&DurationFact> {
            group
                .iter()
                .copied()
                .filter(|f| (min_d..=max_d).contains(&f.days) && (!require_annual || f.is_annual_form))
                .max_by(|a, b| a.rank().cmp(&b.rank()))
        };

        let q1 = best_in(70, 110, false);
        let q2_ytd = best_in(155, 205, false);
        let q3_ytd = best_in(245, 295, false);
        let fy_12m = best_in(330, 400, true);

        let follows_prior_fy = annual_ends.iter().any(|&end| {
            let gap = (fy_start - end).num_days();
            (1..=7).contains(&gap)
        });
        let q1_marked = q1.is_some_and(|f| f.fp.as_deref() == Some("Q1"));
        let ytd_count = [q1, q2_ytd, q3_ytd, fy_12m].into_iter().flatten().count();
        if ytd_count < 2 && fy_12m.is_none() && !follows_prior_fy && !q1_marked {
            continue;
        }

        let fy_year = fy_12m
            .map(|f| fiscal_year_for_period(f.start, f.end))
            .unwrap_or_else(|| fiscal_year_for_period(fy_start, fy_start + chrono::Duration::days(364)));

        if let Some(f1) = q1 {
            quarters.insert(f1.end, (f1.start, 1, fy_year, f1.val));
        }
        if let Some(f2) = q2_ytd {
            if let Some(&dq) = direct_q.get(&f2.end) {
                quarters.insert(f2.end, (dq.start, 2, fy_year, dq.val));
            } else if let Some(f1) = q1
                && f1.tag == f2.tag
            {
                quarters.insert(f2.end, (f1.end + chrono::Duration::days(1), 2, fy_year, f2.val - f1.val));
            }
        }
        if let Some(f3) = q3_ytd {
            if let Some(&dq) = direct_q.get(&f3.end) {
                quarters.insert(f3.end, (dq.start, 3, fy_year, dq.val));
            } else if let Some(f2) = q2_ytd
                && f2.tag == f3.tag
            {
                quarters.insert(f3.end, (f2.end + chrono::Duration::days(1), 3, fy_year, f3.val - f2.val));
            }
        }
        if let Some(f4) = fy_12m {
            if let Some(&dq) = direct_q.get(&f4.end) {
                quarters.insert(f4.end, (dq.start, 4, fy_year, dq.val));
            } else if let Some(f3) = q3_ytd
                && f3.tag == f4.tag
            {
                quarters.insert(f4.end, (f3.end + chrono::Duration::days(1), 4, fy_year, f4.val - f3.val));
            }
        }
    }

    quarters
}

fn build_quarterly_history(
    rev: &[DurationFact],
    ni: &[DurationFact],
    ocf: &[DurationFact],
    capex: &[DurationFact],
    sbc: &[DurationFact],
) -> Vec<QuarterlyFinancials> {
    let q_rev = extract_standalone_quarters(rev);
    let q_ni = extract_standalone_quarters(ni);
    let q_ocf = extract_standalone_quarters(ocf);
    let q_capex = extract_standalone_quarters(capex);
    let q_sbc = extract_standalone_quarters(sbc);

    let mut out: Vec<QuarterlyFinancials> = q_rev
        .iter()
        .filter_map(|(end_dt, &(start_dt, q_num, fy_year, sales_raw))| {
            if sales_raw <= 0.0 {
                return None;
            }
            let &(_, _, _, ni_raw) = q_ni.get(end_dt)?;
            let sales_m = sales_raw / 1e6;
            let net_income_m = ni_raw / 1e6;
            let ocf_m = q_ocf.get(end_dt).map(|t| t.3 / 1e6);
            let capex_m = q_capex.get(end_dt).map(|t| t.3 / 1e6);
            let sbc_m = q_sbc.get(end_dt).map(|t| t.3 / 1e6);
            let fcf_m = ocf_m.zip(capex_m).map(|(o, c)| o - c);
            let adj_fcf_m = fcf_m.map(|f| f - sbc_m.unwrap_or(0.0));

            Some(QuarterlyFinancials {
                label: format!("FY{:02} Q{}", fy_year.rem_euclid(100), q_num),
                fiscal_year: fy_year,
                quarter: q_num,
                period_start: start_dt.format("%Y-%m-%d").to_string(),
                period_end: end_dt.format("%Y-%m-%d").to_string(),
                sales_m,
                net_income_m,
                net_profit_margin: net_income_m / sales_m,
                operating_cash_flow_m: ocf_m,
                capex_m,
                sbc_m,
                fcf_m,
                adj_fcf_m,
                fcf_margin: fcf_m.map(|f| f / sales_m),
                adj_fcf_margin: adj_fcf_m.map(|f| f / sales_m),
            })
        })
        .collect();

    if out.len() > MAX_HISTORY_QUARTERS {
        out.drain(0..out.len() - MAX_HISTORY_QUARTERS);
    }
    out
}

/// Sum the latest 4 strictly contiguous standalone quarters into a TTM baseline.
#[allow(clippy::type_complexity)]
fn compute_ttm(
    quarters: &[QuarterlyFinancials],
) -> Option<(String, i32, f64, f64, Option<f64>, Option<f64>, Option<f64>)> {
    if quarters.len() < 4 {
        return None;
    }
    let slice = &quarters[quarters.len() - 4..];
    let mut parsed = Vec::with_capacity(4);
    for q in slice {
        let s = NaiveDate::parse_from_str(&q.period_start, "%Y-%m-%d").ok()?;
        let e = NaiveDate::parse_from_str(&q.period_end, "%Y-%m-%d").ok()?;
        let days = (e - s).num_days();
        if !(70..=110).contains(&days) {
            return None;
        }
        parsed.push((s, e));
    }
    for win in parsed.windows(2) {
        let gap = (win[1].0 - win[0].1).num_days();
        if !(0..=7).contains(&gap) {
            return None;
        }
    }
    let span_days = (parsed[3].1 - parsed[0].0).num_days();
    if !(330..=400).contains(&span_days) {
        return None;
    }

    let sales: f64 = slice.iter().map(|q| q.sales_m).sum();
    if sales <= 0.0 {
        return None;
    }
    let ni: f64 = slice.iter().map(|q| q.net_income_m).sum();
    let sbc = if slice.iter().all(|q| q.sbc_m.is_some()) {
        Some(slice.iter().filter_map(|q| q.sbc_m).sum())
    } else {
        None
    };
    let fcf = if slice.iter().all(|q| q.fcf_m.is_some()) {
        Some(slice.iter().filter_map(|q| q.fcf_m).sum())
    } else {
        None
    };
    let adj_fcf = fcf.map(|f| f - sbc.unwrap_or(0.0));
    let base_year = slice[3].period_end.get(..4)?.parse::<i32>().ok()?;
    Some(("TTM".to_string(), base_year, sales, ni, sbc, fcf, adj_fcf))
}

struct InstantPoint {
    end: String,
    tag: &'static str,
    val: f64,
}

fn latest_instant(facts: &Value, tags: &[(&str, &'static str)], unit: &str) -> Option<InstantPoint> {
    let mut winner: Option<(String, String, bool, usize, &'static str, f64)> = None;
    for (tag_idx, &(tax, tag)) in tags.iter().enumerate() {
        let Some(items) = facts
            .pointer(&format!("/facts/{tax}/{tag}/units/{unit}"))
            .and_then(Value::as_array)
        else {
            continue;
        };
        let priority = tags.len() - tag_idx;
        for item in items {
            if item.get("start").is_some() {
                continue;
            }
            let Some(form) = item.get("form").and_then(Value::as_str) else {
                continue;
            };
            if !matches!(form, "10-K" | "10-K/A" | "10-Q" | "10-Q/A") {
                continue;
            }
            let (Some(end), Some(val)) = (
                item.get("end").and_then(Value::as_str),
                item.get("val").and_then(Value::as_f64).filter(|v| v.is_finite()),
            ) else {
                continue;
            };
            let filed = item.get("filed").and_then(Value::as_str).unwrap_or("");
            let is_amended = form.ends_with("/A");
            let cand = (end.to_string(), filed.to_string(), is_amended, priority, tag, val);
            if winner.as_ref().is_none_or(|cur| {
                (&cand.0, &cand.1, cand.2, cand.3) > (&cur.0, &cur.1, cur.2, cur.3)
            }) {
                winner = Some(cand);
            }
        }
    }
    winner.map(|(end, _, _, _, tag, val)| InstantPoint { end, tag, val })
}

fn instant_at_date(
    facts: &Value,
    tags: &[(&str, &'static str)],
    unit: &str,
    target_end: &str,
) -> Option<InstantPoint> {
    let mut winner: Option<(String, bool, usize, &'static str, f64)> = None;
    for (tag_idx, &(tax, tag)) in tags.iter().enumerate() {
        let Some(items) = facts
            .pointer(&format!("/facts/{tax}/{tag}/units/{unit}"))
            .and_then(Value::as_array)
        else {
            continue;
        };
        let priority = tags.len() - tag_idx;
        for item in items {
            if item.get("start").is_some() {
                continue;
            }
            let Some(form) = item.get("form").and_then(Value::as_str) else {
                continue;
            };
            if !matches!(form, "10-K" | "10-K/A" | "10-Q" | "10-Q/A") {
                continue;
            }
            if item.get("end").and_then(Value::as_str) != Some(target_end) {
                continue;
            }
            let Some(val) = item.get("val").and_then(Value::as_f64).filter(|v| v.is_finite()) else {
                continue;
            };
            let filed = item.get("filed").and_then(Value::as_str).unwrap_or("");
            let is_amended = form.ends_with("/A");
            let cand = (filed.to_string(), is_amended, priority, tag, val);
            if winner
                .as_ref()
                .is_none_or(|cur| (&cand.0, cand.1, cand.2) > (&cur.0, cur.1, cur.2))
            {
                winner = Some(cand);
            }
        }
    }
    winner.map(|(_, _, _, tag, val)| InstantPoint {
        end: target_end.to_string(),
        tag,
        val,
    })
}

#[derive(Default)]
struct BalanceSheetTotals {
    cash_m: Option<f64>,
    total_debt_m: Option<f64>,
    net_cash_m: Option<f64>,
    enterprise_value_m: Option<f64>,
    date: Option<String>,
}

/// Extract cash (+ separate short-term marketable securities when combined tag is absent),
/// total debt, net cash, and Enterprise Value anchored to one consistent balance-sheet date.
fn extract_balance_sheet(facts: &Value, market_cap_m: f64) -> BalanceSheetTotals {
    let cash_latest = latest_instant(facts, ALL_CASH_ANCHOR_TAGS, "USD");
    let lt_latest = latest_instant(facts, LT_DEBT_TAGS, "USD");
    let anchor_date = match (&cash_latest, &lt_latest) {
        (Some(c), Some(l)) => Some(if c.end >= l.end { c.end.clone() } else { l.end.clone() }),
        (Some(c), None) => Some(c.end.clone()),
        (None, Some(l)) => Some(l.end.clone()),
        (None, None) => None,
    };
    let Some(date) = anchor_date else {
        return BalanceSheetTotals::default();
    };

    let cash_raw = if let Some(combined) = instant_at_date(facts, COMBINED_CASH_TAGS, "USD", &date) {
        Some(combined.val)
    } else {
        let cash_only = instant_at_date(facts, CASH_ONLY_TAGS, "USD", &date).map(|p| p.val);
        let sti = instant_at_date(facts, SHORT_TERM_INVESTMENT_TAGS, "USD", &date).map(|p| p.val);
        match (cash_only, sti) {
            (Some(c), Some(s)) => Some(c + s),
            (Some(c), None) => Some(c),
            (None, Some(s)) => Some(s),
            (None, None) => None,
        }
    };
    let cash_m = cash_raw.map(|v| v / 1e6);
    let lt_pt = instant_at_date(facts, LT_DEBT_TAGS, "USD", &date);
    let dc_pt = instant_at_date(facts, DEBT_CURRENT_TAGS, "USD", &date);
    let ltdc_pt = instant_at_date(facts, LT_DEBT_CURRENT_TAGS, "USD", &date);
    let cp_pt = instant_at_date(facts, COMMERCIAL_PAPER_TAGS, "USD", &date);

    let total_debt_raw: Option<f64> = match &lt_pt {
        Some(lt) if lt.tag == "LongTermDebt" => {
            // `LongTermDebt` already includes current maturities; add only commercial paper if separate.
            Some(lt.val + cp_pt.as_ref().map_or(0.0, |p| p.val))
        }
        Some(lt) => {
            let short = if let Some(dc) = &dc_pt {
                dc.val
            } else {
                ltdc_pt.as_ref().map_or(0.0, |p| p.val) + cp_pt.as_ref().map_or(0.0, |p| p.val)
            };
            Some(lt.val + short)
        }
        None => {
            if let Some(dc) = &dc_pt {
                Some(dc.val)
            } else if ltdc_pt.is_some() || cp_pt.is_some() {
                Some(ltdc_pt.as_ref().map_or(0.0, |p| p.val) + cp_pt.as_ref().map_or(0.0, |p| p.val))
            } else {
                None
            }
        }
    };
    let total_debt_m = total_debt_raw.map(|v| v / 1e6);

    let (net_cash_m, ev_m) = match (cash_m, total_debt_m) {
        (Some(c), Some(d)) => (Some(c - d), Some(market_cap_m + d - c)),
        (Some(c), None) => (Some(c), Some(market_cap_m - c)),
        (None, Some(d)) => (Some(-d), Some(market_cap_m + d)),
        (None, None) => (None, None),
    };

    BalanceSheetTotals {
        cash_m,
        total_debt_m,
        net_cash_m,
        enterprise_value_m: ev_m,
        date: Some(date),
    }
}

fn compute_median_fcf_margin(
    history: &[AnnualFinancials],
    latest_adj_fcf_margin: Option<f64>,
    fallback_npm: f64,
) -> f64 {
    let mut vals: Vec<f64> = history
        .iter()
        .rev()
        .take(3)
        .filter_map(|y| y.adj_fcf_margin.or(y.fcf_margin).filter(|v| v.is_finite()))
        .collect();
    if vals.is_empty() {
        return latest_adj_fcf_margin.unwrap_or(fallback_npm);
    }
    vals.sort_by(f64::total_cmp);
    let mid = vals.len() / 2;
    if vals.len() % 2 == 1 {
        vals[mid]
    } else {
        0.5 * (vals[mid - 1] + vals[mid])
    }
}

fn sales_cagr(history: &[AnnualFinancials]) -> Option<f64> {
    if history.len() < 2 {
        return None;
    }
    let (first, last) = (history.first()?, history.last()?);
    if first.sales_m <= 0.0 || last.sales_m <= 0.0 {
        return None;
    }
    let d0 = NaiveDate::parse_from_str(&first.period_end, "%Y-%m-%d").ok()?;
    let d1 = NaiveDate::parse_from_str(&last.period_end, "%Y-%m-%d").ok()?;
    let elapsed_years = (d1 - d0).num_days() as f64 / 365.25;
    (elapsed_years >= 0.5)
        .then(|| (last.sales_m / first.sales_m).powf(1.0 / elapsed_years) - 1.0)
        .filter(|v| v.is_finite())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn usd_quote(price: f64) -> MarketQuote {
        MarketQuote {
            price,
            currency: "USD".into(),
            company_name: Some("Test Corp".into()),
        }
    }

    #[test]
    fn extracts_quarters_including_new_q1_diluted_shares_and_ev() {
        // FY25 Q1..Q4 + fresh FY26 Q1 only (must NOT be dropped!).
        // Also verifies diluted shares win over smaller single-class instant cover-page shares.
        let facts = json!({
            "facts": {
                "us-gaap": {
                    "Revenues": { "units": { "USD": [
                        { "form": "10-Q", "fp": "Q1", "start": "2025-01-01", "end": "2025-03-31", "filed": "2025-05-01", "val": 10e9 },
                        { "form": "10-Q", "fp": "Q2", "start": "2025-01-01", "end": "2025-06-30", "filed": "2025-08-01", "val": 22e9 },
                        { "form": "10-Q", "fp": "Q2", "start": "2025-04-01", "end": "2025-06-30", "filed": "2025-08-01", "val": 12e9 },
                        { "form": "10-Q", "fp": "Q3", "start": "2025-01-01", "end": "2025-09-30", "filed": "2025-11-01", "val": 35e9 },
                        { "form": "10-Q", "fp": "Q3", "start": "2025-07-01", "end": "2025-09-30", "filed": "2025-11-01", "val": 13e9 },
                        { "form": "10-K", "fp": "FY", "start": "2025-01-01", "end": "2025-12-31", "filed": "2026-02-01", "val": 50e9 },
                        { "form": "10-Q", "fp": "Q1", "start": "2026-01-01", "end": "2026-03-31", "filed": "2026-05-01", "val": 16e9 }
                    ]}},
                    "NetIncomeLoss": { "units": { "USD": [
                        { "form": "10-Q", "fp": "Q1", "start": "2025-01-01", "end": "2025-03-31", "filed": "2025-05-01", "val": 2e9 },
                        { "form": "10-Q", "fp": "Q2", "start": "2025-01-01", "end": "2025-06-30", "filed": "2025-08-01", "val": 4.5e9 },
                        { "form": "10-Q", "fp": "Q2", "start": "2025-04-01", "end": "2025-06-30", "filed": "2025-08-01", "val": 2.5e9 },
                        { "form": "10-Q", "fp": "Q3", "start": "2025-01-01", "end": "2025-09-30", "filed": "2025-11-01", "val": 7.5e9 },
                        { "form": "10-Q", "fp": "Q3", "start": "2025-07-01", "end": "2025-09-30", "filed": "2025-11-01", "val": 3e9 },
                        { "form": "10-K", "fp": "FY", "start": "2025-01-01", "end": "2025-12-31", "filed": "2026-02-01", "val": 10e9 },
                        { "form": "10-Q", "fp": "Q1", "start": "2026-01-01", "end": "2026-03-31", "filed": "2026-05-01", "val": 4e9 }
                    ]}},
                    "NetCashProvidedByUsedInOperatingActivities": { "units": { "USD": [
                        { "form": "10-Q", "fp": "Q1", "start": "2025-01-01", "end": "2025-03-31", "filed": "2025-05-01", "val": 2e9 },
                        { "form": "10-Q", "fp": "Q2", "start": "2025-01-01", "end": "2025-06-30", "filed": "2025-08-01", "val": 5e9 },
                        { "form": "10-Q", "fp": "Q3", "start": "2025-01-01", "end": "2025-09-30", "filed": "2025-11-01", "val": 9e9 },
                        { "form": "10-K", "fp": "FY", "start": "2025-01-01", "end": "2025-12-31", "filed": "2026-02-01", "val": 14e9 },
                        { "form": "10-Q", "fp": "Q1", "start": "2026-01-01", "end": "2026-03-31", "filed": "2026-05-01", "val": 5e9 }
                    ]}},
                    "PaymentsToAcquirePropertyPlantAndEquipment": { "units": { "USD": [
                        { "form": "10-Q", "fp": "Q1", "start": "2025-01-01", "end": "2025-03-31", "filed": "2025-05-01", "val": 1e9 },
                        { "form": "10-Q", "fp": "Q2", "start": "2025-01-01", "end": "2025-06-30", "filed": "2025-08-01", "val": 2e9 },
                        { "form": "10-Q", "fp": "Q3", "start": "2025-01-01", "end": "2025-09-30", "filed": "2025-11-01", "val": 3e9 },
                        { "form": "10-K", "fp": "FY", "start": "2025-01-01", "end": "2025-12-31", "filed": "2026-02-01", "val": 4e9 },
                        { "form": "10-Q", "fp": "Q1", "start": "2026-01-01", "end": "2026-03-31", "filed": "2026-05-01", "val": 1e9 }
                    ]}},
                    "WeightedAverageNumberOfDilutedSharesOutstanding": { "units": { "shares": [
                        { "form": "10-Q", "start": "2026-01-01", "end": "2026-03-31", "filed": "2026-05-01", "val": 1_000_000_000.0 }
                    ]}},
                    "CashCashEquivalentsAndShortTermInvestments": { "units": { "USD": [
                        { "form": "10-Q", "end": "2026-03-31", "filed": "2026-05-01", "val": 25e9 }
                    ]}},
                    "CashAndCashEquivalentsAtCarryingValue": { "units": { "USD": [
                        { "form": "10-Q", "end": "2026-03-31", "filed": "2026-05-01", "val": 10e9 }
                    ]}},
                    "LongTermDebtNoncurrent": { "units": { "USD": [
                        { "form": "10-Q", "end": "2026-03-31", "filed": "2026-05-01", "val": 30e9 }
                    ]}},
                    "CommercialPaper": { "units": { "USD": [
                        { "form": "10-Q", "end": "2026-03-31", "filed": "2026-05-01", "val": 5e9 }
                    ]}},
                    "LongTermDebtCurrent": { "units": { "USD": [
                        { "form": "10-Q", "end": "2026-03-31", "filed": "2026-05-01", "val": 3e9 }
                    ]}}
                },
                "dei": {
                    "EntityCommonStockSharesOutstanding": { "units": { "shares": [
                        { "form": "10-Q", "end": "2026-03-31", "filed": "2026-05-01", "val": 400_000_000.0 }
                    ]}}
                }
            }
        });

        let snap = parse_company_facts(
            "TEST",
            "TEST CORP",
            "0000000001",
            &facts,
            &usd_quote(100.0),
            None,
            None,
            "2026-12-05T00:00:00Z".into(),
        )
        .unwrap();

        assert_eq!(snap.baseline_period, "TTM");
        assert_eq!(snap.quarterly_history.len(), 5);
        assert_eq!(snap.quarterly_history[4].label, "FY26 Q1");
        // TTM = FY25 Q2(12) + Q3(13) + Q4(15) + FY26 Q1(16) = 56B
        assert!((snap.current_sales_m - 56_000.0).abs() < 1e-6);
        // Diluted shares (1B) beat cover-page single-class (400M)
        assert!((snap.diluted_shares_m - 1_000.0).abs() < 1e-6);
        // Cash + short-term investments = 25B; Debt = 30 + 5 + 3 = 38B; EV = 100 + 38 - 25 = 113B
        assert!((snap.cash_m.unwrap() - 25_000.0).abs() < 1e-6);
        assert!((snap.total_debt_m.unwrap() - 38_000.0).abs() < 1e-6);
        assert!((snap.enterprise_value_m.unwrap() - 113_000.0).abs() < 1e-6);
    }

    #[test]
    fn normalizes_dot_tickers_and_never_panics_on_non_contiguous_quarters() {
        assert_eq!(normalize_ticker(" brk.b ").unwrap(), "BRK-B");
        assert!(normalize_ticker("..").is_err());

        // Non-contiguous quarters with empty annual history must return Err, never panic.
        let gapped = json!({ "facts": { "us-gaap": {
            "Revenues": { "units": { "USD": [
                { "form": "10-Q", "fp": "Q1", "start": "2023-01-01", "end": "2023-03-31", "filed": "2023-05-01", "val": 10e9 },
                { "form": "10-Q", "fp": "Q1", "start": "2024-01-01", "end": "2024-03-31", "filed": "2024-05-01", "val": 11e9 },
                { "form": "10-Q", "fp": "Q1", "start": "2025-01-01", "end": "2025-03-31", "filed": "2025-05-01", "val": 12e9 },
                { "form": "10-Q", "fp": "Q1", "start": "2026-01-01", "end": "2026-03-31", "filed": "2026-05-01", "val": 13e9 }
            ]}},
            "NetIncomeLoss": { "units": { "USD": [
                { "form": "10-Q", "fp": "Q1", "start": "2023-01-01", "end": "2023-03-31", "filed": "2023-05-01", "val": 1e9 },
                { "form": "10-Q", "fp": "Q1", "start": "2024-01-01", "end": "2024-03-31", "filed": "2024-05-01", "val": 1e9 },
                { "form": "10-Q", "fp": "Q1", "start": "2025-01-01", "end": "2025-03-31", "filed": "2025-05-01", "val": 1e9 },
                { "form": "10-Q", "fp": "Q1", "start": "2026-01-01", "end": "2026-03-31", "filed": "2026-05-01", "val": 1e9 }
            ]}}
        }}});
        let err = parse_company_facts("GAP", "Gap Co", "0000000001", &gapped, &usd_quote(10.0), None, None, "".into())
            .unwrap_err();
        assert!(matches!(err, EdgarError::MissingData { .. }));

        // Separate cash + AvailableForSaleSecuritiesDebtSecuritiesCurrent must sum when combined tag is absent (RDDT pattern).
        let split_cash = json!({ "facts": { "us-gaap": {
            "Revenues": { "units": { "USD": [
                { "form": "10-K", "start": "2025-01-01", "end": "2025-12-31", "filed": "2026-02-01", "val": 3e9 }
            ]}},
            "NetIncomeLoss": { "units": { "USD": [
                { "form": "10-K", "start": "2025-01-01", "end": "2025-12-31", "filed": "2026-02-01", "val": 1e9 }
            ]}},
            "WeightedAverageNumberOfDilutedSharesOutstanding": { "units": { "shares": [
                { "form": "10-K", "start": "2025-01-01", "end": "2025-12-31", "filed": "2026-02-01", "val": 200e6 }
            ]}},
            "CashAndCashEquivalentsAtCarryingValue": { "units": { "USD": [
                { "form": "10-Q", "end": "2026-09-30", "filed": "2026-10-30", "val": 1_357.6e6 }
            ]}},
            "AvailableForSaleSecuritiesDebtSecuritiesCurrent": { "units": { "USD": [
                { "form": "10-Q", "end": "2026-09-30", "filed": "2026-10-30", "val": 1_675.8e6 }
            ]}}
        }}});
        let rddt_like = parse_company_facts(
            "RDDT",
            "Reddit",
            "0001713445",
            &split_cash,
            &usd_quote(100.0),
            None,
            None,
            "".into(),
        )
        .unwrap();
        assert!((rddt_like.cash_m.unwrap() - 3_033.4).abs() < 1e-6);
        assert!((rddt_like.enterprise_value_m.unwrap() - (20_000.0 - 3_033.4)).abs() < 1e-6);
    }

    #[test]
    fn retains_at_most_five_years_of_quarterly_and_annual_history() {
        let mut rev_items = Vec::new();
        let mut ni_items = Vec::new();
        for year in 2019..=2025 {
            let y = year.to_string();
            let filed_q1 = format!("{y}-05-01");
            let filed_q2 = format!("{y}-08-01");
            let filed_q3 = format!("{y}-11-01");
            let filed_fy = format!("{}-02-15", year + 1);
            let entries = [
                ("10-Q", "Q1", format!("{y}-01-01"), format!("{y}-03-31"), filed_q1, 10e9),
                ("10-Q", "Q2", format!("{y}-01-01"), format!("{y}-06-30"), filed_q2.clone(), 20e9),
                ("10-Q", "Q2", format!("{y}-04-01"), format!("{y}-06-30"), filed_q2, 10e9),
                ("10-Q", "Q3", format!("{y}-01-01"), format!("{y}-09-30"), filed_q3.clone(), 30e9),
                ("10-Q", "Q3", format!("{y}-07-01"), format!("{y}-09-30"), filed_q3, 10e9),
                ("10-K", "FY", format!("{y}-01-01"), format!("{y}-12-31"), filed_fy, 40e9),
            ];
            for (form, fp, start, end, filed, val) in entries {
                rev_items.push(json!({ "form": form, "fp": fp, "start": start, "end": end, "filed": filed, "val": val }));
                ni_items.push(json!({ "form": form, "fp": fp, "start": start, "end": end, "filed": filed, "val": val * 0.2 }));
            }
        }
        let facts = json!({ "facts": { "us-gaap": {
            "Revenues": { "units": { "USD": rev_items } },
            "NetIncomeLoss": { "units": { "USD": ni_items } },
            "WeightedAverageNumberOfDilutedSharesOutstanding": { "units": { "shares": [
                { "form": "10-K", "start": "2025-01-01", "end": "2025-12-31", "filed": "2026-02-15", "val": 1e9 }
            ]}}
        }}});

        let snap = parse_company_facts(
            "LONG",
            "Long History Corp",
            "0000000002",
            &facts,
            &usd_quote(50.0),
            None,
            None,
            "".into(),
        )
        .unwrap();

        assert_eq!(snap.annual_history.len(), 5);
        assert_eq!(snap.annual_history.first().unwrap().fiscal_year, 2021);
        assert_eq!(snap.annual_history.last().unwrap().fiscal_year, 2025);
        assert_eq!(snap.quarterly_history.len(), 20);
        assert_eq!(snap.quarterly_history.first().unwrap().label, "FY21 Q1");
        assert_eq!(snap.quarterly_history.last().unwrap().label, "FY25 Q4");
    }
}
