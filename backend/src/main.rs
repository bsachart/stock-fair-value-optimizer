use std::process::ExitCode;

use clap::{Arg, ArgAction, Command};
use serde::Serialize;

use fairvalue::dcf::{
    Assumptions, CompanyBaseline, DEFAULT_DISCOUNT_RATE, DEFAULT_FCF_CONVERSION, SensitivityAxis,
    SensitivityGrid, Valuation, YearAssumption, evaluate, sensitivity_grid,
};

#[derive(Serialize)]
struct CliOutput {
    ticker: String,
    valuation: Valuation,
    sensitivity: SensitivityGrid,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("error: {msg}");
            ExitCode::FAILURE
        }
    }
}

fn build_cli() -> Command {
    Command::new("fairvalue")
        .about("Compute deterministic equity DCF fair value over an N-year horizon")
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

fn run() -> Result<(), String> {
    let matches = build_cli().get_matches();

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
    let sensitivity = build_default_sensitivity(&company, &assumptions)?;

    if matches.get_flag("json") {
        let payload = CliOutput {
            ticker,
            valuation,
            sensitivity,
        };
        let rendered = serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?;
        println!("{rendered}");
    } else {
        print_report(&ticker, &valuation, &sensitivity);
    }

    Ok(())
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

/// Resolve scalar or per-year schedules into paired `YearAssumption` entries.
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
        let sales_growth = if growths.len() == 1 {
            growths[0]
        } else {
            growths[i]
        };
        let net_profit_margin = if margins.len() == 1 {
            margins[0]
        } else {
            margins[i]
        };
        out.push(YearAssumption {
            sales_growth,
            net_profit_margin,
        });
    }
    Ok(out)
}

/// Build a 5x5 grid centered on the user's average sales growth (+/- 2% steps)
/// and exit multiple (+/- 2x steps, clamped >= 1x).
fn build_default_sensitivity(
    company: &CompanyBaseline,
    assumptions: &Assumptions,
) -> Result<SensitivityGrid, String> {
    let avg_growth = assumptions.years.iter().map(|y| y.sales_growth).sum::<f64>()
        / assumptions.years.len() as f64;
    let growth_steps: Vec<f64> = [-0.04, -0.02, 0.0, 0.02, 0.04]
        .iter()
        .map(|delta| (avg_growth + delta).max(-0.90))
        .collect();

    let base_mult = assumptions.exit_multiple;
    let mult_step = (base_mult * 0.15).max(1.0).round();
    let multiple_steps: Vec<f64> = [-2.0, -1.0, 0.0, 1.0, 2.0]
        .iter()
        .map(|k| (base_mult + k * mult_step).max(0.0))
        .collect();

    sensitivity_grid(
        company,
        assumptions,
        SensitivityAxis::SalesGrowth,
        &growth_steps,
        SensitivityAxis::ExitMultiple,
        &multiple_steps,
    )
    .map_err(|e| e.to_string())
}

fn print_report(ticker: &str, val: &Valuation, grid: &SensitivityGrid) {
    println!("=== {ticker} | {}-Year Equity DCF ===", val.horizon);
    println!(
        "Current Price:          {:>10.2}",
        val.current_price
    );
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
        Some(cagr) => println!("Market-Implied CAGR:    {:>9.1}%  (sales/yr priced in)", cagr * 100.0),
        None => println!("Market-Implied CAGR:           N/A"),
    }

    println!("\nProjections (discount={:.1}%, FCF/NI={:.0}%, exit P/E={:.1}x):",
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
