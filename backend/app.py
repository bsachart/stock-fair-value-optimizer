"""
FastAPI application — routes for filings, predictions, prompts, evaluation.

Wraps existing Python logic and persists everything to SQLite.
"""

import json
import os
import sqlite3
from contextlib import asynccontextmanager
from datetime import UTC, date, datetime, time, timedelta
from pathlib import Path

import httpx
import polars as pl
from dotenv import load_dotenv
from edgar import Company, set_identity
from fastapi import FastAPI, HTTPException, Query
from fastapi.middleware.cors import CORSMiddleware
from openai import OpenAI

from db import Database
from returns import build_returns, fetch_prices
from schema import (
    ComparePromptsRequest,
    ComparisonDetailsResponse,
    ComparisonRunResult,
    CreatePromptRequest,
    EvaluationResponse,
    FetchRequest,
    FetchResponse,
    FilingRecord,
    FilingsResponse,
    FilingTextResponse,
    ModelInfo,
    ModelsResponse,
    PredictionRecord,
    PredictionResult,
    PredictionsResponse,
    PromptRecord,
    PromptsResponse,
    RunPredictionsRequest,
    RunPredictionsResponse,
    TopMissesResponse,
    UpdatePromptRequest,
)

# Load .env from project root (one level up from backend/)
load_dotenv(Path(__file__).resolve().parent.parent / ".env")

# Market midday in UTC (1 PM ET)
_MARKET_MIDDAY_UTC = time(18, 0)

_openrouter_client: OpenAI | None = None


def _get_openrouter_client() -> OpenAI:
    global _openrouter_client
    if _openrouter_client is None:
        _openrouter_client = OpenAI(
            base_url="https://openrouter.ai/api/v1",
            api_key=os.environ.get("OPENROUTER_API_KEY", ""),
        )
    return _openrouter_client


# --- Shared database instance ---
db: Database = None


@asynccontextmanager
async def lifespan(app: FastAPI):
    global db
    if db is None:
        db = Database()
    set_identity("RE llm-earnings-eval@example.com")
    yield
    if db:
        db.close()


app = FastAPI(title="LLM Earnings Evaluation API", lifespan=lifespan)

app.add_middleware(
    CORSMiddleware,
    allow_origins=["*"],
    allow_methods=["*"],
    allow_headers=["*"],
)


# --- Helper functions ---


def _classify_earnings_time(accepted_at: datetime) -> str:
    return "PRE_MARKET" if accepted_at.time() < _MARKET_MIDDAY_UTC else "POST_MARKET"


def _extract_press_release(filing) -> str:
    """Extract press release text from an SEC 8-K filing object."""
    eight_k = filing.obj()
    if eight_k.has_press_release:
        return eight_k.press_releases[0].text()
    return filing.text()


def _query_llm(model: str, messages: list[dict]) -> dict:
    """Query an LLM via OpenRouter, with fallback for models that don't support json_object."""
    client = _get_openrouter_client()

    try:
        response = client.chat.completions.create(
            model=model,
            messages=messages,
            temperature=0.0,
            response_format={"type": "json_object"},
        )
    except Exception as e:
        err_msg = str(e).lower()
        if any(
            x in err_msg
            for x in ["json_object", "response_format", "not supported", "json mode is not enabled"]
        ):
            response = client.chat.completions.create(
                model=model,
                messages=messages,
                temperature=0.0,
            )
        else:
            raise

    raw = response.choices[0].message.content or ""
    clean = raw.strip()

    # Extract JSON from potential markdown wrapping
    if "{" in clean and "}" in clean:
        start = clean.find("{")
        end = clean.rfind("}")
        potential = clean[start : end + 1]
        try:
            json.loads(potential)
            clean = potential
        except json.JSONDecodeError:
            pass

    parsed = json.loads(clean)
    return {
        "parsed": parsed,
        "raw": raw,
        "prompt_tokens": response.usage.prompt_tokens if response.usage else 0,
        "completion_tokens": response.usage.completion_tokens if response.usage else 0,
    }


# --- API Routes ---


