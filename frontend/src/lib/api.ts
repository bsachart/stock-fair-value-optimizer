import type { AnalysisInput } from './types/AnalysisInput';
import type { Assumptions } from './types/Assumptions';
import type { CompanyBaseline } from './types/CompanyBaseline';
import type { CompanySnapshot } from './types/CompanySnapshot';
import type { EvaluateRequest } from './types/EvaluateRequest';
import type { EvaluateResponse } from './types/EvaluateResponse';
import type { PortfolioOptimizeRequest } from './types/PortfolioOptimizeRequest';
import type { PortfolioOptimizeResponse } from './types/PortfolioOptimizeResponse';
import type { TickerAnalysis } from './types/TickerAnalysis';
import type { TickerSummary } from './types/TickerSummary';
import type { TickerWorkspace } from './types/TickerWorkspace';

export const isStaticMode = import.meta.env.VITE_STATIC_MODE === 'true';

const BASE = import.meta.env.BASE_URL || '/';
const SNAPSHOTS_KEY = 'fairvalue:v2:snapshots';
const ANALYSES_KEY = 'fairvalue:v2:analyses';
const PORTFOLIO_KEY = 'fairvalue:v1:portfolio-settings';

interface WasmModule {
  default: (input?: { module_or_path: string } | RequestInfo | URL) => Promise<unknown>;
  evaluate_dcf_json: (reqJson: string) => string;
  optimize_portfolio_json: (reqJson: string) => string;
}

export interface BackupPayload {
  version: number;
  exported_at: string;
  snapshots: Record<string, CompanySnapshot>;
  analyses: Record<string, TickerAnalysis>;
  portfolio?: unknown;
}

let wasmPromise: Promise<WasmModule> | null = null;
const staticCache = new Map<string, TickerWorkspace>();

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

