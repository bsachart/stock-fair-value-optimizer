use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Arg, ArgAction, ArgMatches, Command};
use serde::Serialize;

use fairvalue::dcf::{
    Assumptions, CompanyBaseline, DEFAULT_DISCOUNT_RATE, DEFAULT_FCF_CONVERSION, SensitivityGrid,
    Valuation, YearAssumption, default_sensitivity, evaluate,
};
use fairvalue::edgar::{CompanySnapshot, fetch_snapshot};
use fairvalue::server::{AppState, UpdateAnalysisRequest, build_router};
use fairvalue::store::{Store, TickerAnalysis};

const DEFAULT_DB_PATH: &str = "data/fairvalue.db";
const DEFAULT_STATIC_DIR: &str = "frontend/dist";

#[derive(Serialize)]
struct DcfCliOutput {
    ticker: String,
    valuation: Valuation,
    sensitivity: SensitivityGrid,
}

#[tokio::main]
async fn main() -> ExitCode {
    let _ = dotenvy::dotenv();
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("error: {msg}");
            ExitCode::FAILURE
        }
    }
}

fn build_cli() -> Command {
    Command::new("fairvalue")
        .about("US equity DCF fair-value CLI, SEC EDGAR fetcher, and local web UI server")
        .subcommand_required(true)
        .arg_required_else_help(true)
        .subcommand(build_dcf_cmd())
        .subcommand(build_fetch_cmd())
        .subcommand(build_import_analysis_cmd())
        .subcommand(build_serve_cmd())
}

fn build_dcf_cmd() -> Command {
    Command::new("dcf")
        .about("Compute deterministic equity DCF fair value from explicit numbers")
        .arg(
            Arg::new("ticker")
                .long("ticker")
                .default_value("STOCK")
                .help("Ticker or label shown in output"),
        )
        .arg(
            Arg::new("sales")
                .long("sales")
                .required(true)
                .value_parser(clap::value_parser!(f64))
                .help("Current annual sales (same unit scale as --shares)"),
        )
        .arg(
            Arg::new("shares")
                .long("shares")
                .required(true)
                .value_parser(clap::value_parser!(f64))
                .help("Diluted shares outstanding (same unit scale as --sales)"),
        )
        .arg(
            Arg::new("price")
                .long("price")
                .required(true)
                .value_parser(clap::value_parser!(f64))
                .help("Current share price"),
        )
        .arg(
            Arg::new("years")
                .short('n')
                .long("years")
                .value_parser(clap::value_parser!(usize))
                .help("Forecast horizon N in years (default: 5, or inferred from schedules)"),
        )
        .arg(
            Arg::new("sales_growth")
                .long("sales-growth")
                .required(true)
                .allow_hyphen_values(true)
                .help("Annual sales growth as decimal (e.g. 0.08 or comma list 0.10,0.09,0.08)"),
        )
        .arg(
            Arg::new("npm")
                .long("npm")
                .required(true)
                .allow_hyphen_values(true)
                .help("Net profit margin as decimal (e.g. 0.25 or comma list 0.24,0.25,0.26)"),
        )
        .arg(
            Arg::new("exit_multiple")
                .long("exit-multiple")
                .required(true)
                .value_parser(clap::value_parser!(f64))
                .help("Year-N P/E exit multiple applied to Year-N net income"),
        )
        .arg(
            Arg::new("discount_rate")
                .long("discount-rate")
                .default_value("0.10")
                .allow_hyphen_values(true)
                .value_parser(clap::value_parser!(f64))
                .help("Annual discount rate as decimal (default: 0.10)"),
        )
        .arg(
            Arg::new("fcf_conversion")
                .long("fcf-conversion")
                .default_value("1.0")
                .allow_hyphen_values(true)
                .value_parser(clap::value_parser!(f64))
                .help("FCF / Net Income ratio (default: 1.0)"),
        )
        .arg(
            Arg::new("json")
                .long("json")
                .action(ArgAction::SetTrue)
                .help("Output valuation and sensitivity grid as JSON"),
        )
}

fn build_fetch_cmd() -> Command {
    Command::new("fetch")
        .about("Fetch SEC EDGAR fundamentals and Yahoo Finance price, and save to SQLite")
        .arg(
            Arg::new("ticker")
                .required(true)
                .help("US stock ticker (for example, AAPL)"),
        )
        .arg(
            Arg::new("db")
                .long("db")
                .default_value(DEFAULT_DB_PATH)
                .help("Path to SQLite database"),
        )
        .arg(
            Arg::new("json")
                .long("json")
                .action(ArgAction::SetTrue)
                .help("Print the fetched snapshot as JSON"),
        )
}

