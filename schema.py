from datetime import datetime

from pydantic import BaseModel, Field


class EarningsPrediction(BaseModel):
    t1d_return: float = Field(description="Predicted 1-day return as a decimal, e.g. 0.05 for +5%.")
    t7d_return: float = Field(description="Predicted 7-day return as a decimal, e.g. 0.05 for +5%.")
    reasoning: str = Field(
        default="", description="The step-by-step reasoning for the predictions."
    )


class PredictionRecord(BaseModel):
    ticker: str
    filing_date: str
    accession_no: str
    model: str
    parsed: EarningsPrediction
    raw: str
    prompt_tokens: int
    completion_tokens: int
    queried_at: datetime
