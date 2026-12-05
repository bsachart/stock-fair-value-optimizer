<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from './lib/api';
  import DriverCard from './lib/components/DriverCard.svelte';
  import ProjectionChart from './lib/components/ProjectionChart.svelte';
  import SensitivityTable from './lib/components/SensitivityTable.svelte';
  import { formatMoneyM, formatMultiple, formatPct, formatPrice } from './lib/format';
  import type { AnalysisInput } from './lib/types/AnalysisInput';
  import type { Assumptions } from './lib/types/Assumptions';
  import type { SensitivityGrid } from './lib/types/SensitivityGrid';
  import type { TickerSummary } from './lib/types/TickerSummary';
  import type { TickerWorkspace } from './lib/types/TickerWorkspace';
  import type { Valuation } from './lib/types/Valuation';

  let tickers = $state<TickerSummary[]>([]);
  let workspace = $state<TickerWorkspace | null>(null);
  let valuation = $state<Valuation | null>(null);
  let sensitivity = $state<SensitivityGrid | null>(null);
  let draft = $state<AnalysisInput | null>(null);

  let tickerInput = $state('');
  let loading = $state(false);
  let saving = $state(false);
  let dirty = $state(false);
  let perYearMode = $state(false);
  let errorMsg = $state<string | null>(null);

  let evalTimer: ReturnType<typeof setTimeout> | null = null;
  let evalSeq = 0;
  let workspaceSeq = 0;
  let evalController: AbortController | null = null;
  let loadController: AbortController | null = null;

  onMount(() => {
    refreshList(true);
    return () => cancelPending();
  });

  function cancelPending() {
    if (evalTimer) {
      clearTimeout(evalTimer);
      evalTimer = null;
    }
    evalSeq++;
    evalController?.abort();
    evalController = null;
    loadController?.abort();
    loadController = null;
  }

  function isUniformAssumptions(a: Assumptions): boolean {
    if (a.years.length <= 1) return true;
    const first = a.years[0];
    return a.years.every(
      (y) => y.sales_growth === first.sales_growth && y.net_profit_margin === first.net_profit_margin
    );
  }

  function avgGrowth(a: Assumptions): number {
    if (a.years.length === 0) return 0;
    return a.years.reduce((s, y) => s + y.sales_growth, 0) / a.years.length;
  }

  function avgNpm(a: Assumptions): number {
    if (a.years.length === 0) return 0;
    return a.years.reduce((s, y) => s + y.net_profit_margin, 0) / a.years.length;
  }

  function parseFinite(raw: string): number | null {
    if (raw.trim() === '') return null;
    const n = Number(raw);
    return Number.isFinite(n) ? n : null;
  }

  function isSafeHttpUrl(url: string): boolean {
    return /^https?:\/\//i.test(url);
  }

  async function refreshList(autoSelect = false) {
    try {
      tickers = await api.listTickers();
      if (autoSelect && tickers.length > 0 && !workspace) {
        await openTicker(tickers[0].ticker);
      }
    } catch (e) {
      if (e instanceof DOMException && e.name === 'AbortError') return;
      errorMsg = e instanceof Error ? e.message : String(e);
    }
  }

  function hydrate(ws: TickerWorkspace) {
    if (evalTimer) {
      clearTimeout(evalTimer);
      evalTimer = null;
    }
    evalSeq++;
    evalController?.abort();
    evalController = null;

    workspace = ws;
    valuation = ws.valuation;
    sensitivity = ws.sensitivity;
    draft = {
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
    perYearMode = !isUniformAssumptions(ws.analysis.assumptions);
    dirty = false;
    errorMsg = null;
  }

  async function openTicker(ticker: string) {
    cancelPending();
    const seq = ++workspaceSeq;
    const controller = new AbortController();
    loadController = controller;
    loading = true;
    errorMsg = null;
    try {
      const ws = await api.getTicker(ticker, controller.signal);
      if (seq === workspaceSeq) hydrate(ws);
    } catch (e) {
      if (e instanceof DOMException && e.name === 'AbortError') return;
      if (seq === workspaceSeq) errorMsg = e instanceof Error ? e.message : String(e);
    } finally {
      if (seq === workspaceSeq) loading = false;
    }
  }

  async function handleFetch(e: SubmitEvent) {
    e.preventDefault();
    const sym = tickerInput.trim().toUpperCase();
    if (!sym) return;
    cancelPending();
    const seq = ++workspaceSeq;
    const controller = new AbortController();
    loadController = controller;
    loading = true;
    errorMsg = null;
    try {
      const ws = await api.fetchTicker(sym, controller.signal);
      if (seq !== workspaceSeq) return;
      tickerInput = '';
      hydrate(ws);
      await refreshList(false);
    } catch (err) {
      if (err instanceof DOMException && err.name === 'AbortError') return;
      if (seq === workspaceSeq) errorMsg = err instanceof Error ? err.message : String(err);
    } finally {
      if (seq === workspaceSeq) loading = false;
    }
  }

  async function handleDelete(ticker: string) {
    if (saving) return;
    cancelPending();
    try {
      await api.deleteTicker(ticker);
      if (workspace?.snapshot.ticker === ticker) {
        workspace = null;
        valuation = null;
        sensitivity = null;
        draft = null;
      }
      await refreshList(true);
    } catch (e) {
      errorMsg = e instanceof Error ? e.message : String(e);
    }
  }

  function scheduleLiveEval() {
    dirty = true;
    if (evalTimer) clearTimeout(evalTimer);
    evalTimer = setTimeout(runLiveEval, 60);
  }

  async function runLiveEval() {
    if (!workspace || !draft) return;
    const seq = ++evalSeq;
    evalController?.abort();
    const controller = new AbortController();
    evalController = controller;

    const baseline = {
      current_sales: workspace.snapshot.current_sales_m,
      diluted_shares: workspace.snapshot.diluted_shares_m,
      current_price: workspace.snapshot.current_price,
    };
    const assumptions = $state.snapshot(draft.assumptions);
    try {
      const res = await api.evaluateDcf({ baseline, assumptions }, controller.signal);
      if (seq === evalSeq) {
        valuation = res.valuation;
        sensitivity = res.sensitivity;
        errorMsg = null;
      }
    } catch (e) {
      if (e instanceof DOMException && e.name === 'AbortError') return;
      if (seq === evalSeq) errorMsg = e instanceof Error ? e.message : String(e);
    }
  }

  function setHorizon(raw: string) {
    if (!draft) return;
    const parsed = parseFinite(raw);
    if (parsed === null) return;
    const clamped = Math.max(1, Math.min(15, Math.round(parsed)));
    const years = draft.assumptions.years;
    const last = years[years.length - 1] ?? { sales_growth: 0.08, net_profit_margin: 0.2 };
    if (clamped > years.length) {
      while (years.length < clamped) years.push({ ...last });
    } else {
      years.length = clamped;
    }
    scheduleLiveEval();
  }

  function setUniformGrowth(pct: number) {
    if (!draft || !Number.isFinite(pct) || pct <= -100) return;
    const rate = pct / 100;
    for (const yr of draft.assumptions.years) yr.sales_growth = rate;
    scheduleLiveEval();
  }

  function setUniformNpm(pct: number) {
    if (!draft || !Number.isFinite(pct)) return;
    const rate = pct / 100;
    for (const yr of draft.assumptions.years) yr.net_profit_margin = rate;
    scheduleLiveEval();
  }

  function resetToPrefill() {
    if (!draft?.prefilled_assumptions) return;
    const prefilled = $state.snapshot(draft.prefilled_assumptions);
    draft.assumptions = prefilled;
    perYearMode = !isUniformAssumptions(prefilled);
    scheduleLiveEval();
  }

  async function saveAnalysis() {
    if (!workspace || !draft || saving) return;
    const ticker = workspace.snapshot.ticker;
    const payload: AnalysisInput = {
      ...$state.snapshot(draft),
      source: 'human',
    };
    cancelPending();
    const seq = ++workspaceSeq;
    saving = true;
    errorMsg = null;
    try {
      const ws = await api.updateAnalysis(ticker, payload);
      if (seq !== workspaceSeq) return;
      hydrate(ws);
      await refreshList(false);
    } catch (e) {
      if (seq === workspaceSeq) errorMsg = e instanceof Error ? e.message : String(e);
    } finally {
      if (seq === workspaceSeq) saving = false;
    }
  }
</script>

<div class="shell">
  <header class="topbar">
    <div class="brand">
      <h1>Fair Value</h1>
      <span class="pill">Equity DCF</span>
    </div>

    <form class="fetch-form" onsubmit={handleFetch}>
      <input
        type="text"
        bind:value={tickerInput}
        placeholder="Fetch US ticker (e.g. AAPL, MSFT)"
        maxlength="10"
        disabled={loading || saving}
      />
      <button type="submit" class="primary" disabled={loading || saving || !tickerInput.trim()}>
        {loading ? 'Fetching...' : 'Fetch SEC + Price'}
      </button>
    </form>
  </header>

  {#if tickers.length > 0}
    <nav class="ticker-strip" aria-label="Saved tickers">
      {#each tickers as item (item.ticker)}
        <div class={`ticker-chip ${workspace?.snapshot.ticker === item.ticker ? 'active' : ''}`}>
          <button class="chip-main" disabled={saving} onclick={() => openTicker(item.ticker)}>
            <strong>{item.ticker}</strong>
            <span>{formatPrice(item.current_price)}</span>
            {#if item.upside_pct !== null}
              <span class={item.upside_pct >= 0 ? 'pos' : 'neg'}>
                {formatPct(item.upside_pct, 0, true)}
              </span>
            {/if}
          </button>
          <button
            class="chip-del"
            disabled={saving}
            aria-label={`Remove ${item.ticker}`}
            title={`Remove ${item.ticker}`}
            onclick={() => handleDelete(item.ticker)}
          >
            &times;
          </button>
        </div>
      {/each}
    </nav>
  {/if}

  {#if errorMsg}
    <div class="banner error">{errorMsg}</div>
  {/if}

  {#if workspace && draft && valuation && sensitivity}
    {@const snap = workspace.snapshot}
    {@const cur = snap.currency}
    {@const modeGrowthPct = avgGrowth(draft.assumptions) * 100}
    {@const modeNpmPct = avgNpm(draft.assumptions) * 100}
    <main class="content">
      <section class="company-head">
        <div>
          <h2>
            {snap.ticker}
            <span class="co-name">{snap.company_name}</span>
          </h2>
          <div class="meta-row">
            <span>Market Cap: <strong>{formatMoneyM(snap.market_cap_m, cur)}</strong></span>
            <span>Latest Sales: <strong>{formatMoneyM(snap.current_sales_m, cur)}</strong></span>
            <span>P/E: <strong>{formatMultiple(snap.current_pe)}</strong></span>
            <span>Net Cash: <strong>{formatMoneyM(snap.net_cash_m, cur)}</strong></span>
            {#if snap.latest_10k && isSafeHttpUrl(snap.latest_10k.url)}
              <a href={snap.latest_10k.url} target="_blank" rel="noopener noreferrer">
                10-K ({snap.latest_10k.filing_date}) &nearr;
              </a>
            {/if}
          </div>
        </div>
        <div class="actions">
          <span class="source-tag">Source: {draft.source}{dirty ? ' (unsaved)' : ''}</span>
          {#if draft.prefilled_assumptions}
            <button disabled={saving} onclick={resetToPrefill}>Reset Prefill</button>
          {/if}
          <button class="primary" onclick={saveAnalysis} disabled={saving || !dirty}>
            {saving ? 'Saving...' : 'Save Valuation'}
          </button>
        </div>
      </section>

      <section class="kpi-grid">
        <div class="kpi">
          <span class="kpi-label">Fair Value / Share</span>
          <span class="kpi-val">{formatPrice(valuation.fair_value_per_share, cur)}</span>
          <span class={valuation.upside_pct >= 0 ? 'pos' : 'neg'}>
            {formatPct(valuation.upside_pct, 1, true)} vs {formatPrice(snap.current_price, cur)}
          </span>
        </div>

        <div class="kpi">
          <span class="kpi-label">Implied IRR at Current Price</span>
          <span class="kpi-val">{formatPct(valuation.implied_irr)}</span>
          <span class="sub">Hurdle rate: {formatPct(valuation.discount_rate)}</span>
        </div>

        <div class="kpi">
          <span class="kpi-label">What the Market Is Pricing</span>
          <span class="kpi-val">{formatPct(valuation.market_implied_sales_cagr)}</span>
          <span class="sub">
            Implied annual sales CAGR (vs {modeGrowthPct.toFixed(1)}% modeled)
          </span>
        </div>

        <div class="kpi">
          <span class="kpi-label">Margin of Safety</span>
          <span class="kpi-val">{formatPct(valuation.margin_of_safety_pct)}</span>
          <span class="sub">
            Yr-{valuation.horizon} Terminal P/E: {formatMultiple(valuation.exit_multiple)}
          </span>
        </div>
      </section>

      {#if draft.market_pricing_summary}
        <section class="card market-note">
          <strong>Market Pricing Context:</strong> {draft.market_pricing_summary}
        </section>
      {/if}

      <section class="two-col">
        <div class="card controls">
          <div class="card-head">
            <h3>Your Assumptions</h3>
            <button class="btn-sm" onclick={() => (perYearMode = !perYearMode)}>
              {perYearMode ? 'Switch to Uniform Sliders' : 'Edit Per-Year Curve'}
            </button>
          </div>

          <div class="param-row">
            <label>
              <span>Horizon (N years)</span>
              <input
                type="number"
                min="1"
                max="15"
                value={draft.assumptions.years.length}
                onchange={(e) => setHorizon((e.currentTarget as HTMLInputElement).value)}
              />
            </label>
            <label>
              <span>Discount Rate (%)</span>
              <input
                type="number"
                step="0.5"
                min="-50"
                max="50"
                value={Number((draft.assumptions.discount_rate * 100).toFixed(2))}
                onchange={(e) => {
                  const v = parseFinite((e.currentTarget as HTMLInputElement).value);
                  if (!draft || v === null || v <= -100) return;
                  draft.assumptions.discount_rate = v / 100;
                  scheduleLiveEval();
                }}
              />
            </label>
            <label>
              <span>FCF / Net Income (%)</span>
              <input
                type="number"
                step="5"
                min="0"
                max="200"
                value={Number((draft.assumptions.fcf_conversion * 100).toFixed(0))}
                onchange={(e) => {
                  const v = parseFinite((e.currentTarget as HTMLInputElement).value);
                  if (!draft || v === null) return;
                  draft.assumptions.fcf_conversion = v / 100;
                  scheduleLiveEval();
                }}
              />
            </label>
          </div>

          {#if !perYearMode}
            <div class="slider-group">
              <div class="slider-head">
                <span>Annual Sales Growth (Y1-Y{draft.assumptions.years.length})</span>
                <strong>{modeGrowthPct.toFixed(1)}%</strong>
              </div>
              <input
                type="range"
                min={Math.min(-15, Math.floor(modeGrowthPct))}
                max={Math.max(40, Math.ceil(modeGrowthPct))}
                step="0.5"
                value={modeGrowthPct}
                oninput={(e) => setUniformGrowth(Number((e.currentTarget as HTMLInputElement).value))}
              />
              <div class="hint">
                Historical CAGR: {formatPct(snap.historical_sales_cagr)} | Market-implied: {formatPct(valuation.market_implied_sales_cagr)}
              </div>
            </div>

            <div class="slider-group">
              <div class="slider-head">
                <span>Net Profit Margin (Y1-Y{draft.assumptions.years.length})</span>
                <strong>{modeNpmPct.toFixed(1)}%</strong>
              </div>
              <input
                type="range"
                min={Math.min(-10, Math.floor(modeNpmPct))}
                max={Math.max(60, Math.ceil(modeNpmPct))}
                step="0.5"
                value={modeNpmPct}
                oninput={(e) => setUniformNpm(Number((e.currentTarget as HTMLInputElement).value))}
              />
              <div class="hint">Latest 10-K NPM: {formatPct(snap.latest_npm)}</div>
            </div>
          {:else}
            <div class="table-wrap">
              <table class="num-table edit-table">
                <thead>
                  <tr>
                    <th>Year</th>
                    <th>Sales Growth (%)</th>
                    <th>Net Profit Margin (%)</th>
                  </tr>
                </thead>
                <tbody>
                  {#each draft.assumptions.years as yr, i}
                    <tr>
                      <td>Y+{i + 1}</td>
                      <td>
                        <input
                          type="number"
                          step="0.5"
                          value={Number((yr.sales_growth * 100).toFixed(2))}
                          onchange={(e) => {
                            const v = parseFinite((e.currentTarget as HTMLInputElement).value);
                            if (v === null || v <= -100) return;
                            yr.sales_growth = v / 100;
                            scheduleLiveEval();
                          }}
                        />
                      </td>
                      <td>
                        <input
                          type="number"
                          step="0.5"
                          value={Number((yr.net_profit_margin * 100).toFixed(2))}
                          onchange={(e) => {
                            const v = parseFinite((e.currentTarget as HTMLInputElement).value);
                            if (v === null) return;
                            yr.net_profit_margin = v / 100;
                            scheduleLiveEval();
                          }}
                        />
                      </td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            </div>
          {/if}

          <div class="slider-group">
            <div class="slider-head">
              <span>Year-{draft.assumptions.years.length} Exit P/E Multiple</span>
              <strong>{formatMultiple(draft.assumptions.exit_multiple)}</strong>
            </div>
            <input
              type="range"
              min={Math.min(5, Math.floor(draft.assumptions.exit_multiple))}
              max={Math.max(45, Math.ceil(draft.assumptions.exit_multiple))}
              step="0.5"
              value={draft.assumptions.exit_multiple}
              oninput={(e) => {
                if (!draft) return;
                draft.assumptions.exit_multiple = Number((e.currentTarget as HTMLInputElement).value);
                scheduleLiveEval();
              }}
            />
            <div class="hint">Current trailing P/E: {formatMultiple(snap.current_pe)}</div>
          </div>
        </div>

        <ProjectionChart
          history={snap.annual_history}
          projections={valuation.projections}
          pvFcfTotal={valuation.pv_fcf_total}
          pvTerminalValue={valuation.pv_terminal_value}
          currency={cur}
        />
      </section>

      {#key snap.ticker}
        <section class="drivers-grid">
          <DriverCard
            title="Sales Growth Drivers"
            metric={`Modeled avg: ${modeGrowthPct.toFixed(1)}%/yr`}
            notes={draft.sales_growth_notes}
            onchange={(n) => {
              if (!draft) return;
              draft.sales_growth_notes = n;
              dirty = true;
            }}
          />
          <DriverCard
            title="Net Profit Margin Drivers"
            metric={`Modeled avg: ${modeNpmPct.toFixed(1)}%`}
            notes={draft.npm_notes}
            onchange={(n) => {
              if (!draft) return;
              draft.npm_notes = n;
              dirty = true;
            }}
          />
          <DriverCard
            title="Exit Multiple Drivers"
            metric={`Year-${draft.assumptions.years.length} P/E: ${formatMultiple(draft.assumptions.exit_multiple)}`}
            notes={draft.exit_multiple_notes}
            onchange={(n) => {
              if (!draft) return;
              draft.exit_multiple_notes = n;
              dirty = true;
            }}
          />
        </section>
      {/key}

      <section class="two-col">
        <SensitivityTable
          grid={sensitivity}
          currentPrice={snap.current_price}
          currency={cur}
          activeRowValue={avgGrowth(draft.assumptions)}
          activeColValue={draft.assumptions.exit_multiple}
        />

        <div class="card">
          <div class="card-head">
            <h3>Projected Cash Flows ($M)</h3>
            <span class="sub">
              Terminal Value Yr-{valuation.horizon}: {formatMoneyM(valuation.terminal_value, cur)}
            </span>
          </div>
          <div class="table-wrap">
            <table class="num-table">
              <thead>
                <tr>
                  <th>Year</th>
                  <th>Sales</th>
                  <th>Growth</th>
                  <th>NPM</th>
                  <th>Net Inc</th>
                  <th>FCF</th>
                  <th>PV(FCF)</th>
                </tr>
              </thead>
              <tbody>
                {#each valuation.projections as p}
                  <tr>
                    <td>Y+{p.year}</td>
                    <td>{p.sales.toFixed(0)}</td>
                    <td>{formatPct(p.sales_growth)}</td>
                    <td>{formatPct(p.net_profit_margin)}</td>
                    <td>{p.net_income.toFixed(0)}</td>
                    <td>{p.fcf.toFixed(0)}</td>
                    <td>{p.pv_fcf.toFixed(0)}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        </div>
      </section>

      <section class="card">
        <div class="card-head">
          <h3>Historical 10-K Financials ($M)</h3>
          <span class="sub">
            SEC EDGAR CIK {snap.cik} | Median FCF/NI: {formatPct(snap.median_fcf_conversion, 0)}
          </span>
        </div>
        <div class="table-wrap">
          <table class="num-table">
            <thead>
              <tr>
                <th>FY</th>
                <th>Period End</th>
                <th>Sales</th>
                <th>Net Income</th>
                <th>NPM</th>
                <th>Operating CF</th>
                <th>CapEx</th>
                <th>FCF</th>
                <th>FCF / NI</th>
              </tr>
            </thead>
            <tbody>
              {#each snap.annual_history as yr}
                <tr>
                  <td>{yr.fiscal_year}</td>
                  <td>{yr.period_end}</td>
                  <td>{yr.sales_m.toFixed(0)}</td>
                  <td>{yr.net_income_m.toFixed(0)}</td>
                  <td>{formatPct(yr.net_profit_margin)}</td>
                  <td>{yr.operating_cash_flow_m?.toFixed(0) ?? 'N/A'}</td>
                  <td>{yr.capex_m?.toFixed(0) ?? 'N/A'}</td>
                  <td>{yr.fcf_m?.toFixed(0) ?? 'N/A'}</td>
                  <td>{formatPct(yr.fcf_conversion, 0)}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      </section>
    </main>
  {:else}
    <main class="empty-state">
      <h2>Fetch a US Stock to Start</h2>
      <p>
        Enter a ticker above (such as <code>AAPL</code>, <code>MSFT</code>, or <code>GOOGL</code>) to pull verified SEC
        EDGAR 10-K financials and live pricing. Adjust sales growth, net profit margin, and exit P/E to see fair value
        and market-implied growth immediately.
      </p>
    </main>
  {/if}
</div>
