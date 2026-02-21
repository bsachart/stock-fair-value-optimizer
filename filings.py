"""
Loads and classifies saved earnings filings from disk.
"""

from dataclasses import dataclass
from datetime import UTC, date, datetime
from enum import Enum
from pathlib import Path

from config import Config


class EarningsTime(Enum):
    PRE_MARKET = "pre-market"
    POST_MARKET = "post-market"


@dataclass(frozen=True)
class FilingRecord:
    ticker: str
    filing_date: date
    accepted_at: datetime
    earnings_time: EarningsTime


def _classify_earnings_time(accepted_at: datetime, market_open_hour_utc: int) -> EarningsTime:
    return (
        EarningsTime.PRE_MARKET
        if accepted_at.hour < market_open_hour_utc
        else EarningsTime.POST_MARKET
    )


def _parse_filing(ticker: str, path: Path, market_open_hour_utc: int) -> FilingRecord | None:
    parts = path.stem.split("_")
    try:
        filing_date = date.fromisoformat(parts[1])
        accepted_at = datetime.fromtimestamp(int(parts[3]), tz=UTC)
        return FilingRecord(
            ticker=ticker,
            filing_date=filing_date,
            accepted_at=accepted_at,
            earnings_time=_classify_earnings_time(accepted_at, market_open_hour_utc),
        )
    except (IndexError, ValueError):
        return None


def load_filings(ticker: str, config: Config) -> list[FilingRecord]:
    folder = Path(config.output_dir) / ticker
    if not folder.exists():
        return []

    return [
        record
        for path in folder.glob("*.txt")
        if (record := _parse_filing(ticker, path, config.market_open_hour_utc)) is not None
    ]
