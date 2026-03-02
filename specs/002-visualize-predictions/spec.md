# Feature Specification: Visualize LLM Predictions vs. Ground Truth

**Feature Branch**: `002-visualize-predictions`
**Created**: 2026-03-02
**Status**: Draft
**Input**: User description: "I want to be able to visualize an llm output for a given earnings report against the ground truth. The current table is not designed properly. Similarly for the evaluation tab. Separate the purposes of Predictions and Evaluation clearly."

## User Scenarios & Testing _(mandatory)_

### User Story 1 - Side-by-Side Prediction Comparison (Priority: P1)

A quantitative analyst runs a prediction for a specific filing. instead of just seeing a list of text, they see a "Comparison Card" that highlights the Predicted Return directly against the Actual Return (if available). The "Delta" (error) is visually emphasized (e.g., color-coded by magnitude).

**Why this priority**: Directly addresses the user's need to visualize output against ground truth.

**Independent Test**: Can be tested by running a prediction for a historical filing with known returns and verifying the side-by-side metric display.

**Acceptance Scenarios**:

1. **Given** a prediction is generated for a filing with `actual_t1d_return` = +2% and `predicted_t1d_return` = +5%, **When** the result is displayed, **Then** a "Comparison View" shows both values and a delta of +3% (over-prediction).
2. **Given** a new prediction result, **When** the user clicks "View Details", **Then** the LLM's reasoning is displayed in a dedicated sidebar or expanded row that doesn't clutter the primary metrics list.

---

### User Story 2 - Distinct Functional Hubs (Priority: P2)

The user navigates between "Predictions" and "Evaluation" and immediately understands their different purposes. "Predictions" is the "Operating Room" for running live tests; "Evaluation" is the "Report Card" for historical performance.

**Why this priority**: Resolves the user's confusion between the two tabs.

**Independent Test**: Verified by checking that "Predictions" contains run controls and "Evaluation" contains only aggregate statistics/leaderboards.

**Acceptance Scenarios**:

1. **Given** the user is on the Predictions tab, **When** they look at the UI, **Then** they see filing/model selection and "Run" controls.
2. **Given** the user is on the Evaluation tab, **When** they look at the UI, **Then** they see model leaderboards, MAE charts, and directional accuracy trends across all history.

---

### User Story 3 - Per-Ticker Performance Review (Priority: P2)

The user wants to answer "Which model is best for AAPL?". They navigate to a ticker-specific view or filter the Evaluation tab by ticker. The UI updates to show a "Local Leaderboard" for that ticker, with a chart comparing all models' predictions against the ground truth for that specific stock over time.

**Why this priority**: Directly requested by the user to enable stock-specific model selection.

**Independent Test**: Verified by filtering the Evaluation tab for "MSFT" and seeing a ranked list of models based only on MSFT predictions.

**Acceptance Scenarios**:

1. **Given** multiple models have predicted returns for "TSLA", **When** the user selects "TSLA" in the ticker filter, **Then** a "Ticker Leaderboard" shows models ranked by MAE specifically for TSLA.
2. **Given** a filtered ticker view, **When** the user views the "Performance Chart", **Then** all models' predictions for that ticker are plotted against the actual returns on a single timeline.

---

### User Story 4 - Detailed Error Breakdown (Priority: P3)

The user wants to find "Where did the model fail?". In the Evaluation tab, they can see a list of the largest misses (outliers) to investigate the LLM's reasoning for those specific cases.

**Why this priority**: Enhances the "Evaluation" purpose beyond simple averages.

**Independent Test**: Verified by filtering the evaluation view to show the "Top 5 Misses" and confirming the reasoning is accessible.

**Acceptance Scenarios**:

1. **Given** the Evaluation tab is open, **When** the user clicks on a model's MAE metric, **Then** a list of individual predictions with the highest absolute error for that model is displayed.

---

### Edge Cases

- **Missing Ground Truth**: If a filing is too recent (e.g., today), the Actual Return is displayed as "Pending" or a dash, and the Error Delta is hidden.
- **Multiple Models**: When comparing multiple models for one filing, the UI should allow a "stacked" or "grouped" view to see who was closest to the ground truth.

## Requirements _(mandatory)_

### Functional Requirements

- **FR-001**: System MUST display the Predicted vs. Actual return side-by-side in a dedicated "Result Card" or optimized table row.
- **FR-002**: System MUST calculate and display the "Error Delta" (Absolute Error) for each prediction where actual returns exist.
- **FR-003**: System MUST provide a clear visual distinction between the Predictions Tab (Active Running) and Evaluation Tab (Historical Analysis).
- **FR-004**: System MUST redesign the Results Table in the Predictions tab to focus on comparative metrics, moving reasoning text to a secondary/expandable view.
- **FR-005**: System MUST include a "Leaderboard" in the Evaluation tab showing models ranked by MAE and Directional Accuracy.
- **FR-006**: System MUST allow users to drill down from aggregate evaluation metrics into specific high-error predictions.
- **FR-007**: Predictions Tab MUST hide aggregate evaluation metrics to focus on current session results.
- **FR-008**: System MUST provide a per-ticker "Local Leaderboard" that ranks models based on performance for a specific stock.
- **FR-009**: System MUST visualize multiple models' predictions vs. actual returns on a single timeline for a selected ticker.

### Key Entities

- **ComparisonResult**: A view-model combining a `Prediction` and its corresponding `Filing`'s actual returns, including calculated delta.
- **ModelLeaderboard**: An aggregate view-model summarizing stats for all models across the current database.

## Success Criteria _(mandatory)_

### Measurable Outcomes

- **SC-001**: [Usability] 100% of prediction results show a clear "Predicted vs. Actual" comparison within the first fold of the UI.
- **SC-002**: [Design] The reasoning text no longer occupies more than 20% of the initial screen space in the results list (hidden by default).
- **SC-003**: [Clarity] User can identify the best-performing model (lowest MAE) in the Evaluation tab within 10 seconds of clicking the tab.
- **SC-004**: [Metric Accuracy] Error Deltas are verified accurate to 4 decimal places against `(predicted - actual)`.

## Assumptions

- "Designed properly" implies moving away from dense, text-heavy tables towards metric-focused cards or high-contrast comparison tables.
- The evaluation metrics calculation logic remains in the backend; the frontend change is purely about layout and separation of concerns.
