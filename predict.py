"""
Queries an LLM via OpenRouter and persists results to disk.

Cache layout:
    predictions/{ticker}/{accession_no}_{model_slug}.json
"""

import json
import os
from datetime import UTC, datetime

import httpx
from openai import OpenAI
from pydantic import ValidationError

from paths import PredictionPath
from schema import EarningsPrediction, PredictionRecord

_client = OpenAI(
    base_url="https://openrouter.ai/api/v1",
    api_key=os.environ.get("OPENROUTER_API_KEY"),
)


def list_free_models() -> list[str]:
    response = httpx.get("https://openrouter.ai/api/v1/models")
    response.raise_for_status()
    return [
        m["id"]
        for m in response.json()["data"]
        if m["pricing"]["prompt"] == "0" and m["pricing"]["completion"] == "0"
    ]


def query_model(
    *,
    ticker: str,
    filing_date: str,
    accession_no: str,
    model: str,
    messages: list[dict],
    predictions_dir: str = "predictions",
) -> PredictionRecord:
    path = PredictionPath(ticker=ticker, accession_no=accession_no, model=model).to_path(
        predictions_dir
    )

    if path.exists():
        return PredictionRecord.model_validate_json(path.read_text(encoding="utf-8"))

    response = _client.chat.completions.create(
        model=model,
        messages=messages,
        temperature=0.0,
        response_format={"type": "json_object"},
    )
    raw = response.choices[0].message.content or ""

    try:
        parsed = EarningsPrediction.model_validate(json.loads(raw))
    except (ValidationError, ValueError, json.JSONDecodeError) as e:
        raise ValueError(
            f"Failed to parse response for {ticker}/{accession_no} with {model}.\nRaw:\n{raw}"
        ) from e

    record = PredictionRecord(
        ticker=ticker,
        filing_date=filing_date,
        accession_no=accession_no,
        model=model,
        parsed=parsed,
        raw=raw,
        prompt_tokens=response.usage.prompt_tokens if response.usage else 0,
        completion_tokens=response.usage.completion_tokens if response.usage else 0,
        queried_at=datetime.now(tz=UTC),
    )
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(record.model_dump_json(indent=2), encoding="utf-8")
    return record
