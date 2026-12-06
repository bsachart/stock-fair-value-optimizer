# Stock Fair Value Optimizer

Estimate the **Present Equity Value** of US stocks against their **Market Cap** with human-controlled assumptions, deterministic Rust DCF math, free SEC EDGAR filings, and a single-page Svelte UI.

## Try It Online

**Live Web Interface (GitHub Pages):** [https://bsachart.github.io/stock-fair-value-optimizer/](https://bsachart.github.io/stock-fair-value-optimizer/)

- Runs the exact Rust DCF engine ([dcf.rs](backend/src/dcf.rs)) directly in your browser via **WebAssembly**.
- Watchlist snapshots (`RDDT`, `AAPL`, `INTC`, `MSFT`, `NVDA`, `GOOGL`, `META`, `AMZN`) refresh automatically via GitHub Actions from SEC EDGAR and Yahoo Finance.
- Your assumption edits and qualitative notes auto-save in browser `localStorage`.

Run locally with `fairvalue serve` to fetch **any** US ticker on demand—both local and GitHub Pages persist your snapshots, assumptions, notes, and portfolio settings in browser `localStorage` (with one-click **Export / Import JSON** backup).

---

## How It Works

1. **Fetch verified fundamentals**: Rust pulls up to 5 years of quarterly (`10-Q`) and annual (`10-K`) financials plus balance-sheet Cash & Debt from SEC EDGAR (`data.sec.gov`) and live market pricing from Yahoo Finance.
2. **Model in one unified Financial Model**: Set uniform rates in the **All Years** column (slider or input) or override any individual year (`2027..2031`) directly on the same row, with **TTM** right beside Year 1.
3. **Compare Present Equity Value vs. Market Cap**: Inspect `PV(FCF) + PV(Terminal Value)`, qualitative tailwinds/headwinds, the Annual Sales & FCF chart, the `Sales Growth × Exit P/E` sensitivity matrix, Enterprise Value & Debt, and 5-year Historical SEC filings.
4. **Optional qualitative research**: Use Gemini in Antigravity to read SEC filings and import structured assumptions and tailwinds/headwinds via `fairvalue import-analysis`. The LLM never performs arithmetic—Rust computes every valuation number deterministically.

---

## Valuation Model (Levered-Equity DCF)

### Parameters
- `N`: Forecast horizon in years (`1–15`, default `5`).
- `r`: Discount rate / required annual return (default `10%`).
- `M`: Year-`N` Exit P/E multiple applied to projected Year-`N` Net Income (default `15x`).
- Baseline sales start from **TTM** (latest 4 contiguous SEC `10-Q`/`10-K` quarters) when available, falling back to the latest annual `10-K`.

### Operating Drivers (Per-Year or Uniform, Auto-Saved)
1. **Sales Growth (`g_1 .. g_N`)**: Annual revenue growth for each forecast year (default `0%` for new tickers).
2. **Net Profit Margin (`npm_1 .. npm_N`)**: Net income as a percentage of sales (default: latest quarterly NPM; drives Year-`N` terminal earnings).
3. **FCF Margin (`fcf_1 .. fcf_N`)**: Free Cash Flow as a percentage of sales (default: `NPM / 4`; decoupled from NPM so capital-intensive companies never divide by near-zero net income).

### Formulas

For each year `t` from `1` to `N`:

```text
Sales_t       = Sales_{t-1} * (1 + g_t)
NetIncome_t   = Sales_t * npm_t
FCF_t         = Sales_t * fcf_t
PV(FCF_t)     = FCF_t / (1 + r)^t
```

At Year `N`:

```text
TerminalValue_N      = NetIncome_N * M
PV(TerminalValue)    = TerminalValue_N / (1 + r)^N
PresentEquityValue   = sum(PV(FCF_1..N)) + PV(TerminalValue)
```

Current Market Cap, Total Debt, Cash & Short-Term Investments, and Enterprise Value (`Market Cap + Debt - Cash`) are shown alongside for balance-sheet context.

---

## Architecture

Single Rust crate (`backend/`) compiled either as a stateless native binary (CLI + Axum SEC/Yahoo proxy + static SPA server) or as WebAssembly (`dcf.rs` + `portfolio.rs`) for GitHub Pages, paired with a Svelte 5 + TypeScript SPA (`frontend/`) persisted in browser `localStorage`.

```text
.
├── .github/workflows/
│   └── deploy-pages.yml     # Fetches watchlist, compiles Rust -> WASM, deploys GitHub Pages
├── backend/                 # Rust crate (`fairvalue`, zero database)
│   └── src/
│       ├── main.rs          # CLI (`dcf`, `fetch`, `export-static`, `serve`)
│       ├── edgar.rs         # SEC EDGAR XBRL JSON (5Y 10-Q/10-K + cash/debt) & Yahoo Finance quote
│       ├── dcf.rs           # Pure deterministic DCF & sensitivity grid (native + WASM)
│       ├── portfolio.rs     # Two-stage Tangency + Target Vol + CML/Kelly optimizer (native + WASM)
│       ├── wasm.rs          # WebAssembly entry points (`--no-default-features --features wasm`)
│       └── server.rs        # Stateless Axum API proxy + static Svelte asset serving
└── frontend/                # Svelte 5 + Vite + TypeScript SPA
    └── src/
        ├── App.svelte       # Single-page Valuation & Portfolio (WIP) switcher + Export/Import JSON
        └── lib/
            ├── api.ts       # Unified localStorage persistence + local HTTP / WASM compute transport
            ├── types/       # Auto-generated from Rust `serde` structs via `ts-rs`
            └── components/  # FinancialModel, ProjectionChart, SensitivityTable, CapitalStructureCard, PortfolioPage, FrontierChart
```

---

## Quick Start (Local Mode — Fetch Any US Ticker)

### 1. Configure SEC EDGAR User-Agent

Create `.env` from `.env.example` and set your contact string (required by SEC EDGAR):

```bash
cp .env.example .env
# SEC_USER_AGENT="StockFairValueOptimizer you@example.com"
```

### 2. Build the Svelte UI

```bash
cd frontend
npm install
npm run build
```

### 3. Run the Web UI or CLI

```bash
# Start the stateless local web UI + API proxy on http://127.0.0.1:3000
cargo run --manifest-path backend/Cargo.toml -- serve --port 3000

# Fetch live SEC EDGAR 10-Q/10-K financials + Yahoo Finance quote to stdout
cargo run --manifest-path backend/Cargo.toml -- fetch RDDT

# Run a standalone DCF calculation from the terminal
cargo run --manifest-path backend/Cargo.toml -- dcf \
  --ticker AAPL --sales 391000 --shares 15400 --price 225 \
  --years 5 --sales-growth 0.08 --npm 0.26 --fcf-margin 0.20 --exit-multiple 15

# Export static JSON snapshots (used by GitHub Pages workflow)
cargo run --manifest-path backend/Cargo.toml -- export-static \
  --tickers RDDT,AAPL,INTC,MSFT --out frontend/public/data
```

---

## GitHub Pages Deployment

The workflow in [.github/workflows/deploy-pages.yml](.github/workflows/deploy-pages.yml) builds and deploys automatically on push to `main`, on weekday mornings, or on manual dispatch:

1. In your GitHub repo, open **Settings → Pages → Build and deployment** and set **Source** to **GitHub Actions**.
2. *(Optional)* Add a repository variable `SEC_USER_AGENT` under **Settings → Secrets and variables → Actions → Variables** with your contact email (e.g. `StockFairValueOptimizer you@example.com`).
3. Edit `DEFAULT_WATCHLIST` in `.github/workflows/deploy-pages.yml` (or pass custom tickers via **Actions → Deploy to GitHub Pages → Run workflow**) to customize the hosted watchlist.

---

## Verification

```bash
cargo test --manifest-path backend/Cargo.toml
cargo clippy --manifest-path backend/Cargo.toml --all-targets -- -D warnings
cd frontend && npm run check && npm run build
```

Running `cargo test` automatically regenerates TypeScript definitions from Rust `serde` structs into `frontend/src/lib/types/` via `ts-rs`.
