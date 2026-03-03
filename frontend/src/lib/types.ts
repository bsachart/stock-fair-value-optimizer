export enum EarningsTime {
  PRE_MARKET = 'PRE_MARKET',
  POST_MARKET = 'POST_MARKET',
}

export interface FilingRecord {
  ticker: string;
  accession_no: string;
  filing_date: string;
  accepted_at: string;
  earnings_time: EarningsTime;
  press_release_text: string;
  actual_t1d_return: number | null;
  actual_t7d_return: number | null;
}

export interface PredictionRecord {
  ticker: string;
  accession_no: string;
  model: string;
  prompt_id: string;
  predicted_t1d_return: number;
  predicted_t7d_return: number;
  reasoning: string;
  raw_response: string;
  prompt_tokens: number;
  completion_tokens: number;
  queried_at: string;
}

export interface PromptRecord {
  id: string;
  name: string;
  system_prompt: string;
  content_length: number;
  created_at: string;
  last_modified: string;
  model_count: number;
  filing_count: number;
  prediction_count: number;
}

export interface PredictionResult {
  ticker: string;
  accession_no: string;
  model: string;
  predicted_t1d_return: number;
  predicted_t7d_return: number;
  reasoning: string;
  cached: boolean;
  queried_at: string;
}

export interface ModelInfo {
  id: string;
  name: string;
}

export interface EvaluationMetric {
  model: string;
  filing_count: number;
  mae_t1d: number | null;
  mae_t7d: number | null;
  directional_accuracy_t1d: number | null;
  directional_accuracy_t7d: number | null;
}

export interface FetchRequest {
  tickers: string[];
  lookback_days: number;
}

export interface FetchResponse {
  filings: FilingRecord[];
  errors: { ticker: string; error: string }[];
}

export interface FilingsResponse {
  filings: FilingRecord[];
}

export interface FilingTextResponse {
  ticker: string;
  accession_no: string;
  press_release_text: string;
}

export interface RunPredictionsRequest {
  filings: { ticker: string; accession_no: string }[];
  models: string[];
  prompt_id?: string;
}

export interface RunPredictionsResponse {
  predictions: PredictionResult[];
  errors: {
    ticker: string;
    accession_no: string;
    model: string;
    error: string;
  }[];
}

export interface PredictionsResponse {
  predictions: PredictionRecord[];
}

export interface ModelsResponse {
  models: ModelInfo[];
}

export interface PromptsResponse {
  prompts: PromptRecord[];
}

export interface CreatePromptRequest {
  name?: string;
  system_prompt: string;
}

export interface UpdatePromptRequest {
  name: string;
}

export interface EvaluationResponse {
  models: EvaluationMetric[];
}

export interface ComparisonResult {
  ticker: string;
  accession_no: string;
  model: string;
  filing_date: string;
  predicted_t1d_return: number;
  predicted_t7d_return: number;
  actual_t1d_return: number | null;
  actual_t7d_return: number | null;
  error_t1d: number | null;
  error_t7d: number | null;
  reasoning: string;
}

export interface ComparisonDetailsResponse {
  comparisons: ComparisonResult[];
}

export interface TopMissesResponse {
  comparisons: ComparisonResult[];
}

export interface ComparePromptsRequest {
  prompt_a_id: string;
  prompt_b_id: string;
  filings: { ticker: string; accession_no: string }[];
  models: string[];
}

export interface ComparisonPair {
  ticker: string;
  accession_no: string;
  model: string;
  actual_t1d_return: number;
  prompt_a_pred_t1d: number;
  prompt_b_pred_t1d: number;
  prompt_a_error: number;
  prompt_b_error: number;
  winning_prompt_id: string | null;
}

export interface ComparisonRunResult {
  prompt_a_id: string;
  prompt_b_id: string;
  dataset_size: number;
  prompt_a_r2_t1d: number | null;
  prompt_b_r2_t1d: number | null;
  comparisons: ComparisonPair[];
}
