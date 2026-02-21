from dataclasses import dataclass
from datetime import date
from typing import Literal

from edgar import Company


@dataclass(frozen=True)
class FetchResult:
    filings: list
    status: Literal["ok", "empty", "error"]
    message: str = ""


def fetch_earnings(ticker: str, start_date: date) -> FetchResult:
    try:
        filings = Company(ticker).get_filings(form="8-K").filter(date=f"{start_date}:")
        earnings = [f for f in filings if "2.02" in str(f.items)]

        if not earnings:
            return FetchResult([], "empty", f"No 8-K Item 2.02 filings for {ticker}")

        return FetchResult(earnings, "ok")

    except Exception as e:
        return FetchResult([], "error", str(e))