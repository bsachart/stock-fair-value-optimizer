# Phase 0: Research - Prompt Deduplication and UX

## Deduplication Logic

- **Decision**: Enforce uniqueness of `system_prompt` through the `Database` API methods (`save_prompt` and `update_prompt` will check for existing text and raise a `ValueError`). The FastAPI layer will catch this and return an HTTP `409 Conflict` response with an appropriate error message.
- **Rationale**: The database layer is the single source of truth. Checking before insertion avoids SQLite unique constraint violations while allowing custom exception types for graceful API error responses.
- **Alternatives considered**:
  - Using SQLite `UNIQUE` constraint directly: Clean, but can be harder to parse constraint failure messages cleanly into 409s vs 500s. A simple `SELECT COUNT(*)` or `SELECT id` before insert handles whitespaces and offers fine-grained control.
  - Hashing: A hash column. We already have `_prompt_hash` but checking exact text works perfectly well for SQLite text columns at typical sizes and requires no schema changes.

## Large Prompt Workspace UX

- **Decision**: Transition the "New Prompt" / "Edit Prompt" UI from a constrained card/sidebar into a shadcn-svelte `Dialog` component with `max-w-4xl` sizing (or equivalent), or alternatively a `Sheet` (`side="bottom"` or `side="right"` with `w-full sm:w-[540px]`). We will use a large centered `Dialog` to maximize focus.
- **Rationale**: A large centered dialog provides ample screen real estate without navigating the user completely away from their prompt library context. It meets the "larger, more intuitive workspace" requirement perfectly.
- **Alternatives considered**: Entirely separate route (e.g., `/prompts/new`). Rejected because it breaks context and requires more boilerplate.

## Conflict Highlighting UX

- **Decision**: When creating/editing a prompt that conflicts with an existing one, the backend returns a `409 Conflict` along with the `id` of the conflicting prompt (e.g. `{"detail": "Duplicate prompt", "conflicting_id": "uuid"}`). The frontend catches this, displays an error `toast`, and visually highlights the duplicate prompt in the list.
- **Rationale**: This guides the user directly to the existing prompt instead of just throwing a blind error.
- **Alternatives considered**: Just an error message. Rejected as not helpful enough based on the feature spec.
