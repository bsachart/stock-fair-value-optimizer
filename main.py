import time

from edgar import set_identity

from config import IDENTITY, TICKERS
from fetch import fetch_earnings
from save import save_filing

set_identity(IDENTITY)

for ticker in TICKERS:
    print(f"Fetching {ticker}...")
    try:
        for filing in fetch_earnings(ticker):
            print(f"  Saving {filing.filing_date}")
            save_filing(ticker, filing)
            time.sleep(0.3)
    except Exception as e:
        print(f"  [!] Failed {ticker}: {e}")
        continue