fn build_import_analysis_cmd() -> Command {
    Command::new("import-analysis")
        .about("Import prefilled assumptions and tailwinds/headwinds JSON for a fetched ticker")
        .arg(Arg::new("ticker").required(true).help("US stock ticker"))
        .arg(
            Arg::new("file")
                .long("file")
                .required(true)
                .help("Path to JSON file matching UpdateAnalysisRequest"),
        )
        .arg(
            Arg::new("db")
                .long("db")
                .default_value(DEFAULT_DB_PATH)
                .help("Path to SQLite database"),
        )
}

fn build_serve_cmd() -> Command {
    Command::new("serve")
        .about("Start the local Axum JSON API and Svelte UI server")
        .arg(
            Arg::new("port")
                .long("port")
                .default_value("3000")
                .value_parser(clap::value_parser!(u16))
                .help("TCP port to listen on"),
        )
        .arg(
            Arg::new("db")
                .long("db")
                .default_value(DEFAULT_DB_PATH)
                .help("Path to SQLite database"),
        )
        .arg(
            Arg::new("static_dir")
                .long("static-dir")
                .default_value(DEFAULT_STATIC_DIR)
                .help("Directory containing compiled Svelte static assets"),
        )
}

async fn run() -> Result<(), String> {
    let matches = build_cli().get_matches();
    match matches.subcommand() {
        Some(("dcf", sub)) => run_dcf(sub),
        Some(("fetch", sub)) => run_fetch(sub).await,
        Some(("import-analysis", sub)) => run_import_analysis(sub),
        Some(("serve", sub)) => run_serve(sub).await,
        _ => Err("unknown subcommand".to_string()),
    }
}

fn run_dcf(matches: &ArgMatches) -> Result<(), String> {
    let ticker = matches
        .get_one::<String>("ticker")
        .expect("has default")
        .to_uppercase();
    let company = CompanyBaseline {
        current_sales: *matches.get_one::<f64>("sales").expect("required"),
        diluted_shares: *matches.get_one::<f64>("shares").expect("required"),
        current_price: *matches.get_one::<f64>("price").expect("required"),
    };

    let growth_vals = parse_schedule(
        "sales-growth",
        matches.get_one::<String>("sales_growth").expect("required"),
    )?;
    let npm_vals = parse_schedule("npm", matches.get_one::<String>("npm").expect("required"))?;
    let explicit_years = matches.get_one::<usize>("years").copied();

    let years = build_year_schedule(&growth_vals, &npm_vals, explicit_years)?;
    let exit_multiple = *matches.get_one::<f64>("exit_multiple").expect("required");
    let discount_rate = matches
        .get_one::<f64>("discount_rate")
        .copied()
        .unwrap_or(DEFAULT_DISCOUNT_RATE);
    let fcf_conversion = matches
        .get_one::<f64>("fcf_conversion")
        .copied()
        .unwrap_or(DEFAULT_FCF_CONVERSION);

    let assumptions = Assumptions {
        years,
        exit_multiple,
        discount_rate,
        fcf_conversion,
    };

    let valuation = evaluate(&company, &assumptions).map_err(|e| e.to_string())?;
    let sensitivity = default_sensitivity(&company, &assumptions).map_err(|e| e.to_string())?;

    if matches.get_flag("json") {
        let payload = DcfCliOutput {
            ticker,
            valuation,
            sensitivity,
        };
        let rendered = serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?;
        println!("{rendered}");
    } else {
        print_dcf_report(&ticker, &valuation, &sensitivity);
    }
    Ok(())
}

async fn run_fetch(matches: &ArgMatches) -> Result<(), String> {
    let ticker = matches.get_one::<String>("ticker").expect("required");
    let db_path = PathBuf::from(matches.get_one::<String>("db").expect("has default"));
    let user_agent = resolve_sec_user_agent();

    let snapshot = fetch_snapshot(ticker, &user_agent)
        .await
        .map_err(|e| e.to_string())?;

    let store = Store::open(&db_path).map_err(|e| e.to_string())?;
    store.save_snapshot(&snapshot).map_err(|e| e.to_string())?;
    if store
        .get_analysis(&snapshot.ticker)
        .map_err(|e| e.to_string())?
        .is_none()
    {
        let default_analysis = TickerAnalysis::default_from_snapshot(&snapshot, 5);
        store
            .save_analysis(&default_analysis)
            .map_err(|e| e.to_string())?;
    }

    if matches.get_flag("json") {
        let rendered = serde_json::to_string_pretty(&snapshot).map_err(|e| e.to_string())?;
        println!("{rendered}");
    } else {
        print_snapshot_summary(&snapshot);
    }
    Ok(())
}

