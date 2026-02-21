"""
Loads and classifies saved earnings filings from disk.
"""

from datetime import UTC, datetime
from pathlib import Path

import polars as pl

from config import Config

_SCHEMA = {
    "ticker": pl.String,
    "filing_date": pl.Date,
    "accepted_at": pl.Datetime("us", "UTC"),
    "earnings_time": pl.String,
}


def _parse_row(ticker: str, path: Path) -> dict | None:
    parts = path.stem.split("_")
    try:
        return {
            "ticker": ticker,
            "filing_date": parts[1],
            "accepted_at": datetime.fromtimestamp(int(parts[3]), tz=UTC),
        }
    except (IndexError, ValueError):
        return None


def load_filings(ticker: str, config: Config) -> pl.DataFrame:
    folder = Path(config.output_dir) / ticker
    if not folder.exists():
        return pl.DataFrame(schema=_SCHEMA)

    rows = [r for path in folder.glob("*.txt") if (r := _parse_row(ticker, path)) is not None]
    if not rows:
        return pl.DataFrame(schema=_SCHEMA)

    return (
        pl.DataFrame(rows)
        .with_columns(
            pl.col("filing_date").str.to_date(),
            pl.col("accepted_at").cast(pl.Datetime("us", "UTC")),
        )
        .with_columns(
            pl.when(pl.col("accepted_at").dt.hour() < config.market_open_hour_utc)
            .then(pl.lit("PRE_MARKET"))
            .otherwise(pl.lit("POST_MARKET"))
            .alias("earnings_time")
        )
    )


def load_all_filings(config: Config) -> pl.DataFrame:
    frames = [load_filings(ticker, config) for ticker in config.tickers]
    return pl.concat(frames)
