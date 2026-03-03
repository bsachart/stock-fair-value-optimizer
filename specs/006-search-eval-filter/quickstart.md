# Quickstart Guide: Testing Filters

This repository modification implements entirely reactive and parameter-driven search logic with no setup tasks.

## 1. Verifying Database API

Ensure that filtering works at the SQLite backend. Wait for server reload.
Run `curl -s localhost:8000/api/evaluation?prompt_id=default` and compare it to `curl -s localhost:8000/api/evaluation` after you create diverging predictions across distinct prompts.

## 2. Navigating the UI

- **Filings List**: `http://localhost:5173/filings` (Type text to shrink list immediately)
- **Predictions**: `http://localhost:5173/predictions` (Type model names)
- **Evaluation**: `http://localhost:5173/evaluation` (Select prompt from dropdown instantly re-renders metric cards safely isolating their source prompt).
