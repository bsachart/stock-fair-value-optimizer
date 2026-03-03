# Data Model Additions

There are no structural table schema migrations or database modifications required.

### `ModelEvaluation` (Schema)

This Pydantic wrapper represents aggregated calculation metrics for models across an entity of predictions. It remains structurally identical. The filtering happens prior to instantiation via SQL `WHERE p.prompt_id = ?` directly inside `db.py`.
