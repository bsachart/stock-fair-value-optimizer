# Quickstart: LLM Earnings Evaluation UI

**Feature**: 001-llm-earnings-eval-ui

## Prerequisites

- Python 3.11+
- Node.js 18+
- OpenRouter API key (set as `OPENROUTER_API_KEY` environment variable)

## Setup

### Backend

```bash
cd backend
pip install -e ".[dev]"
```

### Frontend

```bash
cd frontend
npm install
```

## Running

### Start the backend

```bash
cd backend
uvicorn app:app --reload --port 8000
```

### Start the frontend

```bash
cd frontend
npm run dev
```

The UI opens at `http://localhost:5173` and talks to the API at `http://localhost:8000`.

## Development

### Run tests

```bash
cd backend
pytest
```

### Lint & format

```bash
ruff check .
ruff format .
```

## First Use

1. Open `http://localhost:5173`
2. Enter a ticker (e.g., "AAPL") and click **Fetch**
3. Browse fetched filings in the table
4. Click a filing to view the press-release text
5. Select filings + models, click **Run Predictions**
6. Open the **Evaluation** tab to compare model accuracy
