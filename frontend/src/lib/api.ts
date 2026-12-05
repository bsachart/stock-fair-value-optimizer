import type { AnalysisInput } from './types/AnalysisInput';
import type { EvaluateRequest } from './types/EvaluateRequest';
import type { EvaluateResponse } from './types/EvaluateResponse';
import type { TickerAnalysis } from './types/TickerAnalysis';
import type { TickerSummary } from './types/TickerSummary';
import type { TickerWorkspace } from './types/TickerWorkspace';

export const isStaticMode = import.meta.env.VITE_STATIC_MODE === 'true';

const BASE = import.meta.env.BASE_URL || '/';
const STORAGE_PREFIX = 'fairvalue:v1:analysis:';

interface WasmDcfModule {
  default: (input?: { module_or_path: string } | RequestInfo | URL) => Promise<unknown>;
  evaluate_dcf_json: (reqJson: string) => string;
}

let wasmPromise: Promise<WasmDcfModule> | null = null;
const workspaceCache = new Map<string, TickerWorkspace>();

function loadWasm(): Promise<WasmDcfModule> {
  if (!wasmPromise) {
    const jsUrl = new URL(`${BASE}wasm/fairvalue.js`, window.location.origin).href;
    const wasmUrl = new URL(`${BASE}wasm/fairvalue_bg.wasm`, window.location.origin).href;
    wasmPromise = (import(/* @vite-ignore */ jsUrl) as Promise<WasmDcfModule>).then(async (mod) => {
      await mod.default({ module_or_path: wasmUrl });
      return mod;
    });
  }
  return wasmPromise;
}

async function evalWasm(body: EvaluateRequest): Promise<EvaluateResponse> {
  const mod = await loadWasm();
  try {
    const raw = mod.evaluate_dcf_json(JSON.stringify(body));
    return JSON.parse(raw) as EvaluateResponse;
  } catch (err) {
    throw new Error(err instanceof Error ? err.message : String(err));
  }
}

function readStoredAnalysis(ticker: string): TickerAnalysis | null {
  try {
    const raw = window.localStorage.getItem(`${STORAGE_PREFIX}${ticker}`);
    return raw ? (JSON.parse(raw) as TickerAnalysis) : null;
  } catch {
    return null;
  }
}

function writeStoredAnalysis(ticker: string, analysis: TickerAnalysis): void {
  try {
    window.localStorage.setItem(`${STORAGE_PREFIX}${ticker}`, JSON.stringify(analysis));
  } catch {
    // Ignore storage quota or private-browsing errors.
  }
}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const headers = new Headers(init?.headers);
  if (init?.body !== undefined && !headers.has('Content-Type')) {
    headers.set('Content-Type', 'application/json');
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

async function loadStaticBaseWorkspace(ticker: string, signal?: AbortSignal): Promise<TickerWorkspace> {
  const sym = ticker.trim().toUpperCase().replace(/\./g, '-');
  const cached = workspaceCache.get(sym);
  if (cached) return structuredClone(cached);
  const ws = await request<TickerWorkspace>(`${BASE}data/tickers/${encodeURIComponent(sym)}.json`, {
    signal,
  });
  workspaceCache.set(sym, ws);
  return structuredClone(ws);
}

const serverApi = {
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

const staticApi = {
  listTickers: async (signal?: AbortSignal): Promise<TickerSummary[]> => {
    const items = await request<TickerSummary[]>(`${BASE}data/index.json`, { signal });
    const out: TickerSummary[] = [];
    for (const item of items) {
      const saved = readStoredAnalysis(item.ticker);
      if (!saved) {
        out.push(item);
        continue;
      }
      try {
        const ws = await loadStaticBaseWorkspace(item.ticker, signal);
        const evalRes = await evalWasm({
          baseline: {
            current_sales: ws.snapshot.current_sales_m,
            diluted_shares: ws.snapshot.diluted_shares_m,
            current_price: ws.snapshot.current_price,
          },
          assumptions: saved.assumptions,
        });
        out.push({
          ...item,
          fair_value_per_share: evalRes.valuation.fair_value_per_share,
          upside_pct: evalRes.valuation.upside_pct,
          source: saved.source,
          updated_at: saved.updated_at,
        });
      } catch {
        out.push(item);
      }
    }
    return out;
  },

  fetchTicker: async (): Promise<TickerWorkspace> => {
    throw new Error('Live ticker fetching requires running the local Rust server.');
  },

  getTicker: async (ticker: string, signal?: AbortSignal): Promise<TickerWorkspace> => {
    const ws = await loadStaticBaseWorkspace(ticker, signal);
    const saved = readStoredAnalysis(ws.snapshot.ticker);
    if (!saved) return ws;
    try {
      const evalRes = await evalWasm({
        baseline: {
          current_sales: ws.snapshot.current_sales_m,
          diluted_shares: ws.snapshot.diluted_shares_m,
          current_price: ws.snapshot.current_price,
        },
        assumptions: saved.assumptions,
      });
      return {
        snapshot: ws.snapshot,
        analysis: saved,
        valuation: evalRes.valuation,
        sensitivity: evalRes.sensitivity,
      };
    } catch {
      return ws;
    }
  },

  updateAnalysis: async (
    ticker: string,
    body: AnalysisInput,
    signal?: AbortSignal
  ): Promise<TickerWorkspace> => {
    const ws = await loadStaticBaseWorkspace(ticker, signal);
    const evalRes = await evalWasm({
      baseline: {
        current_sales: ws.snapshot.current_sales_m,
        diluted_shares: ws.snapshot.diluted_shares_m,
        current_price: ws.snapshot.current_price,
      },
      assumptions: body.assumptions,
    });
    const analysis: TickerAnalysis = {
      ...body,
      ticker: ws.snapshot.ticker,
      updated_at: new Date().toISOString(),
    };
    writeStoredAnalysis(ws.snapshot.ticker, analysis);
    return {
      snapshot: ws.snapshot,
      analysis,
      valuation: evalRes.valuation,
      sensitivity: evalRes.sensitivity,
    };
  },

  deleteTicker: async (): Promise<void> => {
    // Watchlist tickers are static in GitHub Pages mode.
  },

  evaluateDcf: async (body: EvaluateRequest): Promise<EvaluateResponse> => evalWasm(body),
};

export const api = isStaticMode ? staticApi : serverApi;
