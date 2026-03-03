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

- [ ] **Data Integrity**: Are market hours handled correctly?
- [ ] **LLM Resilience**: Does the code handle non-JSON or malformed LLM output?
- [ ] **Local-First**: Are all artifact/data steps persisted to disk?
- [ ] **Ousterhout Principles**: Is the interface shallow? Is complexity pulled down?
- [ ] **Errors**: Are errors defined out of existence (defaults, internal normalization)?
- [ ] **Quality**: Are `pytest` and `ruff` configured/planned?
- [ ] **End-to-End Verification**: Are you verifying the changes end-to-end to prevent silent failures?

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
# [REMOVE IF UNUSED] Option 1: Single project (DEFAULT)
src/
├── models/
├── services/
├── cli/
└── lib/

tests/
├── contract/
├── integration/
└── unit/

# [REMOVE IF UNUSED] Option 2: Web application (when "frontend" + "backend" detected)
backend/
├── src/
│   ├── models/
│   ├── services/
│   └── api/
└── tests/

frontend/
├── src/
│   ├── components/
│   ├── pages/
│   └── services/
└── tests/

# [REMOVE IF UNUSED] Option 3: Mobile + API (when "iOS/Android" detected)
api/
└── [same as backend above]

ios/ or android/
└── [platform-specific structure: feature modules, UI flows, platform tests]
```

**Structure Decision**: [Document the selected structure and reference the real
directories captured above]

## Complexity Tracking

> **Fill ONLY if Constitution Check has violations that must be justified**

| Violation                  | Why Needed         | Simpler Alternative Rejected Because |
| -------------------------- | ------------------ | ------------------------------------ |
| [e.g., 4th project]        | [current need]     | [why 3 projects insufficient]        |
| [e.g., Repository pattern] | [specific problem] | [why direct DB access insufficient]  |
