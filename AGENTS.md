# Project Rules

Local US equity fair-value tool: one Rust binary (`backend/`) paired with a Svelte SPA (`frontend/`).

## Tech Stack

- **Backend (`backend/`)**: Rust (`edition = "2024"`), `clap`, `serde`, `serde_json`, `thiserror`, Axum (HTTP API + static assets), SQLite (persistence).
- **Frontend (`frontend/`)**: Svelte + TypeScript + Vite SPA.
- **Type sharing**: Rust `serde` structs are the single source of truth. Export TypeScript definitions directly with `ts-rs` (no `.proto` files, no hand-duplicated TS interfaces).
- **Data sources**: Free SEC EDGAR JSON APIs (`data.sec.gov`) and Yahoo Finance market quotes.
- **Qualitative analysis**: Performed directly by Gemini in Antigravity, never via OpenRouter or a backend LLM SDK.

## Engineering Boundaries

- **Zero LLM arithmetic**: Rust (`backend/src/dcf.rs`) executes all DCF, reverse-DCF, IRR, and sensitivity calculations.
- **Deep modules**: Keep module boundaries small (`edgar`, `dcf`, `store`, `server`). Reject shallow pass-through wrappers.
- **No spec-driven ceremony**: Do not add `specs/`, `.specify/`, or boilerplate planning folders.
- **Use installed skills**: Apply `software-design`, `code-quality`, `precise-writing`, `anti-ai-writing`, and `peer-review`.

## Verification Commands

Run these checks after modifying Rust code:

```bash
cargo test --manifest-path backend/Cargo.toml
cargo clippy --manifest-path backend/Cargo.toml --all-targets -- -D warnings
cargo check --manifest-path backend/Cargo.toml --no-default-features --features wasm --lib
```
