use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};
use serde::Serialize;

use fairvalue::dcf::{
    Assumptions, CompanyBaseline, SensitivityGrid, Valuation, YearAssumption, default_sensitivity,
    evaluate,
};
use fairvalue::edgar::{CompanySnapshot, fetch_snapshot};
use fairvalue::server::{AppState, build_router};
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
    #[arg(long, default_value_t = 0.10, allow_hyphen_values = true)]
    discount_rate: f64,
    #[arg(long, default_value_t = 1.0, allow_hyphen_values = true)]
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
        Err(msg) => {
            eprintln!("error: {msg}");
            ExitCode::FAILURE
        }
    }
}

async fn run(cli: Cli) -> Result<(), String> {
    match cli.command {
        Cmd::Dcf(args) => run_dcf(args),
        Cmd::Fetch { ticker, db, json } => run_fetch(&ticker, &db, json).await,
        Cmd::ImportAnalysis { ticker, file, db } => run_import(&ticker, &file, &db),
        Cmd::Serve { port, db, static_dir } => run_serve(port, &db, static_dir).await,
    }
}

fn run_dcf(args: DcfArgs) -> Result<(), String> {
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

    let valuation = evaluate(&company, &assumptions).map_err(|e| e.to_string())?;
    let sensitivity = default_sensitivity(&company, &assumptions).map_err(|e| e.to_string())?;
    let ticker = args.ticker.to_uppercase();

    if args.json {
        let out = serde_json::to_string_pretty(&DcfCliOutput { ticker, valuation, sensitivity })
            .map_err(|e| e.to_string())?;
        println!("{out}");
    } else {
        print_dcf(&ticker, &valuation, &sensitivity);
    }
    Ok(())
}

async fn run_fetch(ticker: &str, db: &Path, json: bool) -> Result<(), String> {
    let snapshot = fetch_snapshot(ticker, &sec_user_agent())
        .await
        .map_err(|e| e.to_string())?;
    let store = Store::open(db).map_err(|e| e.to_string())?;
    store.save_snapshot(&snapshot).map_err(|e| e.to_string())?;
    if store.get_analysis(&snapshot.ticker).map_err(|e| e.to_string())?.is_none() {
        store
            .save_analysis(&TickerAnalysis::default_from_snapshot(&snapshot, 5))
            .map_err(|e| e.to_string())?;
    }

    if json {
        println!("{}", serde_json::to_string_pretty(&snapshot).map_err(|e| e.to_string())?);
    } else {
        print_snapshot(&snapshot);
    }
    Ok(())
}

fn run_import(ticker: &str, file: &Path, db: &Path) -> Result<(), String> {
    let raw = std::fs::read_to_string(file).map_err(|e| format!("read {}: {e}", file.display()))?;
    let input: AnalysisInput = serde_json::from_str(&raw).map_err(|e| format!("invalid JSON: {e}"))?;

    let store = Store::open(db).map_err(|e| e.to_string())?;
    let snap = store
        .get_snapshot(ticker)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("ticker `{}` not found; run `fairvalue fetch` first", ticker.to_uppercase()))?;

    let val = evaluate(&snap.baseline(), &input.assumptions).map_err(|e| e.to_string())?;
    let analysis = TickerAnalysis::from_input(snap.ticker.clone(), input);
    store.save_analysis(&analysis).map_err(|e| e.to_string())?;

    println!(
        "Saved {} ({}) -> Fair Value {:.2} vs {:.2} ({:+.1}%)",
        snap.ticker, analysis.input.source, val.fair_value_per_share, val.current_price, val.upside_pct * 100.0
    );
    Ok(())
}

async fn run_serve(port: u16, db: &Path, static_dir: PathBuf) -> Result<(), String> {
    let store = Store::open(db).map_err(|e| e.to_string())?;
    let app = build_router(AppState::new(store, sec_user_agent()), Some(static_dir.clone()));
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|e| format!("bind {addr}: {e}"))?;

    println!("fairvalue listening on http://{addr} (db: {}, static: {})", db.display(), static_dir.display());
    axum::serve(listener, app).await.map_err(|e| e.to_string())
}

fn sec_user_agent() -> String {
    std::env::var("SEC_USER_AGENT")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| "FairValueApp dev@example.com".to_string())
}

fn parse_schedule(flag: &str, raw: &str) -> Result<Vec<f64>, String> {
    raw.split(',')
        .map(|s| s.trim().parse::<f64>().map_err(|_| format!("invalid float `{}` in --{flag}", s.trim())))
        .collect()
}

fn build_schedule(growths: &[f64], margins: &[f64], years: Option<usize>) -> Result<Vec<YearAssumption>, String> {
    let n = match (growths.len(), margins.len()) {
        (1, 1) => years.unwrap_or(5),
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
    println!("Price: {:.2} {} | Shares: {:.1}M | Market Cap: ${:.0}M", s.current_price, s.currency, s.diluted_shares_m, s.market_cap_m);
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
        println!("{:>6} {:>12.0} {:>12.0} {:>7.1}% {:>12}", yr.fiscal_year, yr.sales_m, yr.net_income_m, yr.net_profit_margin * 100.0, fcf);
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
        println!("{:>4} {:>12.2} {:>7.1}% {:>7.1}% {:>12.2} {:>12.2} {:>12.2}",
            p.year, p.sales, p.sales_growth * 100.0, p.net_profit_margin * 100.0, p.net_income, p.fcf, p.pv_fcf);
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
