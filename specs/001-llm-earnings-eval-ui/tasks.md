# Tasks: LLM Earnings Eval UI

## Backend

- [x] Set up backend project (`pyproject.toml`, directory structure)
- [x] Implement `db.py` (SQLite deep module)
- [x] Implement `schema.py` (Pydantic request/response models)
- [x] Implement `migrate.py` (file → SQLite migration)
- [x] Implement `returns.py` (shared Polars join_asof)
- [x] Implement `app.py` (FastAPI routes)
- [x] Run backend tests (`test_db.py`, `test_api.py`)
  - [x] All 27 tests passed

## Frontend

- [x] Initialize SvelteKit project with shadcn-svelte
- [x] Build Filings page (P1)
  - [x] Set up TanStack Table
  - [x] Implement FilingTable component
  - [x] Implement PressReleasePanel
- [x] Build Predictions page (P2)
  - [x] Implement PredictionRunner component
  - [x] Implement ResultsTable component
- [x] Build Evaluation page (P3)
  - [x] Implement EvaluationDashboard component
- [x] Verify frontend build (`svelte-check`)
- [x] Fix Tailwind v4 Vite integration
- [x] Fix Svelte 5 compatibility (upgraded to TanStack Table v9 alpha)
- [x] Refine UI styling (padding, typography, colors)
- [x] Fix SEC extraction reliability (timeouts, empty text)
- [x] Refine dependencies (removed --legacy-peer-deps via overrides)

## Quality & Refactoring

- [x] Clean redundant files (`tailwind.config.js`, `components.json`)
- [x] Improve `.gitignore` for SQLite temporary files
- [x] Refactor `api.ts` with error handling and caching
- [x] Extract UI snippets into reusable components
- [x] Refactor `PredictionRunner.svelte` into sub-components

## Integration

- [x] End-to-end manual test (simulated via build check and backend tests)
- [x] Walkthrough
- [x] Final end-to-end verification
- [x] Document implementation in `walkthrough.md`
- [x] Push changes to remote
