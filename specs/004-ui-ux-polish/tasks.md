# Tasks: UI/UX Polish

**Input**: Design documents from `/specs/004-ui-ux-polish/`
**Prerequisites**: plan.md (required), spec.md (required for user stories), research.md, data-model.md

**Tests**: `svelte-check` and `ruff` are MANDATORY for quality gates. No new backend logic is introduced.

**Organization**: Tasks are grouped by user story to enable independent implementation and testing of each story.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: Which user story this task belongs to (e.g., US1, US2, US3)
- Include exact file paths in descriptions

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Install missing Shadcn primitives and prepare shared UI utilities

- [x] T001 Add Shadcn Skeleton component via `npx sv add skeleton` (or manual creation) in `frontend/src/lib/components/ui/skeleton/`
- [x] T002 [P] Add Shadcn Sheet component via `npx sv add sheet` (or manual creation) in `frontend/src/lib/components/ui/sheet/`
- [x] T003 [P] Add Shadcn Tooltip component via `npx sv add tooltip` (or manual creation) in `frontend/src/lib/components/ui/tooltip/`

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Shared helper components and utilities used by multiple user stories

**⚠️ CRITICAL**: No user story work should begin until this phase is complete

- [x] T004 Create a reusable `PageHeader` component accepting `title`, `description` props in `frontend/src/lib/components/PageHeader.svelte`. All page routes will use this for consistency.
- [x] T005 [P] Create a reusable `EmptyState` component accepting `icon`, `title`, `description` props in `frontend/src/lib/components/EmptyState.svelte`. All empty list/table states will use this.
- [x] T006 [P] Create a reusable `TruncatedText` component in `frontend/src/lib/components/TruncatedText.svelte` that truncates long text and expands via Shadcn Popover or Dialog on click (FR-006).

**Checkpoint**: Foundation ready — shared primitives and helper components are available for all pages.

---

## Phase 3: User Story 1 - Application Navigation and Overall Layout (Priority: P1) 🎯 MVP

**Goal**: Redesign the global `+layout.svelte` into a polished, responsive dashboard shell with a sidebar/header navigation, mobile hamburger menu, and consistent page structure.

**Independent Test**: The application loads with the redesigned layout. Navigation links highlight the active route. On mobile viewports, the navigation gracefully collapses.

### Implementation for User Story 1

- [x] T007 [US1] Redesign global layout in `frontend/src/routes/+layout.svelte`. Replace the current Tabs-based header navigation with a fixed sidebar navigation for desktop (using Shadcn primitives) and a Sheet-based hamburger menu for mobile. Include the app title, navigation links (Filings, Predictions, Evaluation, Prompts), and a dark mode toggle slot.
- [x] T008 [US1] Update `frontend/src/routes/+page.svelte` (Filings page) to use the new `PageHeader` component and ensure layout consistency with the new shell.
- [x] T009 [P] [US1] Update `frontend/src/routes/evaluation/+page.svelte` to use the new `PageHeader` component.
- [x] T010 [P] [US1] Update `frontend/src/routes/predictions/+page.svelte` to use the new `PageHeader` component.
- [x] T011 [P] [US1] Update `frontend/src/routes/prompts/+page.svelte` to use the new `PageHeader` component.
- [x] T012 [US1] Run `npm --prefix frontend run check` and verify zero type errors across all updated route files.

**Checkpoint**: At this point, the entire application has a cohesive, polished, responsive navigation layout.

---

## Phase 4: User Story 2 - Guided Prediction Execution Flow (Priority: P2)

**Goal**: Polish the `PredictionRunner` component with clearer visual groupings, skeleton loading during initial data fetch, and improved form validation feedback.

**Independent Test**: When the Predictions page loads, skeletons appear during the initial data fetch. Running predictions shows a clear progress bar. Validation errors surface immediately with visual cues. Toast notifications appear on completion.

### Implementation for User Story 2

- [x] T013 [US2] Add Skeleton loading states to `frontend/src/lib/components/PredictionRunner.svelte` during the initial `loadInitialData()` call and configuration area.
- [x] T014 [US2] Improve form validation in `PredictionRunner.svelte`: show disabled "Run" button with a tooltip explanation when no models or filings are selected, and visually indicate required selections.
- [x] T015 [US2] Polish the results area in `PredictionRunner.svelte`: add a smooth transition when results appear, and ensure the compare-mode results (`ComparisonCard`) have consistent visual density with the single-mode results.

