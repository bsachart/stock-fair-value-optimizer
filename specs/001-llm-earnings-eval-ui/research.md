# Research: LLM Earnings Evaluation UI

**Feature**: 001-llm-earnings-eval-ui  
**Date**: 2026-03-02

## R1: Python Backend Framework

**Decision**: FastAPI  
**Rationale**: Async-native, auto-generates OpenAPI docs, first-class Pydantic integration (already used in the project). Lightweight — adds one dependency without framework bloat. The existing codebase is pure Python scripts; FastAPI wraps them with minimal glue.  
**Alternatives considered**:

- Flask: Mature but sync-only by default, no built-in Pydantic integration.
- Litestar: Good Pydantic support but smaller ecosystem, less familiar.
- Django: Far too heavy for a local tool with 5-6 endpoints.

## R2: SQLite Integration

**Decision**: Use `sqlite3` stdlib directly (no ORM)  
**Rationale**: The data model is simple (3 tables: filings, predictions, prompts). An ORM like SQLAlchemy would be overkill — it adds complexity without proportional benefit. The project principle is "Deep Modules": a thin DB module with `create/read/upsert` functions hides all SQL behind a clean interface. Pydantic models serialize/deserialize the rows.  
**Alternatives considered**:

- SQLAlchemy: Full ORM, adds large dependency chain for a 3-table schema.
- Peewee: Lighter ORM but still an unnecessary abstraction layer here.
- `aiosqlite`: Async SQLite wrapper — considered but FastAPI can run sync DB calls in threadpool via `def` endpoints (no async needed for local SQLite reads/writes).

## R3: Svelte Frontend Setup

**Decision**: SvelteKit with TypeScript, using shadcn-svelte for UI components  
**Rationale**: Constitution mandates "Svelte with TypeScript" and "Svelte-Shadcn". SvelteKit provides routing, SSR (though we'll use SPA mode for a local tool), and dev server out of the box. shadcn-svelte provides accessible, composable UI components that match the premium aesthetic requirement.  
**Alternatives considered**:

- Plain Svelte (no SvelteKit): Possible but loses routing and build tooling for free.
- Vite + Svelte: SvelteKit already uses Vite under the hood.

## R4: Frontend-Backend Communication

**Decision**: REST API over HTTP (JSON)  
**Rationale**: The frontend runs locally alongside the backend. FastAPI auto-generates the OpenAPI schema; the Svelte frontend calls simple fetch endpoints. No need for WebSockets, tRPC, or GraphQL — the interaction pattern is request-response for all operations. Long-running LLM calls can use streaming later if needed.  
**Alternatives considered**:

- WebSockets: Unnecessary for request-response; adds complexity.
- tRPC: TypeScript-specific, doesn't pair naturally with a Python backend.

## R5: Migration from File-Based to SQLite Storage

**Decision**: The backend will migrate existing file-based data (earnings_reports/_.txt, predictions/_.json) into SQLite on first run. New data goes directly to SQLite. File-based format is preserved for backward compatibility but SQLite is the source of truth.  
**Rationale**: The spec requires SQLite for persistence. Existing data (~8 tickers of earning reports, ~4 tickers of predictions) should not be lost. A one-time migration on startup is the simplest path.  
**Alternatives considered**:

- Dual-read (check files then SQLite): Adds complexity, violates single source of truth.
- Manual migration script: Extra step for the user, easy to forget.

## R6: Evaluation Metrics

**Decision**: Start with MAE (1d, 7d) and directional accuracy (1d, 7d). Computed on the fly from the predictions + actual returns in SQLite.  
**Rationale**: These are the simplest meaningful metrics. Computing on the fly is fine for the expected data volume (hundreds of predictions, not millions). No pre-aggregation tables needed.  
**Alternatives considered**:

- Pre-computed materialized views: Unnecessary at this scale.
- More advanced metrics (Sharpe-like, IC): Deferred to future iterations per spec.
