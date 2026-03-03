---
description: 'Task list for Search and Prompt Evaluation Filtering'
---

# Tasks: Search and Prompt Evaluation Filtering

**Input**: Design documents from `/specs/006-search-eval-filter/`
**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/search-api.md, quickstart.md

**Tests**: `pytest` and `ruff` are MANDATORY. All core logic must have failing tests written BEFORE implementation (TDD).

**Organization**: Tasks are grouped by user story to enable independent implementation and testing of each story.

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Project initialization and basic structure

_(There are no shared infrastructure setup tasks needed; extending existing codebase.)_

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Core infrastructure that MUST be complete before ANY user story can be implemented

_(No foundational tasks required.)_

---

## Phase 3: User Story 1 - Search through Filings, Predictions, and Evaluation (Priority: P1) 🎯 MVP

**Goal**: Allow users to filter the lists of filings, predictions, and evaluation metrics using client-side reactive text search inputs.

**Independent Test**: Navigate to each list view, type a keyword, and observe the list reactively shrinking to matched items without a page reload.

### Implementation for User Story 1

- [x] T001 [P] [US1] Add reactive search input and ticker filtering logic to `frontend/src/routes/filings/+page.svelte`
- [x] T002 [P] [US1] Add reactive search input and ticker/model filtering logic to `frontend/src/routes/predictions/+page.svelte`
- [x] T003 [P] [US1] Add reactive search input and model filtering logic to `frontend/src/routes/evaluation/+page.svelte`

**Checkpoint**: At this point, User Story 1 should be fully functional and testable independently

---

## Phase 4: User Story 2 - Filter Evaluations by Specific Prompt (Priority: P1)

**Goal**: Allow users to isolate evaluation metrics to a specific prompt to observe the prompt's true accuracy.

**Independent Test**: Select a specific prompt on the Evaluation screen and see the metrics re-calculated only for predictions utilizing that prompt.

### Tests for User Story 2 (MANDATORY) ⚠️

> **NOTE: Write these tests FIRST, ensure they FAIL before implementation (TDD)**

- [x] T004 [P] [US2] Add backend integration test for prompt filtering on `/api/evaluation` and `/api/evaluation/details` in `backend/tests/test_api.py`

### Implementation for User Story 2

- [x] T005 [P] [US2] Update `get_evaluation` and `get_comparison_details` queries in `backend/db.py` to optionally accept and filter by `prompt_id`
- [x] T006 [US2] Update `/api/evaluation` and `/api/evaluation/details` routes in `backend/app.py` to accept the `prompt_id` query parameter and pass it to DB functions
- [x] T007 [P] [US2] Add `prompt_id` parameter to `getEvaluation` and `getEvaluationDetails` requests in `frontend/src/lib/api.ts`
- [x] T008 [US2] Implement prompt selection dropdown to reactively fetch and display metrics for the selected prompt in `frontend/src/routes/evaluation/+page.svelte`

**Checkpoint**: At this point, User Stories 1 AND 2 should both work independently

---

## Phase 5: Polish & Cross-Cutting Concerns

**Purpose**: Improvements that affect multiple user stories

- [x] T009 [P] Run `ruff check --fix .` and `ruff format .` in `backend/`
- [x] T010 [P] Run SvelteKit formatting and types checks (`npm run check`) in `frontend/`

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: Can start immediately
- **Foundational (Phase 2)**: Depends on Setup
- **User Stories (Phase 3+)**: All depend on Foundational phase completion
  - Both US1 and US2 can proceed in parallel, as they target mostly separate logic and state elements, except for shared usage of `evaluation/+page.svelte`, which can be composed sequentially or carefully merged.
- **Polish (Final Phase)**: Depends on all desired user stories being complete

### User Story Dependencies

- **User Story 1 (P1)**: Can start immediately (No dependencies on other stories)
- **User Story 2 (P1)**: Can start immediately (No dependencies on other stories)

### Parallel Opportunities

- Search implementations for filings and predictions (T001, T002) can run in parallel.
- Backend DB and API updates for US2 (T004, T005, T006) can run in parallel with Frontend API extensions (T007).

---

## Implementation Strategy

### Incremental Delivery

1. Complete User Story 1 (Search inputs across pages) → Test independently → Deliver increment
2. Complete User Story 2 (SQL/Backend filtering and UI dropdown) → Test independently → Deliver increment
3. Confirm final Polish tasks.
