# Research: Visualization and Evaluation Separation

## Frontend: Comparing Metrics (Predicted vs. Actual)

- **Decision**: Use a "Comparison Card" component with a dual-bar or high-contrast label layout.
- **Rationale**: User explicitly requested moving away from dense tables. Cards allow for better visual grouping of related metrics (T1D, T7D) and their corresponding deltas.
- **Alternatives considered**:
  - Expanding table rows (rejected as primary view, but kept as secondary for "View Details").
  - Heatmaps (rejected as too complex for simple side-by-side comparison).

## Frontend: Benchmark Timeline Chart

- **Decision**: Use a lightweight charting library like `recharts` (if available) or `layerchart`. Since the user is using `Shadcn`, we will prioritize components that fit the Tailwind/Shadcn aesthetic.
- **Rationale**: A timeline is essential for answering "How does this model perform over time for a specific ticker?".
- **Alternatives considered**:
  - Simple Sparklines (rejected as they lack the scale needed for multi-model comparison).

## Backend: Evaluation Data Drill-Down

- **Decision**: Add a join query to `db.py` that returns individual `ComparisonResult` records (Prediction joined with Filing).
- **Rationale**: Currently, the API only provides aggregates (`mae_t1d`, etc.) or raw `PredictionRecord`s (which lack `actual_t1d_return`). To show a timeline or a "Top Misses" list, we need the joined data.
- **Alternatives considered**:
  - Joining on the frontend (rejected due to data volume and performance concerns when handling hundreds of records across multiple models).

## Navigation: Functional Hubs

- **Decision**: Separate the UI into two primary routes: `/` (Predictions) and `/evaluation` (Historical).
- **Rationale**: Directly addresses "Separate the purposes of Predictions and Evaluation clearly."
- **Alternatives considered**:
  - Tabbed view on a single page (rejected to provide a cleaner state for each "mode").

## Summary Table

| Unknown          | Research Outcome                                                                |
| ---------------- | ------------------------------------------------------------------------------- |
| Charting Library | Svelte-compatible charts (e.g., LayerChart or Recharts)                         |
| Join Logic       | SQL JOIN in `db.py` to provide comparative results                              |
| UI Hierarchy     | Strict separation between Active (Predictions) and Historical (Evaluation) hubs |
