# Implementation Plan: [FEATURE]

**Branch**: `[###-feature-name]` | **Date**: [DATE] | **Spec**: [link]
**Input**: Feature specification from `/specs/[###-feature-name]/spec.md`

**Note**: This template is filled in by the `/speckit.plan` command. See `.specify/templates/plan-template.md` for the execution workflow.

## Summary

Implement prompt deduplication checking at the SQLite database layer to prevent redundant prompts, returning HTTP 409 Conflicts. Overhaul the prompt editing UI to use a full-size Shadcn Dialog/Sheet, providing engineers ample space to draft complex inputs. Improve duplicate error visibility by pointing users to the existing conflict.

## Technical Context

<!--
  ACTION REQUIRED: Replace the content in this section with the technical details
  for the project. The structure here is presented in advisory capacity to guide
  the iteration process.
-->

**Language/Version**: Python 3.12+ (Pydantic v2, Polars)  
**Primary Dependencies**: yfinance, edgar, OpenRouter, httpx, polars, pydantic  
**Storage**: Local JSON cache (predictions/, filings/)  
**Testing**: pytest (Mandatory)  
**Quality**: ruff (check & format)  
**Target Platform**: Linux/Unix  
**Project Type**: CLI / Data Analysis Pipeline / Svelte UI  
**Performance Goals**: Deterministic caching, <1s prediction lookup  
**Constraints**: Market-aware temporal precision, LLM Resilience  
**Scale/Scope**: 10+ tickers, multiple LLM models, benchmark rigor

## Constitution Check

_GATE: Must pass before Phase 0 research. Re-check after Phase 1 design._

- [x] **Data Integrity**: Are market hours handled correctly? (Yes, unchanged)
- [x] **LLM Resilience**: Does the code handle non-JSON or malformed LLM output? (Yes, unchanged)
- [x] **Local-First**: Are all artifact/data steps persisted to disk? (Yes, unchanged)
- [x] **Ousterhout Principles**: Is the interface shallow? Is complexity pulled down? (Yes, validation pushed down to db layer)
- [x] **Errors**: Are errors defined out of existence (defaults, internal normalization)? (Yes, duplicate prompt whitespace explicitly stripped)
- [x] **Quality**: Are `pytest` and `ruff` configured/planned? (Frontend checks apply)
- [x] **End-to-End Verification**: Are you verifying the changes end-to-end to prevent silent failures? (Yes, workflow dictates manual test of duplicate catching)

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

```text
backend/
├── app.py
├── db.py
└── schema.py

frontend/
├── src/
│   ├── routes/prompts/
│   └── lib/components/
```

**Structure Decision**: Modifying SQLite queries in backend (`db.py`), tweaking endpoints (`app.py`), and reworking the prompt editing sidebar component in the frontend UI into a `Dialog` or `Sheet`.
