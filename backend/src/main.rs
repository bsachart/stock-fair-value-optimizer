use std::error::Error;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};
use serde::Serialize;

use fairvalue::dcf::{
    Assumptions, CompanyBaseline, DEFAULT_DISCOUNT_RATE, DEFAULT_FCF_CONVERSION, DEFAULT_HORIZON,
    SensitivityGrid, Valuation, YearAssumption, default_sensitivity, evaluate,
};
use fairvalue::edgar::{CompanySnapshot, fetch_snapshot, normalize_ticker};
use fairvalue::server::{AppState, build_router, validate_workspace};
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
    /// Fetch SEC EDGAR fundamentals and Yahoo Finance price, saving to SQLite.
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
    #[arg(long)]
    exit_multiple: f64,
    #[arg(long, default_value_t = DEFAULT_DISCOUNT_RATE, allow_hyphen_values = true)]
    discount_rate: f64,
    #[arg(long, default_value_t = DEFAULT_FCF_CONVERSION, allow_hyphen_values = true)]
    fcf_conversion: f64,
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
    let assumptions = Assumptions {
        years: build_schedule(&growths, &margins, args.years)?,
        exit_multiple: args.exit_multiple,
        discount_rate: args.discount_rate,
        fcf_conversion: args.fcf_conversion,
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
    let ws = validate_workspace(snap, analysis)?;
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

    let app = build_router(AppState::new(store, sec_user_agent()?), static_opt);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    println!("fairvalue listening on http://{addr} (db: {})", db.display());
    axum::serve(listener, app).await?;
    Ok(())
}

fn sec_user_agent() -> Result<String, Box<dyn Error>> {
    std::env::var("SEC_USER_AGENT")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| {
            "SEC_USER_AGENT is not set; add `SEC_USER_AGENT=\"FairValueApp you@example.com\"` to .env"
                .into()
        })
}

fn parse_schedule(flag: &str, raw: &str) -> Result<Vec<f64>, String> {
    raw.split(',')
        .map(|s| s.trim().parse::<f64>().map_err(|_| format!("invalid float `{}` in --{flag}", s.trim())))
        .collect()
}

fn build_schedule(growths: &[f64], margins: &[f64], years: Option<usize>) -> Result<Vec<YearAssumption>, String> {
    let n = match (growths.len(), margins.len()) {
        (1, 1) => years.unwrap_or(DEFAULT_HORIZON),
        (g, 1) => g,
        (1, m) => m,
        (g, m) if g == m => g,
        (g, m) => return Err(format!("--sales-growth ({g}) and --npm ({m}) lengths differ")),
    };
    if let Some(explicit) = years && explicit != n {
        return Err(format!("--years={explicit} conflicts with schedule length {n}"));
    }
    if n == 0 {
        return Err("--years must be at least 1".to_string());
    }
    Ok((0..n)
        .map(|i| YearAssumption {
            sales_growth: if growths.len() == 1 { growths[0] } else { growths[i] },
            net_profit_margin: if margins.len() == 1 { margins[0] } else { margins[i] },
        })
        .collect())
}

fn print_snapshot(s: &CompanySnapshot) {
    println!("=== {} ({}) | CIK {} ===", s.ticker, s.company_name, s.cik);
    println!(
        "Price: {:.2} {} | Shares: {:.1}M | Market Cap: ${:.0}M",
        s.current_price, s.currency, s.diluted_shares_m, s.market_cap_m
    );
    println!(
        "Sales: ${:.0}M | NPM: {:.1}% | FCF/NI: {:.0}% | P/E: {}",
        s.current_sales_m,
        s.latest_npm * 100.0,
        s.median_fcf_conversion * 100.0,
        s.current_pe.map(|p| format!("{p:.1}x")).unwrap_or_else(|| "N/A".into())
    );
    if let Some(f) = &s.latest_10k {
        println!("Latest 10-K ({}): {}", f.filing_date, f.url);
    }
    println!("\n{:>6} {:>12} {:>12} {:>8} {:>12}", "FY", "Sales($M)", "NetInc($M)", "NPM", "FCF($M)");
    for yr in &s.annual_history {
        let fcf = yr.fcf_m.map(|v| format!("{v:.0}")).unwrap_or_else(|| "N/A".into());
        println!(
            "{:>6} {:>12.0} {:>12.0} {:>7.1}% {:>12}",
            yr.fiscal_year, yr.sales_m, yr.net_income_m, yr.net_profit_margin * 100.0, fcf
        );
    }
}

fn print_dcf(ticker: &str, v: &Valuation, g: &SensitivityGrid) {
    println!("=== {ticker} | {}-Year Equity DCF ===", v.horizon);
    println!("Current Price:       {:>10.2}", v.current_price);
    println!("Fair Value / Share:  {:>10.2}  ({:+.1}%)", v.fair_value_per_share, v.upside_pct * 100.0);
    println!("Margin of Safety:    {:>10}", fmt_opt_pct(v.margin_of_safety_pct));
    println!("Implied IRR:         {:>10}  (hurdle {:.1}%)", fmt_opt_pct(v.implied_irr), v.discount_rate * 100.0);
    println!("Market-Implied CAGR: {:>10}", fmt_opt_pct(v.market_implied_sales_cagr));

    println!("\n{:>4} {:>12} {:>8} {:>8} {:>12} {:>12} {:>12}", "Yr", "Sales", "Growth", "NPM", "NetInc", "FCF", "PV(FCF)");
    for p in &v.projections {
        println!(
            "{:>4} {:>12.2} {:>7.1}% {:>7.1}% {:>12.2} {:>12.2} {:>12.2}",
            p.year, p.sales, p.sales_growth * 100.0, p.net_profit_margin * 100.0, p.net_income, p.fcf, p.pv_fcf
        );
    }
    println!("\nPV(FCF): {:.2} | PV(Terminal): {:.2} | Fair Equity: {:.2}", v.pv_fcf_total, v.pv_terminal_value, v.fair_equity_value);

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
        assert!(parse_schedule("npm", "bad").is_err());

        let s = build_schedule(&[0.10, 0.08], &[0.25], None).unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(s[1].net_profit_margin, 0.25);

        assert!(build_schedule(&[0.1, 0.2], &[0.1, 0.2, 0.3], None).is_err());
        assert!(build_schedule(&[0.1, 0.2], &[0.25], Some(5)).is_err());
    }
}
