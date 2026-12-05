use std::error::Error;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};
use serde::Serialize;

use fairvalue::dcf::{
    Assumptions, CompanyBaseline, DEFAULT_DISCOUNT_RATE, DEFAULT_HORIZON, SensitivityGrid,
    Valuation, YearAssumption, default_sensitivity, evaluate,
};
use fairvalue::edgar::{CompanySnapshot, fetch_snapshot, normalize_ticker};
use fairvalue::server::{AppState, TickerSummary, build_router, validate_workspace};
use fairvalue::store::{AnalysisInput, Store, TickerAnalysis};

const DEFAULT_DB: &str = "data/fairvalue.db";

#[derive(Parser)]
#[command(name = "fairvalue", about = "US equity DCF CLI, SEC EDGAR fetcher, and local web UI")]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Compute deterministic equity DCF fair value from explicit numbers.
    Dcf(DcfArgs),
    /// Fetch SEC EDGAR quarterly/annual fundamentals and Yahoo Finance price, saving to SQLite.
    Fetch {
        ticker: String,
        #[arg(long, default_value = DEFAULT_DB)]
        db: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Import prefilled assumptions and tailwinds/headwinds JSON for a fetched ticker.
    ImportAnalysis {
        ticker: String,
        #[arg(long)]
        file: PathBuf,
        #[arg(long, default_value = DEFAULT_DB)]
        db: PathBuf,
    },
    /// Start the local Axum JSON API and Svelte UI server.
    Serve {
        #[arg(long, default_value_t = 3000)]
        port: u16,
        #[arg(long, default_value = DEFAULT_DB)]
        db: PathBuf,
        #[arg(long, default_value = "frontend/dist")]
        static_dir: PathBuf,
    },
    /// Export static JSON data (`index.json` + `tickers/*.json`) for GitHub Pages deployment.
    ExportStatic {
        /// Comma-separated watchlist tickers to fetch live (ignored when `--from-db` is set).
        #[arg(long, default_value = "RDDT,AAPL,INTC,MSFT,NVDA,GOOGL,META,AMZN")]
        tickers: String,
        #[arg(long, default_value = "frontend/public/data")]
        out: PathBuf,
        #[arg(long, default_value = DEFAULT_DB)]
        db: PathBuf,
        /// Export tickers already saved in SQLite without hitting SEC EDGAR / Yahoo Finance.
        #[arg(long)]
        from_db: bool,
    },
}

#[derive(Args)]
struct DcfArgs {
    #[arg(long, default_value = "STOCK")]
    ticker: String,
    #[arg(long)]
    sales: f64,
    #[arg(long)]
    shares: f64,
    #[arg(long)]
    price: f64,
    #[arg(short = 'n', long)]
    years: Option<usize>,
    #[arg(long, allow_hyphen_values = true)]
    sales_growth: String,
    #[arg(long, allow_hyphen_values = true)]
    npm: String,
    /// FCF margin (`FCF / Sales`) as decimal or comma list. Defaults to `--npm` if omitted.
    #[arg(long, allow_hyphen_values = true)]
    fcf_margin: Option<String>,
    #[arg(long)]
    exit_multiple: f64,
    #[arg(long, default_value_t = DEFAULT_DISCOUNT_RATE, allow_hyphen_values = true)]
    discount_rate: f64,
    #[arg(long)]
    json: bool,
}

#[derive(Serialize)]
struct DcfCliOutput {
    ticker: String,
    valuation: Valuation,
    sensitivity: SensitivityGrid,
}

