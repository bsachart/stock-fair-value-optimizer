# Data Model: LLM Earnings Evaluation UI

**Feature**: 001-llm-earnings-eval-ui  
**Date**: 2026-03-02

## Entity Relationship

```mermaid
erDiagram
    FILING ||--o{ PREDICTION : "has many"
    PROMPT ||--o{ PREDICTION : "used by"

    FILING {
        text ticker PK
        text accession_no PK
        date filing_date
        datetime accepted_at
        text earnings_time
        text press_release_text
        real actual_t1d_return
        real actual_t7d_return
    }

    PREDICTION {
        text accession_no FK
        text ticker FK
        text model PK
        text prompt_id FK
        real predicted_t1d_return
        real predicted_t7d_return
        text reasoning
        text raw_response
        int prompt_tokens
        int completion_tokens
        datetime queried_at
    }

    PROMPT {
        text id PK
        text system_prompt
        datetime created_at
    }
```

## Tables

### `filings`

Stores fetched SEC 8-K Item 2.02 filings with computed actual returns.

| Column             | Type     | Constraints    | Notes                                         |
| ------------------ | -------- | -------------- | --------------------------------------------- |
| ticker             | TEXT     | PK (composite) | Stock symbol                                  |
| accession_no       | TEXT     | PK (composite) | SEC accession number (no dashes)              |
| filing_date        | DATE     | NOT NULL       | Date of the 8-K filing                        |
| accepted_at        | DATETIME | NOT NULL       | SEC acceptance timestamp (UTC)                |
| earnings_time      | TEXT     | NOT NULL       | `PRE_MARKET` or `POST_MARKET`                 |
| press_release_text | TEXT     | NOT NULL       | Full press release content                    |
| actual_t1d_return  | REAL     | NULLABLE       | 1-day return (null if price data unavailable) |
| actual_t7d_return  | REAL     | NULLABLE       | 7-day return (null if price data unavailable) |

### `predictions`

Stores LLM prediction results, keyed by filing × model × prompt.

| Column               | Type     | Constraints                  | Notes                    |
| -------------------- | -------- | ---------------------------- | ------------------------ |
| ticker               | TEXT     | PK (composite), FK → filings |                          |
| accession_no         | TEXT     | PK (composite), FK → filings |                          |
| model                | TEXT     | PK (composite)               | OpenRouter model ID      |
| prompt_id            | TEXT     | PK (composite), FK → prompts | Links to the prompt used |
| predicted_t1d_return | REAL     | NOT NULL                     | Model's 1-day prediction |
| predicted_t7d_return | REAL     | NOT NULL                     | Model's 7-day prediction |
| reasoning            | TEXT     |                              | Model's reasoning text   |
| raw_response         | TEXT     | NOT NULL                     | Full raw LLM response    |
| prompt_tokens        | INTEGER  | NOT NULL                     | Token usage              |
| completion_tokens    | INTEGER  | NOT NULL                     | Token usage              |
| queried_at           | DATETIME | NOT NULL                     | UTC timestamp            |

### `prompts`

Stores prompt configurations used for LLM queries.

| Column        | Type     | Constraints | Notes                  |
| ------------- | -------- | ----------- | ---------------------- |
| id            | TEXT     | PK          | UUID or hash           |
| system_prompt | TEXT     | NOT NULL    | The system prompt text |
| created_at    | DATETIME | NOT NULL    | UTC timestamp          |

## Validation Rules

- `earnings_time` must be one of: `PRE_MARKET`, `POST_MARKET`
- Return values are decimals (e.g., 0.05 for +5%, -0.03 for -3%)
- `accession_no` stored without dashes (matches existing convention)
- `model` stored as full OpenRouter model ID (e.g., `arcee-ai/trinity-large-preview:free`)
- A prediction is uniquely identified by (ticker, accession_no, model, prompt_id) — this allows re-running with different prompts
