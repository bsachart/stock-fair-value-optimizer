# Prompt Management Research and Decisions

## 1. Database Schema for Prompts

**Unknown/Requirement**: How to augment the `prompts` table to support names, editing, and clone-on-edit, replacing the simplistic hash-based ID logic?

**Decision**:

- We will change `prompts.id` to be a UUID instead of a content hash.
- We will add `name`, `content_length` and `last_modified` columns.
- During clone-on-edit, when the user edits a prompt, the frontend will actually send a POST request to create a NEW prompt (with a new UUID) with the same/new name (e.g., "Myprompt v2" or just the same name but different UUID). The old prompt remains in the DB so previous predictions' `prompt_id` foreign keys resolve properly.

**Rationale**:
The prior logic (`id` = hash of template) doesn't allow tracking "Name" or easily listing multiple similar but distinct prompts. UUIDs give us unique records, preserving historical references without collision. Clone-on-edit is trivially implemented as a `POST` (create new) rather than `PUT` (update).

---

## 2. R² (Coefficient of Determination) Calculation

**Unknown/Requirement**: How to calculate R-squared efficiently for prompt comparison?

**Decision**:
We will calculate R² in Python (`backend/api.py` or a dedicated service tool) fetching `actual_t1d_return` and `predicted_t1d_return` from the DB using `get_comparison_details(model=..., prompt_id=...)`.
Formula:

- SS_res = Sum((y_actual - y_pred)²)
- SS_tot = Sum((y_actual - y_mean)²)
- R² = 1 - (SS_res / SS_tot)

**Rationale**:
Doing statistical math like R² in SQLite is cumbersome and limits our ability to detect invalid subsets (e.g. division by zero if SS_tot is 0). Polars or pure Python handles this trivially using the existing deep module paradigm which returns cleanly shaped `ComparisonResult` models.

---

## 3. Comparing Specific Subsets of Filings/Models

**Unknown/Requirement**: How to allow users to select specific models/filings for a comparison run?

**Decision**:
We will introduce a new `PromptComparisonRequest` API endpoint that takes a list of `FilingIdentifier` (ticker, accession_no), a list of `models`, and two `prompt_id`s (`prompt_a`, `prompt_b`). It will return a comparison summary block containing:

- The unified dataset of target predictions
- Aggregated metrics (R² for Prompt A, R² for Prompt B).

**Rationale**:
Avoids muddying the existing `run_predictions` endpoint. Allows the frontend to request a structured comparison explicitly and get back the exact payload needed for the "Comparison View" UI.
