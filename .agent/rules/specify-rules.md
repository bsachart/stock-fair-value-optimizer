# llm-earnings-report Development Guidelines

Auto-generated from all feature plans. Last updated: 2026-03-02

## Active Technologies

- Python 3.12+ (Backend), TypeScript / Svelte 5 (Frontend) (002-visualize-predictions)
- Python 3.12+ (Pydantic v2, Polars) + OpenRouter, polars, pydantic, sqlite3 (003-prompt-management)
- Local SQLite `earnings.db` (Adding schema migration for `prompts` table UUIDs, names, length) (003-prompt-management)
- Python 3.12+ (Pydantic v2, Polars) + yfinance, edgar, OpenRouter, httpx, polars, pydantic (004-ui-ux-polish)
- Local JSON cache (predictions/, filings/) (004-ui-ux-polish)
- SQLite local proxy cache (006-search-eval-filter)

- Python 3.11+ (Pydantic v2, Polars), TypeScript (Svelte) + fastapi, uvicorn, yfinance, edgar, httpx, polars, pydantic, openai (backend); SvelteKit, shadcn-svelte, TypeScript (frontend) (001-llm-earnings-eval-ui)

## Project Structure

```text
src/
tests/
```

## Commands

cd src [ONLY COMMANDS FOR ACTIVE TECHNOLOGIES][ONLY COMMANDS FOR ACTIVE TECHNOLOGIES] pytest [ONLY COMMANDS FOR ACTIVE TECHNOLOGIES][ONLY COMMANDS FOR ACTIVE TECHNOLOGIES] ruff check .

## Code Style

Python 3.11+ (Pydantic v2, Polars), TypeScript (Svelte): Follow standard conventions

## Recent Changes

- 006-search-eval-filter: Added Python 3.12+ (Pydantic v2, Polars) + yfinance, edgar, OpenRouter, httpx, polars, pydantic
- 005-prompt-deduplication-ux: Added Python 3.12+ (Pydantic v2, Polars) + yfinance, edgar, OpenRouter, httpx, polars, pydantic
- 004-ui-ux-polish: Added Python 3.12+ (Pydantic v2, Polars) + yfinance, edgar, OpenRouter, httpx, polars, pydantic

<!-- MANUAL ADDITIONS START -->

## Version Control

- **Autonomous Commits**: The AI/LLM agent is actively encouraged and permitted to proactively commit and push code to the repository from time to time during tasks, to create logical checkpoints and act as an autonomous pair programmer.
<!-- MANUAL ADDITIONS END -->
