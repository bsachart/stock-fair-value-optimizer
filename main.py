import time

from edgar import set_identity

from config import SYSTEM_CLOCK, Config
from fetch import fetch_earnings
from save import save_filing

config = Config(
    tickers=["MSFT", "GOOGL", "AAPL", "NVO", "CROX", "INTC", "JPM", "C", "VIRT"],
    output_dir="earnings_reports",
    identity="Ben S bogsacha@gmail.com",
    lookback_days=365,
)

set_identity(config.identity)

for ticker in config.tickers:
    print(f"Fetching {ticker}...")
    result = fetch_earnings(ticker, config.start_date(SYSTEM_CLOCK))

    if result.status == "empty":
        print(f"  [~] {result.message}")
        continue
    if result.status == "error":
        print(f"  [!] {result.message}")
        continue

    for filing in result.filings:
        print(f"  Saving {filing.filing_date}")
        save_filing(ticker, filing, config)
        time.sleep(0.3)
