import type { AnalysisInput } from './types/AnalysisInput';
import type { CompanyBaseline } from './types/CompanyBaseline';
import type { CompanySnapshot } from './types/CompanySnapshot';
import type { EvaluateRequest } from './types/EvaluateRequest';
import type { EvaluateResponse } from './types/EvaluateResponse';
import type { PortfolioOptimizeRequest } from './types/PortfolioOptimizeRequest';
import type { PortfolioOptimizeResponse } from './types/PortfolioOptimizeResponse';
import type { TickerAnalysis } from './types/TickerAnalysis';
import type { TickerSummary } from './types/TickerSummary';
import type { TickerWorkspace } from './types/TickerWorkspace';
import type { Valuation } from './types/Valuation';

export const isStaticMode = import.meta.env.VITE_STATIC_MODE === 'true';

const BASE = import.meta.env.BASE_URL || '/';
const SUMMARIES_KEY = 'fairvalue:v3:summaries';
const ANALYSES_KEY = 'fairvalue:v2:analyses';
const PORTFOLIO_KEY = 'fairvalue:v1:portfolio-settings';
const LEGACY_SNAPSHOTS_KEY = 'fairvalue:v2:snapshots';

interface WasmModule {
  default: (input?: { module_or_path: string } | RequestInfo | URL) => Promise<unknown>;
  evaluate_dcf_json: (reqJson: string) => string;
  optimize_portfolio_json: (reqJson: string) => string;
}

export interface BackupPayload {
  version: number;
  exported_at: string;
  summaries: Record<string, TickerSummary>;
  analyses: Record<string, TickerAnalysis>;
  portfolio?: unknown;
}

let wasmPromise: Promise<WasmModule> | null = null;

// Clean up any legacy EDGAR snapshots previously stored in localStorage.
try {
  window.localStorage.removeItem(LEGACY_SNAPSHOTS_KEY);
} catch {
  // Ignore private-browsing storage errors.
}

export function baselineOf(snapshot: CompanySnapshot): CompanyBaseline {
  return {
    current_sales: snapshot.current_sales_m,
    diluted_shares: snapshot.diluted_shares_m,
    current_price: snapshot.current_price,
  };
}

function readJsonMap<T>(key: string): Record<string, T> {
  try {
    const raw = window.localStorage.getItem(key);
    if (!raw) return {};
    const parsed = JSON.parse(raw);
    return parsed && typeof parsed === 'object' ? (parsed as Record<string, T>) : {};
  } catch {
    return {};
  }
}

function writeJsonMap<T>(key: string, map: Record<string, T>): void {
  try {
    window.localStorage.setItem(key, JSON.stringify(map));
  } catch {
    // Ignore quota or private-mode errors.
  }
}

function loadWasm(): Promise<WasmModule> {
  if (!wasmPromise) {
    const jsUrl = new URL(`${BASE}wasm/fairvalue.js`, window.location.origin).href;
    const wasmUrl = new URL(`${BASE}wasm/fairvalue_bg.wasm`, window.location.origin).href;
    wasmPromise = (import(/* @vite-ignore */ jsUrl) as Promise<WasmModule>)
      .then(async (mod) => {
        await mod.default({ module_or_path: wasmUrl });
        return mod;
      })
      .catch((err) => {
        wasmPromise = null;
        throw err;
      });
  }
  return wasmPromise;
}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const headers = new Headers(init?.headers);
  if (init?.body !== undefined && !headers.has('Content-Type')) {
    headers.set('Content-Type', 'application/json');
  }
  const res = await fetch(path, { ...init, headers });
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
  return (await res.json()) as T;
}

async function evaluateDcf(body: EvaluateRequest, signal?: AbortSignal): Promise<EvaluateResponse> {
  if (isStaticMode) {
    const mod = await loadWasm();
    try {
      return JSON.parse(mod.evaluate_dcf_json(JSON.stringify(body))) as EvaluateResponse;
    } catch (err) {
      throw new Error(err instanceof Error ? err.message : String(err));
    }
  }
  return request<EvaluateResponse>('/api/dcf/evaluate', {
    method: 'POST',
    body: JSON.stringify(body),
    signal,
  });
}

async function optimizePortfolio(
  body: PortfolioOptimizeRequest,
  signal?: AbortSignal
): Promise<PortfolioOptimizeResponse> {
  if (isStaticMode) {
    const mod = await loadWasm();
    try {
      return JSON.parse(mod.optimize_portfolio_json(JSON.stringify(body))) as PortfolioOptimizeResponse;
    } catch (err) {
      throw new Error(err instanceof Error ? err.message : String(err));
    }
  }
  return request<PortfolioOptimizeResponse>('/api/portfolio/optimize', {
    method: 'POST',
    body: JSON.stringify(body),
    signal,
  });
}

function summaryFrom(ws: TickerWorkspace): TickerSummary {
  return {
    ticker: ws.snapshot.ticker,
    company_name: ws.snapshot.company_name,
    current_price: ws.snapshot.current_price,
    market_cap_m: ws.snapshot.market_cap_m,
    fair_equity_value: ws.valuation.fair_equity_value,
    fair_value_per_share: ws.valuation.fair_value_per_share,
    upside_pct: ws.valuation.upside_pct,
    horizon: ws.valuation.horizon,
    discount_rate: ws.valuation.discount_rate,
    source: ws.analysis.source,
    updated_at: ws.analysis.updated_at,
  };
}

function saveSummaryLocal(summary: TickerSummary): void {
  const summaries = readJsonMap<TickerSummary>(SUMMARIES_KEY);
  summaries[summary.ticker] = summary;
  writeJsonMap(SUMMARIES_KEY, summaries);
}

