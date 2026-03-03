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
  UpdatePromptRequest,
  PromptRecord,
  EvaluationResponse,
  ComparisonDetailsResponse,
  TopMissesResponse,
  ComparePromptsRequest,
  ComparisonRunResult,
} from './types';

const API_BASE = 'http://localhost:8000/api';

// Simple in-memory cache for static data
const cache = new Map<string, { data: any; timestamp: number }>();
const CACHE_TTL = 5 * 60 * 1000; // 5 minutes

async function request<T>(
  path: string,
  options?: RequestInit,
  useCache = false,
): Promise<T> {
  if (useCache && cache.has(path)) {
    const entry = cache.get(path)!;
    if (Date.now() - entry.timestamp < CACHE_TTL) {
      return entry.data as T;
    }
    cache.delete(path);
  }

  try {
    const resp = await fetch(`${API_BASE}${path}`, {
      ...options,
      headers: {
        'Content-Type': 'application/json',
        ...options?.headers,
      },
    });

    if (!resp.ok) {
      let message = `Request failed with status ${resp.status}`;
      let parsedDetail = null;
      try {
        const err = await resp.json();
        parsedDetail = err.detail;
        if (typeof err.detail === 'string') {
          message = err.detail;
        } else if (
          err.detail &&
          typeof err.detail === 'object' &&
          err.detail.message
        ) {
          message = err.detail.message;
        }
      } catch {
        /* ignore parse error */
      }
      const error = new Error(message);
      (error as any).status = resp.status;
      (error as any).detail = parsedDetail;
      throw error;
    }

    if (resp.status === 204) {
      return undefined as T;
    }

    const data = await resp.json();
    if (useCache) {
      cache.set(path, { data, timestamp: Date.now() });
    }
    return data;
  } catch (e: any) {
    if (e.name === 'TypeError' && e.message === 'Failed to fetch') {
      throw new Error(
        'Cannot connect to backend server. Make sure it is running on http://localhost:8000',
      );
    }
    throw e;
  }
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

  comparePrompts: (req: ComparePromptsRequest) =>
    request<ComparisonRunResult>('/predictions/compare', {
      method: 'POST',
      body: JSON.stringify(req),
    }),

  // Models
  listModels: () => request<ModelsResponse>('/models', undefined, true),

  // Prompts
  listPrompts: () => request<PromptsResponse>('/prompts', undefined, true),

  createPrompt: (req: CreatePromptRequest) =>
    request<PromptRecord>('/prompts', {
      method: 'POST',
      body: JSON.stringify(req),
    }).then((p) => {
      cache.delete('/prompts');
      return p;
    }),

  updatePrompt: (id: string, req: UpdatePromptRequest) =>
    request<PromptRecord>(`/prompts/${id}`, {
      method: 'PUT',
      body: JSON.stringify(req),
    }).then((p) => {
      cache.delete('/prompts');
      return p;
    }),

  deletePrompt: (id: string) =>
    request<void>(`/prompts/${id}`, {
      method: 'DELETE',
    }).then(() => {
      cache.delete('/prompts');
    }),

  // Evaluation
  getEvaluation: (ticker?: string, promptId?: string) => {
    const params = new URLSearchParams();
    if (ticker) params.append('ticker', ticker);
    if (promptId) params.append('prompt_id', promptId);
    const query = params.toString();
    return request<EvaluationResponse>(
      `/evaluation${query ? `?${query}` : ''}`,
    );
  },

  getEvaluationDetails: (
    ticker?: string,
    model?: string,
    promptId?: string,
  ) => {
    const params = new URLSearchParams();
    if (ticker) params.append('ticker', ticker);
    if (model) params.append('model', model);
    if (promptId) params.append('prompt_id', promptId);
    const query = params.toString();
    return request<ComparisonDetailsResponse>(
      `/evaluation/details${query ? `?${query}` : ''}`,
    );
  },

  getTopMisses: (model?: string, limit?: number) => {
    const params = new URLSearchParams();
    if (model) params.append('model', model);
    if (limit) params.append('limit', String(limit));
    const query = params.toString();
    return request<TopMissesResponse>(
      `/evaluation/top-misses${query ? `?${query}` : ''}`,
    );
  },
};
