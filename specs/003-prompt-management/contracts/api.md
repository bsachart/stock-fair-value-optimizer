# HTTP API Contracts

## `POST /api/prompts`

Create a new prompt (or clone an existing one under a new UUID).
**Request Body**:

```json
{
  "name": "My New Prompt",
  "system_prompt": "You are a quant..."
}
```

**Response**: `200 OK`

```json
{
  "id": "e8321a-uuid",
  "name": "My New Prompt",
  "system_prompt": "You are a quant...",
  "content_length": 500,
  "created_at": "...",
  "last_modified": "..."
}
```

## `PUT /api/prompts/{prompt_id}`

Updates the metadata (like name) for an existing prompt. Overwriting the template text triggers a 400 Bad Request to enforce Clone-on-Edit (the UI must POST instead).

## `DELETE /api/prompts/{prompt_id}`

Soft or hard delete a prompt.

## `POST /api/predictions/compare`

Trigger predictions to compare two prompts on the same dataset. Returns performance evaluation block.

**Request Body**:

```json
{
  "prompt_a_id": "prompt-uuid-a",
  "prompt_b_id": "prompt-uuid-b",
  "filings": [{ "ticker": "AAPL", "accession_no": "123" }],
  "models": ["openai/o3-mini", "anthropic/claude-3-opus"]
}
```

**Response**: `200 OK` - See `ComparisonRunResult` in `data-model.md`.