function defaultAnalysisFor(snapshot: CompanySnapshot): TickerAnalysis {
  const latestQ = snapshot.quarterly_history.at(-1)?.net_profit_margin ?? snapshot.latest_npm;
  const npm = Math.round(Math.max(-0.5, Math.min(0.7, latestQ)) * 1000) / 1000;
  const fcfMargin = Math.round((npm / 4) * 1000) / 1000;
  const assumptions: Assumptions = {
    years: Array.from({ length: 5 }, () => ({
      sales_growth: 0,
      net_profit_margin: npm,
      fcf_margin: fcfMargin,
    })),
    exit_multiple: 15,
    discount_rate: 0.1,
  };
  return {
    ticker: snapshot.ticker,
    updated_at: new Date().toISOString(),
    source: 'default',
    assumptions,
    prefilled_assumptions: structuredClone(assumptions),
    sales_growth_notes: { tailwinds: [], headwinds: [], rationale: '' },
    npm_notes: { tailwinds: [], headwinds: [], rationale: '' },
    exit_multiple_notes: { tailwinds: [], headwinds: [], rationale: '' },
  };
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

async function loadStaticWorkspace(ticker: string, signal?: AbortSignal): Promise<TickerWorkspace> {
  const sym = ticker.trim().toUpperCase().replace(/\./g, '-');
  const cached = staticCache.get(sym);
  if (cached) return structuredClone(cached);
  const ws = await request<TickerWorkspace>(`${BASE}data/tickers/${encodeURIComponent(sym)}.json`, {
    signal,
  });
  staticCache.set(sym, ws);
  return structuredClone(ws);
}

async function hydrateWithLocalAnalysis(
  snapshot: CompanySnapshot,
  fallbackAnalysis?: TickerAnalysis,
  signal?: AbortSignal
): Promise<TickerWorkspace> {
  const analyses = readJsonMap<TickerAnalysis>(ANALYSES_KEY);
  const analysis = analyses[snapshot.ticker] ?? fallbackAnalysis ?? defaultAnalysisFor(snapshot);
  const { valuation, sensitivity } = await evaluateDcf(
    { baseline: baselineOf(snapshot), assumptions: analysis.assumptions },
    signal
  );
  return { snapshot, analysis, valuation, sensitivity };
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

  deleteTickerLocal(ticker: string): void {
    const sym = ticker.trim().toUpperCase().replace(/\./g, '-');
    const snapshots = readJsonMap<CompanySnapshot>(SNAPSHOTS_KEY);
    const analyses = readJsonMap<TickerAnalysis>(ANALYSES_KEY);
    delete snapshots[sym];
    delete analyses[sym];
    writeJsonMap(SNAPSHOTS_KEY, snapshots);
    writeJsonMap(ANALYSES_KEY, analyses);
  },

  async listTickers(signal?: AbortSignal): Promise<TickerSummary[]> {
    const localSnaps = readJsonMap<CompanySnapshot>(SNAPSHOTS_KEY);
    const analyses = readJsonMap<TickerAnalysis>(ANALYSES_KEY);

    if (isStaticMode) {
      const index = await request<TickerSummary[]>(`${BASE}data/index.json`, { signal });
      const seen = new Set(index.map((i) => i.ticker));
      const staticSummaries = await Promise.all(
        index.map(async (item) => {
          const saved = analyses[item.ticker];
          if (!saved) return item;
          try {
            const base = await loadStaticWorkspace(item.ticker, signal);
            const ws = await hydrateWithLocalAnalysis(base.snapshot, base.analysis, signal);
            return summaryFrom(ws);
          } catch (err) {
            if (err instanceof DOMException && err.name === 'AbortError') throw err;
            return item;
          }
        })
      );
      const extraLocal = await Promise.all(
        Object.values(localSnaps)
          .filter((s) => !seen.has(s.ticker))
          .map(async (s) => summaryFrom(await hydrateWithLocalAnalysis(s, undefined, signal)))
      );
      return [...extraLocal, ...staticSummaries];
    }

    const snaps = Object.values(localSnaps);
    const summaries = await Promise.all(
      snaps.map(async (snap) => {
        try {
          return summaryFrom(await hydrateWithLocalAnalysis(snap, undefined, signal));
        } catch (err) {
          if (err instanceof DOMException && err.name === 'AbortError') throw err;
          return {
            ticker: snap.ticker,
            company_name: snap.company_name,
            current_price: snap.current_price,
            market_cap_m: snap.market_cap_m,
            fair_equity_value: null,
            fair_value_per_share: null,
            upside_pct: null,
            horizon: null,
            discount_rate: null,
            source: 'snapshot',
            updated_at: snap.fetched_at,
          };
        }
      })
    );
    return summaries.sort((a, b) => b.updated_at.localeCompare(a.updated_at));
  },

  async getTicker(ticker: string, signal?: AbortSignal): Promise<TickerWorkspace> {
    const sym = ticker.trim().toUpperCase().replace(/\./g, '-');
    const localSnaps = readJsonMap<CompanySnapshot>(SNAPSHOTS_KEY);
    if (localSnaps[sym]) {
      return hydrateWithLocalAnalysis(localSnaps[sym], undefined, signal);
    }
    if (isStaticMode) {
      const base = await loadStaticWorkspace(sym, signal);
      return hydrateWithLocalAnalysis(base.snapshot, base.analysis, signal);
    }
    throw new Error(`Ticker ${sym} is not saved yet. Fetch it above first.`);
  },

  async fetchTicker(ticker: string, signal?: AbortSignal): Promise<TickerWorkspace> {
    if (isStaticMode) {
      throw new Error('Live ticker fetching requires running the local Rust server.');
    }
    const fetched = await request<TickerWorkspace>(`/api/fetch/${encodeURIComponent(ticker)}`, {
      method: 'POST',
      signal,
    });
    const snapshots = readJsonMap<CompanySnapshot>(SNAPSHOTS_KEY);
    snapshots[fetched.snapshot.ticker] = fetched.snapshot;
    writeJsonMap(SNAPSHOTS_KEY, snapshots);
    return hydrateWithLocalAnalysis(fetched.snapshot, fetched.analysis, signal);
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
      version: 2,
      exported_at: new Date().toISOString(),
      snapshots: readJsonMap<CompanySnapshot>(SNAPSHOTS_KEY),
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
    if (parsed.snapshots && typeof parsed.snapshots === 'object') {
      const cur = readJsonMap<CompanySnapshot>(SNAPSHOTS_KEY);
      for (const [k, v] of Object.entries(parsed.snapshots)) {
        if (v && typeof v === 'object' && 'ticker' in v) {
          cur[k.toUpperCase()] = v;
          count++;
        }
      }
      writeJsonMap(SNAPSHOTS_KEY, cur);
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
