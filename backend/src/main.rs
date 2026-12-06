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
use fairvalue::edgar::{CompanySnapshot, fetch_snapshot};
use fairvalue::server::{AppState, TickerWorkspace, build_router};

#[derive(Parser)]
#[command(name = "fairvalue", about = "US equity DCF CLI, SEC EDGAR fetcher, and stateless web UI")]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Compute deterministic equity DCF fair value from explicit numbers.
    Dcf(DcfArgs),
    /// Fetch SEC EDGAR quarterly/annual fundamentals and Yahoo Finance price.
    Fetch {
        ticker: String,
        #[arg(long)]
        json: bool,
    },
    /// Start the stateless local Axum API and Svelte UI server.
    Serve {
        #[arg(long, default_value_t = 3000)]
        port: u16,
        #[arg(long, default_value = "frontend/dist")]
        static_dir: PathBuf,
    },
    /// Export static JSON data (`index.json` + `tickers/*.json`) for GitHub Pages deployment.
    ExportStatic {
        /// Comma-separated watchlist tickers to fetch live.
        #[arg(long, default_value = "RDDT,AAPL,INTC,MSFT,NVDA,GOOGL,META,AMZN")]
        tickers: String,
        #[arg(long, default_value = "frontend/public/data")]
        out: PathBuf,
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
        Cmd::Fetch { ticker, json } => run_fetch(&ticker, json).await,
        Cmd::Serve { port, static_dir } => run_serve(port, static_dir).await,
        Cmd::ExportStatic { tickers, out } => run_export_static(&tickers, &out).await,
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
        println!(
            "{}",
            serde_json::to_string_pretty(&DcfCliOutput {
                ticker,
                valuation,
                sensitivity,
            })?
        );
    } else {
        print_dcf(&ticker, &valuation, &sensitivity);
    }
    Ok(())
}

async fn run_fetch(ticker: &str, json: bool) -> Result<(), Box<dyn Error>> {
    let snapshot = fetch_snapshot(ticker, &sec_user_agent()?).await?;
    if json {
        println!("{}", serde_json::to_string_pretty(&snapshot)?);
    } else {
        print_snapshot(&snapshot);
    }
    Ok(())
}

async fn run_serve(port: u16, static_dir: PathBuf) -> Result<(), Box<dyn Error>> {
    let ua = std::env::var("SEC_USER_AGENT")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let static_opt = static_dir.is_dir().then_some(static_dir);
    let app = build_router(AppState::new(ua.clone()), static_opt.clone());
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = tokio::net::TcpListener::bind(addr).await?;

    println!("Fair Value server listening on http://{addr}");
    if ua.is_none() {
        println!("Note: SEC_USER_AGENT is not set; live fetching is disabled.");
    }
    if static_opt.is_none() {
        println!("Note: frontend/dist not found; run `cd frontend && npm run build` for the UI.");
    }
    axum::serve(listener, app).await?;
    Ok(())
}

async fn run_export_static(tickers_csv: &str, out_dir: &Path) -> Result<(), Box<dyn Error>> {
    let tickers_dir = out_dir.join("tickers");
    std::fs::create_dir_all(&tickers_dir)?;

    let ua = sec_user_agent()?;
    let symbols: Vec<&str> = tickers_csv
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();

    let mut workspaces = Vec::new();
    for (idx, raw) in symbols.iter().enumerate() {
        if idx > 0 {
            // Respect SEC EDGAR rate limits (<= 10 req/s).
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        }
        match fetch_snapshot(raw, &ua).await {
            Ok(snapshot) => match TickerWorkspace::from_snapshot(snapshot) {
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
            },
            Err(err) => eprintln!("warning: failed to fetch {raw}: {err}"),
        }
    }

    if workspaces.is_empty() {
        return Err("no tickers exported; check watchlist or SEC_USER_AGENT".into());
    }

    let mut summaries = Vec::with_capacity(workspaces.len());
    for ws in &workspaces {
        let ticker_file = tickers_dir.join(format!("{}.json", ws.snapshot.ticker));
        std::fs::write(&ticker_file, serde_json::to_string(ws)?)?;
        summaries.push(ws.summary());
    }

    std::fs::write(out_dir.join("index.json"), serde_json::to_string_pretty(&summaries)?)?;
    println!("Wrote {} tickers to {}", summaries.len(), out_dir.display());
    Ok(())
}

