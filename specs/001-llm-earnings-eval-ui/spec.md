# Feature Specification: LLM Earnings Evaluation UI

**Feature Branch**: `001-llm-earnings-eval-ui`  
**Created**: 2026-03-01  
**Status**: Implemented  
**Input**: User description: "Svelte UI for fetching SEC earnings, testing LLM predictions, and evaluating model performance on return forecasting"

## User Scenarios & Testing _(mandatory)_

### User Story 1 — Fetch & Browse Earnings (Priority: P1)

A researcher opens the app, enters one or more stock tickers and a lookback window, and triggers a fetch of 8-K Item 2.02 filings from the SEC. The fetched filings, along with their computed 1-day and 7-day actual returns, are saved to a local SQLite database and displayed in a browsable table. The user can click any row to view the full press-release text in the same format the LLM will receive.

**Why this priority**: Without earnings data, nothing else in the app works. This is the foundation.

**Independent Test**: Can be fully tested by entering a ticker (e.g., "AAPL"), fetching filings, and confirming they appear in the table with correct dates, accession numbers, and actual returns.

**Acceptance Scenarios**:

1. **Given** the app is running and no filings exist, **When** the user enters "MSFT" and clicks Fetch, **Then** recent 8-K 2.02 filings for MSFT are fetched, actual 1d/7d returns are computed, results are persisted to SQLite, and rows appear in the filings table.
2. **Given** filings already exist in the database, **When** the app loads, **Then** previously fetched filings are loaded and displayed without re-fetching.
3. **Given** a row in the filings table, **When** the user clicks it, **Then** the full press-release text is displayed in a readable panel using the same format sent to the LLM.

---

### User Story 2 — Run LLM Predictions (Priority: P2)

The user selects one or more earnings reports from the table, chooses one or more LLM models (via OpenRouter), optionally edits the system prompt, and runs predictions. Each model returns a predicted 1d return, predicted 7d return, and reasoning. Results are saved to SQLite and displayed alongside actual returns for easy comparison.

**Why this priority**: The core value proposition — seeing what LLMs predict versus reality.

**Independent Test**: Can be tested by selecting a filing, picking a model, running the prediction, and verifying the predicted returns and reasoning appear and are saved.

**Acceptance Scenarios**:

1. **Given** at least one filing is loaded, **When** the user selects it, picks a model, and clicks Run, **Then** the LLM is queried, and the prediction (predicted 1d/7d return + reasoning) appears in the results view alongside actual returns.
2. **Given** a prediction already exists for a specific filing × model combination, **When** the user re-runs it, **Then** the cached result is returned without a new API call.
3. **Given** the user selects multiple filings and multiple models, **When** they click Run All, **Then** predictions are generated for each filing × model combination and displayed in a results table.

---

### User Story 3 — Compare & Evaluate Models (Priority: P3)

The user views an evaluation dashboard that shows aggregate accuracy metrics for each model. Metrics include mean absolute error (MAE) for 1d and 7d predicted vs. actual returns, directional accuracy (did the model predict the correct sign?), and the ability to filter/group by ticker or market-cap segment if data allows.

**Why this priority**: Enables the user to draw conclusions about which models are better at forecasting and in what conditions.

**Independent Test**: Can be tested by running predictions across at least two models and two tickers, then checking that the evaluation view correctly computes MAE, directional accuracy, and that filtering by ticker produces different metrics.

**Acceptance Scenarios**:

1. **Given** predictions exist for multiple models, **When** the user opens the evaluation view, **Then** a summary table shows each model's MAE (1d, 7d) and directional accuracy percentage.
2. **Given** the evaluation view is open, **When** the user filters by a specific ticker, **Then** metrics update to reflect only that ticker's filings.
3. **Given** predictions exist, **When** the user views the evaluation, **Then** they can see a side-by-side comparison of predicted vs. actual returns for individual filings.

---

### Edge Cases

