# Implementation Plan: LLM Earnings Evaluation UI

**Branch**: `001-llm-earnings-eval-ui` | **Date**: 2026-03-02 | **Status**: Implemented | **Spec**: [spec.md](file:///home/bog/Documents/llm-earnings-report/specs/001-llm-earnings-eval-ui/spec.md)  
**Input**: Feature specification from `/specs/001-llm-earnings-eval-ui/spec.md`

## Summary

Build a Svelte + FastAPI application for fetching SEC earnings filings, running LLM return predictions via OpenRouter, and comparing model accuracy. The existing Python scripts (`fetch.py`, `predict.py`, `returns.py`, etc.) are wrapped in a FastAPI backend with SQLite persistence. The Svelte frontend provides a browsable filings table, prediction runner, and evaluation dashboard.

## Technical Context

**Language/Version**: Python 3.11+ (Pydantic v2, Polars), TypeScript (Svelte)  
**Primary Dependencies**: fastapi, uvicorn, yfinance, edgar, httpx, polars, pydantic, openai (backend); SvelteKit, shadcn-svelte, TypeScript (frontend)  
**Storage**: SQLite (local, single file)  
**Testing**: pytest (backend)  
**Quality**: ruff (check & format)  
**Target Platform**: Linux/Unix (local development tool)  
**Project Type**: Web application (Svelte frontend + Python FastAPI backend)  
**Performance Goals**: Deterministic caching, <1s reads from SQLite  
**Constraints**: Market-aware temporal precision, LLM Resilience, no redundant API calls  
**Scale/Scope**: 10+ tickers, multiple LLM models, benchmark rigor

## Constitution Check

_GATE: Must pass before Phase 0 research. Re-check after Phase 1 design._

- [x] **Data Integrity**: Market hours handled via `earnings_time` (PRE/POST) with correct baseline price selection in `returns.py`. Migrated to SQLite with same logic.
- [x] **LLM Resilience**: Existing fallback parsing in `predict.py` (markdown extraction, JSON-mode fallback) carried forward. Models that fail are logged, not fatal.
- [x] **Local-First**: All data persisted to SQLite. No data lost on restart. Predictions cached by (filing × model × prompt).
- [x] **Ousterhout Principles**: Backend `db.py` is a deep module — simple interface (`upsert_filing`, `get_predictions`, etc.) hiding all SQL. Frontend uses clean API client.
- [x] **Errors**: SEC fetch errors surfaced as non-fatal per-ticker messages. LLM parse failures logged with raw response preserved. Missing price data = null returns.
- [x] **Quality**: pytest for backend, ruff for linting/formatting.

## Project Structure

### Documentation (this feature)

```text
specs/001-llm-earnings-eval-ui/
├── plan.md              # This file
├── research.md          # Phase 0: technology decisions
├── data-model.md        # Phase 1: SQLite schema
├── quickstart.md        # Phase 1: setup & run guide
└── contracts/
    └── api.md           # Phase 1: REST API contract
```

### Source Code (repository root)

```text
backend/
├── app.py               # FastAPI application & route definitions
├── db.py                # SQLite database module (deep module)
├── migrate.py           # One-time migration from file-based storage
├── config.py            # Reused from root (or imported)
├── fetch.py             # Adapted from root fetch.py + save.py
├── predict.py           # Adapted from root predict.py
├── returns.py           # Adapted from root returns.py
├── prompt.py            # Adapted from root prompt.py
├── schema.py            # Pydantic models (extended from root)
├── paths.py             # Reused from root
├── pyproject.toml       # Dependencies + ruff config
└── tests/
    ├── test_db.py       # Database CRUD tests
    ├── test_api.py      # API endpoint tests (httpx TestClient)
    └── test_eval.py     # Evaluation metric computation tests

frontend/
├── package.json
├── svelte.config.js
├── src/
│   ├── routes/
│   │   ├── +layout.svelte
│   │   ├── +page.svelte          # Filings view (P1)
│   │   ├── predictions/
│   │   │   └── +page.svelte      # Predictions view (P2)
│   │   └── evaluation/
│   │       └── +page.svelte      # Evaluation view (P3)
│   ├── lib/
│   │   ├── api.ts                # API client (typed fetch wrappers)
│   │   └── types.ts              # TypeScript types matching API
│   └── components/
│       ├── FilingsTable.svelte
│       ├── PressReleasePanel.svelte
│       ├── PredictionRunner.svelte
│       ├── ResultsTable.svelte
│       └── EvaluationDashboard.svelte
└── static/
```

**Structure Decision**: Web application layout with separate `backend/` and `frontend/` directories. Existing root-level Python scripts are adapted (not copied verbatim) into the backend package. The root scripts remain for standalone CLI use.

## Complexity Tracking

No constitution violations — no entries needed.
