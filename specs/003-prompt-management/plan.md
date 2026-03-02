# Implementation Plan: [FEATURE]

**Branch**: `[###-feature-name]` | **Date**: [DATE] | **Spec**: [link]
**Input**: Feature specification from `/specs/[###-feature-name]/spec.md`

**Note**: This template is filled in by the `/speckit.plan` command. See `.specify/templates/plan-template.md` for the execution workflow.

## Summary

[Extract from feature spec: primary requirement + technical approach from research]

## Technical Context

<!--
  ACTION REQUIRED: Replace the content in this section with the technical details
  for the project. The structure here is presented in advisory capacity to guide
  the iteration process.
-->

**Language/Version**: Python 3.12+ (Pydantic v2, Polars)  
**Primary Dependencies**: OpenRouter, polars, pydantic, sqlite3
**Storage**: Local SQLite `earnings.db` (Adding schema migration for `prompts` table UUIDs, names, length)
**Testing**: pytest (Mandatory)  
**Quality**: ruff (check & format)  
**Target Platform**: Linux/Unix  
**Project Type**: SvelteKit Frontend / FastAPI Backend
**Performance Goals**: R² calculation <100ms
**Constraints**: Deep Modules (abstract R² math from API endpoints), Local-First Traceability (save new prompts as UUIDs in DB for clone-on-edit history mapping)
**Scale/Scope**: Arbitrary subsets of filings and models for A/B Prompt testing

## Constitution Check

_GATE: Must pass before Phase 0 research. Re-check after Phase 1 design._

- [x] **Data Integrity**: Are market hours handled correctly? (N/A for prompt CRUD; existing comparisons rely on it)
- [x] **LLM Resilience**: Does the code handle non-JSON or malformed LLM output? (Yes, prompt must reiterate JSON schema instructions intrinsically)
- [x] **Local-First**: Are all artifact/data steps persisted to disk? (Yes, all prompts to SQLite via `backend/db.py`)
- [x] **Ousterhout Principles**: Is the interface shallow? Is complexity pulled down? (Yes, R² logic hidden in `backend/db.py` or a dedicated service)
- [x] **Errors**: Are errors defined out of existence (defaults, internal normalization)? (Yes, default prompt names, clone-on-edit automatically drops old ID dependencies)
- [x] **Quality**: Are `pytest` and `ruff` configured/planned? (Yes)

## Project Structure

### Documentation (this feature)

```text
specs/[###-feature]/
├── plan.md              # This file (/speckit.plan command output)
├── research.md          # Phase 0 output (/speckit.plan command)
├── data-model.md        # Phase 1 output (/speckit.plan command)
├── quickstart.md        # Phase 1 output (/speckit.plan command)
├── contracts/           # Phase 1 output (/speckit.plan command)
└── tasks.md             # Phase 2 output (/speckit.tasks command - NOT created by /speckit.plan)
```

### Source Code (repository root)

<!--
  ACTION REQUIRED: Replace the placeholder tree below with the concrete layout
  for this feature. Delete unused options and expand the chosen structure with
  real paths (e.g., apps/admin, packages/something). The delivered plan must
  not include Option labels.
-->

```text
backend/
├── app.py           # New endpoints /prompts & /compare
├── db.py            # SQLite schema changes + query fetching
├── schema.py        # Updated Pydantic models (PromptRecord, ComparisonRunResult)
└── tests/
    └── test_db.py   # Tests for new R² queries & Clone logic

frontend/
├── src/
│   ├── routes/prompts/       # New page for Prompt CRUD
│   ├── routes/predictions/   # Updated with comparison modal/view
│   ├── lib/components/       # Comparison metrics display
│   └── lib/api.ts            # New client calls
```

**Structure Decision**: Web application (FastAPI backend + SvelteKit frontend). Code touches both sides to integrate the prompt management and comparison visualization.

## Complexity Tracking

> **Fill ONLY if Constitution Check has violations that must be justified**

| Violation                  | Why Needed         | Simpler Alternative Rejected Because |
| -------------------------- | ------------------ | ------------------------------------ |
| [e.g., 4th project]        | [current need]     | [why 3 projects insufficient]        |
| [e.g., Repository pattern] | [specific problem] | [why direct DB access insufficient]  |