@app.post("/api/filings/fetch", response_model=FetchResponse)
def fetch_filings(req: FetchRequest):
    """Fetch SEC 8-K 2.02 filings for given tickers and compute actual returns."""
    all_filings: list[FilingRecord] = []
    errors: list[dict] = []

    for ticker in req.tickers:
        try:
            company = Company(ticker)
            raw_filings = company.get_filings(form="8-K")
            cutoff = (date.today() - timedelta(days=req.lookback_days)).isoformat()
            filtered = raw_filings.filter(date=f"{cutoff}:")
            earnings = [f for f in filtered if "2.02" in str(f.items)]

            if not earnings:
                errors.append(
                    {"ticker": ticker, "error": f"No 8-K Item 2.02 filings found for {ticker}"}
                )
                continue

            # Build rows for Polars DataFrame
            rows: list[dict] = []
            texts: dict[str, str] = {}  # accession_no -> press release text
            for f in earnings:
                accession_no = f.accession_no.replace("-", "")
                accepted_at = f.acceptance_datetime
                earnings_time = _classify_earnings_time(accepted_at)

                try:
                    # Attempt robust extraction with obj().press_releases
                    # Note: f.obj() can be slow/timeout for large filings
                    eight_k = f.obj()
                    if eight_k.has_press_release:
                        text = eight_k.press_releases[0].text()
                    else:
                        text = f.text()

                    if not text or len(text) < 100:
                        # Fallback to direct HTML extraction if it seems empty
                        text = f.html() or ""
                except Exception as e:
                    print(f"Warning: Extraction failed for {ticker} {accession_no}: {e}")
                    text = ""
                texts[accession_no] = text

                rows.append(
                    {
                        "ticker": ticker,
                        "filing_date": f.filing_date,
                        "accession_no": accession_no,
                        "accepted_at": accepted_at,
                        "earnings_time": earnings_time,
                    }
                )

            # Compute returns using Polars join_asof
            filings_df = pl.DataFrame(rows).with_columns(
                pl.col("filing_date").cast(pl.Date),
                pl.col("accepted_at").cast(pl.Datetime("us", "UTC")),
            )
            filing_dates = filings_df["filing_date"].to_list()
            prices = fetch_prices([ticker], filing_dates)
            filings_with_returns = build_returns(filings_df, prices)

            for row in filings_with_returns.iter_rows(named=True):
                record = FilingRecord(
                    ticker=row["ticker"],
                    accession_no=row["accession_no"],
                    filing_date=row["filing_date"].isoformat()
                    if isinstance(row["filing_date"], date)
                    else str(row["filing_date"]),
                    accepted_at=row["accepted_at"].isoformat()
                    if isinstance(row["accepted_at"], datetime)
                    else str(row["accepted_at"]),
                    earnings_time=row["earnings_time"],
                    press_release_text=texts.get(row["accession_no"], ""),
                    actual_t1d_return=row.get("actual_t1d_return"),
                    actual_t7d_return=row.get("actual_t7d_return"),
                )
                db.upsert_filing(record)
                all_filings.append(record)

        except Exception as e:
            errors.append({"ticker": ticker, "error": str(e)})

    return FetchResponse(filings=all_filings, errors=errors)


@app.get("/api/filings", response_model=FilingsResponse)
def list_filings(ticker: str | None = Query(None)):
    return FilingsResponse(filings=db.get_filings(ticker))


@app.get("/api/filings/{ticker}/{accession_no}/text", response_model=FilingTextResponse)
def get_filing_text(ticker: str, accession_no: str):
    filing = db.get_filing(ticker, accession_no)
    if not filing:
        raise HTTPException(status_code=404, detail="Filing not found")
    return FilingTextResponse(
        ticker=filing.ticker,
        accession_no=filing.accession_no,
        press_release_text=filing.press_release_text,
    )


@app.post("/api/predictions/run", response_model=RunPredictionsResponse)
def run_predictions(req: RunPredictionsRequest):
    """Run LLM predictions for selected filings x models."""
    results: list[PredictionResult] = []
    errors: list[dict] = []

    # Get the prompt
    prompt = db.get_prompt(req.prompt_id)
    if not prompt:
        prompt_id = db.get_default_prompt_id()
        prompt = db.get_prompt(prompt_id)
        if not prompt:
            raise HTTPException(status_code=404, detail="Prompt not found")

    for filing_ref in req.filings:
        ticker = filing_ref["ticker"]
        accession_no = filing_ref["accession_no"]

        filing = db.get_filing(ticker, accession_no)
        if not filing:
            errors.append(
                {
                    "ticker": ticker,
                    "accession_no": accession_no,
                    "model": "",
                    "error": "Filing not found",
                }
            )
            continue

        for model in req.models:
            # Check cache
            existing = db.get_prediction(ticker, accession_no, model, prompt.id)
            if existing:
                results.append(
                    PredictionResult(
                        ticker=ticker,
                        accession_no=accession_no,
                        model=model,
                        predicted_t1d_return=existing.predicted_t1d_return,
                        predicted_t7d_return=existing.predicted_t7d_return,
                        reasoning=existing.reasoning,
                        cached=True,
                        queried_at=existing.queried_at,
                    )
                )
                continue

            # Build messages
            messages = [
                {"role": "system", "content": prompt.system_prompt},
                {
                    "role": "user",
                    "content": f"Ticker: {ticker}\n\n{filing.press_release_text.strip()}",
                },
            ]

            try:
                llm_result = _query_llm(model, messages)
                parsed = llm_result["parsed"]

                pred = PredictionRecord(
                    ticker=ticker,
                    accession_no=accession_no,
                    model=model,
                    prompt_id=prompt.id,
                    predicted_t1d_return=float(parsed.get("t1d_return", 0.0)),
                    predicted_t7d_return=float(parsed.get("t7d_return", 0.0)),
                    reasoning=str(parsed.get("reasoning", "")),
                    raw_response=llm_result["raw"],
                    prompt_tokens=llm_result["prompt_tokens"],
                    completion_tokens=llm_result["completion_tokens"],
                    queried_at=datetime.now(tz=UTC).isoformat(),
                )
                db.upsert_prediction(pred)

                results.append(
                    PredictionResult(
                        ticker=ticker,
                        accession_no=accession_no,
                        model=model,
                        predicted_t1d_return=pred.predicted_t1d_return,
                        predicted_t7d_return=pred.predicted_t7d_return,
                        reasoning=pred.reasoning,
                        cached=False,
                        queried_at=pred.queried_at,
                    )
                )
            except Exception as e:
                errors.append(
                    {
                        "ticker": ticker,
                        "accession_no": accession_no,
                        "model": model,
                        "error": str(e),
                    }
                )

    return RunPredictionsResponse(predictions=results, errors=errors)


