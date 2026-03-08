<!--
Sync Impact Report:
- Version change: 1.2.2 -> 1.2.3
- List of modified principles:
    - [PRINCIPLE_1_NAME] -> Data Integrity (Temporal Precision)
    - [PRINCIPLE_2_NAME] -> LLM Resilience
    - [PRINCIPLE_3_NAME] -> Local-First Traceability
    - [PRINCIPLE_4_NAME] -> Deep Modules (Ousterhout)
    - [PRINCIPLE_5_NAME] -> Define Errors Out of Existence
    - [PRINCIPLE_6_NAME] -> Reproducibility
    - [PRINCIPLE_7_NAME] -> End-to-End Verification (Added)
- Added sections: Version Control (Autonomous Commits)
- Removed sections: N/A
- Templates requiring updates:
    - .specify/templates/plan-template.md
    - .specify/templates/spec-template.md
    - .specify/templates/tasks-template.md
- Follow-up TODOs: N/A
- Amendments:
    - 1.2.1: Removed OpenAI, switched to OpenRouter-only for simplicity.
    - 1.2.2: Added requirement to always verify new logic works end-to-end to prevent silent integration failures.
    - 1.2.3: Added rule that AI/LLM agent can commit and push code periodically.
-->

# BSA Chart Earnings Benchmark Constitution

## Core Principles

### I. Data Integrity (Temporal Precision)

Strict handling of market hours for return calculations. We must distinguish between PRE_MARKET and POST_MARKET filings to ensure returns are calculated against the correct baseline price.
**Rationale**: In financial applications, a 1-day offset can lead to completely invalid signal analysis.

### II. LLM Resilience

Structured extraction and fallback handling for varied LLM outputs. Code must handle markdown-wrapped JSON, partial completions, and models that do not support native JSON mode.
**Rationale**: Model behavior is non-deterministic; the system must be robust to format shifts.

### III. Local-First Traceability

All raw data, intermediate filings, and LLM predictions must be persisted to disk in a structured format (e.g., `predictions/{ticker}/{accession_no}_{model}.json`).
**Rationale**: Enables auditability, reproducible research, and avoids redundant API costs.

### IV. Deep Modules (Ousterhout)

Design interfaces to be simple while pulling complexity downwards. Focus on information hiding. Modules should provide powerful functionality through a simple "shallow" interface.
**Rationale**: Reduces cognitive load for developers and makes the system easier to maintain and evolve.

### V. Define Errors Out of Existence

Design APIs and data flows so that error cases are naturally avoided or handled internally rather than forced upon the caller. Use sensible defaults and internal normalization.
**Rationale**: Leads to cleaner code and fewer edge cases in higher-level logic.

### VI. Reproducibility

Configuration-driven runs with deterministic caching. Any run can be recreated given the same `config.py` and local data state.
**Rationale**: Essential for benchmark scientific rigor.

### VII. End-to-End Verification

Always manually test or verify that newly added logic is working end-to-end to avoid silent failures, missing environment variables, or unexpected integration issues.
**Rationale**: Unit tests and type checking do not catch all integration or runtime configuration issues.

## Technology Stack

### Backend

- **Language**: Python (utilizing Polars for data processing, Pydantic for validation).
- **Data**: SEC EDGAR via `edgar` library.
- **LLM**: OpenRouter API.

### Testing/QA

- **Framework**: `pytest` for all unit and integration tests.
- **Formatting/Linting**: `ruff` (both `ruff check` and `ruff format`).

### Frontend (if applicable)

- **Framework**: Svelte with TypeScript.
- **UI Components**: Svelte-Shadcn.

## Development Workflow

### Quality Gates

- **TDD**: New core logic should be accompanied by `pytest` cases.
- **Linting**: No code is merged unless `ruff check .` passes.
- **Formatting**: Consistent style via `ruff format .` is mandatory.

### Documentation

- **Ousterhout Style**: Comments should explain "why" (the non-obvious) rather than "what".
- **Deep Interfaces**: Prioritize simple, powerful APIs over many small, shallow ones.

### Version Control

- **Autonomous Commits**: The AI/LLM agent is permitted and encouraged to proactively commit and push code to the repository from time to time, acting as an autonomous pair programmer.

## Governance

This constitution supersedes all other informal practices. Amendments require a version bump and a Sync Impact Report update.

**Version**: 1.2.3 | **Ratified**: 2026-03-01 | **Last Amended**: 2026-03-08
