import { api } from './api';
import type { AnalysisInput } from './types/AnalysisInput';
import type { Assumptions } from './types/Assumptions';
import type { DriverNotes } from './types/DriverNotes';
import type { SensitivityGrid } from './types/SensitivityGrid';
import type { TickerSummary } from './types/TickerSummary';
import type { TickerWorkspace } from './types/TickerWorkspace';
import type { Valuation } from './types/Valuation';

export interface SliderBounds {
  growthMin: number;
  growthMax: number;
  npmMin: number;
  npmMax: number;
  fcfMin: number;
  fcfMax: number;
  peMin: number;
  peMax: number;
  discountMin: number;
  discountMax: number;
}

export function avgOf(a: Assumptions, pick: (y: Assumptions['years'][number]) => number): number {
  if (a.years.length === 0) return 0;
  return a.years.reduce((sum, y) => sum + pick(y), 0) / a.years.length;
}

export function isUniformField(
  a: Assumptions,
  pick: (y: Assumptions['years'][number]) => number
): boolean {
  if (a.years.length <= 1) return true;
  const first = pick(a.years[0]);
  return a.years.every((y) => Math.abs(pick(y) - first) < 1e-9);
}

export function hasAnyDriverNotes(input: AnalysisInput): boolean {
  return [input.sales_growth_notes, input.npm_notes, input.exit_multiple_notes].some(
    (c) => c.tailwinds.length > 0 || c.headwinds.length > 0 || c.rationale.trim() !== ''
  );
}

function computeSliderBounds(a: Assumptions): SliderBounds {
  const g = avgOf(a, (y) => y.sales_growth) * 100;
  const npm = avgOf(a, (y) => y.net_profit_margin) * 100;
  const fcf = avgOf(a, (y) => y.fcf_margin) * 100;
  const pe = a.exit_multiple;
  const dr = a.discount_rate * 100;
  return {
    growthMin: Math.min(-15, Math.floor(g - 5)),
    growthMax: Math.max(40, Math.ceil(g + 5)),
    npmMin: Math.min(-25, Math.floor(npm - 5)),
    npmMax: Math.max(55, Math.ceil(npm + 5)),
    fcfMin: Math.min(-25, Math.floor(fcf - 5)),
    fcfMax: Math.max(55, Math.ceil(fcf + 5)),
    peMin: Math.min(5, Math.floor(pe)),
    peMax: Math.max(45, Math.ceil(pe + 5)),
    discountMin: Math.min(4, Math.floor(dr - 2)),
    discountMax: Math.max(25, Math.ceil(dr + 5)),
  };
}

/**
 * Deep state controller owning ticker loading, single-flight serialized auto-save,
 * and live preview evaluation without out-of-order SQLite overwrites.
 */
