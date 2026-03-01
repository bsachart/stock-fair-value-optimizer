"""
One-time migration: reads existing file-based earnings reports and predictions
into the SQLite database.

Run: python migrate.py
"""

import json
import sys
from datetime import UTC, date, datetime, time
from pathlib import Path

import polars as pl

from db import Database
from returns import build_returns, fetch_prices
from schema import FilingRecord, PredictionRecord

# Paths relative to project root
_PROJECT_ROOT = Path(__file__).parent.parent
_EARNINGS_DIR = _PROJECT_ROOT / "earnings_reports"
_PREDICTIONS_DIR = _PROJECT_ROOT / "predictions"

# Market midday in UTC (1 PM ET) — matches the original config.py
_MARKET_MIDDAY_UTC = time(18, 0)


def _parse_filing_path(path: Path) -> dict | None:
    """Parse a filing filename: {TICKER}_{date}_{accession}_{timestamp}.txt"""
    parts = path.stem.split("_")
    try:
        return {
            "ticker": parts[0],
            "filing_date": date.fromisoformat(parts[1]),
            "accession_no": parts[2],
            "accepted_at": datetime.fromtimestamp(int(parts[3]), tz=UTC),
        }
    except (IndexError, ValueError):
        return None


def _classify_earnings_time(accepted_at: datetime) -> str:
    return "PRE_MARKET" if accepted_at.time() < _MARKET_MIDDAY_UTC else "POST_MARKET"


def _parse_prediction_path(path: Path) -> dict | None:
    """Parse: {TICKER}_{accession}_{model-slug}.json"""
    stem = path.stem
    try:
        ticker, rest = stem.split("_", 1)
        accession_no, slug = rest.rsplit("_", 1)
        model = slug.replace("--", "/")
        return {"ticker": ticker, "accession_no": accession_no, "model": model}
    except (ValueError, IndexError):
        return None


def migrate(db: Database) -> dict:
    """Migrate file-based data to SQLite. Returns summary stats."""
    filings_migrated = 0
    predictions_migrated = 0
    errors: list[str] = []

    if not _EARNINGS_DIR.exists():
        return {"filings": 0, "predictions": 0, "errors": ["No earnings_reports directory"]}

    # Parse all filing paths into rows
    rows: list[dict] = []
    texts: dict[tuple[str, str], str] = {}  # (ticker, accession_no) -> text

    for ticker_dir in sorted(_EARNINGS_DIR.iterdir()):
        if not ticker_dir.is_dir():
            continue
        for path in sorted(ticker_dir.glob("*.txt")):
            parsed = _parse_filing_path(path)
            if parsed is None:
                errors.append(f"Could not parse {path.name}")
                continue
            key = (parsed["ticker"], parsed["accession_no"])
            texts[key] = path.read_text(encoding="utf-8")
            rows.append(
                {
                    "ticker": parsed["ticker"],
                    "filing_date": parsed["filing_date"],
                    "accession_no": parsed["accession_no"],
                    "accepted_at": parsed["accepted_at"],
                    "earnings_time": _classify_earnings_time(parsed["accepted_at"]),
                }
            )

    if not rows:
        return {"filings": 0, "predictions": 0, "errors": errors}

    # Build a Polars DataFrame and compute returns via join_asof
    filings_df = pl.DataFrame(rows).with_columns(
        pl.col("filing_date").cast(pl.Date),
        pl.col("accepted_at").cast(pl.Datetime("us", "UTC")),
    )

    tickers = filings_df["ticker"].unique().to_list()
    filing_dates = filings_df["filing_date"].to_list()

    print(f"  Fetching prices for {len(tickers)} tickers...")
    prices = fetch_prices(tickers, filing_dates)
    filings_with_returns = build_returns(filings_df, prices)

    # Insert into SQLite
    for row in filings_with_returns.iter_rows(named=True):
        key = (row["ticker"], row["accession_no"])
        filing = FilingRecord(
            ticker=row["ticker"],
            accession_no=row["accession_no"],
            filing_date=row["filing_date"].isoformat()
            if isinstance(row["filing_date"], date)
            else str(row["filing_date"]),
            accepted_at=row["accepted_at"].isoformat()
            if isinstance(row["accepted_at"], datetime)
            else str(row["accepted_at"]),
            earnings_time=row["earnings_time"],
            press_release_text=texts.get(key, ""),
            actual_t1d_return=row.get("actual_t1d_return"),
            actual_t7d_return=row.get("actual_t7d_return"),
        )
        db.upsert_filing(filing)
        filings_migrated += 1

    # Migrate predictions
    if _PREDICTIONS_DIR.exists():
        default_prompt_id = db.get_default_prompt_id()
        for ticker_dir in sorted(_PREDICTIONS_DIR.iterdir()):
            if not ticker_dir.is_dir():
                continue
            for path in sorted(ticker_dir.glob("*.json")):
                parsed = _parse_prediction_path(path)
                if parsed is None:
                    errors.append(f"Could not parse prediction {path.name}")
                    continue
                try:
                    data = json.loads(path.read_text(encoding="utf-8"))
                except json.JSONDecodeError:
                    errors.append(f"Invalid JSON in {path.name}")
                    continue

                pred = PredictionRecord(
                    ticker=parsed["ticker"],
                    accession_no=parsed["accession_no"],
                    model=parsed["model"],
                    prompt_id=default_prompt_id,
                    predicted_t1d_return=data.get("parsed", {}).get("t1d_return", 0.0),
                    predicted_t7d_return=data.get("parsed", {}).get("t7d_return", 0.0),
                    reasoning=data.get("parsed", {}).get("reasoning", ""),
                    raw_response=data.get("raw", ""),
                    prompt_tokens=data.get("prompt_tokens", 0),
                    completion_tokens=data.get("completion_tokens", 0),
                    queried_at=data.get("queried_at", datetime.now(tz=UTC).isoformat()),
                )
                db.upsert_prediction(pred)
                predictions_migrated += 1

    return {"filings": filings_migrated, "predictions": predictions_migrated, "errors": errors}


if __name__ == "__main__":
    print("Migrating file-based data to SQLite...")
    db = Database()
    stats = migrate(db)
    db.close()
    print("\nMigration complete:")
    print(f"  Filings: {stats['filings']}")
    print(f"  Predictions: {stats['predictions']}")
    if stats["errors"]:
        print(f"  Errors: {len(stats['errors'])}")
        for e in stats["errors"]:
            print(f"    - {e}")
    sys.exit(0)
