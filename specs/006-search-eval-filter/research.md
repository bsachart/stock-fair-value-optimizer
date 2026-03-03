# Research: Search and Prompt Evaluation Filtering

## Context

The user requires the ability to filter and search through rows on the Filings, Predictions, and Evaluation pages. Evaluation metrics also need to be isolated to a specific prompt rather than aggregating all predictions regardless of the prompt used.

## Finding 1: Client-Side Structural Filtering

**Decision**: Implement search filters using standard Svelte reactive bindings (`$derived` or `$state` with reactive blocks) on the `Filings`, `Predictions`,, and `Evaluation` list components.
**Rationale**: All current API list loads retrieve the entire payload (or a sufficiently large chunk). Filtering client-side is near-instant, preventing round-trip latency and simplifying the backend avoiding pagination search.
**Alternatives**: We could implement server-side search (`/api/filings?search=XYZ`), but for the current predictable scale, client-side is simpler, instantaneous (meeting the SC requirement), and leverages native Svelte capabilities smoothly.

## Finding 2: Isolating Evaluation by Prompt

**Decision**: Modify the `db.get_evaluation()` query and `/api/evaluation` endpoint to optionally accept a `prompt_id` query parameter. By default, the UI will select the `default` prompt (or the first available prompt) from the `/api/prompts` list and append `?prompt_id=XYZ`.
**Rationale**: Aggregations across multiple prompts skew data. The database layer `get_evaluation` uses SQL aggregations on the `predictions` table, which already carries `prompt_id`. Adding an `AND p.prompt_id = ?` block when `prompt_id` is supplied handles this securely and efficiently.
**Alternatives**: We could download all predictions and aggregate on the client, but the backend is designed to handle this computation over large lists containing actual vs. predicted values. Modifying the SQL layer is much safer and matches the architecture.
