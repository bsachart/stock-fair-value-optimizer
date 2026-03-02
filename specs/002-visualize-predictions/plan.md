# Implementation Plan: Visualize LLM Predictions vs. Ground Truth

**Branch**: `002-visualize-predictions` | **Date**: 2026-03-02 | **Spec**: [spec.md](./spec.md)
**Input**: Feature specification from `/specs/002-visualize-predictions/spec.md`

## Summary

This feature transforms the dense, text-heavy earnings evaluation table into a metric-focused visualization tool. It separates the "Predictions" (active running) from "Evaluation" (historical metrics) and introduces comparative visualizations, including side-by-side Predicted vs. Actual return cards, a per-ticker performance timeline, and model leaderboards.

## Technical Context

**Language/Version**: Python 3.12+ (Backend), TypeScript / Svelte 5 (Frontend)
**Primary Dependencies**:

- Backend: FastAPI, Polars, Pydantic, SQLite
- Frontend: Svelte, Tailwind CSS, Svelte-Shadcn, `recharts` (or `layerchart`) for timeline visualization.
  **Storage**: SQLite (`earnings.db`) stores filings and predictions.
  **Testing**: `pytest` for backend logic; Svelte testing library for frontend components.
  **Quality**: `ruff` for backend linting/formatting.
  **Target Platform**: Linux/Unix
  **Project Type**: Web Application (Svelte + FastAPI)
  **Performance Goals**: <500ms for aggregate evaluation queries; smooth chart rendering for 50+ data points.
  **Constraints**: Visual distinction between current session and historical data; color-coded delta emphasis.

## Constitution Check

_GATE: Must pass before Phase 0 research. Re-check after Phase 1 design._

- [x] **Data Integrity**: Handled by existing backend (`returns.py`) which respects market hours.
- [x] **LLM Resilience**: Existing fallback logic in `app.py` handles malformed JSON.
- [x] **Local-First**: Predictions and filings are persisted in `earnings.db`.
- [x] **Ousterhout Principles**: Frontend will move layout logic into deep components, keeping route pages shallow.
- [x] **Errors**: Calculated deltas will default to `null` if ground truth is missing, preventing math errors.
- [x] **Quality**: `pytest` and `ruff` are integrated into the workflow.

## Project Structure

### Documentation (this feature)

```text
specs/002-visualize-predictions/
├── plan.md              # This file
├── research.md          # Phase 0 output
├── data-model.md        # Phase 1 output
├── quickstart.md        # Phase 1 output
├── contracts/           # Phase 1 output
└── tasks.md             # Phase 2 output
```

### Source Code (repository root)

```text
backend/
├── app.py               # Main API entry point (updated with evaluation endpoints)
├── db.py                # Data access (updated for comparison details)
├── schema.py            # Pydantic models (updated with ComparisonResult)
└── tests/               # Integration tests for new endpoints

frontend/
├── src/
│   ├── components/      # New visualization components (Charts, Cards, Leaderboards)
│   ├── routes/
│   │   ├── (index)      # Predictions Tab (Active)
│   │   └── evaluation/  # Evaluation Tab (Historical)
│   └── lib/             # API services and types
└── tests/               # Component unit tests
```

**Structure Decision**: Standard "backend/frontend" split. Adding specific route for evaluation to separate concerns as requested by the user.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
| --------- | ---------- | ------------------------------------ |
| N/A       |            |                                      |
