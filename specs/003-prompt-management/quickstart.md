# Prompt Management Quickstart

## Local Setup

1. **DB Migration**: SQLite `earnings.db` needs schema update.
   - We'll need a script to run an `ALTER TABLE prompts ADD COLUMN name TEXT; UPDATE prompts SET name = "default" WHERE id = "...";`.
   - Also need to change `prompts.id` to UUID or at least just start writing UUIDs instead of content hashes going forward.
2. **Backend**:
   - Install dependencies if any new ones are needed for R² (e.g. `scikit-learn`), but pure Python/math or Polars works too. Let's stick to Python standard math or Polars since Polars is already in the stack (`polars` gives pearson correlation, square it for R²).
   - See `backend/schema.py` and `backend/api.py`.
3. **Frontend**:
   - Pages: `/prompts` (new CRUD interface).
   - Component: `ComparisonCard` might need a variant or extension to show the new Comparison Result Block from API.
   - State: Make sure queries to `/api/prompts` are invalidated when a prompt is generated (clone-on-edit).
