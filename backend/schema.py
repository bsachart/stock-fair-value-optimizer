"""
Pydantic models for API requests, responses, and internal data transfer.

Extends the original schema.py with API-specific types.
"""

from enum import Enum

from pydantic import BaseModel, Field, computed_field


class EarningsTime(str, Enum):
    PRE_MARKET = "PRE_MARKET"
    POST_MARKET = "POST_MARKET"


# --- Database / internal models ---


class FilingRecord(BaseModel):
    """A single SEC 8-K 2.02 filing with computed actual returns."""

    ticker: str
    accession_no: str
    filing_date: str
    accepted_at: str
    earnings_time: EarningsTime
    press_release_text: str
    actual_t1d_return: float | None = None
    actual_t7d_return: float | None = None


class PredictionRecord(BaseModel):
    """An LLM prediction for a specific filing."""

    ticker: str
    accession_no: str
    model: str
    prompt_id: str
    predicted_t1d_return: float
    predicted_t7d_return: float
    reasoning: str = ""
    raw_response: str
    prompt_tokens: int
    completion_tokens: int
    queried_at: str


class PromptRecord(BaseModel):
    """A saved system prompt configuration."""

    id: str
    name: str
    system_prompt: str
    created_at: str
    last_modified: str

    model_count: int = 0
    filing_count: int = 0
    prediction_count: int = 0

    @computed_field
    def content_length(self) -> int:
        return len(self.system_prompt)


# --- API request models ---


class FetchRequest(BaseModel):
    tickers: list[str]
    lookback_days: int = 365


class RunPredictionsRequest(BaseModel):
    filings: list[dict]  # [{"ticker": "AAPL", "accession_no": "..."}]
    models: list[str]
    prompt_id: str = "default"


class CreatePromptRequest(BaseModel):
    name: str | None = None
    system_prompt: str


class UpdatePromptRequest(BaseModel):
    name: str


class ComparePromptsRequest(BaseModel):
    prompt_a_id: str
    prompt_b_id: str
    filings: list[dict]
    models: list[str]


# --- API response models ---


class FetchResponse(BaseModel):
    filings: list[FilingRecord]
    errors: list[dict] = Field(default_factory=list)


class FilingsResponse(BaseModel):
    filings: list[FilingRecord]


class FilingTextResponse(BaseModel):
    ticker: str
    accession_no: str
    press_release_text: str


class PredictionResult(BaseModel):
    ticker: str
    accession_no: str
    model: str
    predicted_t1d_return: float
    predicted_t7d_return: float
    reasoning: str = ""
    cached: bool = False
    queried_at: str


class RunPredictionsResponse(BaseModel):
    predictions: list[PredictionResult]
    errors: list[dict] = Field(default_factory=list)


class PredictionsResponse(BaseModel):
    predictions: list[PredictionRecord]


class ModelInfo(BaseModel):
    id: str
    name: str


class ModelsResponse(BaseModel):
    models: list[ModelInfo]


class PromptsResponse(BaseModel):
    prompts: list[PromptRecord]


class ModelEvaluation(BaseModel):
    model: str
    filing_count: int
    mae_t1d: float
    mae_t7d: float
    directional_accuracy_t1d: float
    directional_accuracy_t7d: float


class EvaluationResponse(BaseModel):
    models: list[ModelEvaluation]


class ComparisonResult(BaseModel):
    """A joined view of a prediction and its filing's actual returns."""

    ticker: str
    accession_no: str
    model: str
    prompt_id: str | None = None
    filing_date: str
    predicted_t1d_return: float
    predicted_t7d_return: float
    actual_t1d_return: float | None = None
    actual_t7d_return: float | None = None
    error_t1d: float | None = None
    error_t7d: float | None = None
    reasoning: str = ""


class ComparisonDetailsResponse(BaseModel):
    comparisons: list[ComparisonResult]


class TopMissesResponse(BaseModel):
    comparisons: list[ComparisonResult]


class ComparisonPair(BaseModel):
    ticker: str
    accession_no: str
    model: str
    actual_t1d_return: float
    prompt_a_pred_t1d: float
    prompt_b_pred_t1d: float
    prompt_a_error: float
    prompt_b_error: float
    winning_prompt_id: str | None


class ComparisonRunResult(BaseModel):
    prompt_a_id: str
    prompt_b_id: str
    dataset_size: int
    prompt_a_r2_t1d: float | None
    prompt_b_r2_t1d: float | None
    comparisons: list[ComparisonPair]
