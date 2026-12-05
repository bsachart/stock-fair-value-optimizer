# LLM Stock Fair Value

Estimate the fair value of US stocks with human-controlled assumptions, LLM research assistance, deterministic Rust math, and a Svelte UI.

## How It Works

1. **Fetch verified fundamentals**: Rust pulls historical financials and latest 10-K text from SEC EDGAR (`data.sec.gov`) and the latest share price from Yahoo Finance.
2. **Compute what the market is pricing**: Rust runs a deterministic reverse DCF to find the annual sales growth rate implied by today's share price.
3. **Prefill assumptions with Gemini in Antigravity**: Antigravity reads the historical financials, market-implied growth, and 10-K excerpts (Business, Risk Factors, MD&A). It prefills N-year assumptions and lists concrete tailwinds and headwinds for each driver.
4. **Adjust and value in the UI or CLI**: You review the headwinds and tailwinds, edit the three core assumptions, and inspect Fair Value per Share, Margin of Safety, Implied IRR, and sensitivity tables.

The LLM never performs arithmetic. Rust computes every financial number deterministically.

## Valuation Model

### Parameters
- `N`: Forecast horizon in years (default: `5`).
- `r`: Discount rate / required annual equity return (default: `10%`).
- Baseline sales start from **TTM** (latest 4 contiguous SEC `10-Q`/`10-K` quarters) when available, falling back to the latest annual `10-K`.

### Four Drivers (Prefilled, Auto-Saved on Edit)
1. **Sales growth (`g_1 .. g_N`)**: Annual revenue growth for each forecast year.
2. **Net profit margin (`npm_1 .. npm_N`)**: Net income as a percentage of sales (drives Year-`N` exit earnings).
3. **FCF margin (`fcf_1 .. fcf_N`)**: Free Cash Flow as a percentage of sales (decoupled from NPM so capital-intensive companies never divide by near-zero net income).
4. **Exit multiple (`M`)**: Year-`N` P/E multiple applied to projected Year-`N` Net Income.

### Formulas (Levered-Equity DCF)

For each year `t` from `1` to `N`:

```text
Sales_t       = Sales_{t-1} * (1 + g_t)
NetIncome_t   = Sales_t * npm_t
FCF_t         = Sales_t * fcf_t
PV(FCF_t)     = FCF_t / (1 + r)^t
```

At Year `N`:

```text
TerminalValue_N    = NetIncome_N * M
PV(TerminalValue)  = TerminalValue_N / (1 + r)^N
FairEquityValue    = sum(PV(FCF_1..N)) + PV(TerminalValue)
FairValuePerShare  = FairEquityValue / DilutedShares
```

Because Net Income, levered FCF, and Exit P/E are equity-level, this formula values equity directly at cost of equity `r`. Current Market Cap, Total Debt, Cash & Short-Term Investments, Enterprise Value (`Market Cap + Debt - Cash`), and Implied Fair EV are plotted alongside for leverage context.

### What the Market Is Pricing (Reverse DCF)

Rust solves deterministically for two market-implied numbers:
- **Implied Sales CAGR**: The constant annual sales growth rate over `N` years that sets `FairValuePerShare == CurrentPrice` (holding NPM, FCF margin, exit multiple, and `r` fixed).
- **Implied IRR**: The annualized return earned if you buy at `CurrentPrice` and your projected cash flows and exit value occur.

## Architecture

Single Rust binary (CLI + embedded Axum HTTP server + SQLite) paired with a static Svelte SPA.

```text
.
├── backend/                 # Rust crate (`fairvalue`)
│   └── src/
│       ├── main.rs          # CLI (`dcf`, `fetch`, `serve`)
│       ├── edgar.rs         # SEC EDGAR JSON API + 10-K excerpts + Yahoo quote -> Snapshot
│       ├── dcf.rs           # Pure deterministic DCF, Reverse DCF, IRR, sensitivity grid
│       ├── store.rs         # SQLite persistence for snapshots, agent notes, and human overrides
│       └── server.rs        # Axum JSON API + static Svelte asset serving
└── frontend/                # Svelte SPA (Vite + TypeScript)
    └── src/                 # Interactive assumptions editor, cash-flow chart, sensitivity grid
```

### Deep Module Boundaries
- `edgar`: Hides SEC CIK lookup, XBRL tag fallback, TTM/annual alignment, and 10-K section extraction behind one `fetch_snapshot(ticker)` call.
- `dcf`: Pure functions with zero I/O. Takes `(Snapshot, Assumptions)` and returns `Valuation`.
- `store`: Hides SQLite schema and queries behind save/load methods for snapshots, Antigravity-generated analyses, and valuation runs.

## Quick Start

### 1. Build the Svelte UI

```bash
cd frontend
npm install
npm run build
```

### 2. Run the Rust CLI or Web UI

```bash
# Fetch live SEC EDGAR 10-K financials + Yahoo price for a ticker
cargo run --manifest-path backend/Cargo.toml -- fetch AAPL

# Start the local web UI + JSON API on http://127.0.0.1:3000
cargo run --manifest-path backend/Cargo.toml -- serve --port 3000

# Run a standalone DCF calculation from the terminal
cargo run --manifest-path backend/Cargo.toml -- dcf \
  --ticker AAPL --sales 391000 --shares 15400 --price 225 \
  --years 5 --sales-growth 0.08 --npm 0.26 --fcf-margin 0.25 --exit-multiple 22

# Import Gemini/Antigravity prefilled assumptions and tailwinds/headwinds JSON
cargo run --manifest-path backend/Cargo.toml -- import-analysis AAPL --file analysis.json
```

### 3. Verify and Export TypeScript Types

```bash
cargo test --manifest-path backend/Cargo.toml
cargo clippy --manifest-path backend/Cargo.toml --all-targets -- -D warnings
cd frontend && npm run check && npm run build
```

Running `cargo test` automatically regenerates TypeScript types from Rust `serde` structs into `frontend/src/lib/types/` via `ts-rs`.

## Configuration

Set this environment variable in `.env` (see `.env.example`):
- `SEC_USER_AGENT`: Contact string required by SEC EDGAR (for example, `FairValueApp you@example.com`).

No LLM API key is required in the backend when running analysis through Gemini in Antigravity.
