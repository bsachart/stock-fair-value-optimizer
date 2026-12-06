<script lang="ts">
  import { api } from '../api';
  import { formatMoneyM, formatPct } from '../format';
  import type { PortfolioAssetInput } from '../types/PortfolioAssetInput';
  import type { PortfolioOptimizeResponse } from '../types/PortfolioOptimizeResponse';
  import type { TickerSummary } from '../types/TickerSummary';
  import FrontierChart from './FrontierChart.svelte';

  interface Props {
    tickers: TickerSummary[];
    onOpenTicker: (ticker: string) => void;
  }

  let { tickers, onOpenTicker }: Props = $props();

  const STORAGE_KEY = 'fairvalue:v1:portfolio-settings';

  interface Settings {
    riskFreePct: number;
    borrowingSpreadPct: number;
    targetVolPct: number;
    maxWeightPct: number;
    defaultCorr: number;
    vols: Record<string, number>;
    corrs: Record<string, number>;
    excluded: Record<string, boolean>;
  }

  function loadSettings(): Settings {
    const base: Settings = {
      riskFreePct: 4.0,
      borrowingSpreadPct: 4.0,
      targetVolPct: 15.0,
      maxWeightPct: 100.0,
      defaultCorr: 0.35,
      vols: {},
      corrs: {},
      excluded: {},
    };
    try {
      const raw = window.localStorage.getItem(STORAGE_KEY);
      return raw ? { ...base, ...(JSON.parse(raw) as Partial<Settings>) } : base;
    } catch {
      return base;
    }
  }

  const init = loadSettings();
  let riskFreePct = $state(init.riskFreePct);
  let borrowingSpreadPct = $state(init.borrowingSpreadPct);
  let targetVolPct = $state(init.targetVolPct);
  let maxWeightPct = $state(init.maxWeightPct);
  let defaultCorr = $state(init.defaultCorr);
  let vols = $state<Record<string, number>>(init.vols);
  let corrs = $state<Record<string, number>>(init.corrs);
  let excluded = $state<Record<string, boolean>>(init.excluded);

  let result = $state<PortfolioOptimizeResponse | null>(null);
  let optimizedKey = $state<string | null>(null);
  let optimizing = $state(false);
  let showCorrelations = $state(false);
  let errorMsg = $state<string | null>(null);
  let autoOptimized = false;

  const pairKey = (a: string, b: string) => (a < b ? `${a}|${b}` : `${b}|${a}`);
  const volOf = (t: string) => {
    const v = vols[t];
    return typeof v === 'number' && Number.isFinite(v) && v > 0 ? v : 30.0;
  };
  const corrOf = (a: string, b: string) => {
    if (a === b) return 1.0;
    const v = corrs[pairKey(a, b)];
    return typeof v === 'number' && Number.isFinite(v) ? v : defaultCorr;
  };

  /** Total expected annual return: (Present Equity Value / Market Cap)^(1 / N) * (1 + r) - 1. */
  function expectedReturnOf(t: TickerSummary): number | null {
    if (
      t.fair_equity_value === null ||
      t.fair_equity_value <= 0 ||
      t.market_cap_m <= 0 ||
      !t.horizon ||
      t.horizon <= 0
    ) {
      return null;
    }
    const r = t.discount_rate ?? 0.10;
    const mu = Math.pow(t.fair_equity_value / t.market_cap_m, 1 / t.horizon) * (1 + r) - 1;
    return Number.isFinite(mu) ? mu : null;
  }

  const rows = $derived(
    tickers.map((t) => {
      const mu = expectedReturnOf(t);
      const included = !excluded[t.ticker] && mu !== null;
      return { summary: t, mu, volPct: volOf(t.ticker), included };
    })
  );

  const selectedAssets = $derived<PortfolioAssetInput[]>(
    rows
      .filter((r) => r.included && r.mu !== null)
      .map((r) => ({
        ticker: r.summary.ticker,
        expected_return: r.mu as number,
        volatility: r.volPct / 100,
      }))
  );

  const corrMatrix = $derived(
    selectedAssets.map((a) => selectedAssets.map((b) => corrOf(a.ticker, b.ticker)))
  );

  const equalWeight = $derived(selectedAssets.length > 0 ? 1 / selectedAssets.length : 0);

  const inputKey = $derived(
    JSON.stringify([selectedAssets, corrMatrix, riskFreePct, borrowingSpreadPct, targetVolPct, maxWeightPct])
  );
  const isStale = $derived(result !== null && optimizedKey !== inputKey);

  const allocByTicker = $derived.by(() => {
    const map = new Map<string, { tangency: number; target: number }>();
    if (result) {
      for (const a of result.allocations) {
        map.set(a.ticker, { tangency: a.tangency_weight, target: a.target_weight });
      }
    }
    return map;
  });

  $effect(() => {
    try {
      window.localStorage.setItem(
        STORAGE_KEY,
        JSON.stringify({
          riskFreePct,
          borrowingSpreadPct,
          targetVolPct,
          maxWeightPct,
          defaultCorr,
          vols: $state.snapshot(vols),
          corrs: $state.snapshot(corrs),
          excluded: $state.snapshot(excluded),
        } satisfies Settings)
      );
    } catch {
      // Ignore storage quota errors.
    }
  });

  // Optimize once automatically on opening the Portfolio page.
  $effect(() => {
    if (!autoOptimized && selectedAssets.length > 0) {
      autoOptimized = true;
      void runOptimize();
    }
  });

  async function runOptimize() {
    if (selectedAssets.length === 0) {
      errorMsg = 'Select at least one stock with positive Present Equity Value.';
      return;
    }
    optimizing = true;
    errorMsg = null;
    const keyAtStart = inputKey;
    try {
      result = await api.optimizePortfolio({
        assets: selectedAssets,
        correlations: corrMatrix,
        risk_free_rate: riskFreePct / 100,
        borrowing_spread: borrowingSpreadPct / 100,
        target_volatility: targetVolPct / 100,
        min_weight: 0.0,
        max_weight: maxWeightPct / 100,
      });
      optimizedKey = keyAtStart;
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    } finally {
      optimizing = false;
    }
  }

  function resetToEqual() {
    result = null;
    optimizedKey = null;
    errorMsg = null;
  }

  function setVol(ticker: string, raw: string) {
    const n = Number(raw);
    if (Number.isFinite(n) && n > 0 && n <= 300) vols = { ...vols, [ticker]: n };
  }

  function setCorr(a: string, b: string, raw: string) {
    const n = Number(raw);
    if (Number.isFinite(n) && n >= -1 && n <= 1) {
      corrs = { ...corrs, [pairKey(a, b)]: Number(n.toFixed(2)) };
    }
  }
