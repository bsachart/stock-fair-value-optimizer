# API Contracts: LLM Earnings Evaluation UI

**Feature**: 001-llm-earnings-eval-ui  
**Date**: 2026-03-02  
**Base URL**: `http://localhost:8000`

## Endpoints

### Filings

#### `POST /api/filings/fetch`

Fetch SEC 8-K 2.02 filings for given tickers and compute actual returns.

**Request**:

```json
{
  "tickers": ["AAPL", "MSFT"],
  "lookback_days": 365
}
```

**Response** `200`:

```json
{
  "filings": [
    {
      "ticker": "AAPL",
      "accession_no": "000032019325000055",
      "filing_date": "2025-05-01",
      "accepted_at": "2025-05-01T20:30:21Z",
      "earnings_time": "POST_MARKET",
      "actual_t1d_return": 0.032,
      "actual_t7d_return": -0.011
    }
  ],
  "errors": [{ "ticker": "XYZ", "error": "No 8-K Item 2.02 filings found" }]
}
```

---

#### `GET /api/filings`

List all stored filings. Supports optional ticker filter.

**Query params**: `?ticker=AAPL`

**Response** `200`:

```json
{
  "filings": [...]
}
```

---

#### `GET /api/filings/{ticker}/{accession_no}/text`

Get the full press-release text for a filing.

**Response** `200`:

```json
{
  "ticker": "AAPL",
  "accession_no": "000032019325000055",
  "press_release_text": "Exhibit 99.1\nApple reports second quarter..."
}
```

---

### Predictions

#### `POST /api/predictions/run`

Run LLM predictions for selected filings × models.

**Request**:

```json
{
  "filings": [{ "ticker": "AAPL", "accession_no": "000032019325000055" }],
  "models": ["arcee-ai/trinity-large-preview:free"],
  "prompt_id": "default"
}
```

**Response** `200`:

```json
{
  "predictions": [
    {
      "ticker": "AAPL",
      "accession_no": "000032019325000055",
      "model": "arcee-ai/trinity-large-preview:free",
      "predicted_t1d_return": 0.03,
      "predicted_t7d_return": 0.05,
      "reasoning": "Apple reported Q2 2025 revenue...",
      "cached": false,
      "queried_at": "2026-03-02T00:00:00Z"
    }
  ],
  "errors": [
    {
      "ticker": "AAPL",
      "accession_no": "000032019325000055",
      "model": "bad-model/v1",
      "error": "Failed to parse response"
    }
  ]
}
```

---

#### `GET /api/predictions`

List all stored predictions. Supports optional filters.

**Query params**: `?ticker=AAPL&model=arcee-ai/trinity-large-preview:free`

**Response** `200`:

```json
{
  "predictions": [...]
}
```

---

### Models

#### `GET /api/models`

List available LLM models from OpenRouter.

**Response** `200`:

```json
{
  "models": [
    {
      "id": "arcee-ai/trinity-large-preview:free",
      "name": "Trinity Large Preview"
    }
  ]
}
```

---

### Prompts

#### `GET /api/prompts`

List saved prompts.

**Response** `200`:

```json
{
  "prompts": [
    {
      "id": "default",
      "system_prompt": "You are a quantitative analyst...",
      "created_at": "2026-03-02T00:00:00Z"
    }
  ]
}
```

#### `POST /api/prompts`

Save a new prompt.

**Request**:

```json
{
  "system_prompt": "You are a quantitative analyst..."
}
```

**Response** `201`:

```json
{
  "id": "abc123",
  "system_prompt": "You are a quantitative analyst...",
  "created_at": "2026-03-02T00:00:00Z"
}
```

---

### Evaluation

#### `GET /api/evaluation`

Get aggregate evaluation metrics. Supports optional ticker filter.

**Query params**: `?ticker=AAPL`

**Response** `200`:

```json
{
  "models": [
    {
      "model": "arcee-ai/trinity-large-preview:free",
      "filing_count": 12,
      "mae_t1d": 0.042,
      "mae_t7d": 0.067,
      "directional_accuracy_t1d": 0.75,
      "directional_accuracy_t7d": 0.58
    }
  ]
}
```

## Error Format

All errors follow:

```json
{
  "detail": "Human-readable error message"
}
```

Status codes: `400` (bad request), `404` (not found), `500` (internal error).
