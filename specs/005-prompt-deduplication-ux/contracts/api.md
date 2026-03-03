# Phase 1: API Contracts - Prompt Deduplication

## Prompt Endpoints (`/api/prompts`)

### 1. Create a Prompt (`POST /api/prompts`)

This endpoint registers a new system prompt.

**Request Body** (`application/json`):

```json
{
  "system_prompt": "You are a quantitative analyst...",
  "name": "Base Quant Model v2"
}
```

**Normal Response** (`200 OK`):
Returns the created `PromptRecord`.

**Conflict Response** (`409 Conflict`):
Returned if a prompt with the _exact_ (trimmed) content already exists.

```json
{
  "detail": {
    "message": "A prompt with this exact content already exists",
    "conflicting_id": "c0e4e2585c54"
  }
}
```

### 2. Update a Prompt (`PUT /api/prompts/{prompt_id}`)

This endpoint updates an existing prompt's name.

_Note: If we allow updating content (currently we only update name), the deduplication check must exclude the prompt's own ID from the check to ensure you can save a prompt without conflicting with itself._

**Request Body** (`application/json`):

```json
{
  "name": "Updated Name"
}
```

**Normal Response** (`200 OK`):
Returns the updated `PromptRecord`.
