<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from './lib/api';
  import DriverCard from './lib/components/DriverCard.svelte';
  import ProjectionChart from './lib/components/ProjectionChart.svelte';
  import SensitivityTable from './lib/components/SensitivityTable.svelte';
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

  let tickerInput = $state('');
  let loading = $state(false);
  let saving = $state(false);
  let dirty = $state(false);
  let perYearMode = $state(false);
  let errorMsg = $state<string | null>(null);

  // Editable draft of the active ticker's assumptions and qualitative notes.
  let draft = $state<AnalysisInput | null>(null);

  let evalTimer: ReturnType<typeof setTimeout> | null = null;
  let evalSeq = 0;

  onMount(async () => {
    await refreshList(true);
  });

  async function refreshList(autoSelect = false) {
    try {
      tickers = await api.listTickers();
      if (autoSelect && tickers.length > 0 && !workspace) {
        await openTicker(tickers[0].ticker);
      }
    } catch (e) {
      errorMsg = e instanceof Error ? e.message : String(e);
    }
  }

  function hydrate(ws: TickerWorkspace) {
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
    const yrs = ws.analysis.assumptions.years;
    const isUniform =
      yrs.every((y) => y.sales_growth === yrs[0].sales_growth) &&
      yrs.every((y) => y.net_profit_margin === yrs[0].net_profit_margin);
    perYearMode = !isUniform;
    dirty = false;
    errorMsg = null;
  }

  async function openTicker(ticker: string) {
    loading = true;
    errorMsg = null;
    try {
      hydrate(await api.getTicker(ticker));
    } catch (e) {
      errorMsg = e instanceof Error ? e.message : String(e);
    } finally {
      loading = false;
    }
  }

  async function handleFetch(e: SubmitEvent) {
    e.preventDefault();
    const sym = tickerInput.trim().toUpperCase();
    if (!sym) return;
    loading = true;
    errorMsg = null;
    try {
      const ws = await api.fetchTicker(sym);
      tickerInput = '';
      hydrate(ws);
      await refreshList(false);
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
    }
  }

  async function handleDelete(ticker: string) {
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
    const baseline = {
      current_sales: workspace.snapshot.current_sales_m,
      diluted_shares: workspace.snapshot.diluted_shares_m,
      current_price: workspace.snapshot.current_price,
    };
    try {
      const res = await api.evaluateDcf({ baseline, assumptions: draft.assumptions });
      if (seq === evalSeq) {
        valuation = res.valuation;
        sensitivity = res.sensitivity;
        errorMsg = null;
      }
    } catch (e) {
      if (seq === evalSeq) {
        errorMsg = e instanceof Error ? e.message : String(e);
      }
    }
  }

  function setHorizon(nextN: number) {
    if (!draft) return;
    const clamped = Math.max(1, Math.min(15, Math.round(nextN)));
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
    if (!draft) return;
    const rate = pct / 100;
    for (const yr of draft.assumptions.years) yr.sales_growth = rate;
    scheduleLiveEval();
  }

  function setUniformNpm(pct: number) {
    if (!draft) return;
    const rate = pct / 100;
    for (const yr of draft.assumptions.years) yr.net_profit_margin = rate;
    scheduleLiveEval();
  }

  function resetToPrefill() {
    if (!draft?.prefilled_assumptions) return;
    draft.assumptions = structuredClone(draft.prefilled_assumptions);
    scheduleLiveEval();
  }

  async function saveAnalysis() {
    if (!workspace || !draft) return;
    saving = true;
    errorMsg = null;
    try {
      const payload: AnalysisInput = {
        ...draft,
        source: 'human',
      };
      const ws = await api.updateAnalysis(workspace.snapshot.ticker, payload);
      hydrate(ws);
      await refreshList(false);
    } catch (e) {
      errorMsg = e instanceof Error ? e.message : String(e);
    } finally {
      saving = false;
    }
  }

  function avgGrowthPct(a: Assumptions): number {
    return (a.years.reduce((s, y) => s + y.sales_growth, 0) / a.years.length) * 100;
  }

  function avgNpmPct(a: Assumptions): number {
    return (a.years.reduce((s, y) => s + y.net_profit_margin, 0) / a.years.length) * 100;
  }

  function fmtMoneyM(m: number | null): string {
    if (m === null) return 'N/A';
    if (Math.abs(m) >= 1000) return `$${(m / 1000).toFixed(1)}B`;
    return `$${m.toFixed(0)}M`;
  }

  function fmtPct(v: number | null, digits = 1): string {
    if (v === null) return 'N/A';
    return `${(v * 100).toFixed(digits)}%`;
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
        disabled={loading}
      />
      <button type="submit" class="primary" disabled={loading || !tickerInput.trim()}>
        {loading ? 'Fetching...' : 'Fetch SEC + Price'}
      </button>
    </form>
  </header>

  {#if tickers.length > 0}
    <nav class="ticker-strip" aria-label="Saved tickers">
      {#each tickers as item}
        <div class={`ticker-chip ${workspace?.snapshot.ticker === item.ticker ? 'active' : ''}`}>
          <button class="chip-main" onclick={() => openTicker(item.ticker)}>
            <strong>{item.ticker}</strong>
            <span>${item.current_price.toFixed(2)}</span>
            {#if item.upside_pct !== null}
              <span class={item.upside_pct >= 0 ? 'pos' : 'neg'}>
                {item.upside_pct >= 0 ? '+' : ''}{(item.upside_pct * 100).toFixed(0)}%
              </span>
            {/if}
          </button>
          <button
            class="chip-del"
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
    <main class="content">
      <section class="company-head">
        <div>
          <h2>
            {snap.ticker}
            <span class="co-name">{snap.company_name}</span>
          </h2>
          <div class="meta-row">
            <span>Market Cap: <strong>{fmtMoneyM(snap.market_cap_m)}</strong></span>
            <span>Latest Sales: <strong>{fmtMoneyM(snap.current_sales_m)}</strong></span>
            <span>P/E: <strong>{snap.current_pe ? `${snap.current_pe.toFixed(1)}x` : 'N/A'}</strong></span>
            <span>Net Cash: <strong>{fmtMoneyM(snap.net_cash_m)}</strong></span>
            {#if snap.latest_10k}
              <a href={snap.latest_10k.url} target="_blank" rel="noreferrer">
                10-K ({snap.latest_10k.filing_date}) &nearr;
              </a>
            {/if}
          </div>
        </div>
        <div class="actions">
          <span class="source-tag">Source: {draft.source}{dirty ? ' (unsaved)' : ''}</span>
          {#if draft.prefilled_assumptions}
            <button onclick={resetToPrefill}>Reset Prefill</button>
          {/if}
          <button class="primary" onclick={saveAnalysis} disabled={saving || !dirty}>
            {saving ? 'Saving...' : 'Save Valuation'}
          </button>
        </div>
      </section>

      <section class="kpi-grid">
        <div class="kpi">
          <span class="kpi-label">Fair Value / Share</span>
          <span class="kpi-val">${valuation.fair_value_per_share.toFixed(2)}</span>
          <span class={valuation.upside_pct >= 0 ? 'pos' : 'neg'}>
            {valuation.upside_pct >= 0 ? '+' : ''}{(valuation.upside_pct * 100).toFixed(1)}% vs ${snap.current_price.toFixed(2)}
          </span>
        </div>

        <div class="kpi">
          <span class="kpi-label">Implied IRR at Current Price</span>
          <span class="kpi-val">{fmtPct(valuation.implied_irr)}</span>
          <span class="sub">Hurdle rate: {fmtPct(valuation.discount_rate)}</span>
        </div>

        <div class="kpi">
          <span class="kpi-label">What the Market Is Pricing</span>
          <span class="kpi-val">{fmtPct(valuation.market_implied_sales_cagr)}</span>
          <span class="sub">
            Implied annual sales CAGR (vs {avgGrowthPct(draft.assumptions).toFixed(1)}% modeled)
          </span>
        </div>

        <div class="kpi">
          <span class="kpi-label">Margin of Safety</span>
          <span class="kpi-val">{fmtPct(valuation.margin_of_safety_pct)}</span>
          <span class="sub">
            Yr-{valuation.horizon} Terminal P/E: {valuation.exit_multiple.toFixed(1)}x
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
                oninput={(e) => setHorizon(Number((e.currentTarget as HTMLInputElement).value))}
              />
            </label>
            <label>
              <span>Discount Rate (%)</span>
              <input
                type="number"
                step="0.5"
                min="1"
                max="30"
                value={Number((draft.assumptions.discount_rate * 100).toFixed(2))}
                oninput={(e) => {
                  if (!draft) return;
                  draft.assumptions.discount_rate = Number((e.currentTarget as HTMLInputElement).value) / 100;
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
                oninput={(e) => {
                  if (!draft) return;
                  draft.assumptions.fcf_conversion = Number((e.currentTarget as HTMLInputElement).value) / 100;
                  scheduleLiveEval();
                }}
              />
            </label>
          </div>

          {#if !perYearMode}
            <div class="slider-group">
              <div class="slider-head">
                <span>Annual Sales Growth (Y1-Y{draft.assumptions.years.length})</span>
                <strong>{avgGrowthPct(draft.assumptions).toFixed(1)}%</strong>
              </div>
              <input
                type="range"
                min="-15"
                max="40"
                step="0.5"
                value={avgGrowthPct(draft.assumptions)}
                oninput={(e) => setUniformGrowth(Number((e.currentTarget as HTMLInputElement).value))}
              />
              <div class="hint">
                Historical CAGR: {fmtPct(snap.historical_sales_cagr)} | Market-implied: {fmtPct(valuation.market_implied_sales_cagr)}
              </div>
            </div>

            <div class="slider-group">
              <div class="slider-head">
                <span>Net Profit Margin (Y1-Y{draft.assumptions.years.length})</span>
                <strong>{avgNpmPct(draft.assumptions).toFixed(1)}%</strong>
              </div>
              <input
                type="range"
                min="-10"
                max="60"
                step="0.5"
                value={avgNpmPct(draft.assumptions)}
                oninput={(e) => setUniformNpm(Number((e.currentTarget as HTMLInputElement).value))}
              />
              <div class="hint">Latest 10-K NPM: {fmtPct(snap.latest_npm)}</div>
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
                          oninput={(e) => {
                            yr.sales_growth = Number((e.currentTarget as HTMLInputElement).value) / 100;
                            scheduleLiveEval();
                          }}
                        />
                      </td>
                      <td>
                        <input
                          type="number"
                          step="0.5"
                          value={Number((yr.net_profit_margin * 100).toFixed(2))}
                          oninput={(e) => {
                            yr.net_profit_margin = Number((e.currentTarget as HTMLInputElement).value) / 100;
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
              <strong>{draft.assumptions.exit_multiple.toFixed(1)}x</strong>
            </div>
            <input
              type="range"
              min="5"
              max="45"
              step="0.5"
              value={draft.assumptions.exit_multiple}
              oninput={(e) => {
                if (!draft) return;
                draft.assumptions.exit_multiple = Number((e.currentTarget as HTMLInputElement).value);
                scheduleLiveEval();
              }}
            />
            <div class="hint">Current trailing P/E: {snap.current_pe ? `${snap.current_pe.toFixed(1)}x` : 'N/A'}</div>
          </div>
        </div>

        <ProjectionChart
          history={snap.annual_history}
          projections={valuation.projections}
          pvFcfTotal={valuation.pv_fcf_total}
          pvTerminalValue={valuation.pv_terminal_value}
        />
      </section>

      <section class="drivers-grid">
        <DriverCard
          title="Sales Growth Drivers"
          metric={`Modeled avg: ${avgGrowthPct(draft.assumptions).toFixed(1)}%/yr`}
          notes={draft.sales_growth_notes}
          onchange={(n) => {
            if (!draft) return;
            draft.sales_growth_notes = n;
            dirty = true;
          }}
        />
        <DriverCard
          title="Net Profit Margin Drivers"
          metric={`Modeled avg: ${avgNpmPct(draft.assumptions).toFixed(1)}%`}
          notes={draft.npm_notes}
          onchange={(n) => {
            if (!draft) return;
            draft.npm_notes = n;
            dirty = true;
          }}
        />
        <DriverCard
          title="Exit Multiple Drivers"
          metric={`Year-${draft.assumptions.years.length} P/E: ${draft.assumptions.exit_multiple.toFixed(1)}x`}
          notes={draft.exit_multiple_notes}
          onchange={(n) => {
            if (!draft) return;
            draft.exit_multiple_notes = n;
            dirty = true;
          }}
        />
      </section>

      <section class="two-col">
        <SensitivityTable grid={sensitivity} currentPrice={snap.current_price} />

        <div class="card">
          <div class="card-head">
            <h3>Projected Cash Flows ($M)</h3>
            <span class="sub">Terminal Value Yr-{valuation.horizon}: {fmtMoneyM(valuation.terminal_value)}</span>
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
                    <td>{(p.sales_growth * 100).toFixed(1)}%</td>
                    <td>{(p.net_profit_margin * 100).toFixed(1)}%</td>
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
          <span class="sub">SEC EDGAR CIK {snap.cik} | Median FCF/NI: {(snap.median_fcf_conversion * 100).toFixed(0)}%</span>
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
                  <td>{(yr.net_profit_margin * 100).toFixed(1)}%</td>
                  <td>{yr.operating_cash_flow_m?.toFixed(0) ?? 'N/A'}</td>
                  <td>{yr.capex_m?.toFixed(0) ?? 'N/A'}</td>
                  <td>{yr.fcf_m?.toFixed(0) ?? 'N/A'}</td>
                  <td>{yr.fcf_conversion !== null ? `${(yr.fcf_conversion * 100).toFixed(0)}%` : 'N/A'}</td>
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
