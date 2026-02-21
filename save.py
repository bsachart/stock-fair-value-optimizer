from pathlib import Path

from edgar import Filing

from config import Config


def save_filing(ticker: str, filing: Filing, config: Config) -> None:
    folder = Path(config.output_dir) / ticker
    folder.mkdir(parents=True, exist_ok=True)
    acc = filing.accession_no.replace("-", "")
    base = f"{ticker}_{filing.filing_date}_{acc}"

    eight_k = filing.obj()

    content = eight_k.press_releases[0].text() if eight_k.has_press_release else filing.text()

    path = folder / f"{base}.txt"
    path.write_text(content, encoding="utf-8")