#[tokio::main]
async fn main() -> ExitCode {
    let _ = dotenvy::dotenv();
    match run(Cli::parse()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

async fn run(cli: Cli) -> Result<(), Box<dyn Error>> {
    match cli.command {
        Cmd::Dcf(args) => run_dcf(args),
        Cmd::Fetch { ticker, db, json } => run_fetch(&ticker, &db, json).await,
        Cmd::ImportAnalysis { ticker, file, db } => run_import(&ticker, &file, &db),
        Cmd::Serve { port, db, static_dir } => run_serve(port, &db, static_dir).await,
        Cmd::ExportStatic { tickers, out, db, from_db } => {
            run_export_static(&tickers, &out, &db, from_db).await
        }
    }
}

fn run_dcf(args: DcfArgs) -> Result<(), Box<dyn Error>> {
    let company = CompanyBaseline {
        current_sales: args.sales,
        diluted_shares: args.shares,
        current_price: args.price,
    };
    let growths = parse_schedule("sales-growth", &args.sales_growth)?;
    let margins = parse_schedule("npm", &args.npm)?;
    let fcf_margins = match &args.fcf_margin {
        Some(raw) => parse_schedule("fcf-margin", raw)?,
        None => margins.clone(),
    };
    let assumptions = Assumptions {
        years: build_schedule(&growths, &margins, &fcf_margins, args.years)?,
        exit_multiple: args.exit_multiple,
        discount_rate: args.discount_rate,
    };

    let valuation = evaluate(&company, &assumptions)?;
    let sensitivity = default_sensitivity(&company, &assumptions)?;
    let ticker = args.ticker.trim().to_uppercase();

    if args.json {
        println!("{}", serde_json::to_string_pretty(&DcfCliOutput { ticker, valuation, sensitivity })?);
    } else {
        print_dcf(&ticker, &valuation, &sensitivity);
    }
    Ok(())
}

async fn run_fetch(ticker: &str, db: &Path, json: bool) -> Result<(), Box<dyn Error>> {
    let snapshot = fetch_snapshot(ticker, &sec_user_agent()?).await?;
    let store = Store::open(db)?;
    store.save_snapshot(&snapshot)?;
    let default = TickerAnalysis::default_from_snapshot(&snapshot, DEFAULT_HORIZON);
    store.insert_analysis_if_absent(&default)?;

    if json {
        println!("{}", serde_json::to_string_pretty(&snapshot)?);
    } else {
        print_snapshot(&snapshot);
    }
    Ok(())
}

fn run_import(ticker: &str, file: &Path, db: &Path) -> Result<(), Box<dyn Error>> {
    let sym = normalize_ticker(ticker)?;
    let raw = std::fs::read_to_string(file)?;
    let input: AnalysisInput = serde_json::from_str(&raw)?;
    if input.source.trim().is_empty() {
        return Err("analysis JSON `source` must be non-empty".into());
    }

    let store = Store::open(db)?;
    let snap = store
        .get_snapshot(&sym)?
        .ok_or_else(|| format!("ticker `{sym}` not found; run `fairvalue fetch {sym}` first"))?;

    let analysis = TickerAnalysis::from_input(snap.ticker.clone(), input);
    let ws = validate_workspace(snap, analysis, true)?;
    store.save_analysis(&ws.analysis)?;

    println!(
        "Saved {} ({}) -> Fair Value {:.2} vs {:.2} ({:+.1}%)",
        ws.snapshot.ticker,
        ws.analysis.input.source,
        ws.valuation.fair_value_per_share,
        ws.valuation.current_price,
        ws.valuation.upside_pct * 100.0
    );
    Ok(())
}

async fn run_serve(port: u16, db: &Path, static_dir: PathBuf) -> Result<(), Box<dyn Error>> {
    let store = Store::open(db)?;
    let static_opt = if static_dir.is_dir() {
        Some(static_dir.clone())
    } else {
        eprintln!(
            "warning: static dir `{}` not found; serving API only (run `cd frontend && npm run build`)",
            static_dir.display()
        );
        None
    };

    let app = build_router(AppState::new(store, optional_sec_user_agent()), static_opt);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    println!("fairvalue listening on http://{addr} (db: {})", db.display());
    axum::serve(listener, app).await?;
    Ok(())
}

async fn run_export_static(
    tickers_csv: &str,
    out_dir: &Path,
    db: &Path,
    from_db: bool,
) -> Result<(), Box<dyn Error>> {
    let tickers_dir = out_dir.join("tickers");
    std::fs::create_dir_all(&tickers_dir)?;

    let mut workspaces = Vec::new();
    if from_db {
        let store = Store::open(db)?;
        for rec in store.list_records()? {
            let analysis = rec.analysis.unwrap_or_else(|| {
                TickerAnalysis::default_from_snapshot(&rec.snapshot, DEFAULT_HORIZON)
            });
            match validate_workspace(rec.snapshot, analysis, false) {
                Ok(ws) => workspaces.push(ws),
                Err(err) => eprintln!("skipping invalid DB record: {err}"),
            }
        }
    } else {
        let ua = sec_user_agent()?;
        let symbols: Vec<&str> = tickers_csv
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        for (idx, raw) in symbols.iter().enumerate() {
            if idx > 0 {
                // Respect SEC EDGAR rate limits (<= 10 req/s).
                tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            }
            match fetch_snapshot(raw, &ua).await {
                Ok(snapshot) => {
                    let analysis = TickerAnalysis::default_from_snapshot(&snapshot, DEFAULT_HORIZON);
                    match validate_workspace(snapshot, analysis, false) {
                        Ok(ws) => {
                            println!(
                                "Exported {} -> Present Equity Value ${:.1}B vs Market Cap ${:.1}B",
                                ws.snapshot.ticker,
                                ws.valuation.fair_equity_value / 1e3,
                                ws.snapshot.market_cap_m / 1e3,
                            );
                            workspaces.push(ws);
                        }
                        Err(err) => eprintln!("warning: valuation failed for {raw}: {err}"),
                    }
                }
                Err(err) => eprintln!("warning: failed to fetch {raw}: {err}"),
            }
        }
    }

    if workspaces.is_empty() {
        return Err("no tickers exported; check watchlist or SEC_USER_AGENT".into());
    }

    let mut summaries = Vec::with_capacity(workspaces.len());
    for ws in &workspaces {
        let ticker_file = tickers_dir.join(format!("{}.json", ws.snapshot.ticker));
        std::fs::write(&ticker_file, serde_json::to_string(ws)?)?;
        summaries.push(TickerSummary {
            ticker: ws.snapshot.ticker.clone(),
            company_name: ws.snapshot.company_name.clone(),
            current_price: ws.snapshot.current_price,
            fair_value_per_share: Some(ws.valuation.fair_value_per_share),
            upside_pct: Some(ws.valuation.upside_pct),
            source: ws.analysis.input.source.clone(),
            updated_at: ws.analysis.updated_at.clone(),
        });
    }

    std::fs::write(out_dir.join("index.json"), serde_json::to_string_pretty(&summaries)?)?;
    println!("Wrote {} tickers to {}", summaries.len(), out_dir.display());
    Ok(())
}

fn optional_sec_user_agent() -> Option<String> {
    std::env::var("SEC_USER_AGENT")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn sec_user_agent() -> Result<String, Box<dyn Error>> {
    optional_sec_user_agent().ok_or_else(|| {
        "SEC_USER_AGENT is not set; add `SEC_USER_AGENT=\"FairValueApp you@example.com\"` to .env"
            .into()
    })
}

fn parse_schedule(flag: &str, raw: &str) -> Result<Vec<f64>, String> {
    raw.split(',')
        .map(|s| s.trim().parse::<f64>().map_err(|_| format!("invalid float `{}` in --{flag}", s.trim())))
        .collect()
}

fn build_schedule(
    growths: &[f64],
    margins: &[f64],
    fcf_margins: &[f64],
    years: Option<usize>,
) -> Result<Vec<YearAssumption>, String> {
    if years == Some(0) {
        return Err("--years must be at least 1".to_string());
    }
    let mut n = years;
    for len in [growths.len(), margins.len(), fcf_margins.len()] {
        if len > 1 {
            if let Some(expected) = n
                && expected != len
            {
                return Err(format!("schedule lengths conflict (expected {expected}, got {len})"));
            }
            n = Some(len);
        }
    }
    let horizon = n.unwrap_or(DEFAULT_HORIZON);
    let pick = |slice: &[f64], i: usize| if slice.len() == 1 { slice[0] } else { slice[i] };
    Ok((0..horizon)
        .map(|i| YearAssumption {
            sales_growth: pick(growths, i),
            net_profit_margin: pick(margins, i),
            fcf_margin: pick(fcf_margins, i),
        })
        .collect())
}

fn print_snapshot(s: &CompanySnapshot) {
    println!("=== {} ({}) | CIK {} | Baseline: {} ===", s.ticker, s.company_name, s.cik, s.baseline_period);
    println!(
        "Price: {:.2} {} | Market Cap: ${:.0}M | EV: {} | Debt: {} | Cash: {}",
        s.current_price,
        s.currency,
        s.market_cap_m,
        s.enterprise_value_m.map(|v| format!("${v:.0}M")).unwrap_or_else(|| "N/A".into()),
        s.total_debt_m.map(|v| format!("${v:.0}M")).unwrap_or_else(|| "N/A".into()),
        s.cash_m.map(|v| format!("${v:.0}M")).unwrap_or_else(|| "N/A".into()),
    );
    println!(
        "Sales ({}): ${:.0}M | NPM: {:.1}% | SBC: {} | Adj. FCF Margin: {} | Adj. FCF Yield: {} | P/E: {}",
        s.baseline_period,
        s.current_sales_m,
        s.latest_npm * 100.0,
        s.latest_sbc_m.map(|v| format!("${v:.0}M")).unwrap_or_else(|| "N/A".into()),
        fmt_opt_pct(s.latest_adj_fcf_margin.or(s.latest_fcf_margin)),
        fmt_opt_pct(s.trailing_adj_fcf_yield),
        s.current_pe.map(|p| format!("{p:.1}x")).unwrap_or_else(|| "N/A".into())
    );
    println!("\nQuarterly History ($M):");
    println!(
        "{:>8} {:>10} {:>10} {:>8} {:>8} {:>10} {:>8}",
        "Quarter", "Sales", "NetInc", "NPM", "SBC", "AdjFCF", "AdjFCF%"
    );
    for q in s.quarterly_history.iter().rev() {
        let sbc = q.sbc_m.map(|v| format!("{v:.0}")).unwrap_or_else(|| "N/A".into());
        let fcf = q.adj_fcf_m.or(q.fcf_m).map(|v| format!("{v:.0}")).unwrap_or_else(|| "N/A".into());
        println!(
            "{:>8} {:>10.0} {:>10.0} {:>7.1}% {:>8} {:>10} {:>8}",
            q.label,
            q.sales_m,
            q.net_income_m,
            q.net_profit_margin * 100.0,
            sbc,
            fcf,
            fmt_opt_pct(q.adj_fcf_margin.or(q.fcf_margin))
        );
    }
}

fn print_dcf(ticker: &str, v: &Valuation, g: &SensitivityGrid) {
    println!("=== {ticker} | {}-Year Equity DCF ===", v.horizon);
    println!("Current Price:       {:>10.2}", v.current_price);
    println!("Present Value / Sh:  {:>10.2}  ({:+.1}%)", v.fair_value_per_share, v.upside_pct * 100.0);
    println!("Margin of Safety:    {:>10}", fmt_opt_pct(v.margin_of_safety_pct));
    println!("PV of Adj. FCF:      {:>10.2}  (discount {:.1}%)", v.pv_fcf_total, v.discount_rate * 100.0);
    println!("PV of Terminal Val:  {:>10.2}  (at {:.1}x P/E)", v.pv_terminal_value, v.exit_multiple);

    println!("\n{:>4} {:>12} {:>8} {:>8} {:>8} {:>12} {:>12}", "Yr", "Sales", "Growth", "NPM", "FCF%", "FCF", "PV(FCF)");
    for p in &v.projections {
        println!(
            "{:>4} {:>12.2} {:>7.1}% {:>7.1}% {:>7.1}% {:>12.2} {:>12.2}",
            p.year, p.sales, p.sales_growth * 100.0, p.net_profit_margin * 100.0, p.fcf_margin * 100.0, p.fcf, p.pv_fcf
        );
    }
    println!("\nSensitivity (Sales Growth rows x Exit P/E cols):");
    print!("{:>10}", "Growth\\PE");
    for col in &g.col_values {
        print!(" {:>9.1}x", col);
    }
    println!();
    for (r, rv) in g.row_values.iter().enumerate() {
        print!("{:>9.1}%", rv * 100.0);
        for cell in &g.fair_values[r] {
            print!(" {:>10.2}", cell);
        }
        println!();
    }
}

fn fmt_opt_pct(v: Option<f64>) -> String {
    v.map(|x| format!("{:.1}%", x * 100.0)).unwrap_or_else(|| "N/A".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule_parsing_and_matching() {
        assert_eq!(parse_schedule("npm", "0.2, 0.25").unwrap(), vec![0.2, 0.25]);
        let s = build_schedule(&[0.10, 0.08], &[0.25], &[0.20], None).unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(s[1].fcf_margin, 0.20);
        assert!(build_schedule(&[0.1, 0.2], &[0.1, 0.2, 0.3], &[0.1], None).is_err());
    }
}
