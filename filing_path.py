from dataclasses import dataclass
from datetime import date
from pathlib import Path


@dataclass(frozen=True)
class FilingPath:
    ticker: str
    filing_date: date
    accession_no: str

    @staticmethod
    def parse(path: Path) -> "FilingPath | None":
        parts = path.stem.split("_")
        try:
            return FilingPath(
                ticker=parts[0],
                filing_date=date.fromisoformat(parts[1]),
                accession_no=parts[2],
            )
        except (IndexError, ValueError):
            return None

    def to_path(self, output_dir: str) -> Path:
        folder = Path(output_dir) / self.ticker
        return folder / f"{self.ticker}_{self.filing_date}_{self.accession_no}.txt"