- What happens when the SEC API is unreachable or rate-limited? → The system displays a clear error message and does not corrupt the database.
- What happens when an LLM returns malformed or non-JSON output? → The system applies existing fallback parsing (extract JSON from markdown) and stores the raw response for inspection. If parsing fails entirely, the error is logged and the failure is displayed in the UI without crashing.
- What happens when yfinance cannot find price data for a return calculation? → The filing is stored but actual returns are marked as unavailable (null), and the UI indicates data is missing.
- What happens when the user fetches a ticker with zero 8-K 2.02 filings? → The UI displays an informational message ("No earnings filings found for [ticker]").

## Requirements _(mandatory)_

### Functional Requirements

- **FR-001**: System MUST fetch 8-K Item 2.02 filings from SEC EDGAR for user-specified tickers.
- **FR-002**: System MUST compute actual 1-day and 7-day returns for each filing using market price data, correctly accounting for PRE_MARKET vs. POST_MARKET timing.
- **FR-003**: System MUST persist all fetched filings, press-release text, computed returns, and LLM predictions to a local SQLite database.
- **FR-004**: System MUST display filed earnings in a sortable, browsable table showing ticker, date, accession number, earnings timing, and actual returns.
- **FR-005**: System MUST allow the user to view the full press-release text for any filing in the same format the LLM receives.
- **FR-006**: System MUST allow querying one or more LLM models via OpenRouter with the earnings press-release text and a configurable prompt.
- **FR-007**: System MUST parse LLM responses into structured predictions (predicted 1d return, predicted 7d return, reasoning), with fallback parsing for malformed output.
- **FR-008**: System MUST cache predictions per filing × model combination and skip redundant API calls.
- **FR-009**: System MUST display prediction results alongside actual returns for comparison.
- **FR-010**: System MUST compute and display aggregate evaluation metrics: MAE for 1d/7d returns and directional accuracy, per model.
- **FR-011**: System MUST allow filtering evaluation metrics by ticker.
- **FR-012**: System MUST allow the user to edit the system prompt used for LLM queries.

### Key Entities

- **Filing**: A single SEC 8-K Item 2.02 earnings filing. Attributes: ticker, filing date, accession number, acceptance timestamp, earnings timing (PRE/POST market), press-release text, actual 1d return, actual 7d return.
- **Prediction**: An LLM's response for a given filing. Attributes: filing reference, model identifier, predicted 1d return, predicted 7d return, reasoning text, raw LLM response, token usage, timestamp.
- **Prompt**: The configurable system prompt used for LLM queries. Attributes: prompt text, creation timestamp.
- **EvaluationResult**: Computed metric for a model across a set of filings. Attributes: model, MAE (1d), MAE (7d), directional accuracy (1d), directional accuracy (7d), filing count.

## Success Criteria _(mandatory)_

### Measurable Outcomes

- **SC-001**: [Data Integrity] 100% of filing dates are correctly mapped to PRE/POST market hours and actual returns are computed against the correct baseline price.
- **SC-002**: [LLM Resilience] System successfully parses at least 95% of LLM responses, including malformed or markdown-wrapped ones.
- **SC-003**: [Usability] A user can go from opening the app to viewing their first LLM prediction against actual returns in under 5 minutes.
- **SC-004**: [Persistence] All fetched data and predictions survive app restarts without re-fetching from external APIs.
- **SC-005**: [Evaluation] Users can identify the best-performing model (by MAE and directional accuracy) across their dataset within 30 seconds of opening the evaluation view.

## Assumptions

- The user has an OpenRouter API key available (set via environment variable).
- The existing Python backend logic (SEC fetching, return calculations, LLM querying) will be reused and exposed via a FastAPI server; it will not be rewritten in TypeScript.
- The Svelte frontend communicates with this local FastAPI backend.
- All external data (SEC filings, price data, LLM predictions) is fetched once and cached in SQLite. Subsequent requests for the same data are served from the local database — no redundant API calls.
- "Same format taken by the LLM" means displaying the raw press-release text as plain text, identical to what is included in the LLM's user message.
- Market-cap segmentation for evaluation is a future enhancement; the initial version focuses on per-ticker and overall metrics.
- The initial set of models will be auto-detected from OpenRouter's free model list, matching the existing `list_free_models()` behavior.
