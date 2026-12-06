# Project Rules

Local & static US equity Present Equity Value & Portfolio Optimizer: one Rust crate (`backend/`, compiled natively or to WebAssembly) paired with a Svelte SPA (`frontend/`).

## Tech Stack

- **Backend (`backend/`)**: Rust (`edition = "2024"`), `clap`, `serde`, `serde_json`, `thiserror`, stateless Axum proxy (`POST /api/fetch/{ticker}`, `/api/dcf/evaluate`, `/api/portfolio/optimize`, static assets), and `wasm-bindgen` for GitHub Pages. No database—browser `localStorage` + JSON Export/Import handles all persistence.
- **Frontend (`frontend/`)**: Svelte 5 + TypeScript + Vite SPA.
- **Type sharing**: Rust `serde` structs are the single source of truth. Export TypeScript definitions directly with `ts-rs` (no `.proto` files, no hand-duplicated TS interfaces).
- **Data sources**: Free SEC EDGAR JSON APIs (`data.sec.gov`) and Yahoo Finance market quotes.
- **Qualitative analysis**: Performed directly by Gemini in Antigravity, never via OpenRouter or a backend LLM SDK.

## Engineering Boundaries

- **Zero LLM arithmetic**: Rust (`backend/src/dcf.rs`, `backend/src/portfolio.rs`) executes all DCF, sensitivity, and portfolio optimization math (natively and via WASM).
- **Deep modules**: Keep module boundaries small (`edgar`, `dcf`, `portfolio`, `server`, `wasm`). Reject shallow pass-through wrappers.
- **No spec-driven ceremony**: Do not add `specs/`, `.specify/`, or boilerplate planning folders.
- **Use installed skills**: Apply `software-design`, `code-quality`, `precise-writing`, `anti-ai-writing`, and `peer-review`.

## Verification Commands

Run these checks after modifying Rust code:

```bash
cargo test --manifest-path backend/Cargo.toml
cargo clippy --manifest-path backend/Cargo.toml --all-targets -- -D warnings
cargo check --manifest-path backend/Cargo.toml --no-default-features --features wasm --lib
```