</script>

<main class="content">
  <section class="wip-banner">
    <span class="wip-pill">WIP</span>
    <span>
      <strong>Portfolio Optimizer (Work in Progress)</strong> &mdash; Expected return &mu; =
      <code>(Present Equity / Market Cap)<sup>1/N</sup> &times; (1 + r) &minus; 1</code>.
      Volatilities (&sigma;) and correlations (&rho;) are manual for now (long-only).
    </span>
  </section>

  {#if errorMsg}
    <div class="banner error"><span>{errorMsg}</span></div>
  {/if}

  <section class="card">
    <div class="card-head">
      <div>
        <h3>Constraints &amp; Solver</h3>
        <span class="sub">
          Stage 1: Max Sharpe (long-only) &middot; Stage 2: Cash mix to target volatility
        </span>
      </div>
      <div class="solver-actions">
        {#if result}
          <button class="btn-sm" onclick={resetToEqual}>Reset to 1/N</button>
        {/if}
        <button
          class="primary"
          disabled={optimizing || selectedAssets.length === 0}
          onclick={runOptimize}
        >
          {optimizing ? 'Optimizing...' : isStale ? 'Re-Optimize' : 'Optimize Portfolio'}
        </button>
      </div>
    </div>

    <div class="param-grid">
      <div class="term-item">
        <div class="term-head">
          <span class="term-label">Risk-Free (R<sub>f</sub>)</span>
          <label class="num-unit">
            <input type="number" class="inline-num" step="0.25" bind:value={riskFreePct} /><span>%</span>
          </label>
        </div>
        <input type="range" min="0" max="10" step="0.25" bind:value={riskFreePct} />
      </div>

      <div class="term-item">
        <div class="term-head">
          <span class="term-label">Borrow Spread (CML)</span>
          <label class="num-unit">
            <input type="number" class="inline-num" step="0.5" min="0" max="15" bind:value={borrowingSpreadPct} /><span>%</span>
          </label>
        </div>
        <input type="range" min="0" max="10" step="0.5" bind:value={borrowingSpreadPct} />
      </div>

      <div class="term-item">
        <div class="term-head">
          <span class="term-label">Target Vol (&sigma;<sub>target</sub>)</span>
          <label class="num-unit">
            <input type="number" class="inline-num" step="1" min="0" max="60" bind:value={targetVolPct} /><span>%</span>
          </label>
        </div>
        <input type="range" min="0" max="50" step="1" bind:value={targetVolPct} />
      </div>

      <div class="term-item">
        <div class="term-head">
          <span class="term-label">Max Weight / Stock</span>
          <label class="num-unit">
            <input type="number" class="inline-num" step="5" min="10" max="100" bind:value={maxWeightPct} /><span>%</span>
          </label>
        </div>
        <input type="range" min="10" max="100" step="5" bind:value={maxWeightPct} />
      </div>
    </div>
  </section>

  <section class="card">
    <div class="card-head">
      <div>
        <h3>Portfolio Assets ({selectedAssets.length} selected)</h3>
        <span class="sub">
          {#if result}
            Showing Stage 1 Tangency &amp; Stage 2 Target weights{#if isStale} &middot; inputs changed, click Re-Optimize{/if}
          {:else}
            Default equal-weight (1/N = {formatPct(equalWeight, 1)} each) &middot; click Optimize Portfolio to solve
          {/if}
        </span>
      </div>
    </div>

    <div class="table-wrap-full">
      <table class="num-table">
        <thead>
          <tr>
            <th>Use</th>
            <th>Ticker</th>
            <th>Present Equity</th>
            <th>Market Cap</th>
            <th>&mu; (CAGR)</th>
            <th>Vol (&sigma; %)</th>
            <th>{result ? 'Tangency' : '1/N Weight'}</th>
            {#if result}
              <th>Target</th>
            {/if}
          </tr>
        </thead>
        <tbody>
          {#each rows as row (row.summary.ticker)}
            {@const alloc = allocByTicker.get(row.summary.ticker)}
            <tr>
              <td>
                <input
                  type="checkbox"
                  checked={row.included}
                  disabled={row.mu === null}
                  aria-label={`Include ${row.summary.ticker}`}
                  onchange={(e) => {
                    excluded = {
                      ...excluded,
                      [row.summary.ticker]: !(e.currentTarget as HTMLInputElement).checked,
                    };
                  }}
                />
              </td>
              <td class="yr-label">
                <button class="ticker-link" onclick={() => onOpenTicker(row.summary.ticker)}>
                  {row.summary.ticker}
                </button>
              </td>
              <td>{formatMoneyM(row.summary.fair_equity_value)}</td>
              <td>{formatMoneyM(row.summary.market_cap_m)}</td>
              <td class={row.mu !== null && row.mu < 0 ? 'neg-cell' : row.mu !== null && row.mu > 0 ? 'pos-cell' : ''}>
                {formatPct(row.mu, 1, true)}
              </td>
              <td>
                <input
                  type="number"
                  class="cell-input"
                  step="1"
                  min="1"
                  max="300"
                  aria-label={`${row.summary.ticker} volatility percent`}
                  value={row.volPct}
                  onchange={(e) => setVol(row.summary.ticker, (e.currentTarget as HTMLInputElement).value)}
                />
              </td>
              <td>
                {#if result}
                  {row.included ? formatPct(alloc?.tangency ?? 0, 1) : '—'}
                {:else}
                  <strong>{row.included ? formatPct(equalWeight, 1) : '0.0%'}</strong>
                {/if}
              </td>
              {#if result}
                <td><strong>{row.included ? formatPct(alloc?.target ?? 0, 1) : '—'}</strong></td>
              {/if}
            </tr>
          {/each}
          {#if result}
            <tr class="cash-row">
              <td></td>
              <td class="yr-label">Cash (R<sub>f</sub> {riskFreePct.toFixed(1)}%)</td>
              <td colspan="4" class="sub">
                {#if result.all_cash_reason}
                  {result.all_cash_reason}
                {:else}
                  Target: &mu; {formatPct(result.target.expected_return)}, &sigma; {formatPct(result.target.volatility)}, Sharpe {result.target.sharpe_ratio.toFixed(2)}
                  {#if result.kelly_peak}
                    &middot; Kelly peak {result.kelly_peak.leverage.toFixed(2)}x (g = {formatPct(result.kelly_peak.kelly_growth)})
                  {/if}
                {/if}
              </td>
              <td>0.0%</td>
              <td><strong>{formatPct(result.cash_weight, 1)}</strong></td>
            </tr>
          {/if}
        </tbody>
      </table>
    </div>
  </section>

  {#if selectedAssets.length >= 2}
    <section class="drivers-section">
      {#if !showCorrelations}
        <button class="drivers-toggle" onclick={() => (showCorrelations = true)}>
          + Pairwise Correlations (&rho; = {defaultCorr.toFixed(2)} default)
        </button>
      {:else}
        <div class="card">
          <div class="card-head">
            <div>
              <h3>Pairwise Correlations (&rho;)</h3>
              <span class="sub">Symmetric &mdash; editing one cell updates its mirror</span>
            </div>
            <div class="corr-default">
              <span class="sub">Default:</span>
              <input
                type="number"
                class="inline-num"
                step="0.05"
                min="-0.95"
                max="0.99"
                bind:value={defaultCorr}
                aria-label="Default pairwise correlation"
              />
              <button class="btn-sm" onclick={() => (corrs = {})}>Apply All</button>
              <button class="btn-sm" onclick={() => (showCorrelations = false)}>Hide</button>
            </div>
          </div>
          <div class="table-wrap-full">
            <table class="num-table">
              <thead>
                <tr>
                  <th>Asset</th>
                  {#each selectedAssets as col (col.ticker)}
                    <th>{col.ticker}</th>
                  {/each}
                </tr>
              </thead>
              <tbody>
                {#each selectedAssets as rowA, i (rowA.ticker)}
                  <tr>
                    <td class="yr-label">{rowA.ticker}</td>
                    {#each selectedAssets as colB, j (colB.ticker)}
                      {#if i === j}
                        <td class="diag-cell">1.00</td>
                      {:else}
                        <td>
                          <input
                            type="number"
                            class="cell-input corr-input"
                            step="0.05"
                            min="-1"
                            max="1"
                            aria-label={`Correlation ${rowA.ticker}-${colB.ticker}`}
                            value={corrOf(rowA.ticker, colB.ticker)}
                            onchange={(e) => setCorr(rowA.ticker, colB.ticker, (e.currentTarget as HTMLInputElement).value)}
                          />
                        </td>
                      {/if}
                    {/each}
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        </div>
      {/if}
    </section>
  {/if}

  {#if result}
    <FrontierChart assets={selectedAssets} {result} riskFreeRate={riskFreePct / 100} />
  {/if}
</main>

<style>
  .wip-banner {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    padding: 0.7rem 1rem;
    border-radius: 10px;
    background: rgba(250, 204, 21, 0.08);
    border: 1px solid rgba(250, 204, 21, 0.3);
    font-size: 0.83rem;
  }
  .wip-banner code {
    background: var(--surface-2);
    padding: 0.06rem 0.32rem;
    border-radius: 4px;
    color: var(--accent);
  }
  .wip-pill {
    flex-shrink: 0;
    font-size: 0.68rem;
    font-weight: 700;
    letter-spacing: 0.06em;
    padding: 0.16rem 0.5rem;
    border-radius: 999px;
    background: rgba(250, 204, 21, 0.18);
    color: #fde047;
  }
  .solver-actions { display: flex; align-items: center; gap: 0.55rem; }
  .param-grid { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 1.1rem; }
  .cash-row td { background: rgba(52, 211, 153, 0.04); }
  .ticker-link { border: 0; background: transparent; padding: 0; color: var(--accent); font-weight: 600; font-size: inherit; }
  .ticker-link:hover { text-decoration: underline; }
  .pos-cell { color: var(--pos); font-weight: 600; }
  .corr-default { display: flex; align-items: center; gap: 0.5rem; }
  .diag-cell { color: var(--muted); }
  input[type='number'].corr-input { width: 64px; }
  @media (max-width: 960px) {
    .param-grid { grid-template-columns: 1fr; }
  }
</style>
