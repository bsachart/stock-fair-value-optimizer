import type {
  FetchRequest,
  FetchResponse,
  FilingsResponse,
  FilingTextResponse,
  RunPredictionsRequest,
  RunPredictionsResponse,
  PredictionsResponse,
  ModelsResponse,
  PromptsResponse,
  CreatePromptRequest,
  PromptRecord,
  EvaluationResponse,
} from './types';

const API_BASE = 'http://localhost:8000/api';

async function request<T>(path: string, options?: RequestInit): Promise<T> {
  const resp = await fetch(`${API_BASE}${path}`, {
    ...options,
    headers: {
      'Content-Type': 'application/json',
      ...options?.headers,
    },
  });

  if (!resp.ok) {
    const err = await resp.json().catch(() => ({ detail: resp.statusText }));
    throw new Error(err.detail || `Request failed with status ${resp.status}`);
  }

  return resp.json();
}

export const api = {
  // Filings
  fetchFilings: (req: FetchRequest) =>
    request<FetchResponse>('/filings/fetch', {
      method: 'POST',
      body: JSON.stringify(req),
    }),

  listFilings: (ticker?: string) =>
    request<FilingsResponse>(`/filings${ticker ? `?ticker=${ticker}` : ''}`),

  getFilingText: (ticker: string, accessionNo: string) =>
    request<FilingTextResponse>(`/filings/${ticker}/${accessionNo}/text`),

  // Predictions
  runPredictions: (req: RunPredictionsRequest) =>
    request<RunPredictionsResponse>('/predictions/run', {
      method: 'POST',
      body: JSON.stringify(req),
    }),

  listPredictions: (ticker?: string, model?: string) => {
    const params = new URLSearchParams();
    if (ticker) params.append('ticker', ticker);
    if (model) params.append('model', model);
    const query = params.toString();
    return request<PredictionsResponse>(
      `/predictions${query ? `?${query}` : ''}`,
    );
  },

  // Models
  listModels: () => request<ModelsResponse>('/models'),

  // Prompts
  listPrompts: () => request<PromptsResponse>('/prompts'),

  createPrompt: (req: CreatePromptRequest) =>
    request<PromptRecord>('/prompts', {
      method: 'POST',
      body: JSON.stringify(req),
    }),

  // Evaluation
  getEvaluation: (ticker?: string) =>
    request<EvaluationResponse>(
      `/evaluation${ticker ? `?ticker=${ticker}` : ''}`,
    ),
};
