"""
Computes t+1d and t+7d price returns around earnings filing dates.

Reuses the Polars join_asof approach from the original returns.py.
All return computation goes through build_returns() — one function, one pattern.
"""

from datetime import timedelta

import polars as pl
import yfinance as yf


def fetch_prices(tickers: list[str], filing_dates: list) -> pl.DataFrame:
    """Fetch daily close prices for the date range needed to compute returns."""
    frames = []
    # Group filing dates by ticker for efficient fetching
    start = (min(filing_dates) - timedelta(days=5)).isoformat()
    end = (max(filing_dates) + timedelta(days=20)).isoformat()

    for ticker in tickers:
        raw = yf.download(ticker, start=start, end=end, auto_adjust=False, progress=False)
        if raw.empty:
            continue
        raw = raw[["Close"]].reset_index()
        raw.columns = ["date", "close"]
        frames.append(
            pl.from_pandas(raw)
            .with_columns(pl.col("date").cast(pl.Date))
            .with_columns(pl.lit(ticker).alias("ticker"))
        )

    if not frames:
        return pl.DataFrame(schema={"ticker": pl.String, "date": pl.Date, "close": pl.Float64})
    return pl.concat(frames)


def build_returns(filings: pl.DataFrame, prices: pl.DataFrame) -> pl.DataFrame:
    """Compute 1d and 7d returns using Polars join_asof.

    Expects filings with columns: ticker, filing_date (Date), earnings_time (String).
    Returns filings with added: actual_t1d_return, actual_t7d_return.
    """
    closes = prices.select(["ticker", "date", "close"]).sort(["ticker", "date"])

    return (
        filings.sort(["ticker", "filing_date"])
        .with_columns(
            pl.when(pl.col("earnings_time") == "PRE_MARKET")
            .then(pl.col("filing_date") - pl.duration(days=1))
            .otherwise(pl.col("filing_date"))
            .alias("pre_event_date"),
            pl.when(pl.col("earnings_time") == "PRE_MARKET")
            .then(pl.col("filing_date"))
            .otherwise(pl.col("filing_date") + pl.duration(days=1))
            .alias("t1_date"),
            (pl.col("filing_date") + pl.duration(days=7)).alias("t7_date"),
        )
        .join_asof(
            closes,
            left_on="pre_event_date",
            right_on="date",
            by="ticker",
            strategy="backward",
        )
        .rename({"close": "event_price"})
        .drop("date_right", strict=False)
        .join_asof(
            closes,
            left_on="t1_date",
            right_on="date",
            by="ticker",
            strategy="forward",
        )
        .rename({"close": "t1_close"})
        .drop("date_right", strict=False)
        .join_asof(
            closes,
            left_on="t7_date",
            right_on="date",
            by="ticker",
            strategy="forward",
        )
        .rename({"close": "t7_close"})
        .drop("date_right", strict=False)
        .with_columns(
            actual_t1d_return=(pl.col("t1_close") - pl.col("event_price")) / pl.col("event_price"),
            actual_t7d_return=(pl.col("t7_close") - pl.col("event_price")) / pl.col("event_price"),
        )
        .drop(["pre_event_date", "t1_date", "t7_date", "event_price", "t1_close", "t7_close"])
    )