fn run_import_analysis(matches: &ArgMatches) -> Result<(), String> {
    let ticker = matches
        .get_one::<String>("ticker")
        .expect("required")
        .trim()
        .to_uppercase();
    let file_path = PathBuf::from(matches.get_one::<String>("file").expect("required"));
    let db_path = PathBuf::from(matches.get_one::<String>("db").expect("has default"));

    let raw = std::fs::read_to_string(&file_path)
        .map_err(|e| format!("failed to read `{}`: {e}", file_path.display()))?;
    let req: UpdateAnalysisRequest =
        serde_json::from_str(&raw).map_err(|e| format!("invalid analysis JSON: {e}"))?;

    let store = Store::open(&db_path).map_err(|e| e.to_string())?;
    let snapshot = store
        .get_snapshot(&ticker)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("ticker `{ticker}` not found in DB; run `fairvalue fetch {ticker}` first"))?;

    let valuation = evaluate(&snapshot.baseline(), &req.assumptions).map_err(|e| e.to_string())?;
    let analysis = TickerAnalysis {
        ticker: snapshot.ticker.clone(),
        updated_at: chrono::Utc::now().to_rfc3339(),
        source: req.source,
        assumptions: req.assumptions,
        prefilled_assumptions: req.prefilled_assumptions,
        sales_growth_notes: req.sales_growth_notes,
        npm_notes: req.npm_notes,
        exit_multiple_notes: req.exit_multiple_notes,
        market_pricing_summary: req.market_pricing_summary,
    };
    store.save_analysis(&analysis).map_err(|e| e.to_string())?;

    println!(
        "Saved analysis for {} (source: {}) -> Fair Value: {:.2} vs Price: {:.2} ({:+.1}%)",
        snapshot.ticker,
        analysis.source,
        valuation.fair_value_per_share,
        valuation.current_price,
        valuation.upside_pct * 100.0
    );
    Ok(())
}

async fn run_serve(matches: &ArgMatches) -> Result<(), String> {
    let port = *matches.get_one::<u16>("port").expect("has default");
    let db_path = PathBuf::from(matches.get_one::<String>("db").expect("has default"));
    let static_dir = PathBuf::from(matches.get_one::<String>("static_dir").expect("has default"));
    let user_agent = resolve_sec_user_agent();

    let store = Store::open(&db_path).map_err(|e| e.to_string())?;
    let state = AppState::new(store, user_agent);
    let app = build_router(state, Some(static_dir.clone()));

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|e| format!("failed to bind {addr}: {e}"))?;

    println!(
        "fairvalue listening on http://{addr} (db: {}, static: {})",
        db_path.display(),
        static_dir.display()
    );
    axum::serve(listener, app)
        .await
        .map_err(|e| format!("server error: {e}"))
}

fn resolve_sec_user_agent() -> String {
    std::env::var("SEC_USER_AGENT")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| "FairValueApp dev@example.com".to_string())
}

fn parse_schedule(flag: &str, raw: &str) -> Result<Vec<f64>, String> {
    let values: Result<Vec<f64>, String> = raw
        .split(',')
        .map(|part| {
            let trimmed = part.trim();
            trimmed
                .parse::<f64>()
                .map_err(|_| format!("invalid float `{trimmed}` in --{flag}"))
        })
        .collect();
    let values = values?;
    if values.is_empty() {
        return Err(format!("--{flag} must contain at least one value"));
    }
    Ok(values)
}

fn build_year_schedule(
    growths: &[f64],
    margins: &[f64],
    explicit_years: Option<usize>,
) -> Result<Vec<YearAssumption>, String> {
    let inferred = match (growths.len(), margins.len()) {
        (1, 1) => explicit_years.unwrap_or(5),
        (g, 1) => g,
        (1, m) => m,
        (g, m) if g == m => g,
        (g, m) => {
            return Err(format!(
                "--sales-growth has {g} values but --npm has {m} values; provide matching lengths or a single scalar"
            ));
        }
    };

    if let Some(n) = explicit_years
        && n != inferred
    {
        return Err(format!(
            "--years={n} conflicts with schedule length {inferred}"
        ));
    }
    if inferred == 0 {
        return Err("--years must be at least 1".to_string());
    }

    let mut out = Vec::with_capacity(inferred);
    for i in 0..inferred {
        out.push(YearAssumption {
            sales_growth: if growths.len() == 1 {
                growths[0]
            } else {
                growths[i]
            },
            net_profit_margin: if margins.len() == 1 {
                margins[0]
            } else {
                margins[i]
            },
        });
    }
    Ok(out)
}

