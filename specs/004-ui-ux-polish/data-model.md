# Data Model: UI/UX Polish

The backend data models remain functionally identical to `003-prompt-management`, but the frontend UI now interacts with them utilizing client-side table representations and pagination wrappers.

## UI Data Structures (Virtual/Derived)

### Evaluated Model Table Row

Derived context binding for the `EvaluationMetric` model:

- `model` (Model reference name)
- `filing_count` (total run iterations)
- `r2_t1d` (computed variance)
- `r2_t7d` (computed variance)

### Filing Entity Row

- `ticker` (string)
- `accession_no` (string)
- `filing_date` (string)
- `earnings_time` (Enum: PRE_MARKET, POST_MARKET, UNKNOWN)
- `press_release_text` (string, **Truncated View**)

### Prompt History Row

- `id` (uuid)
- `name` (string)
- `created_at` (datetime)
- `content_length` (integer)
- `system_prompt` (string, **Truncated View**)

## Application View State (Svelte 5 Runes)

- `$state(page=1)`: Pagination marker
- `$state(limit=25)`: List chunk limit
- `$state(sortKey)`: Active column identifying the property path
- `$state(sortDirection)`: 'asc' or 'desc'