/** Merge saved user assumptions/notes onto a freshly fetched (ephemeral) EDGAR workspace. */
async function applyLocalAnalysis(
  fetched: TickerWorkspace,
  signal?: AbortSignal
): Promise<TickerWorkspace> {
  const analyses = readJsonMap<TickerAnalysis>(ANALYSES_KEY);
  const saved = analyses[fetched.snapshot.ticker];
  const ws: TickerWorkspace = saved
    ? {
        snapshot: fetched.snapshot,
        analysis: saved,
        ...(await evaluateDcf(
          { baseline: baselineOf(fetched.snapshot), assumptions: saved.assumptions },
          signal
        )),
      }
    : fetched;
  saveSummaryLocal(summaryFrom(ws));
  return ws;
}

export const api = {
  evaluateDcf,
  optimizePortfolio,

  saveAnalysisLocal(ticker: string, input: AnalysisInput): TickerAnalysis {
    const sym = ticker.trim().toUpperCase().replace(/\./g, '-');
    const analysis: TickerAnalysis = {
      ...input,
      ticker: sym,
      updated_at: new Date().toISOString(),
    };
    const analyses = readJsonMap<TickerAnalysis>(ANALYSES_KEY);
    analyses[sym] = analysis;
    writeJsonMap(ANALYSES_KEY, analyses);
    return analysis;
  },

  saveValuationSummaryLocal(
    snapshot: CompanySnapshot,
    val: Valuation,
    updatedAt: string,
    source: string
  ): void {
    saveSummaryLocal({
      ticker: snapshot.ticker,
      company_name: snapshot.company_name,
      current_price: snapshot.current_price,
      market_cap_m: snapshot.market_cap_m,
      fair_equity_value: val.fair_equity_value,
      fair_value_per_share: val.fair_value_per_share,
      upside_pct: val.upside_pct,
      horizon: val.horizon,
      discount_rate: val.discount_rate,
      source,
      updated_at: updatedAt,
    });
  },

  deleteTickerLocal(ticker: string): void {
    const sym = ticker.trim().toUpperCase().replace(/\./g, '-');
    const summaries = readJsonMap<TickerSummary>(SUMMARIES_KEY);
    const analyses = readJsonMap<TickerAnalysis>(ANALYSES_KEY);
    delete summaries[sym];
    delete analyses[sym];
    writeJsonMap(SUMMARIES_KEY, summaries);
    writeJsonMap(ANALYSES_KEY, analyses);
  },

  async listTickers(signal?: AbortSignal): Promise<TickerSummary[]> {
    const localSummaries = readJsonMap<TickerSummary>(SUMMARIES_KEY);

    if (isStaticMode) {
      const index = await request<TickerSummary[]>(`${BASE}data/index.json`, { signal });
      return index.map((item) => localSummaries[item.ticker] ?? item);
    }

    return Object.values(localSummaries).sort((a, b) => b.updated_at.localeCompare(a.updated_at));
  },

  /** Fetch ephemeral EDGAR snapshot on demand (discarded when switching tickers). */
  async getTicker(ticker: string, signal?: AbortSignal): Promise<TickerWorkspace> {
    const sym = ticker.trim().toUpperCase().replace(/\./g, '-');
    const fetched = isStaticMode
      ? await request<TickerWorkspace>(`${BASE}data/tickers/${encodeURIComponent(sym)}.json`, {
          signal,
        })
      : await request<TickerWorkspace>(`/api/fetch/${encodeURIComponent(sym)}`, {
          method: 'POST',
          signal,
        });
    return applyLocalAnalysis(fetched, signal);
  },

  async fetchTicker(ticker: string, signal?: AbortSignal): Promise<TickerWorkspace> {
    if (isStaticMode) {
      throw new Error('Live ticker fetching requires running the local Rust server.');
    }
    return this.getTicker(ticker, signal);
  },

  exportBackupJson(): string {
    let portfolio: unknown = undefined;
    try {
      const raw = window.localStorage.getItem(PORTFOLIO_KEY);
      if (raw) portfolio = JSON.parse(raw);
    } catch {
      // Ignore invalid portfolio JSON.
    }
    const payload: BackupPayload = {
      version: 3,
      exported_at: new Date().toISOString(),
      summaries: readJsonMap<TickerSummary>(SUMMARIES_KEY),
      analyses: readJsonMap<TickerAnalysis>(ANALYSES_KEY),
      ...(portfolio !== undefined ? { portfolio } : {}),
    };
    return JSON.stringify(payload, null, 2);
  },

  importBackupJson(raw: string): number {
    const parsed = JSON.parse(raw) as Partial<BackupPayload>;
    if (!parsed || typeof parsed !== 'object') {
      throw new Error('Invalid backup JSON file.');
    }
    let count = 0;
    if (parsed.summaries && typeof parsed.summaries === 'object') {
      const cur = readJsonMap<TickerSummary>(SUMMARIES_KEY);
      for (const [k, v] of Object.entries(parsed.summaries)) {
        if (v && typeof v === 'object' && 'ticker' in v) {
          cur[k.toUpperCase()] = v;
          count++;
        }
      }
      writeJsonMap(SUMMARIES_KEY, cur);
    }
    if (parsed.analyses && typeof parsed.analyses === 'object') {
      const cur = readJsonMap<TickerAnalysis>(ANALYSES_KEY);
      for (const [k, v] of Object.entries(parsed.analyses)) {
        if (v && typeof v === 'object' && 'assumptions' in v) {
          cur[k.toUpperCase()] = v;
          count++;
        }
      }
      writeJsonMap(ANALYSES_KEY, cur);
    }
    if (parsed.portfolio !== undefined) {
      try {
        window.localStorage.setItem(PORTFOLIO_KEY, JSON.stringify(parsed.portfolio));
      } catch {
        // Ignore storage errors.
      }
    }
    return count;
  },
};
