# Feature Specification: Prompt Management and Comparison

**Feature Branch**: `003-prompt-management`  
**Created**: 2026-03-02  
**Status**: Draft  
**Input**: User description: "I want to allow adding new prompts, editing them and compare the performance of 2 different prompts on a set of models/earnings reports."

## User Scenarios & Testing _(mandatory)_

### User Story 1 - Create and Edit Prompts (Priority: P1)

As a researcher, I want to create and save different prompt templates so that I can experiment with different instruction strategies for LLMs.

**Why this priority**: Core functionality needed before any comparison can happen.

**Independent Test**: Can be fully tested by creating a prompt, saving it, and then editing it to change its content. Verifies persistence.

**Acceptance Scenarios**:

1. **Given** I am on the Prompts page, **When** I click "New Prompt" and enter a name and template, **Then** the prompt is saved and appears in the list.
2. **Given** an existing prompt, **When** I click "Edit" and change the template text, **Then** the prompt is updated in the database.

---

### User Story 2 - Compare Prompt Performance (Priority: P1)

As a researcher, I want to select two different prompts and run them against the same set of models and earnings reports so that I can see which one produces better predictions.

**Why this priority**: This is the primary value proposition for "Prompt Engineering" in this app.

**Independent Test**: Can be tested by selecting two prompts, choosing a subset of filings/models, and observing a comparison view showing results from both prompts.

**Acceptance Scenarios**:

1. **Given** I have at least two prompts, **When** I select Prompt A and Prompt B for comparison, **Then** the system triggers prediction runs for both (using the same models/filings).
2. **Given** comparison runs have completed, **When** I view the results, **Then** I see the predictions side-by-side for each filing/model combination.

---

### User Story 3 - Visual Performance Delta (Priority: P2)

As a researcher, I want to see a clear metric of which prompt performed "better" (e.g., lower error vs actual price movement) so I can quickly identify the superior prompt.

**Why this priority**: Makes the comparison actionable rather than just qualitative.

**Independent Test**: Can be tested by checking if the comparison view highlights the prompt with the lower absolute error for each prediction.

**Acceptance Scenarios**:

1. **Given** comparison results, **When** I am in the comparison view, **Then** the system displays the performance metric (e.g. Mean Squared Error) for each prompt across the selected dataset.

---

### Edge Cases

- **Prompt Deletion**: What happens to previous prediction results if the prompt that generated them is deleted?
- **Invalid Templates**: How does the system handle prompts that don't include the required variables (e.g. `{{filing_text}}`)?
- **Large Comparisons**: How does the system handle a comparison involving dozens of models and filings (potential timeout/cost issues)?

## Requirements _(mandatory)_

### Functional Requirements

- **FR-001**: System MUST allow users to create, read, update, and delete (CRUD) prompt templates.
- **FR-002**: Each prompt MUST have a unique name and a text template.
- **FR-003**: System MUST allow selecting two prompts for a "Comparison Run".
- **FR-004**: A Comparison Run MUST execute predictions for the same Model-Filing pairs using both selected prompts.
- **FR-005**: System MUST store which prompt was used for every prediction record.
- **FR-006**: System MUST display a "Comparison View" showing side-by-side predictions for the two chosen prompts.
- **FR-007**: System MUST calculate R-squared (coefficient of determination) as the primary performance metric for prompt comparison.
- **FR-008**: System MUST preserve previous prompt versions by duplicating the prompt during an edit (Clone-on-Edit approach).
- **FR-009**: System MUST allow users to select a specific subset of filings and models for the comparison.

### Key Entities _(include if feature involves data)_

- **Prompt**: Represents an LLM instruction template.
  - Attributes: Name, Template Text, Content Length (chars), Creation Date, Last Modified.
- **Prediction**: (Existing entity, updated)
  - New Attribute: Prompt ID (link to the prompt used for this prediction).
- **ComparisonRun**: Represents a collection of predictions made for comparison.
  - Attributes: Prompt A ID, Prompt B ID, Dataset ID (filings/models used).

## Success Criteria _(mandatory)_

### Measurable Outcomes

- **SC-001**: [Data Consistency] 100% of comparison results use identical filing data for both Prompt A and Prompt B.
- **SC-002**: [Usability] Users can initiate a comparison of 2 prompts across 3 models and 5 filings in under 4 clicks from the Prompts page.
- **SC-003**: [Performance Visualization] Comparison view clearly identifies the "Winning" prompt (lower error) for each model/filing pair.
- **SC-004**: [Reliability] System prevents running comparisons if the prompts exceed the token limits of the selected models.