**Checkpoint**: The prediction flow provides clear feedback at every stage — loading, validating, executing, and displaying results.

---

## Phase 5: User Story 3 - Advanced Data Density and Visualization (Priority: P3)

**Goal**: Improve data tables (Filings, Evaluation, Prompts) with pagination, clearer column headers, and truncated text expansion.

**Independent Test**: The Filings table supports pagination. The Evaluation leaderboard supports client-side sorting. Long prompt text in the Prompts page is truncated by default and expandable.

### Implementation for User Story 3

- [x] T016 [US3] Add client-side pagination to `frontend/src/lib/components/FilingsTable.svelte` using `@tanstack/svelte-table` `getPaginationRowModel`. Display page controls (Prev/Next, page number, rows-per-page selector) below the table.
- [x] T017 [US3] Add client-side sorting and pagination to the Model Rankings table inside `frontend/src/lib/components/EvaluationDashboard.svelte`. Enable clickable column headers with sort indicators and pagination below.
- [x] T018 [US3] Update the prompts list in `frontend/src/routes/prompts/+page.svelte` to use the `TruncatedText` component (from T006) for `system_prompt` display, truncating prompts over 200 characters and showing full text on expand.
- [x] T019 [P] [US3] Add row count summary text (e.g., "Showing 1-25 of 142 filings") to `FilingsTable.svelte` and `EvaluationDashboard.svelte`.

**Checkpoint**: All major list views are sortable, paginated, and handle long text gracefully.

---

## Phase 6: Polish & Cross-Cutting Concerns

**Purpose**: Final cleanup and quality validation

- [x] T020 Run `npm --prefix frontend run check` and fix any remaining Svelte/TypeScript diagnostics across all modified files.
- [x] T021 [P] Run `ruff check backend/ && ruff format backend/` to ensure backend compliance is maintained.
- [x] T022 Verify responsive behavior on 375px viewport across all pages (Filings, Predictions, Evaluation, Prompts).

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: No dependencies — can start immediately
- **Foundational (Phase 2)**: Depends on Phase 1 completion (Skeleton, Sheet, Tooltip available)
- **User Stories (Phase 3+)**: All depend on Foundational phase completion
  - User stories can proceed sequentially in priority order (P1 → P2 → P3)
- **Polish (Phase 6)**: Depends on all user stories being complete

### User Story Dependencies

- **User Story 1 (P1)**: Can start after Foundational (Phase 2) — No dependencies on other stories
- **User Story 2 (P2)**: Can start after Foundational (Phase 2) — Independent of US1
- **User Story 3 (P3)**: Can start after Foundational (Phase 2) — Independent of US1/US2

### Within Each User Story

- Layout and structural changes before content refinement
- Shared component integration before page-specific polish
- Story complete before moving to next priority

### Parallel Opportunities

- T002 and T003 can run in parallel with each other (Phase 1)
- T005 and T006 can run in parallel (Phase 2)
- T009, T010, T011 can run in parallel (all update different route files)
- T019 can run in parallel with T016–T018 (different files)
- T020 and T021 can run in parallel (frontend vs backend checks)

---

## Parallel Example: User Story 1

```bash
# After T007 (layout) is complete, update all route pages in parallel:
Task: "Update Filings page to use PageHeader in frontend/src/routes/+page.svelte"
Task: "Update Evaluation page to use PageHeader in frontend/src/routes/evaluation/+page.svelte"
Task: "Update Predictions page to use PageHeader in frontend/src/routes/predictions/+page.svelte"
Task: "Update Prompts page to use PageHeader in frontend/src/routes/prompts/+page.svelte"
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Complete Phase 1: Install Shadcn primitives
2. Complete Phase 2: Build shared components (PageHeader, EmptyState, TruncatedText)
3. Complete Phase 3: Redesign navigation layout
4. **STOP and VALIDATE**: All four pages render correctly with the new layout
5. Ship if ready

### Incremental Delivery

1. Complete Setup + Foundational → Foundation ready
2. Add User Story 1 → Navigation overhaul → Validate (MVP!)
3. Add User Story 2 → Prediction flow polish → Validate
4. Add User Story 3 → Data table improvements → Validate
5. Each story adds polish without breaking previous stories

---

## Notes

- [P] tasks = different files, no dependencies
- [Story] label maps task to specific user story for traceability
- Each user story should be independently completable and testable
- Commit after each task or logical group
- Stop at any checkpoint to validate story independently
- Total tasks: 22
