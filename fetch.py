from datetime import date

from edgar import Company


class NoFilingsFound(Exception):
    pass


class FetchError(Exception):
    pass


def fetch_earnings(ticker: str, start_date: date) -> list:
    try:
        filings = Company(ticker).get_filings(form="8-K").filter(date=f"{start_date}:")
        earnings = [f for f in filings if "2.02" in str(f.items)]
    except Exception as e:
        raise FetchError(f"Failed to fetch filings for {ticker}") from e

    if not earnings:
        raise NoFilingsFound(f"No 8-K Item 2.02 filings for {ticker}")

    return earnings
