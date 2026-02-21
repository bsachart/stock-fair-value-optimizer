from edgar import Filing

from config import Config
from filing_path import FilingPath


def extract_content(filing: Filing) -> str:
    eight_k = filing.obj()
    if eight_k.has_press_release:
        return eight_k.press_releases[0].text()
    return filing.text()


def save_filing(ticker: str, filing: Filing, config: Config) -> None:
    fp = FilingPath(
        ticker=ticker,
        filing_date=filing.filing_date,
        accession_no=filing.accession_no.replace("-", ""),
        accepted_at=filing.acceptance_datetime,
    )
    path = fp.to_path(config.output_dir)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(extract_content(filing), encoding="utf-8")