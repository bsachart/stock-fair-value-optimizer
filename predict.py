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

    try:
        response = _client.chat.completions.create(
            model=model,
            messages=messages,
            temperature=0.0,
            response_format={"type": "json_object"},
        )
    except Exception as e:
        # Fallback if the model doesn't support json_object mode
        # Catch various strings: "json_object", "response_format", "not supported"
        err_msg = str(e).lower()
        if any(x in err_msg for x in ["json_object", "response_format", "not supported"]):
            response = _client.chat.completions.create(
                model=model,
                messages=messages,
                temperature=0.0,
            )
        else:
            raise e

    raw = response.choices[0].message.content or ""
    clean_raw = raw.strip()

    # Extract JSON from potential markdown or surrounding text
    if "{" in clean_raw and "}" in clean_raw:
        # If it looks like it has a JSON object, try to extract just the object
        start = clean_raw.find("{")
        end = clean_raw.rfind("}")
        potential_json = clean_raw[start : end + 1]
        try:
            # Test if it's valid JSON; if so, use it
            json.loads(potential_json)
            clean_raw = potential_json
        except json.JSONDecodeError:
            # If not, fall back to whatever we had
            pass

    try:
        parsed = EarningsPrediction.model_validate(json.loads(clean_raw))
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
