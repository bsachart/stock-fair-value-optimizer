# Phase 1: Data Model Updates - Prompt Deduplication

## `prompts` Table (SQLite)

- No schema migrations are strictly necessary. The validation is purely logical before insertion.

### Enforced Rules

- **Uniqueness**: `system_prompt` must be logically unique. When saving or updating a prompt via `Database.save_prompt` or `Database.update_prompt`, the system must query `SELECT id FROM prompts WHERE system_prompt = ?`.
- **Trimming**: The system must `strip()` leading and trailing whitespaces from the prompt text before checking and before saving, to prevent trivial bypasses (e.g. adding a hidden space at the end to duplicate content).

### Example SQL Check

```sql
SELECT id FROM prompts WHERE system_prompt = ?
```

If a row is returned, the DB layer raises a `ValueError("A prompt with this exact content already exists")`.

## Data Mapping

- `PromptRecord` Pydantic models remain entirely untouched.
- `Exception` handling mapping:
  - `ValueError` -> mapped in `FastAPI` routes to HTTP `409 Conflict` containing the conflicting `PromptRecord`'s ID if possible, otherwise just a generic `409` string error.
