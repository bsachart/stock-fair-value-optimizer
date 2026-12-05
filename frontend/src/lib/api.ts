import type { AnalysisInput } from './types/AnalysisInput';
import type { EvaluateRequest } from './types/EvaluateRequest';
import type { EvaluateResponse } from './types/EvaluateResponse';
import type { TickerSummary } from './types/TickerSummary';
import type { TickerWorkspace } from './types/TickerWorkspace';

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const headers: Record<string, string> = {};
  if (init?.body !== undefined) {
    headers['Content-Type'] = 'application/json';
  }
  if (init?.headers) {
    Object.assign(headers, init.headers);
  }

  const res = await fetch(path, {
    ...init,
    headers,
  });

  if (!res.ok) {
    let message = `Request failed (${res.status})`;
    const text = (await res.text()).trim();
    if (text) {
      try {
        const body = JSON.parse(text) as { error?: string };
        message = body.error || text;
      } catch {
        message = text;
      }
    }
    throw new Error(message);
  }

  if (res.status === 204) return undefined as T;
  return (await res.json()) as T;
}

export const api = {
  listTickers: (signal?: AbortSignal) => request<TickerSummary[]>('/api/tickers', { signal }),
  fetchTicker: (ticker: string, signal?: AbortSignal) =>
    request<TickerWorkspace>(`/api/tickers/${encodeURIComponent(ticker)}/fetch`, {
      method: 'POST',
      signal,
    }),
  getTicker: (ticker: string, signal?: AbortSignal) =>
    request<TickerWorkspace>(`/api/tickers/${encodeURIComponent(ticker)}`, { signal }),
  updateAnalysis: (ticker: string, body: AnalysisInput, signal?: AbortSignal) =>
    request<TickerWorkspace>(`/api/tickers/${encodeURIComponent(ticker)}/analysis`, {
      method: 'PUT',
      body: JSON.stringify(body),
      signal,
    }),
  deleteTicker: (ticker: string, signal?: AbortSignal) =>
    request<void>(`/api/tickers/${encodeURIComponent(ticker)}`, {
      method: 'DELETE',
      signal,
    }),
  evaluateDcf: (body: EvaluateRequest, signal?: AbortSignal) =>
    request<EvaluateResponse>('/api/dcf/evaluate', {
      method: 'POST',
      body: JSON.stringify(body),
      signal,
    }),
};
