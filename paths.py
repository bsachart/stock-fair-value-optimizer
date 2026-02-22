# paths.py
from dataclasses import dataclass
from datetime import UTC, date, datetime
from pathlib import Path


@dataclass(frozen=True)
class FilingPath:
    ticker: str
    filing_date: date
    accession_no: str
    accepted_at: datetime

    @staticmethod
    def parse(path: Path) -> "FilingPath | None":
        parts = path.stem.split("_")
        try:
            return FilingPath(
                ticker=parts[0],
                filing_date=date.fromisoformat(parts[1]),
                accession_no=parts[2],
                accepted_at=datetime.fromtimestamp(int(parts[3]), tz=UTC),
            )
        except (IndexError, ValueError):
            return None

    def to_path(self, output_dir: str) -> Path:
        folder = Path(output_dir) / self.ticker
        ts = int(self.accepted_at.timestamp())
        return folder / f"{self.ticker}_{self.filing_date}_{self.accession_no}_{ts}.txt"


@dataclass(frozen=True)
class PredictionPath:
    ticker: str
    accession_no: str
    model: str  # e.g. "anthropic/claude-opus-4"

    @staticmethod
    def parse(path: Path) -> "PredictionPath | None":
        # Format: {ticker}_{accession_no}_{slug}.json
        # accession_no might contain underscores, but ticker is always the first part
        # and slug is always the last part.
        stem = path.stem
        try:
            ticker, rest = stem.split("_", 1)
            accession_no, slug = rest.rsplit("_", 1)
            return PredictionPath(
                ticker=ticker,
                accession_no=accession_no,
                model=slug.replace("--", "/"),
            )
        except (ValueError, IndexError):
            return None

    def to_path(self, predictions_dir: str) -> Path:
        slug = self.model.replace("/", "--")
        return (
            Path(predictions_dir) / self.ticker / f"{self.ticker}_{self.accession_no}_{slug}.json"
        )