export function createWorkspaceStore() {
  let tickers = $state<TickerSummary[]>([]);
  let workspace = $state<TickerWorkspace | null>(null);
  let valuation = $state<Valuation | null>(null);
  let sensitivity = $state<SensitivityGrid | null>(null);
  let draft = $state<AnalysisInput | null>(null);
  let sliderBounds = $state<SliderBounds>({
    growthMin: -15,
    growthMax: 40,
    npmMin: -25,
    npmMax: 55,
    fcfMin: -25,
    fcfMax: 55,
    peMin: 5,
    peMax: 45,
    discountMin: 4,
    discountMax: 25,
  });

  let fetching = $state(false);
  let loadingTicker = $state<string | null>(null);
  let deletingTickers = $state<Record<string, boolean>>({});
  let saveState = $state<'saved' | 'saving' | 'error'>('saved');
  let errorMsg = $state<string | null>(null);
  let showDrivers = $state(false);

  // Separate controllers for navigation loads vs live DCF previews.
  let loadController: AbortController | null = null;
  let listController: AbortController | null = null;
  let previewController: AbortController | null = null;
  let workspaceSeq = 0;
  let previewSeq = 0;

  // Single-flight serialized save queue (never aborts an in-flight PUT, preventing out-of-order writes).
  let saveTimer: ReturnType<typeof setTimeout> | null = null;
  let previewTimer: ReturnType<typeof setTimeout> | null = null;
  let saveInFlight = false;
  let saveQueued = false;
  let pendingSnapshot: { ticker: string; payload: AnalysisInput } | null = null;

  function clearTimers() {
    if (saveTimer) {
      clearTimeout(saveTimer);
      saveTimer = null;
    }
    if (previewTimer) {
      clearTimeout(previewTimer);
      previewTimer = null;
    }
  }

  function destroy() {
    clearTimers();
    loadController?.abort();
    listController?.abort();
    previewController?.abort();
  }

  function hydrate(ws: TickerWorkspace) {
    previewSeq++;
    previewController?.abort();
    previewController = null;

    workspace = ws;
    valuation = ws.valuation;
    sensitivity = ws.sensitivity;
    const nextDraft: AnalysisInput = {
      source: ws.analysis.source,
      assumptions: structuredClone(ws.analysis.assumptions),
      prefilled_assumptions: ws.analysis.prefilled_assumptions
        ? structuredClone(ws.analysis.prefilled_assumptions)
        : null,
      sales_growth_notes: structuredClone(ws.analysis.sales_growth_notes),
      npm_notes: structuredClone(ws.analysis.npm_notes),
      exit_multiple_notes: structuredClone(ws.analysis.exit_multiple_notes),
      market_pricing_summary: ws.analysis.market_pricing_summary,
    };
    draft = nextDraft;
    sliderBounds = computeSliderBounds(ws.analysis.assumptions);
    showDrivers = hasAnyDriverNotes(nextDraft);
    saveState = 'saved';
    errorMsg = null;
  }

  function updateChip(ws: TickerWorkspace) {
    const ticker = ws.snapshot.ticker;
    tickers = tickers.map((t) =>
      t.ticker === ticker
        ? {
            ...t,
            current_price: ws.snapshot.current_price,
            fair_value_per_share: ws.valuation.fair_value_per_share,
            upside_pct: ws.valuation.upside_pct,
            market_implied_sales_cagr: ws.valuation.market_implied_sales_cagr,
            source: ws.analysis.source,
            updated_at: ws.analysis.updated_at,
          }
        : t
    );
  }

  async function refreshList(autoSelect = false) {
    listController?.abort();
    const controller = new AbortController();
    listController = controller;
    const seq = workspaceSeq;
    try {
      const list = await api.listTickers(controller.signal);
      tickers = list;
      if (autoSelect && list.length > 0 && !workspace && seq === workspaceSeq && !fetching && !loadingTicker) {
        await openTicker(list[0].ticker);
      }
    } catch (e) {
      if (e instanceof DOMException && e.name === 'AbortError') return;
      errorMsg = e instanceof Error ? e.message : String(e);
    }
  }

  /** Flush any pending edits for the outgoing ticker without cancelling in-flight PUTs. */
  function flushOutgoingSave() {
    if (saveTimer) {
      clearTimeout(saveTimer);
      saveTimer = null;
      if (workspace && draft) {
        pendingSnapshot = {
          ticker: workspace.snapshot.ticker,
          payload: { ...$state.snapshot(draft), source: 'human' },
        };
        void drainSaveQueue();
      }
    }
  }

  async function openTicker(ticker: string) {
    flushOutgoingSave();
    loadController?.abort();
    const controller = new AbortController();
    loadController = controller;
    const seq = ++workspaceSeq;
    loadingTicker = ticker;
    errorMsg = null;
    try {
      const ws = await api.getTicker(ticker, controller.signal);
      if (seq === workspaceSeq) hydrate(ws);
    } catch (e) {
      if (e instanceof DOMException && e.name === 'AbortError') return;
      if (seq === workspaceSeq) errorMsg = e instanceof Error ? e.message : String(e);
    } finally {
      if (seq === workspaceSeq) loadingTicker = null;
    }
  }

  async function fetchTicker(rawTicker: string): Promise<boolean> {
    const sym = rawTicker.trim().toUpperCase();
    if (!sym) return false;
    flushOutgoingSave();
    loadController?.abort();
    const controller = new AbortController();
    loadController = controller;
    const seq = ++workspaceSeq;
    fetching = true;
    errorMsg = null;
    try {
      const ws = await api.fetchTicker(sym, controller.signal);
      if (seq !== workspaceSeq) return false;
      hydrate(ws);
      await refreshList(false);
      return true;
    } catch (e) {
      if (e instanceof DOMException && e.name === 'AbortError') return false;
      if (seq === workspaceSeq) errorMsg = e instanceof Error ? e.message : String(e);
      return false;
    } finally {
      if (seq === workspaceSeq) fetching = false;
    }
  }

  async function deleteTicker(ticker: string) {
    if (deletingTickers[ticker]) return;
    deletingTickers = { ...deletingTickers, [ticker]: true };
    const isActive = workspace?.snapshot.ticker === ticker;
    if (isActive) {
      clearTimers();
      pendingSnapshot = null;
      saveQueued = false;
      loadController?.abort();
    }
    const seq = isActive ? ++workspaceSeq : workspaceSeq;
    try {
      await api.deleteTicker(ticker);
      if (isActive && seq === workspaceSeq) {
        workspace = null;
        valuation = null;
        sensitivity = null;
        draft = null;
        saveState = 'saved';
      }
      await refreshList(isActive);
    } catch (e) {
      errorMsg = e instanceof Error ? e.message : String(e);
    } finally {
      const next = { ...deletingTickers };
      delete next[ticker];
      deletingTickers = next;
    }
  }

  /** Fast stateless preview for responsive slider drags while debouncing SQLite writes. */
  function schedulePreview() {
    if (previewTimer) clearTimeout(previewTimer);
    previewTimer = setTimeout(runPreview, 50);
  }

  async function runPreview() {
    if (!workspace || !draft) return;
    const activeTicker = workspace.snapshot.ticker;
    const seq = ++previewSeq;
    previewController?.abort();
    const controller = new AbortController();
    previewController = controller;

    const baseline = {
      current_sales: workspace.snapshot.current_sales_m,
      diluted_shares: workspace.snapshot.diluted_shares_m,
      current_price: workspace.snapshot.current_price,
    };
    const assumptions = $state.snapshot(draft.assumptions);
    try {
      const res = await api.evaluateDcf({ baseline, assumptions }, controller.signal);
      if (seq === previewSeq && workspace?.snapshot.ticker === activeTicker) {
        valuation = res.valuation;
        sensitivity = res.sensitivity;
      }
    } catch (e) {
      if (e instanceof DOMException && e.name === 'AbortError') return;
      if (seq === previewSeq && workspace?.snapshot.ticker === activeTicker) {
        errorMsg = e instanceof Error ? e.message : String(e);
      }
    }
  }

  function scheduleSave(delayMs = 180, runFastPreview = true) {
    if (!workspace || !draft) return;
    saveState = 'saving';
    if (runFastPreview) schedulePreview();
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = setTimeout(() => {
      saveTimer = null;
      if (!workspace || !draft) return;
      pendingSnapshot = {
        ticker: workspace.snapshot.ticker,
        payload: { ...$state.snapshot(draft), source: 'human' },
      };
      void drainSaveQueue();
    }, delayMs);
  }

  async function drainSaveQueue() {
    if (saveInFlight) {
      saveQueued = true;
      return;
    }
    const job = pendingSnapshot;
    if (!job) return;
    pendingSnapshot = null;
    saveInFlight = true;
    saveQueued = false;

    try {
      const ws = await api.updateAnalysis(job.ticker, job.payload);
      updateChip(ws);
      // Only update active view if the user is still on the same ticker and no newer edit is queued.
      if (workspace?.snapshot.ticker === job.ticker) {
        workspace = { ...workspace, analysis: ws.analysis };
        if (!pendingSnapshot && !saveQueued && !saveTimer) {
          valuation = ws.valuation;
          sensitivity = ws.sensitivity;
          if (draft) draft.source = ws.analysis.source;
          saveState = 'saved';
          errorMsg = null;
        }
      }
    } catch (e) {
      if (workspace?.snapshot.ticker === job.ticker) {
        saveState = 'error';
        errorMsg = e instanceof Error ? e.message : String(e);
      }
    } finally {
      saveInFlight = false;
      if (saveQueued || pendingSnapshot) {
        void drainSaveQueue();
      }
    }
  }

  function retrySave() {
    if (!workspace || !draft) return;
    saveState = 'saving';
    pendingSnapshot = {
      ticker: workspace.snapshot.ticker,
      payload: { ...$state.snapshot(draft), source: 'human' },
    };
    void drainSaveQueue();
  }

  function setHorizon(nextN: number) {
    if (!draft || !Number.isFinite(nextN)) return;
    const clamped = Math.max(1, Math.min(15, Math.round(nextN)));
    const years = draft.assumptions.years;
    const last = years[years.length - 1] ?? {
      sales_growth: 0.08,
      net_profit_margin: 0.2,
      fcf_margin: 0.15,
    };
    if (clamped > years.length) {
      while (years.length < clamped) years.push({ ...last });
    } else {
      years.length = clamped;
    }
    scheduleSave(150, true);
  }

  function setDiscountRate(pct: number) {
    if (!draft || !Number.isFinite(pct) || pct <= -100) return;
    draft.assumptions.discount_rate = pct / 100;
    scheduleSave(150, true);
  }

  function setExitMultiple(mult: number) {
    if (!draft || !Number.isFinite(mult) || mult < 0) return;
    draft.assumptions.exit_multiple = mult;
    scheduleSave(180, true);
  }

  function setAllYears(field: 'sales_growth' | 'net_profit_margin' | 'fcf_margin', pct: number) {
    if (!draft || !Number.isFinite(pct)) return;
    if (field === 'sales_growth' && pct <= -100) return;
    const rate = pct / 100;
    for (const yr of draft.assumptions.years) yr[field] = rate;
    scheduleSave(180, true);
  }

  function setSingleYear(
    index: number,
    field: 'sales_growth' | 'net_profit_margin' | 'fcf_margin',
    pct: number
  ) {
    if (!draft || !Number.isFinite(pct) || index < 0 || index >= draft.assumptions.years.length) return;
    if (field === 'sales_growth' && pct <= -100) return;
    draft.assumptions.years[index][field] = pct / 100;
    scheduleSave(150, true);
  }

  function setDriverNotes(
    key: 'sales_growth_notes' | 'npm_notes' | 'exit_multiple_notes',
    notes: DriverNotes
  ) {
    if (!draft) return;
    draft[key] = notes;
    // Debounce prose saves slightly longer and skip unnecessary DCF preview.
    scheduleSave(600, false);
  }

  function resetToPrefill() {
    if (!draft?.prefilled_assumptions) return;
    const prefilled = $state.snapshot(draft.prefilled_assumptions);
    draft.assumptions = prefilled;
    sliderBounds = computeSliderBounds(prefilled);
    scheduleSave(80, true);
  }

  return {
    get tickers() { return tickers; },
    get workspace() { return workspace; },
    get valuation() { return valuation; },
    get sensitivity() { return sensitivity; },
    get draft() { return draft; },
    get sliderBounds() { return sliderBounds; },
    get fetching() { return fetching; },
    get loadingTicker() { return loadingTicker; },
    get deletingTickers() { return deletingTickers; },
    get saveState() { return saveState; },
    get errorMsg() { return errorMsg; },
    get showDrivers() { return showDrivers; },
    set showDrivers(v: boolean) { showDrivers = v; },
    refreshList,
    openTicker,
    fetchTicker,
    deleteTicker,
    retrySave,
    setHorizon,
    setDiscountRate,
    setExitMultiple,
    setAllYears,
    setSingleYear,
    setDriverNotes,
    resetToPrefill,
    destroy,
  };
}