fn sec_user_agent() -> Result<String, Box<dyn Error>> {
    std::env::var("SEC_USER_AGENT")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            "SEC_USER_AGENT env var is required (e.g. `FairValueApp you@example.com` in `.env`)"
                .into()
        })
}

fn parse_schedule(name: &str, raw: &str) -> Result<Vec<f64>, String> {
    let vals: Result<Vec<f64>, _> = raw
        .split(',')
        .map(|s| s.trim().parse::<f64>().map_err(|_| format!("invalid `{name}` value: `{s}`")))
        .collect();
    let vals = vals?;
    if vals.is_empty() {
        Err(format!("`{name}` must not be empty"))
    } else {
        Ok(vals)
    }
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
        "Sales ({}): ${:.0}M | NPM: {:.1}% | FCF Margin: {} | P/E: {}",
        s.baseline_period,
        s.current_sales_m,
        s.latest_npm * 100.0,
        fmt_opt_pct(s.latest_fcf_margin),
        s.current_pe.map(|p| format!("{p:.1}x")).unwrap_or_else(|| "N/A".into())
    );
    println!("\nQuarterly History ($M):");
    println!(
        "{:>8} {:>10} {:>10} {:>8} {:>10} {:>8}",
        "Quarter", "Sales", "NetInc", "NPM", "FCF", "FCF%"
    );
    for q in s.quarterly_history.iter().rev() {
        let fcf = q.fcf_m.map(|v| format!("{v:.0}")).unwrap_or_else(|| "N/A".into());
        println!(
            "{:>8} {:>10.0} {:>10.0} {:>7.1}% {:>10} {:>8}",
            q.label,
            q.sales_m,
            q.net_income_m,
            q.net_profit_margin * 100.0,
            fcf,
            fmt_opt_pct(q.fcf_margin)
        );
    }
}

fn print_dcf(ticker: &str, v: &Valuation, g: &SensitivityGrid) {
    println!("=== {ticker} | {}-Year Equity DCF ===", v.horizon);
    println!(
        "Present Equity Val:  {:>10.2}  ({:+.1}% vs market cap)",
        v.fair_equity_value,
        v.upside_pct * 100.0
    );
    println!("PV of FCF:           {:>10.2}  (discount {:.1}%)", v.pv_fcf_total, v.discount_rate * 100.0);
    println!("PV of Terminal Val:  {:>10.2}  (at {:.1}x P/E)", v.pv_terminal_value, v.exit_multiple);

    println!("\n{:>4} {:>12} {:>8} {:>8} {:>8} {:>12} {:>12}", "Yr", "Sales", "Growth", "NPM", "FCF%", "FCF", "PV(FCF)");
    for p in &v.projections {
        println!(
            "{:>4} {:>12.2} {:>7.1}% {:>7.1}% {:>7.1}% {:>12.2} {:>12.2}",
            p.year, p.sales, p.sales_growth * 100.0, p.net_profit_margin * 100.0, p.fcf_margin * 100.0, p.fcf, p.pv_fcf
        );
    }
    println!("\nSensitivity: Present Equity Value (Sales Growth rows x Exit P/E cols):");
    print!("{:>10}", "Growth\\PE");
    for col in &g.multiple_values {
        print!(" {:>9.1}x", col);
    }
    println!();
    for (r, rv) in g.growth_values.iter().enumerate() {
        print!("{:>9.1}%", rv * 100.0);
        for cell in &g.fair_equity_values[r] {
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
        let yrs = build_schedule(&[0.08], &[0.20, 0.22], &[0.15, 0.18], None).unwrap();
        assert_eq!(yrs.len(), 2);
        assert_eq!(yrs[1].sales_growth, 0.08);
        assert_eq!(yrs[1].fcf_margin, 0.18);
        assert!(build_schedule(&[0.05, 0.06], &[0.1, 0.2, 0.3], &[0.1], None).is_err());
    }
}
