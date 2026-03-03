# Tasks: Prompt Deduplication and UX Improvement

**Input**: Design documents from `/specs/005-prompt-deduplication-ux/`
**Prerequisites**: plan.md (required), spec.md (required for user stories), research.md, data-model.md, contracts/api.md

**Tests**: `pytest` and `ruff` are MANDATORY for quality gates. `svelte-check` is MANDATORY for frontend.

**Organization**: Tasks are grouped by user story to enable independent implementation and testing of each story.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: Which user story this task belongs to (e.g., US1, US2, US3)
- Include exact file paths in descriptions

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Project initialization and basic structure

- [ ] T001 Install Shadcn Dialog component via `npx sv add dialog` (or manually configure if already present) in `frontend/src/lib/components/ui/dialog/`

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Shared helper methods and utilities used by multiple user stories

**⚠️ CRITICAL**: No user story work should begin until this phase is complete

- [ ] T002 Implement `check_duplicate_prompt(system_prompt: str)` query in `backend/db.py` that strips whitespace and checks if the text exists. Modify `save_prompt` and `update_prompt` to raise a `ValueError` if a duplicate exists.

**Checkpoint**: Foundation ready — database uniqueness check is centrally enforced.

---

## Phase 3: User Story 1 - Prevent Content Duplication (Priority: P1) 🎯 MVP

**Goal**: Update the backend API layer to surface the deduplication validation rule gracefully.

**Independent Test**: Creating a duplicate prompt via CURL returns a 409 Conflict with a precise error message rather than creating the prompt or raising an untyped 500 error.

### Implementation for User Story 1

- [ ] T003 [US1] Write failing test `test_create_duplicate_prompt` in `backend/tests/test_api.py` that attempts to POST an identical prompt and expects a 409 status code.
- [ ] T004 [US1] Update `create_prompt` and `update_prompt` endpoints in `backend/app.py` to catch `ValueError` from `db.py` and raise an `HTTPException` with status code `409 Conflict` containing the text "A prompt with this exact content already exists".
- [ ] T005 [US1] Ensure all backend `pytest` unit tests pass after API updates.

**Checkpoint**: The API securely prevents creation of duplicate prompts by content.

---

## Phase 4: User Story 2 - Expanded Prompt Workspace (Priority: P1)

**Goal**: Provide a larger, focused workspace for prompt engineers.

**Independent Test**: Clicking to create a prompt opens a large modal/dialog taking up significant screen real estate. The fields and textareas are spacious.

### Implementation for User Story 2

- [ ] T006 [US2] Create new component `frontend/src/lib/components/PromptEditorDialog.svelte` using Shadcn Dialog/Sheet primitives. Ensure the `system_prompt` `Textarea` spans a substantial height (e.g., `rows="15"` or `min-h-[400px]`).
- [ ] T007 [US2] Refactor `frontend/src/routes/prompts/+page.svelte` to remove the small sidebar "New Prompt" card. Add a "Create Prompt" button in the generic `PageHeader` area (or above the list) that opens the `PromptEditorDialog.svelte`.
- [ ] T008 [US2] Update frontend API call logic within `PromptEditorDialog` to handle normal prompt creation and closure of the dialog upon success.

**Checkpoint**: Users have a spacious dialog for writing complex prompts.

---

## Phase 5: User Story 3 - Highlight Duplicate on Conflict (Priority: P2)

**Goal**: Enhance form validation to handle the 409 Conflict specifically and guide the user.

**Independent Test**: Saving a duplicate prompt yields a toast notification complaining about the duplicate, rather than a generic server error.

### Implementation for User Story 3

- [ ] T009 [US3] Extract the conflicting prompt ID logic in `backend/db.py` to return the `id` in the `ValueError`, and parse this ID in `backend/app.py` to include it in the `409` JSON response body.
- [ ] T010 [US3] Update the frontend `api.ts` error handling or the local try/catch block inside `PromptEditorDialog.svelte` to specifically parse a `409` status code and flash a toast saying "This prompt already exists in your library!".
- [ ] T011 [US3] (Optional) Add visual highlighting to the existing prompt card in `+page.svelte` if the conflict `id` matches an item in the list data.

**Checkpoint**: Duplicates are not only blocked, but handled optimally in the UI.

---

## Phase 6: Polish & Cross-Cutting Concerns

**Purpose**: Final cleanup and quality validation

- [ ] T012 Run `npm --prefix frontend run check` and resolve any outstanding Svelte/TS diagnostics.
- [ ] T013 [P] Run `ruff check backend/ && ruff format backend/` to ensure backend compliance.

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: No dependencies — can start immediately
- **Foundational (Phase 2)**: Depends on Phase 1 completion
- **User Stories (Phase 3+)**: All depend on Foundational phase completion
  - User story 1 and 2 can proceed in parallel, but US3 depends on US1.
- **Polish (Phase 6)**: Depends on all user stories being complete

### User Story Dependencies

- **User Story 1 (P1)**: Can start after Foundational (Phase 2) — No dependencies on other stories
- **User Story 2 (P1)**: Can start after Foundational (Phase 2) — Independent of US1
- **User Story 3 (P2)**: MUST start after US1 is complete (needs the 409 HTTP code configured in backend).

### Within Each User Story

- Backend tests and endpoints before Frontend.
- Component structural changes before complex state mapping.
- Story complete before moving to next priority.

### Parallel Opportunities

- T003 & T004 can run with T006, as backend endpoint tuning and frontend UI markup creation do not block each other.
- T012 and T013 can run in parallel (frontend vs backend checks).

---

## Implementation Strategy

### MVP First (User Story 1 & 2)

1. Complete Phase 1 & 2: Dialogue components exist, backend enforces basic block.
2. Complete Phase 3: Fast API correctly relays the 409 block. Let the UI just throw generic network errors for now.
3. Complete Phase 4: Big dialog handles prompt inputs. (MVP Achieved! Duplicates are prevented, and developers have space to type!)

### Incremental Delivery

4. Add Phase 5: Now go back and parse the 409 perfectly to give a great toast/highlight UX instead of a raw network error fallback.
5. Ship polished experience.
