import { api, baselineOf, isStaticMode } from './api';
import type { AnalysisInput } from './types/AnalysisInput';
import type { Assumptions } from './types/Assumptions';
import type { DriverNotes } from './types/DriverNotes';
import type { SensitivityGrid } from './types/SensitivityGrid';
import type { TickerSummary } from './types/TickerSummary';
import type { TickerWorkspace } from './types/TickerWorkspace';
import type { Valuation } from './types/Valuation';

export type RateField = 'sales_growth' | 'net_profit_margin' | 'fcf_margin';
export type SliderKey = RateField | 'exit_multiple' | 'discount_rate';
type SliderBounds = Record<SliderKey, [number, number]>;

const DEFAULT_SLIDER_BOUNDS: SliderBounds = {
  sales_growth: [-15, 40],
  net_profit_margin: [-25, 55],
  fcf_margin: [-25, 55],
  exit_multiple: [5, 45],
  discount_rate: [4, 25],
};

const SAVE_DEBOUNCE_MS = 160;
const STATIC_SAVE_DEBOUNCE_MS = 30;
const PREVIEW_DEBOUNCE_MS = 50;
const NOTES_DEBOUNCE_MS = 600;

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

function hasAnyDriverNotes(input: AnalysisInput): boolean {
  return [input.sales_growth_notes, input.npm_notes, input.exit_multiple_notes].some(
    (c) => c.tailwinds.length > 0 || c.headwinds.length > 0 || c.rationale.trim() !== ''
  );
}

function computeSliderBounds(a: Assumptions): SliderBounds {
  const fit = (key: SliderKey, val: number, padLow: number, padHigh: number, floor?: number): [number, number] => {
    const [dMin, dMax] = DEFAULT_SLIDER_BOUNDS[key];
    const lo = Math.min(dMin, Math.floor(val - padLow));
    return [floor !== undefined ? Math.max(floor, lo) : lo, Math.max(dMax, Math.ceil(val + padHigh))];
  };
  return {
    sales_growth: fit('sales_growth', avgOf(a, (y) => y.sales_growth) * 100, 5, 5),
    net_profit_margin: fit('net_profit_margin', avgOf(a, (y) => y.net_profit_margin) * 100, 5, 5),
    fcf_margin: fit('fcf_margin', avgOf(a, (y) => y.fcf_margin) * 100, 5, 5),
    exit_multiple: fit('exit_multiple', a.exit_multiple, 0, 5, 0),
    discount_rate: fit('discount_rate', a.discount_rate * 100, 2, 5),
  };
}

/**
 * Deep state controller owning ticker loading, assumption validation,
 * single-flight serialized auto-save, and live valuation updates.
 */
