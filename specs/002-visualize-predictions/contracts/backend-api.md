# Backend API Contract: Evaluation and Comparisons

## Endpoint: `GET /api/evaluation`

Returns aggregate evaluation metrics for models.

### Query Parameters

- `ticker`: `str | None` - Optional filter by ticker.

### Response `EvaluationResponse`

```json
{
  "models": [
    {
      "model": "gpt-4o",
      "filing_count": 12,
      "mae_t1d": 0.0234,
      "mae_t7d": 0.0456,
      "directional_accuracy_t1d": 0.65,
      "directional_accuracy_t7d": 0.58
    }
  ]
}
```

## Endpoint: `GET /api/evaluation/details`

Returns individual comparison records (Prediction joined with Filing).

### Query Parameters

- `ticker`: `str | None` - Filter by ticker.
- `model`: `str | None` - Filter by model.

### Response `ComparisonResultResponse`

```json
{
  "comparisons": [
    {
      "ticker": "AAPL",
      "accession_no": "000032019324000006",
      "model": "gpt-4o",
      "filing_date": "2024-02-01",
      "actual_t1d_return": 0.05,
      "predicted_t1d_return": 0.03,
      "error_t1d": 0.02,
      "reasoning": "Strong iPhone sales forecast..."
    }
  ]
}
```

## Endpoint: `GET /api/evaluation/top-misses`

Returns the predictions with the highest absolute error.

### Query Parameters

- `model`: `str | None` - Filter by model.
- `limit`: `int` (default 5).

### Response `TopMissesResponse`

(Same structure as `/api/evaluation/details`)

```json
{
  "comparisons": [ ... ]
}
```