@app.post("/api/predictions/compare", response_model=ComparisonRunResult)
def compare_prompts(req: ComparePromptsRequest):
    p_a = db.get_prompt(req.prompt_a_id)
    p_b = db.get_prompt(req.prompt_b_id)
    if not p_a or not p_b:
        raise HTTPException(status_code=404, detail="One or both prompts not found")

    run_req_a = RunPredictionsRequest(
        filings=req.filings, models=req.models, prompt_id=req.prompt_a_id
    )
    run_predictions(run_req_a)

    run_req_b = RunPredictionsRequest(
        filings=req.filings, models=req.models, prompt_id=req.prompt_b_id
    )
    run_predictions(run_req_b)

    return db.compare_prompts(req.prompt_a_id, req.prompt_b_id, req.filings, req.models)


@app.get("/api/predictions", response_model=PredictionsResponse)
def list_predictions(ticker: str | None = Query(None), model: str | None = Query(None)):
    return PredictionsResponse(predictions=db.get_predictions(ticker, model))


@app.get("/api/models", response_model=ModelsResponse)
def list_models():
    """List available models from OpenRouter."""
    try:
        response = httpx.get("https://openrouter.ai/api/v1/models")
        response.raise_for_status()
        models = [
            ModelInfo(id=m["id"], name=m.get("name", m["id"]))
            for m in response.json()["data"]
            if m["pricing"]["prompt"] == "0" and m["pricing"]["completion"] == "0"
        ]
        return ModelsResponse(models=models)
    except Exception as e:
        raise HTTPException(status_code=500, detail=f"Failed to fetch models: {e}") from e


@app.get("/api/prompts", response_model=PromptsResponse)
def list_prompts():
    return PromptsResponse(prompts=db.get_prompts())


@app.post("/api/prompts", response_model=PromptRecord, status_code=201)
def create_prompt(req: CreatePromptRequest):
    try:
        return db.save_prompt(system_prompt=req.system_prompt, name=req.name)
    except ValueError as e:
        raise HTTPException(
            status_code=409,
            detail={
                "message": "A prompt with this exact content already exists",
                "conflicting_id": str(e),
            },
        ) from e


@app.put("/api/prompts/{prompt_id}", response_model=PromptRecord)
def update_prompt(prompt_id: str, req: UpdatePromptRequest):
    prompt = db.update_prompt(prompt_id, name=req.name)
    if not prompt:
        raise HTTPException(status_code=404, detail="Prompt not found")
    return prompt


@app.delete("/api/prompts/{prompt_id}", status_code=204)
def delete_prompt(prompt_id: str):
    try:
        db.delete_prompt(prompt_id)
    except sqlite3.IntegrityError as e:
        raise HTTPException(
            status_code=400,
            detail="Cannot delete prompt with existing predictions. Remove predictions first.",
        ) from e


@app.get("/api/evaluation", response_model=EvaluationResponse)
def get_evaluation(ticker: str | None = Query(None), prompt_id: str | None = Query(None)):
    return EvaluationResponse(models=db.get_evaluation(ticker, prompt_id))


@app.get("/api/evaluation/details", response_model=ComparisonDetailsResponse)
def get_evaluation_details(
    ticker: str | None = Query(None),
    model: str | None = Query(None),
    prompt_id: str | None = Query(None),
):
    return ComparisonDetailsResponse(
        comparisons=db.get_comparison_details(ticker, model, prompt_id)
    )


@app.get("/api/evaluation/top-misses", response_model=TopMissesResponse)
def get_top_misses(model: str | None = Query(None), limit: int = Query(5, ge=1, le=50)):
    return TopMissesResponse(comparisons=db.get_top_misses(model, limit))
