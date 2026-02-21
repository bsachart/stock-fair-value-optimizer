import time

from edgar import set_identity

from config import SYSTEM_CLOCK, Config
from fetch import FetchError, NoFilingsFound, fetch_earnings
from save import save_filing

config = Config(
    tickers=["MSFT", "GOOGL", "AAPL", "NVO", "CROX", "INTC", "JPM", "C", "VIRT"],
    output_dir="earnings_reports",
    identity="RE random_email@gmail.com",
    lookback_days=365,
)

set_identity(config.identity)

for ticker in config.tickers:
    print(f"Fetching {ticker}...")
    try:
        for filing in fetch_earnings(ticker, config.start_date(SYSTEM_CLOCK)):
            print(f"  Saving {filing.filing_date}")
            save_filing(ticker, filing, config)
            time.sleep(0.3)
    except NoFilingsFound as e:
        print(f"  [~] {e}")
    except FetchError as e:
        print(f"  [!] {e}")
