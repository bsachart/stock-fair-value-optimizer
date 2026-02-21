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
        start = (ticker_filings["filing_date"].min() - timedelta(days=5)).isoformat()
        end = (ticker_filings["filing_date"].max() + timedelta(days=20)).isoformat()
        frames.append(_fetch_prices(ticker, start, end))
    return pl.concat(frames)


def _build_returns(filings: pl.DataFrame, prices: pl.DataFrame) -> pl.DataFrame:
    closes = prices.select(["ticker", "date", "close"]).sort(["ticker", "date"])

    return (
        filings.sort(["ticker", "filing_date"])
        .with_columns(
            # pre_event_date: look up the last close BEFORE the market could react
            pl.when(pl.col("earnings_time") == "PRE_MARKET")
            .then(pl.col("filing_date") - pl.duration(days=1))
            .otherwise(pl.col("filing_date"))
            .alias("pre_event_date"),
            # t1_date: first full reaction-day close
            pl.when(pl.col("earnings_time") == "PRE_MARKET")
            .then(pl.col("filing_date"))
            .otherwise(pl.col("filing_date") + pl.duration(days=1))
            .alias("t1_date"),
            (pl.col("filing_date") + pl.duration(days=7)).alias("t7_date"),
        )
        # event_price: last close before earnings release
        .join_asof(
            closes,
            left_on="pre_event_date",
            right_on="date",
            by="ticker",
            strategy="backward",
        )
        .rename({"close": "event_price"})
        .drop("date_right", strict=False)
        # t1 close: end of first reaction day
        .join_asof(
            closes,
            left_on="t1_date",
            right_on="date",
            by="ticker",
            strategy="forward",
        )
        .rename({"close": "t1_close"})
        .drop("date_right", strict=False)
        # t7 close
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
            t1_return=(pl.col("t1_close") - pl.col("event_price")) / pl.col("event_price"),
            t7_return=(pl.col("t7_close") - pl.col("event_price")) / pl.col("event_price"),
        )
    )


def inspect_returns(filings: pl.DataFrame, config: Config) -> pl.DataFrame:
    """Returns full intermediate DataFrame with all helper columns — for validation."""
    prices = _fetch_all_prices(filings)
    return _build_returns(filings, prices)


def add_returns(filings: pl.DataFrame, config: Config) -> pl.DataFrame:
    prices = _fetch_all_prices(filings)
    return _build_returns(filings, prices).drop(
        ["pre_event_date", "t1_close", "t7_close", "t1_date", "t7_date"]
    )
