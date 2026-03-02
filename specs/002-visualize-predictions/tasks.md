# Tasks: Visualize LLM Predictions vs. Ground Truth

**Input**: Design documents from `/specs/002-visualize-predictions/`
**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/backend-api.md

**Tests**: `pytest` and `ruff` are MANDATORY. All core logic must have failing tests written BEFORE implementation (TDD).

**Organization**: Tasks are grouped by user story to enable independent implementation and testing of each story.

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Project initialization and basic structure

- [x] T001 Install LayerChart charting library for Svelte in `frontend/package.json`

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Core infrastructure that MUST be complete before ANY user story can be implemented

**⚠️ CRITICAL**: No user story work can begin until this phase is complete

- [ ] T002 Update Database schema/queries in `backend/db.py` to support `ComparisonResult` fetching
- [ ] T003 Update Pydantic schemas in `backend/schema.py` for new evaluation models and comparison responses
- [ ] T004 Implement new evaluation endpoints `/api/evaluation/details` and `/api/evaluation/top-misses` in `backend/app.py`
- [ ] T005 Update frontend types in `frontend/src/lib/types.ts` for `ComparisonResult` and API definitions
- [ ] T006 Implement API fetching functions in `frontend/src/lib/api.ts` for details and top-misses

**Checkpoint**: Foundation ready - backend provides all needed comparison data.

---

## Phase 3: User Story 1 - Side-by-Side Prediction Comparison (Priority: P1) 🎯 MVP

**Goal**: Show predicted return directly against actual return with calculated error delta. Give quick details in an expandable view.

**Independent Test**: Can be tested by running a prediction for a historical filing with known returns and verifying the side-by-side metric display.

### Tests for User Story 1 (MANDATORY) ⚠️

- [ ] T007 [P] [US1] Integration test for `/api/evaluation/details` resolving joined actual vs predicted in `backend/tests/test_evaluation.py`

### Implementation for User Story 1

- [ ] T008 [P] [US1] Create `ComparisonCard.svelte` component in `frontend/src/lib/components/ComparisonCard.svelte` that computes and color-codes the delta
- [ ] T009 [US1] Update `frontend/src/routes/+page.svelte` (Predictions Hub) to use `ComparisonCard` instead of text-heavy rows in the results view
- [ ] T010 [US1] Implement expandable row / details sidebar for LLM reasoning text in the Predictions tab

**Checkpoint**: At this point, User Story 1 should be fully functional and testable independently.

---

## Phase 4: User Story 2 - Distinct Functional Hubs (Priority: P2)

**Goal**: Separate the UI into an active "Predictions" (running live tests) and "Evaluation" (historical) hub.

**Independent Test**: Verified by checking that "Predictions" contains run controls and "Evaluation" contains only aggregate statistics/leaderboards.

### Implementation for User Story 2

- [ ] T011 [P] [US2] Create or update top-level navigation in `frontend/src/routes/+layout.svelte` to contain links for Predictions and Evaluation
- [ ] T012 [US2] Move Model Leaderboard and aggregate evaluation metrics out of `frontend/src/routes/+page.svelte`
- [ ] T013 [US2] Create new route `frontend/src/routes/evaluation/+page.svelte` and place the Model Leaderboard there

**Checkpoint**: At this point, User Stories 1 AND 2 should both work independently.

---

## Phase 5: User Story 3 - Per-Ticker Performance Review (Priority: P2)

**Goal**: Allow user to filter Evaluation by ticker and see a "Local Leaderboard" and performance chart for that stock.

**Independent Test**: Verified by filtering the Evaluation tab for a specific ticker and seeing a ranked list and temporal chart.

### Implementation for User Story 3

- [ ] T014 [P] [US3] Create `TickerPerformanceTimeline.svelte` in `frontend/src/lib/components/` using LayerChart
- [ ] T015 [US3] Add ticker filtering dropdown to `frontend/src/routes/evaluation/+page.svelte`
- [ ] T016 [US3] Wire up `TickerPerformanceTimeline` component to fetch and display `/api/evaluation/details` data when a ticker is selected

**Checkpoint**: All models' predictions vs actuals for a ticker are visible on a timeline.

---

## Phase 6: User Story 4 - Detailed Error Breakdown (Priority: P3)

**Goal**: Allow drilling down into a model's MAE to see the highest absolute error predictions (top misses).

**Independent Test**: Verified by filtering the evaluation view to show top misses and confirming reasoning is accessible.

### Tests for User Story 4 (MANDATORY) ⚠️

- [ ] T017 [P] [US4] Integration test for `/api/evaluation/top-misses` endpoint in `backend/tests/test_evaluation.py`

### Implementation for User Story 4

- [ ] T018 [P] [US4] Create `TopMissesTable.svelte` in `frontend/src/lib/components/TopMissesTable.svelte`
- [ ] T019 [US4] Add drill-down logic in `frontend/src/routes/evaluation/+page.svelte` when a user clicks a row in the Model Leaderboard

**Checkpoint**: All user stories should now be independently functional.

---

## Phase N: Polish & Cross-Cutting Concerns

**Purpose**: Improvements that affect multiple user stories

- [ ] T020 Run `ruff check .` and `pytest` in `backend/`
- [ ] T021 Manual testing of the complete UI flows (run prediction, evaluate historical, view ticker timeline)
- [ ] T022 Clean up unused or legacy prediction table components

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: No dependencies - can start immediately
- **Foundational (Phase 2)**: Depends on Setup completion - BLOCKS all user stories
- **User Stories (Phase 3+)**: All depend on Foundational phase completion
  - Phase 3 (US1) first.
  - Phase 4 (US2) next.
  - Phase 5 (US3) depends on US2 (evaluation route exists).
  - Phase 6 (US4) depends on US2.
- **Polish (Final Phase)**: Depends on all desired user stories being complete

### Parallel Opportunities

- T002 and T003 can be done in parallel.
- Frontend components (`ComparisonCard.svelte`, `TopMissesTable.svelte`, `TickerPerformanceTimeline.svelte`) can be stubbed out and styled in parallel by taking dummy data before their respective parent routes are wired up.

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Complete Phase 1: Setup
2. Complete Phase 2: Foundational (CRITICAL - blocks all stories)
3. Complete Phase 3: User Story 1
4. **STOP and VALIDATE**: Test User Story 1 independently

### Incremental Delivery

1. Complete Setup + Foundational → Foundation ready
2. Add User Story 1 → Test independently → Deploy/Demo (MVP!)
3. Add User Story 2 → Test independently → Deploy/Demo
4. Add User Story 3 → Test independently → Deploy/Demo
5. Add User Story 4 → Test independently → Deploy/Demo
