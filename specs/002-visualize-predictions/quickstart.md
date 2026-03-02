# Quickstart: 002-visualize-predictions

## Key Paths

- **Backend**: `backend/app.py` (API), `backend/db.py` (JOIN queries)
- **Frontend Components**: `frontend/src/lib/components/ComparisonCard.svelte`, `frontend/src/lib/components/ModelLeaderboard.svelte`, `frontend/src/lib/components/TickerPerformanceTimeline.svelte`
- **Frontend Routes**: `frontend/src/routes/(index)/+page.svelte` (Predictions), `frontend/src/routes/evaluation/+page.svelte` (Evaluation)

## Testing the Feature

### Backend (pytest)

```bash
pytest backend/tests/test_evaluation.py
```

### Frontend (User Flow)

1.  Navigate to `/` (Predictions Tab). Run a prediction for a historical ticker (e.g., TSLA). Verify the "Result Card" shows side-by-side Predicted vs. Actual return.
2.  Navigate to `/evaluation`. Select "TSLA" from the ticker filter. Verify the leaderboard and timeline chart update correctly.
3.  Click an MAE metric in the Model Leaderboard. Verify the "Detailed Comparisons" table displays the high-error predictions.

## Local Development Hub

- **Backend**: `uvicorn app:app --reload` (port 8000)
- **Frontend**: `npm run dev` (port 5173 / 3000)
