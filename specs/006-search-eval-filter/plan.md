# Implementation Plan: Search and Evaluation Filtering

**Branch**: `006-search-eval-filter` | **Date**: 2026-03-03 | **Spec**: [spec.md](file:///home/bog/Documents/llm-earnings-report/specs/006-search-eval-filter/spec.md)
**Input**: Feature specification from `/specs/006-search-eval-filter/spec.md`

**Note**: This template is filled in by the `/speckit.plan` command. See `.specify/templates/plan-template.md` for the execution workflow.

## Summary

This functionality significantly reduces user payload noise by dynamically filtering lists (Filings, Predictions). It additionally modifies the SQL `get_evaluation` aggregations natively, securing calculation accuracy isolated deliberately to strictly the chosen predictor prompt.

## Technical Context

**Language/Version**: Python 3.12+ (Pydantic v2, Polars)  
**Primary Dependencies**: yfinance, edgar, OpenRouter, httpx, polars, pydantic  
**Frontend Framework**: Svelte + TypeScript
**Storage**: SQLite local proxy cache  
**Testing**: pytest (Mandatory)  
**Quality**: ruff (check & format)  
**Target Platform**: Linux/Unix  
**Performance Goals**: Client-side filtering > Server-side filtering to maintain instant search functionality for listed subsets.
**Constraints**: Deep module interfaces.  
**Scale/Scope**: ~1k rows visualized smoothly.

## Constitution Check

_GATE: Must pass before Phase 0 research. Re-check after Phase 1 design._

- [x] **Data Integrity**: Are market hours handled correctly? (N/A)
- [x] **LLM Resilience**: Does the code handle non-JSON or malformed LLM output? (N/A)
- [x] **Local-First**: Are all artifact/data steps persisted to disk? (SQL queries used, purely proxy)
- [x] **Ousterhout Principles**: Is the interface shallow? Is complexity pulled down? (Database takes the query parameter, logic encapsulates filtering internally).
- [x] **Errors**: Are errors defined out of existence (defaults, internal normalization)? (Defaults used to secure initial payload requests safely without parameter).
- [x] **Quality**: Are `pytest` and `ruff` configured/planned?
- [x] **End-to-End Verification**: Are you verifying the changes end-to-end to prevent silent failures?

## Project Structure

### Documentation (this feature)

```text
specs/006-search-eval-filter/
├── plan.md              # This file (/speckit.plan command output)
├── research.md          # Phase 0 output (/speckit.plan command)
├── data-model.md        # Phase 1 output (/speckit.plan command)
├── quickstart.md        # Phase 1 output (/speckit.plan command)
├── contracts/           # Phase 1 output (/speckit.plan command)
└── tasks.md             # Phase 2 output (/speckit.tasks command - NOT created by /speckit.plan)
```

### Source Code (repository root)

```text
backend/
├── app.py
├── db.py                 # Query `WHERE p.prompt_id = ?` injection.
└── schema.py

frontend/
├── src/routes/
│   ├── filings/+page.svelte
│   ├── predictions/+page.svelte
│   └── evaluation/+page.svelte
├── src/lib/api.ts        # Endpoint bindings.
└── src/lib/types.ts
```

**Structure Decision**: Extending existing SvelteKit router templates to include standard input fields wrapped dynamically with `$derived` arrays. Modifying the Fast API layer interface explicitly in Python modules.

## Complexity Tracking

> **Fill ONLY if Constitution Check has violations that must be justified**

| Violation | Why Needed | Simpler Alternative Rejected Because |
| --------- | ---------- | ------------------------------------ |
| N/A       |            |                                      |
