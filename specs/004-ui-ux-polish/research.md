# Post-Planning Research: UI/UX Polish

## Technical Decisions

### Shadcn Svelte Layout & Navigation

**Decision**: Use `shadcn-svelte` sidebar or a custom responsive flex layout with standard Shadcn UI primitives for the main navigation. Create a unified layout in `frontend/src/routes/+layout.svelte`.
**Rationale**: Shadcn-svelte provides atomic, customizable primitives. The new layout will give the app a polished, "dashboard" feel and resolve responsive navigation challenges.
**Alternatives**: Pre-built dashboard templates (less flexible, conflicts with our existing SvelteKit structure).

### Complex UI States (Loading & Feedback)

**Decision**: Utilize `lucide-svelte` icons (spinners) and `shadcn-svelte` Skeleton components during Prediction/Comparison API calls. Use `svelte-sonner` (default in Shadcn-Svelte) for toast notifications triggered upon API success/failure.
**Rationale**: Meets FR-002 and FR-005. Skeletons indicate layout shape while fetching, and Sonner handles asynchronous task queues smoothly.

### Advanced Data Density (Tables)

**Decision**: Implement standard Svelte `{#each}` loops wrapped in Shadcn Table primitives (`Table`, `TableHeader`, `TableRow`, `TableCell`) mimicking data-table logic, adding custom client-side sorting and pagination states.
**Rationale**: For SvelteKit, utilizing native state reactivity with `$state()` for sorting/pagination is straightforward and lightweight compared to adding a heavy third-party table library (like Tanstack Table, unless required for extreme complexity).
**Alternatives**: Integrating `@tanstack/svelte-table` (may be overkill as datasets are fetched fully or are small-to-medium in size).

### Text Truncation and Expansion

**Decision**: Use CSS `truncate`, `line-clamp`, and Shadcn `Popover` or `Dialog` primitives to reveal full content on click for long prompts and reasoning text.
**Rationale**: Meets FR-006 to keep data tables readable.

## Unknowns Resolved

- **How to implement sorting/pagination without heavy dependencies?** Native Svelte 5 `$state()` combined with array slicing and sorting is performant for client-side lists returned from SQLite.
- **How to manage toast lifecycle?** `svelte-sonner` handles overlapping and asynchronous toast updates natively.
