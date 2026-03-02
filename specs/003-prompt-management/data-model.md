# Data Model

## SQL Database (`earnings.db`)

### `prompts`

Modified to support clone-on-edit and explicit naming.

- `id`: TEXT PRIMARY KEY (UUID format)
- `name`: TEXT NOT NULL (defaults to "Prompt [date]" if omitted)
- `system_prompt`: TEXT NOT NULL
- `content_length`: INTEGER NOT NULL (derived from system_prompt length at creation)
- `created_at`: TEXT NOT NULL (ISO 8601)
- `last_modified`: TEXT NOT NULL (ISO 8601)

### `predictions`

Unchanged, but `prompt_id` is now a foreign key referencing the UUID in `prompts`.

---

## Pydantic Output Models

### `PromptRecord` (Modified)

```python
class PromptRecord(BaseModel):
    id: str
    name: str
    system_prompt: str
    content_length: int
    created_at: str
    last_modified: str
```

### `ComparisonRunResult` (New)

A unified block comparing two prompts across a shared dataset of model/filing configurations.

```python
class ComparisonRunResult(BaseModel):
    prompt_a_id: str
    prompt_b_id: str
    dataset_size: int           # Num of successful actual vs selected pairs

    # R2 Metric
    prompt_a_r2_t1d: float | None
    prompt_b_r2_t1d: float | None

    # Detailed differences
    comparisons: list[ComparisonPair]

class ComparisonPair(BaseModel):
    ticker: str
    accession_no: str
    model: str
    actual_t1d_return: float
    prompt_a_pred_t1d: float
    prompt_b_pred_t1d: float
    prompt_a_error: float
    prompt_b_error: float
    winning_prompt_id: str | None # Usually whichever has lowest absolute error
```
