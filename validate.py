"""
Validates return calculations by printing intermediate columns for manual spot-checking.
Run: py validate.py
"""

import polars as pl

from config import Config
from filings import load_all_filings
from returns import inspect_returns

config = Config(
    tickers=["MSFT", "GOOGL", "AAPL", "NVO", "CROX", "INTC", "JPM", "C", "VIRT"],
    output_dir="earnings_reports",
    identity="RE random_email@gmail.com",
    lookback_days=365,
)

pl.Config.set_tbl_rows(50)
pl.Config.set_tbl_cols(20)

filings = load_all_filings(config)
print(f"Loaded {len(filings)} filings across {filings['ticker'].n_unique()} tickers\n")
print("Earnings time distribution:")
print(filings["earnings_time"].value_counts().sort("earnings_time"), "\n")

df = inspect_returns(filings, config)

# One ticker at a time for readability
for ticker in config.tickers:
    print(f"\n{'='*80}")
    print(f"  {ticker}")
    print(f"{'='*80}")
    print(
        df.filter(pl.col("ticker") == ticker)
        .select(
            [
                "filing_date",
                "accession_no",
                "accepted_at",
                "earnings_time",
                "pre_event_date",
                "event_price",
                "t1_date",
                "t1_close",
                "t1_return",
                "t7_date",
                "t7_close",
                "t7_return",
            ]
        )
        .sort("filing_date")
    )