fn print_snapshot_summary(snap: &CompanySnapshot) {
    println!("=== {} ({}) | CIK {} ===", snap.ticker, snap.company_name, snap.cik);
    println!(
        "Price: {:.2} {}  |  Diluted Shares: {:.1}M  |  Market Cap: ${:.0}M",
        snap.current_price, snap.currency, snap.diluted_shares_m, snap.market_cap_m
    );
    println!(
        "Latest Sales: ${:.0}M  |  NPM: {:.1}%  |  Median FCF/NI: {:.0}%  |  P/E: {}",
        snap.current_sales_m,
        snap.latest_npm * 100.0,
        snap.median_fcf_conversion * 100.0,
        snap.current_pe
            .map(|pe| format!("{pe:.1}x"))
            .unwrap_or_else(|| "N/A".to_string())
    );
    if let Some(cagr) = snap.historical_sales_cagr {
        println!("Historical Sales CAGR: {:+.1}%", cagr * 100.0);
    }
    if let Some(filing) = &snap.latest_10k {
        println!("Latest 10-K ({}): {}", filing.filing_date, filing.url);
    }
    println!("\nAnnual History ($M):");
    println!(
        "{:>6} {:>12} {:>12} {:>8} {:>12} {:>8}",
        "FY", "Sales", "Net Inc", "NPM", "FCF", "FCF/NI"
    );
    for yr in &snap.annual_history {
        let fcf_str = yr
            .fcf_m
            .map(|v| format!("{v:.0}"))
            .unwrap_or_else(|| "N/A".to_string());
        let conv_str = yr
            .fcf_conversion
            .map(|v| format!("{:.0}%", v * 100.0))
            .unwrap_or_else(|| "N/A".to_string());
        println!(
            "{:>6} {:>12.0} {:>12.0} {:>7.1}% {:>12} {:>8}",
            yr.fiscal_year,
            yr.sales_m,
            yr.net_income_m,
            yr.net_profit_margin * 100.0,
            fcf_str,
            conv_str
        );
    }
}

fn print_dcf_report(ticker: &str, val: &Valuation, grid: &SensitivityGrid) {
    println!("=== {ticker} | {}-Year Equity DCF ===", val.horizon);
    println!("Current Price:          {:>10.2}", val.current_price);
    println!(
        "Fair Value / Share:     {:>10.2}  ({:+.1}% vs current)",
        val.fair_value_per_share,
        val.upside_pct * 100.0
    );
    match val.margin_of_safety_pct {
        Some(mos) => println!("Margin of Safety:       {:>9.1}%", mos * 100.0),
        None => println!("Margin of Safety:              N/A"),
    }
    match val.implied_irr {
        Some(irr) => println!(
            "Implied IRR at Price:   {:>9.1}%  (hurdle: {:.1}%)",
            irr * 100.0,
            val.discount_rate * 100.0
        ),
        None => println!("Implied IRR at Price:          N/A"),
    }
    match val.market_implied_sales_cagr {
        Some(cagr) => println!(
            "Market-Implied CAGR:    {:>9.1}%  (sales/yr priced in)",
            cagr * 100.0
        ),
        None => println!("Market-Implied CAGR:           N/A"),
    }

    println!(
        "\nProjections (discount={:.1}%, FCF/NI={:.0}%, exit P/E={:.1}x):",
        val.discount_rate * 100.0,
        val.fcf_conversion * 100.0,
        val.exit_multiple
    );
    println!(
        "{:>4} {:>12} {:>8} {:>8} {:>12} {:>12} {:>12}",
        "Year", "Sales", "Growth", "NPM", "Net Inc", "FCF", "PV(FCF)"
    );
    for p in &val.projections {
        println!(
            "{:>4} {:>12.2} {:>7.1}% {:>7.1}% {:>12.2} {:>12.2} {:>12.2}",
            p.year,
            p.sales,
            p.sales_growth * 100.0,
            p.net_profit_margin * 100.0,
            p.net_income,
            p.fcf,
            p.pv_fcf
        );
    }
    println!(
        "\nPV(FCF Total):          {:>12.2}  ({:.1}%)",
        val.pv_fcf_total,
        share_pct(val.pv_fcf_total, val.fair_equity_value)
    );
    println!(
        "Terminal Value (Yr {}):  {:>12.2}  -> PV: {:>12.2}  ({:.1}%)",
        val.horizon,
        val.terminal_value,
        val.pv_terminal_value,
        share_pct(val.pv_terminal_value, val.fair_equity_value)
    );
    println!("Fair Equity Value:      {:>12.2}", val.fair_equity_value);

    println!("\nSensitivity: Fair Value / Share (Sales Growth rows x Exit P/E cols)");
    print!("{:>10}", "Growth\\PE");
    for col in &grid.col_values {
        print!(" {:>9.1}x", col);
    }
    println!();
    for (r_idx, row_val) in grid.row_values.iter().enumerate() {
        print!("{:>9.1}%", row_val * 100.0);
        for cell in &grid.fair_values[r_idx] {
            print!(" {:>10.2}", cell);
        }
        println!();
    }
}

fn share_pct(part: f64, total: f64) -> f64 {
    if total.abs() < 1e-12 {
        0.0
    } else {
        (part / total) * 100.0
    }
}
