# Tasks: Prompt Management and Comparison

**Input**: Design documents from `/specs/003-prompt-management/`
**Prerequisites**: plan.md (required), spec.md, research.md, data-model.md, contracts/

**Tests**: `pytest` and `ruff` are MANDATORY. All core logic must have failing tests written BEFORE implementation (TDD).

**Organization**: Tasks are grouped by user story to enable independent implementation and testing of each story.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: Which user story this task belongs to (e.g., US1, US2, US3)
- Include exact file paths in descriptions

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Project initialization and basic structure

- [ ] T001 Update Pydantic data models for Prompts (`PromptRecord`, `ComparisonRunResult`) in `backend/schema.py`
- [ ] T002 Implement SQLite schema migration (UUIDs, name, content_length) in `backend/db.py`

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Core infrastructure that MUST be complete before ANY user story can be implemented

**⚠️ CRITICAL**: No user story work can begin until this phase is complete

- [ ] T003 Implement clone-on-edit and explicit naming CRUD logic for Prompts in `backend/db.py`
- [ ] T004 Implement R² calculation logic in `backend/db.py` or new service module
- [ ] T005 Test core DB functions with pytest in `backend/tests/test_db.py`

**Checkpoint**: Foundation ready - DB supports UUID prompts and R² queries.

---

## Phase 3: User Story 1 - Create and Edit Prompts (Priority: P1) 🎯 MVP

**Goal**: Researchers can create, list, and edit prompt templates with clone-on-edit versioning.

**Independent Test**: I can navigate to `/prompts`, create a new prompt, see it in a list, and editing it creates a new prompt entry rather than overwriting historical predictions.

### Implementation for User Story 1

- [ ] T006 [US1] Implement `/api/prompts` endpoints (GET, POST, PUT, DELETE) in `backend/app.py`
- [ ] T007 [P] [US1] Add Prompt API methods to frontend in `frontend/src/lib/api.ts`
- [ ] T008 [US1] Create basic Prompts routing page in `frontend/src/routes/prompts/+page.svelte`
- [ ] T009 [US1] Implement prompt creation form and listing table in `frontend/src/routes/prompts/+page.svelte`

**Checkpoint**: At this point, the Prompts CRUD interface is functional and testable independently.

---

## Phase 4: User Story 2 - Compare Prompt Performance (Priority: P1)

**Goal**: Select two prompts, run them against same models/filings, and trigger a comparison API request.

**Independent Test**: I can select two different prompts from the Prediction interface and the system queries the backend to run and evaluate both.

### Implementation for User Story 2

- [ ] T010 [US2] Implement `/api/predictions/compare` endpoint in `backend/app.py`
- [ ] T011 [P] [US2] Add compare API method to frontend in `frontend/src/lib/api.ts`
- [ ] T012 [US2] Add dual prompt selector UI in `frontend/src/routes/predictions/+page.svelte`
- [ ] T013 [US2] Update frontend state to send `prompt_a_id` and `prompt_b_id` via `PredictionRunner` in `frontend/src/lib/components/PredictionRunner.svelte`

**Checkpoint**: The frontend can now request side-by-side prompt comparisons and receive the payload.

---

## Phase 5: User Story 3 - Visual Performance Delta (Priority: P2)

**Goal**: Clear visual metric of which prompt performed better using R² and prediction errors.

**Independent Test**: The comparison view cleanly shows R² for both prompts and highlights the prompt with the lower absolute error.

### Implementation for User Story 3

- [ ] T014 [US3] Update visual comparison card component in `frontend/src/lib/components/ComparisonCard.svelte`
- [ ] T015 [US3] Highlight winning prompt per-prediction and display aggregated R² in `frontend/src/lib/components/ComparisonCard.svelte`

**Checkpoint**: All user stories should now be independently functional.

---

## Phase 6: Polish & Cross-Cutting Concerns

**Purpose**: Improvements that affect multiple user stories

- [ ] T016 Write endpoint integration tests for `/api/prompts` and `/api/predictions/compare` in `backend/tests/test_evaluation.py`
- [ ] T017 Validate `ruff check .` && `ruff format .` compliance across codebase
- [ ] T018 Test edge case: deleting a prompt that has existing predictions

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: Start immediately
- **Foundational (Phase 2)**: Depends on Phase 1
- **User Stories**: Depend on Phase 2, can run sequentially or in parallel.

### User Story Dependencies

- **User Story 1**: Independent CRUD.
- **User Story 2**: Needs User Story 1 (requires existing prompts).
- **User Story 3**: Needs User Story 2 (requires comparison payload).

## Parallel Example: User Story 1 & 2

```bash
# Frontend and Backend parallel execution
Task: "Add Prompt API methods to frontend in frontend/src/lib/api.ts"
Task: "Implement /api/prompts endpoints in backend/app.py"
```