export function createWorkspaceStore() {
  let tickers = $state<TickerSummary[]>([]);
  let workspace = $state<TickerWorkspace | null>(null);
  let valuation = $state<Valuation | null>(null);
  let sensitivity = $state<SensitivityGrid | null>(null);
  let draft = $state<AnalysisInput | null>(null);
  let sliderBounds = $state<SliderBounds>(structuredClone(DEFAULT_SLIDER_BOUNDS));
  let hydrationSeq = $state(0);

  let fetching = $state(false);
  let loadingTicker = $state<string | null>(null);
  let deletingTickers = $state<Record<string, boolean>>({});
  let saveState = $state<'saved' | 'saving' | 'error'>('saved');
  let errorMsg = $state<string | null>(null);
  let showDrivers = $state(false);

  let loadController: AbortController | null = null;
  let listController: AbortController | null = null;
  let previewController: AbortController | null = null;
  let workspaceSeq = 0;
  let previewSeq = 0;

  // Single-flight serialized save queue: never aborts an in-flight write, preventing out-of-order overwrites.
  let saveTimer: ReturnType<typeof setTimeout> | null = null;
  let previewTimer: ReturnType<typeof setTimeout> | null = null;
  let saveInFlight = false;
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

  function expandBound(key: SliderKey, val: number) {
    const [lo, hi] = sliderBounds[key];
    const floor = key === 'exit_multiple' ? 0 : undefined;
    const nextLo = val < lo ? Math.floor(val - 5) : lo;
    const clampedLo = floor !== undefined ? Math.max(floor, nextLo) : nextLo;
    const nextHi = val > hi ? Math.ceil(val + 5) : hi;
    if (clampedLo !== lo || nextHi !== hi) {
      sliderBounds = { ...sliderBounds, [key]: [clampedLo, nextHi] };
    }
  }

  function hydrate(ws: TickerWorkspace) {
    previewSeq++;
    previewController?.abort();
    previewController = null;

    workspace = ws;
    valuation = ws.valuation;
    sensitivity = ws.sensitivity;

    const { ticker: _t, updated_at: _u, ...analysisInput } = structuredClone(ws.analysis);
    draft = analysisInput;
    sliderBounds = computeSliderBounds(analysisInput.assumptions);
    showDrivers = hasAnyDriverNotes(analysisInput);
    hydrationSeq++;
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
            market_cap_m: ws.snapshot.market_cap_m,
            fair_equity_value: ws.valuation.fair_equity_value,
            fair_value_per_share: ws.valuation.fair_value_per_share,
            upside_pct: ws.valuation.upside_pct,
            horizon: ws.valuation.horizon,
            discount_rate: ws.valuation.discount_rate,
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

  function enqueueSave() {
    if (!workspace || !draft) return;
    pendingSnapshot = {
      ticker: workspace.snapshot.ticker,
      payload: { ...$state.snapshot(draft), source: 'human' },
    };
    void drainSaveQueue();
  }

  function flushOutgoingSave() {
    if (saveTimer) {
      clearTimeout(saveTimer);
      saveTimer = null;
      enqueueSave();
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

  function schedulePreview() {
    if (previewTimer) clearTimeout(previewTimer);
    previewTimer = setTimeout(runPreview, PREVIEW_DEBOUNCE_MS);
  }

  async function runPreview() {
    if (!workspace || !draft) return;
    const activeTicker = workspace.snapshot.ticker;
    const seq = ++previewSeq;
    previewController?.abort();
    const controller = new AbortController();
    previewController = controller;

    try {
      const res = await api.evaluateDcf(
        { baseline: baselineOf(workspace.snapshot), assumptions: $state.snapshot(draft.assumptions) },
        controller.signal
      );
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

  function scheduleSave(delayMs = SAVE_DEBOUNCE_MS, runFastPreview = true) {
    if (!workspace || !draft) return;
    saveState = 'saving';
    // In static mode, updateAnalysis runs WASM + localStorage directly (~1ms), so skip duplicate preview pass.
    if (runFastPreview && !isStaticMode) {
      schedulePreview();
    }
    const effectiveDelay = isStaticMode && runFastPreview ? STATIC_SAVE_DEBOUNCE_MS : delayMs;
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = setTimeout(() => {
      saveTimer = null;
      enqueueSave();
    }, effectiveDelay);
  }

  async function drainSaveQueue() {
    if (saveInFlight || !pendingSnapshot) return;
    const job = pendingSnapshot;
    pendingSnapshot = null;
    saveInFlight = true;

    try {
      const ws = await api.updateAnalysis(job.ticker, job.payload);
      updateChip(ws);
      if (workspace?.snapshot.ticker === job.ticker) {
        workspace = { ...workspace, analysis: ws.analysis };
        if (!pendingSnapshot && !saveTimer) {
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
      if (pendingSnapshot) void drainSaveQueue();
    }
  }

  function retrySave() {
    if (!workspace || !draft) return;
    saveState = 'saving';
    enqueueSave();
  }

  function setHorizon(nextN: number): boolean {
    if (!draft || !Number.isFinite(nextN)) return false;
    const clamped = Math.max(1, Math.min(15, Math.round(nextN)));
    const years = draft.assumptions.years;
    if (clamped === years.length) return true;
    const last = years[years.length - 1] ?? {
      sales_growth: 0.0,
      net_profit_margin: 0.2,
      fcf_margin: 0.05,
    };
    if (clamped > years.length) {
      while (years.length < clamped) years.push({ ...last });
    } else {
      years.length = clamped;
    }
    scheduleSave();
    return true;
  }

  function setDiscountRate(pct: number, typed = false): boolean {
    if (!draft || !Number.isFinite(pct) || pct <= -100) return false;
    draft.assumptions.discount_rate = pct / 100;
    if (typed) expandBound('discount_rate', pct);
    scheduleSave();
    return true;
  }

  function setExitMultiple(mult: number, typed = false): boolean {
    if (!draft || !Number.isFinite(mult) || mult < 0) return false;
    draft.assumptions.exit_multiple = mult;
    if (typed) expandBound('exit_multiple', mult);
    scheduleSave();
    return true;
  }

  function setAllYears(field: RateField, pct: number, typed = false): boolean {
    if (!draft || !Number.isFinite(pct) || (field === 'sales_growth' && pct <= -100)) return false;
    const rate = pct / 100;
    for (const yr of draft.assumptions.years) yr[field] = rate;
    if (typed) expandBound(field, pct);
    scheduleSave();
    return true;
  }

  function setSingleYear(index: number, field: RateField, pct: number): boolean {
    if (
      !draft ||
      !Number.isFinite(pct) ||
      index < 0 ||
      index >= draft.assumptions.years.length ||
      (field === 'sales_growth' && pct <= -100)
    ) {
      return false;
    }
    draft.assumptions.years[index][field] = pct / 100;
    scheduleSave();
    return true;
  }

  function flattenAllYears() {
    if (!draft || draft.assumptions.years.length <= 1) return;
    const fields: RateField[] = ['sales_growth', 'net_profit_margin', 'fcf_margin'];
    for (const field of fields) {
      const avg = Number(avgOf(draft.assumptions, (y) => y[field]).toFixed(4));
      for (const yr of draft.assumptions.years) yr[field] = avg;
    }
    scheduleSave();
  }

  function setDriverNotes(
    key: 'sales_growth_notes' | 'npm_notes' | 'exit_multiple_notes',
    notes: DriverNotes
  ) {
    if (!draft) return;
    draft[key] = notes;
    scheduleSave(NOTES_DEBOUNCE_MS, false);
  }

  function resetToPrefill() {
    if (!draft?.prefilled_assumptions) return;
    const prefilled = $state.snapshot(draft.prefilled_assumptions);
    draft.assumptions = prefilled;
    sliderBounds = computeSliderBounds(prefilled);
    scheduleSave(STATIC_SAVE_DEBOUNCE_MS, true);
  }

  return {
    get tickers() { return tickers; },
    get workspace() { return workspace; },
    get valuation() { return valuation; },
    get sensitivity() { return sensitivity; },
    get draft() { return draft; },
    get sliderBounds() { return sliderBounds; },
    get hydrationSeq() { return hydrationSeq; },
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
    flattenAllYears,
    setDriverNotes,
    resetToPrefill,
    destroy,
  };
}

export type WorkspaceStore = ReturnType<typeof createWorkspaceStore>;
