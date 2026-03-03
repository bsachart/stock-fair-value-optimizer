# Feature Specification: Prompt Deduplication and UX Improvement

**Feature Branch**: `005-prompt-deduplication-ux`  
**Created**: 2026-03-03  
**Status**: Draft  
**Input**: User description: "Can you help not having duplicate prompts? we should not allow 2 different prompts if they have the same promtp. Think on how to improve the prompt editing. The current panel for editing is quite small."

## User Scenarios & Testing _(mandatory)_

### User Story 1 - Prevent Content Duplication (Priority: P1)

As an analyst, I want the system to prevent me from creating multiple prompts with identical content, so that my prompt library remains clean and I don't waste time managing redundant entries.

**Why this priority**: Directly addresses the user's primary concern about cluttered prompt lists and redundant data.

**Independent Test**: Attempt to create a new prompt with the exact text of an existing "Default Quant" prompt. The system should block the creation and notify the user that an identical prompt already exists.

**Acceptance Scenarios**:

1. **Given** a prompt with text "X" already exists, **When** I try to create a new prompt with text "X", **Then** I see an error message "A prompt with this exact content already exists" and the prompt is not saved.
2. **Given** a prompt with text "X" and name "A" exists, **When** I try to create a new prompt with text "X" and name "B", **Then** the system still blocks it (deduplication is based on content, not name).

---

### User Story 2 - Expanded Prompt Workspace (Priority: P1)

As a prompt engineer, I want a larger, more focused workspace for writing and editing system prompts, so that I can see long, complex prompts without scrolling in a tiny box.

**Why this priority**: The user specifically mentioned the current panel is "quite small," which hinders their ability to craft sophisticated prompts.

**Independent Test**: Clicking "Create Prompt" or "Edit" on an existing prompt opens a large dialog or a dedicated fullscreen workspace that takes up most of the screen, providing a much larger text area.

**Acceptance Scenarios**:

1. **Given** I am on the Prompts page, **When** I click "New Prompt", **Then** a large, focused editor appears (e.g., in a centered dialog or wide sheet) with significant vertical and horizontal space.
2. **Given** I am editing a 500+ character prompt, **When** the editor opens, **Then** I am able to see the majority of the prompt text without aggressive vertical scrolling compared to the current sidebar-style card.

---

### User Story 3 - Highlight Duplicate on Conflict (Priority: P2)

As a user, when I accidentally try to create a duplicate, I want to be shown which existing prompt it conflicts with, so I can go find and use that one instead.

**Why this priority**: Improves the "error" experience by providing a helpful path forward.

**Independent Test**: Trigger a duplicate error and verify the UI points to or highlights the conflicting prompt in the list.

**Acceptance Scenarios**:

1. **Given** I attempt to save a duplicate of "Default Prompt", **When** the error occurs, **Then** the UI provides a link or visual highlight to the "Default Prompt" in my library.

---

## Edge Cases

- **Whitespace Sensitivity**: Should "Hello " (with space) be different from "Hello"?
  - _Assumption_: Yes, exact character match, but maybe trim leading/trailing whitespace for comparison.
- **Concurrent Creation**: If two users try to create the same prompt at the same time.
  - _Mitigation_: Backend should have a unique constraint or check-before-insert logic.
- **Empty Prompts**: Preventing creators from saving an empty string as a system prompt.

## Requirements _(mandatory)_

### Functional Requirements

- **FR-001**: System MUST compute a unique fingerprint (e.g., hash) or perform a direct content comparison for all saved system prompts.
- **FR-002**: System MUST reject any attempt to save (create or update) a prompt if an identical `system_prompt` content already exists in the database.
- **FR-003**: System MUST provide a user-friendly error message when a duplicate is detected.
- **FR-004**: System MUST move the prompt editor from the small "New Prompt" side-card into a large-format UI component (e.g., Dialog/Modal or dedicated expanded view).
- **FR-005**: The expanded editor MUST support auto-focus and provide clear "Save" and "Cancel" actions.
- **FR-006**: Prompt names MUST remain optional, but the uniqueness check MUST ignore the name and focus solely on the `system_prompt` body.

### Key Entities _(include if feature involves data)_

- **Prompt**:
  - `system_prompt` (Text): The primary content.
  - `name` (String, Optional): The user-defined identifier.
  - `id` (UUID): Unique identifier.
  - Uniqueness is defined by `system_prompt` content.

## Success Criteria _(mandatory)_

### Measurable Outcomes

- **SC-001**: [Data Integrity] 0% duplicate system prompts (by content) exist in the database after the update.
- **SC-002**: [UX] The editing text area is at least 3x larger (in height/width) than the current card-based input.
- **SC-003**: [Performance] Uniqueness check adds <20ms to the prompt saving process.
- **SC-004**: [Error Handling] 100% of duplicate attempts result in a clear, actionable validation message to the user.
