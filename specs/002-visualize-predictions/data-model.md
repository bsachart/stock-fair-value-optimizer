# Data Model: LLM Predictions vs. Actuals

## Entity: `ComparisonResult`

This is a joined view of a `PredictionRecord` and its corresponding `FilingRecord`.

### Fields

- `ticker`: `str`
- `accession_no`: `str`
- `model`: `str`
- `filing_date`: `str`
- `actual_t1d_return`: `float | None`
- `predicted_t1d_return`: `float`
- `error_t1d`: `float | None` (computed: `abs(predicted_t1d_return - actual_t1d_return)`)
- `reasoning`: `str` (from LLM)

## Entity: `ModelEvaluation` (Existing, to be expanded)

Aggregate metrics for a model across a set of filings.

### Fields

- `model`: `str`
- `filing_count`: `int`
- `mae_t1d`: `float`
- `mae_t7d`: `float`
- `directional_accuracy_t1d`: `float`
- `directional_accuracy_t7d`: `float`
- `top_misses`: `list[ComparisonResult]` (Optional, for drill-down)

## Relationships

- **Prediction** (1) ↔ (1) **Filing** (via `ticker`, `accession_no`)
- **Model** (1) ↔ (N) **ComparisonResults**

## State Transitions

- **Pending Ground Truth**: `actual_t1d_return` is `null`. `error_t1d` is `null`. UI shows "Pending".
- **Evaluated**: `actual_t1d_return` is set. `error_t1d` is computed. UI shows Delta and color-coding.
