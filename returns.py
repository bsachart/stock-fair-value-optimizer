"""
Computes t+1d and t+7d price returns around earnings filing dates.
"""

from datetime import timedelta

import polars as pl
import yfinance as yf

from config import Config


def _fetch_prices(ticker: str, start: str, end: str) -> pl.DataFrame:
    raw = yf.download(ticker, start=start, end=end, auto_adjust=False, progress=False)
    if raw.empty:
        return pl.DataFrame(
            schema={"ticker": pl.String, "date": pl.Date, "open": pl.Float64, "close": pl.Float64}
        )

    raw = raw[["Open", "Close"]].reset_index()
    raw.columns = ["date", "open", "close"]
    return (
        pl.from_pandas(raw)
        .with_columns(pl.col("date").cast(pl.Date))
        .with_columns(pl.lit(ticker).alias("ticker"))
    )


def _fetch_all_prices(filings: pl.DataFrame) -> pl.DataFrame:
    frames = []
    for ticker in filings["ticker"].unique().to_list():
        ticker_filings = filings.filter(pl.col("ticker") == ticker)
        start = ticker_filings["filing_date"].min().isoformat()
        end = (ticker_filings["filing_date"].max() + timedelta(days=20)).isoformat()
        frames.append(_fetch_prices(ticker, start, end))
    return pl.concat(frames)


def add_returns(filings: pl.DataFrame, config: Config) -> pl.DataFrame:
    prices = _fetch_all_prices(filings)

    # For each filing, find the next trading day and the one 7 calendar days later
    return (
        filings.join_asof(
            prices.select(["ticker", "date", "open"]).sort("date"),
            left_on="filing_date",
            right_on="date",
            by="ticker",
            strategy="forward",  # next trading day
        )
        .rename({"open": "next_open"})
        .join_asof(
            prices.select(["ticker", "date", "close"]).sort("date"),
            left_on="filing_date",
            right_on="date",
            by="ticker",
            strategy="forward",
        )
        .rename({"close": "next_close"})
        .with_columns(
            pl.when(pl.col("earnings_time") == "PRE_MARKET")
            .then(pl.col("next_open"))
            .otherwise(pl.col("next_close"))
            .alias("event_price")
        )
        .join_asof(
            prices.select(["ticker", "date", "close"]).sort("date"),
            left_on="t7_date",
            right_on="date",
            by="ticker",
            strategy="forward",
        )
        .rename({"close": "t7_close"})
        .with_columns(
            t1_return=(pl.col("next_close") - pl.col("event_price")) / pl.col("event_price"),
            t7_return=(pl.col("t7_close") - pl.col("event_price")) / pl.col("event_price"),
        )
        .drop(["next_open", "next_close", "t7_close", "t7_date"])
    )
