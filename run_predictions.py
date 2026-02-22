"""
Queries LLMs for each saved filing and caches predictions to disk.
Run: python run_predictions.py
"""

import time

from config import Config
from filings import load_all_filings
from paths import FilingPath
from predict import list_free_models, query_model
from prompt import build_messages

config = Config(
    tickers=["MSFT", "GOOGL", "AAPL", "NVO", "CROX", "INTC", "JPM", "C", "VIRT"],
    lookback_days=365,
    models=[
        "anthropic/claude-opus-4",
        "openai/gpt-4o",
        "google/gemini-2.0-flash-001",
    ],
)

free_models = list_free_models()
print(f"Found {len(free_models)} free models: {free_models}")

filings = load_all_filings(config)
print(f"Loaded {len(filings)} filings across {filings['ticker'].n_unique()} tickers")
print(f"Running {len(config.models)} models\n")

for row in filings.iter_rows(named=True):
    fp = FilingPath(
        ticker=row["ticker"],
        filing_date=row["filing_date"],
        accession_no=row["accession_no"],
        accepted_at=row["accepted_at"],
    )
    press_release = fp.to_path(config.output_dir).read_text(encoding="utf-8")
    messages = build_messages(fp.ticker, press_release)

    for model in config.models:
        print(f"  [{fp.ticker}] {fp.filing_date} — {model} ... ", end="", flush=True)
        try:
            record = query_model(
                ticker=fp.ticker,
                filing_date=fp.filing_date.isoformat(),
                accession_no=fp.accession_no,
                model=model,
                messages=messages,
                predictions_dir=config.predictions_dir,
            )
            print(f"t1d={record.parsed.t1d_return:+.2%}  t7d={record.parsed.t7d_return:+.2%}")
        except Exception as e:
            print(f"ERROR: {e}")

        time.sleep(0.5)
