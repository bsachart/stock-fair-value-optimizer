import type { AnalysisInput } from './types/AnalysisInput';
import type { EvaluateRequest } from './types/EvaluateRequest';
import type { EvaluateResponse } from './types/EvaluateResponse';
import type { TickerSummary } from './types/TickerSummary';
import type { TickerWorkspace } from './types/TickerWorkspace';

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(path, {
    headers: { 'Content-Type': 'application/json', ...init?.headers },
    ...init,
  });

  if (!res.ok) {
    let message = `Request failed (${res.status})`;
    try {
      const body = (await res.json()) as { error?: string };
      if (body.error) message = body.error;
    } catch {
      // keep status fallback
    }
    throw new Error(message);
  }

  if (res.status === 204) return undefined as T;
  return (await res.json()) as T;
}

export const api = {
  listTickers: () => request<TickerSummary[]>('/api/tickers'),
  fetchTicker: (ticker: string) =>
    request<TickerWorkspace>(`/api/tickers/${encodeURIComponent(ticker)}/fetch`, { method: 'POST' }),
  getTicker: (ticker: string) =>
    request<TickerWorkspace>(`/api/tickers/${encodeURIComponent(ticker)}`),
  updateAnalysis: (ticker: string, body: AnalysisInput) =>
    request<TickerWorkspace>(`/api/tickers/${encodeURIComponent(ticker)}/analysis`, {
      method: 'PUT',
      body: JSON.stringify(body),
    }),
  deleteTicker: (ticker: string) =>
    request<void>(`/api/tickers/${encodeURIComponent(ticker)}`, { method: 'DELETE' }),
  evaluateDcf: (body: EvaluateRequest) =>
    request<EvaluateResponse>('/api/dcf/evaluate', {
      method: 'POST',
      body: JSON.stringify(body),
    }),
};
