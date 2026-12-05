<script lang="ts">
  import { onMount } from 'svelte';
  import CapitalStructureCard from './lib/components/CapitalStructureCard.svelte';
  import DriverCard from './lib/components/DriverCard.svelte';
  import ProjectionChart from './lib/components/ProjectionChart.svelte';
  import SensitivityTable from './lib/components/SensitivityTable.svelte';
  import {
    currencySymbol,
    formatMoneyM,
    formatMultiple,
    formatPct,
    formatPrice,
    formatTableNum,
  } from './lib/format';
  import { avgOf, createWorkspaceStore, isUniformField } from './lib/workspace.svelte';

  const store = createWorkspaceStore();

  let tickerInput = $state('');
  let cadence = $state<'annual' | 'quarterly'>('annual');
  let inputMode = $state<'uniform' | 'by-year'>('uniform');
  let lastTickerMode = $state<string | null>(null);

  onMount(() => {
    store.refreshList(true);
    return () => store.destroy();
  });

  // Automatically open By Year mode when switching to a ticker with a custom per-year curve.
  $effect(() => {
    const t = store.workspace?.snapshot.ticker ?? null;
    const d = store.draft;
    if (t && d && t !== lastTickerMode) {
      lastTickerMode = t;
      const uniform =
        isUniformField(d.assumptions, (y) => y.sales_growth) &&
        isUniformField(d.assumptions, (y) => y.net_profit_margin) &&
        isUniformField(d.assumptions, (y) => y.fcf_margin);
      inputMode = uniform ? 'uniform' : 'by-year';
    }
  });

  function parseFinite(raw: string): number | null {
    if (raw.trim() === '') return null;
    const n = Number(raw);
    return Number.isFinite(n) ? n : null;
  }

  function isSafeHttpUrl(url: string): boolean {
    return /^https?:\/\//i.test(url);
  }

  async function handleFetch(e: SubmitEvent) {
    e.preventDefault();
    if (await store.fetchTicker(tickerInput)) {
      tickerInput = '';
    }
  }

  function verdictLabel(upside: number): { text: string; cls: string } {
    if (upside >= 0.15) return { text: 'Undervalued', cls: 'badge-up' };
    if (upside <= -0.15) return { text: 'Overvalued', cls: 'badge-down' };
    return { text: 'Near Fair Value', cls: 'badge-flat' };
  }

  function handleHorizonInput(el: HTMLInputElement, current: number) {
    const parsed = parseFinite(el.value);
    if (parsed === null) {
      el.value = String(current);
      return;
    }
    const clamped = Math.max(1, Math.min(15, Math.round(parsed)));
    el.value = String(clamped);
    if (clamped !== current) store.setHorizon(clamped);
  }

  function handleYearCell(
    el: HTMLInputElement,
    index: number,
    field: 'sales_growth' | 'net_profit_margin' | 'fcf_margin',
    currentPct: number
  ) {
    const parsed = parseFinite(el.value);
    if (parsed === null || (field === 'sales_growth' && parsed <= -100)) {
      el.value = String(Number(currentPct.toFixed(1)));
      return;
    }
    store.setSingleYear(index, field, parsed);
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
        placeholder="Fetch ticker (e.g. INTC, AAPL, MSFT)"
        maxlength="10"
        disabled={store.fetching}
        aria-label="Stock ticker to fetch"
      />
      <button type="submit" class="primary" disabled={store.fetching || !tickerInput.trim()}>
        {store.fetching ? 'Fetching...' : 'Fetch'}
      </button>
    </form>
  </header>

  {#if store.tickers.length > 0}
    <nav class="ticker-strip" aria-label="Saved tickers">
      {#each store.tickers as item (item.ticker)}
        <div class={`ticker-chip ${store.workspace?.snapshot.ticker === item.ticker ? 'active' : ''}`}>
          <button class="chip-main" onclick={() => store.openTicker(item.ticker)}>
            <strong>{item.ticker}</strong>
            <span class="chip-price">{formatPrice(item.current_price)}</span>
            {#if item.upside_pct !== null}
              <span class={item.upside_pct >= 0 ? 'pos' : 'neg'}>
                {formatPct(item.upside_pct, 0, true)}
              </span>
            {/if}
          </button>
          <button
            class="chip-del"
            disabled={!!store.deletingTickers[item.ticker]}
            aria-label={`Remove ${item.ticker}`}
            title={`Remove ${item.ticker}`}
            onclick={() => store.deleteTicker(item.ticker)}
          >
            &times;
          </button>
        </div>
      {/each}
    </nav>
  {/if}

  {#if store.errorMsg}
    <div class="banner error">
      <span>{store.errorMsg}</span>
      {#if store.saveState === 'error'}
        <button class="btn-sm" onclick={store.retrySave}>Retry Save</button>
      {/if}
    </div>
  {/if}

  {#if store.workspace && store.draft && store.valuation && store.sensitivity}
    {@const snap = store.workspace.snapshot}
    {@const draft = store.draft}
    {@const valuation = store.valuation}
    {@const sensitivity = store.sensitivity}
    {@const cur = snap.currency}
    {@const sym = currencySymbol(cur)}
    {@const growthPct = avgOf(draft.assumptions, (y) => y.sales_growth) * 100}
    {@const npmPct = avgOf(draft.assumptions, (y) => y.net_profit_margin) * 100}
    {@const fcfPct = avgOf(draft.assumptions, (y) => y.fcf_margin) * 100}
    {@const valAvgGrowth =
      valuation.projections.length > 0
        ? valuation.projections.reduce((s, p) => s + p.sales_growth, 0) / valuation.projections.length
        : 0}
    {@const growthIsUniform = isUniformField(draft.assumptions, (y) => y.sales_growth)}
    {@const verdict = verdictLabel(valuation.upside_pct)}
    {@const gaugeMax = Math.max(snap.current_price, Math.max(0, valuation.fair_value_per_share), 1) * 1.15}
    {@const histCadence =
      cadence === 'quarterly' && snap.quarterly_history.length > 0
        ? 'quarterly'
        : snap.annual_history.length > 0
          ? 'annual'
          : 'quarterly'}
    {@const exitYear = snap.base_year + draft.assumptions.years.length}
    {@const sbcPctOfSales = snap.latest_sbc_m !== null && snap.current_sales_m > 0 ? snap.latest_sbc_m / snap.current_sales_m : null}

    <main
      class={`content ${store.loadingTicker ? 'is-loading' : ''}`}
      aria-busy={store.loadingTicker !== null}
    >
      <section class="company-head">
        <div>
          <div class="title-line">
            <h2>{snap.ticker}</h2>
            <span class="co-name">{snap.company_name}</span>
            <span class="base-pill">{snap.baseline_period} {snap.base_year}</span>
          </div>
          <div class="meta-row">
            <span>Price: <strong>{formatPrice(snap.current_price, cur)}</strong></span>
            <span>Sales ({snap.baseline_period}): <strong>{formatMoneyM(snap.current_sales_m, cur)}</strong></span>
            <span>SBC: <strong>{formatMoneyM(snap.latest_sbc_m, cur)}</strong>{#if sbcPctOfSales !== null} ({formatPct(sbcPctOfSales)}){/if}</span>
            <span>P/E: <strong>{formatMultiple(snap.current_pe)}</strong></span>
            <span>EV: <strong>{formatMoneyM(snap.enterprise_value_m, cur)}</strong></span>
            {#if snap.latest_filing && isSafeHttpUrl(snap.latest_filing.url)}
              <a href={snap.latest_filing.url} target="_blank" rel="noopener noreferrer">
                {snap.latest_filing.form} ({snap.latest_filing.filing_date}) &nearr;
              </a>
            {/if}
            {#if snap.latest_10k && snap.latest_10k.url !== snap.latest_filing?.url && isSafeHttpUrl(snap.latest_10k.url)}
              <a href={snap.latest_10k.url} target="_blank" rel="noopener noreferrer">
                10-K ({snap.latest_10k.filing_date}) &nearr;
              </a>
            {/if}
          </div>
        </div>

        <div class="toolbar">
          <div class="segmented" role="group" aria-label="View cadence">
            <button
              class={cadence === 'annual' ? 'seg-active' : ''}
              onclick={() => (cadence = 'annual')}
            >
              Annual
            </button>
            <button
              class={cadence === 'quarterly' ? 'seg-active' : ''}
              onclick={() => (cadence = 'quarterly')}
            >
              Quarterly
            </button>
          </div>
          {#if draft.prefilled_assumptions}
            <button class="btn-ghost" onclick={store.resetToPrefill}>Reset</button>
          {/if}
          {#if store.saveState === 'error'}
            <button class="save-pill error" onclick={store.retrySave}>Save failed &middot; Retry</button>
          {:else}
            <span class={`save-pill ${store.saveState}`}>
              {store.saveState === 'saving' ? 'Saving...' : 'Auto-saved'}
            </span>
          {/if}
        </div>
      </section>

      <section class="hero-grid">
        <div class="card hero-verdict">
          <div class="verdict-top">
            <span class="kpi-label">Fair Value / Share</span>
            <span class={`verdict-badge ${verdict.cls}`}>{verdict.text}</span>
          </div>
          <div class="hero-nums">
            <span class="hero-fv">{formatPrice(valuation.fair_value_per_share, cur)}</span>
            <span class={valuation.upside_pct >= 0 ? 'pos hero-diff' : 'neg hero-diff'}>
              {formatPct(valuation.upside_pct, 1, true)} vs {formatPrice(snap.current_price, cur)}
            </span>
          </div>
          <div class="gauge">
            <div
              class="gauge-fill"
              style="width: {Math.max(0, Math.min(100, (Math.max(0, valuation.fair_value_per_share) / gaugeMax) * 100))}%"
            ></div>
            <div
              class="gauge-marker"
              style="left: {Math.max(0, Math.min(100, (snap.current_price / gaugeMax) * 100))}%"
              title={`Current Price: ${formatPrice(snap.current_price, cur)}`}
            ></div>
          </div>
          <div class="gauge-caption">
            <span>Margin of safety: <strong>{formatPct(valuation.margin_of_safety_pct)}</strong></span>
            <span>Market price marker: <strong>{formatPrice(snap.current_price, cur)}</strong></span>
          </div>
        </div>

        <div class="kpi-stack">
          <div class="kpi">
            <span class="kpi-label">Implied IRR at Price</span>
            <span class="kpi-val">{formatPct(valuation.implied_irr)}</span>
            <span class="sub">vs {formatPct(valuation.discount_rate)} hurdle</span>
          </div>
          <div class="kpi">
            <span class="kpi-label">Market-Implied Sales CAGR</span>
            <span class="kpi-val">{formatPct(valuation.market_implied_sales_cagr)}</span>
            <span class="sub">vs {growthPct.toFixed(1)}% modeled</span>
          </div>
          <div class="kpi">
            <span class="kpi-label">Adj. FCF Yield (ex-SBC)</span>
            <span class="kpi-val">{formatPct(valuation.avg_fcf_yield_on_price)}</span>
            <span class="sub">
              {valuation.horizon}-yr avg on price &middot; TTM {formatPct(snap.trailing_adj_fcf_yield)}
            </span>
          </div>
        </div>
      </section>

      {#if draft.market_pricing_summary}
        <section class="card market-note">
          <strong>Market Pricing Context:</strong> {draft.market_pricing_summary}
        </section>
      {/if}

      <section class="main-split">
        <div class="card controls">
          <div class="card-head">
            <h3>Valuation Drivers</h3>
            <div class="segmented" role="group" aria-label="Parameter input mode">
              <button
                class={inputMode === 'uniform' ? 'seg-active' : ''}
                onclick={() => (inputMode = 'uniform')}
              >
                Uniform
              </button>
              <button
                class={inputMode === 'by-year' ? 'seg-active' : ''}
                onclick={() => (inputMode = 'by-year')}
              >
                By Year
              </button>
            </div>
          </div>

          <div class="inline-params">
            <label>
              <span>Horizon</span>
              <input
                type="number"
                min="1"
                max="15"
                aria-label="Forecast horizon in years"
                value={draft.assumptions.years.length}
                onchange={(e) => handleHorizonInput(e.currentTarget as HTMLInputElement, draft.assumptions.years.length)}
              />
              <em>yr ({snap.base_year + 1}&ndash;{exitYear})</em>
            </label>
          </div>

          {#if inputMode === 'uniform'}
            <div class="slider-group">
              <div class="slider-head">
                <span>
                  Sales Growth
                  {#if !growthIsUniform}
                    <em class="custom-tag" title="Custom per-year curve; dragging sets all years uniform">custom</em>
                  {/if}
                </span>
                <strong>{growthPct.toFixed(1)}%</strong>
              </div>
              <input
                type="range"
                aria-label="Annual sales growth percentage"
                min={store.sliderBounds.growthMin}
                max={store.sliderBounds.growthMax}
                step="0.5"
                value={growthPct}
                oninput={(e) => store.setAllYears('sales_growth', Number((e.currentTarget as HTMLInputElement).value))}
              />
              <div class="hint">
                Historical CAGR: {formatPct(snap.historical_sales_cagr)} &middot; Market-implied: {formatPct(valuation.market_implied_sales_cagr)}
              </div>
            </div>

            <div class="slider-group">
              <div class="slider-head">
                <span>
                  Net Profit Margin <em class="role-tag">exit earnings</em>
                  {#if !isUniformField(draft.assumptions, (y) => y.net_profit_margin)}
                    <em class="custom-tag" title="Custom per-year curve; dragging sets all years uniform">custom</em>
                  {/if}
                </span>
                <strong>{npmPct.toFixed(1)}%</strong>
              </div>
              <input
                type="range"
                aria-label="Net profit margin percentage"
                min={store.sliderBounds.npmMin}
                max={store.sliderBounds.npmMax}
                step="0.5"
                value={npmPct}
                oninput={(e) => store.setAllYears('net_profit_margin', Number((e.currentTarget as HTMLInputElement).value))}
              />
              <div class="hint">Latest {snap.baseline_period} NPM: {formatPct(snap.latest_npm)}</div>
            </div>

            <div class="slider-group">
              <div class="slider-head">
                <span>
                  SBC-Adjusted FCF Margin <em class="role-tag">ex-SBC cash flow</em>
                  {#if !isUniformField(draft.assumptions, (y) => y.fcf_margin)}
                    <em class="custom-tag" title="Custom per-year curve; dragging sets all years uniform">custom</em>
                  {/if}
                </span>
                <strong>{fcfPct.toFixed(1)}%</strong>
              </div>
              <input
                type="range"
                aria-label="SBC-adjusted free cash flow margin percentage"
                min={store.sliderBounds.fcfMin}
                max={store.sliderBounds.fcfMax}
                step="0.5"
                value={fcfPct}
                oninput={(e) => store.setAllYears('fcf_margin', Number((e.currentTarget as HTMLInputElement).value))}
              />
              <div class="hint">
                TTM Adj. FCF%: {formatPct(snap.latest_adj_fcf_margin ?? snap.latest_fcf_margin)} (raw {formatPct(snap.latest_fcf_margin)}) &middot; 3Y median: {formatPct(snap.median_fcf_margin)}
              </div>
            </div>
          {:else}
            <div class="table-wrap by-year-wrap">
              <table class="num-table">
                <thead>
                  <tr>
                    <th>Year</th>
                    <th>Sales Growth %</th>
                    <th>NPM %</th>
                    <th>Adj. FCF %</th>
                  </tr>
                </thead>
                <tbody>
                  {#each draft.assumptions.years as yr, i (`${snap.ticker}-cfg-${i}`)}
                    {@const calYear = snap.base_year + i + 1}
                    <tr>
                      <td class="yr-label">{calYear}</td>
                      <td>
                        <input
                          class="cell-input"
                          type="number"
                          step="0.5"
                          aria-label={`${calYear} sales growth percent`}
                          value={Number((yr.sales_growth * 100).toFixed(1))}
                          onchange={(e) =>
                            handleYearCell(e.currentTarget as HTMLInputElement, i, 'sales_growth', yr.sales_growth * 100)}
                        />
                      </td>
                      <td>
                        <input
                          class="cell-input"
                          type="number"
                          step="0.5"
                          aria-label={`${calYear} net profit margin percent`}
                          value={Number((yr.net_profit_margin * 100).toFixed(1))}
                          onchange={(e) =>
                            handleYearCell(
                              e.currentTarget as HTMLInputElement,
                              i,
                              'net_profit_margin',
                              yr.net_profit_margin * 100
                            )}
                        />
                      </td>
                      <td>
                        <input
                          class="cell-input"
                          type="number"
                          step="0.5"
                          aria-label={`${calYear} SBC-adjusted FCF margin percent`}
                          value={Number((yr.fcf_margin * 100).toFixed(1))}
                          onchange={(e) =>
                            handleYearCell(e.currentTarget as HTMLInputElement, i, 'fcf_margin', yr.fcf_margin * 100)}
                        />
                      </td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            </div>
            <div class="hint">
              TTM baseline: NPM {formatPct(snap.latest_npm)} &middot; Adj. FCF% {formatPct(snap.latest_adj_fcf_margin ?? snap.latest_fcf_margin)} &middot; Market-implied CAGR {formatPct(valuation.market_implied_sales_cagr)}
            </div>
          {/if}

          <div class="slider-group">
            <div class="slider-head">
              <span>{exitYear} Exit P/E Multiple</span>
              <strong>{formatMultiple(draft.assumptions.exit_multiple)}</strong>
            </div>
            <input
              type="range"
              aria-label="Exit P/E multiple"
              min={store.sliderBounds.peMin}
              max={store.sliderBounds.peMax}
              step="0.5"
              value={draft.assumptions.exit_multiple}
              oninput={(e) => store.setExitMultiple(Number((e.currentTarget as HTMLInputElement).value))}
            />
            <div class="hint">
              Trailing P/E: {formatMultiple(snap.current_pe)} &middot; {exitYear} Terminal Value: {formatMoneyM(valuation.terminal_value, cur)}
            </div>
          </div>

          <div class="slider-group">
            <div class="slider-head">
              <span>Discount Rate <em class="role-tag">required annual return</em></span>
              <strong>{formatPct(draft.assumptions.discount_rate)}</strong>
            </div>
            <input
              type="range"
              aria-label="Annual discount rate percentage"
              min={store.sliderBounds.discountMin}
              max={store.sliderBounds.discountMax}
              step="0.5"
              value={draft.assumptions.discount_rate * 100}
              oninput={(e) => store.setDiscountRate(Number((e.currentTarget as HTMLInputElement).value))}
            />
            <div class="hint">
              Default 10.0% &middot; Implied IRR at current price: {formatPct(valuation.implied_irr)}
            </div>
          </div>
        </div>

        <div class="right-stack">
          <ProjectionChart {cadence} snapshot={snap} {valuation} />
          <CapitalStructureCard snapshot={snap} {valuation} />
        </div>
      </section>

      <section class="two-col">
        <SensitivityTable
          grid={sensitivity}
          currentPrice={snap.current_price}
          currency={cur}
          activeRowValue={valAvgGrowth}
          activeColValue={valuation.exit_multiple}
          isUniformRow={growthIsUniform}
        />

        <div class="card">
          <div class="card-head">
            <div>
              <h3>{cadence === 'quarterly' ? 'Quarterly' : 'Annual'} Projections ({sym}M)</h3>
              <span class="sub">
                {#if cadence === 'annual'}
                  SBC-adjusted cash flows &middot; edit percentages directly here or in By Year mode
                {:else}
                  Smooth intra-year breakdown summing identically to annual projections
                {/if}
              </span>
            </div>
          </div>

          <div class="table-wrap">
            {#if cadence === 'annual'}
              <table class="num-table">
                <thead>
                  <tr>
                    <th>Year</th>
                    <th>Sales</th>
                    <th>Growth %</th>
                    <th>NPM %</th>
                    <th>Adj. FCF %</th>
                    <th>Net Inc</th>
                    <th>Adj. FCF</th>
                    <th>PV(FCF)</th>
                  </tr>
                </thead>
                <tbody>
                  {#each draft.assumptions.years as yr, i (`${snap.ticker}-y-${i}`)}
                    {@const p = valuation.projections[i]}
                    {@const calYear = snap.base_year + i + 1}
                    <tr>
                      <td>{calYear}</td>
                      <td>{p ? formatTableNum(p.sales) : '...'}</td>
                      <td>
                        <input
                          class="cell-input"
                          type="number"
                          step="0.5"
                          aria-label={`${calYear} sales growth percent`}
                          value={Number((yr.sales_growth * 100).toFixed(1))}
                          onchange={(e) =>
                            handleYearCell(e.currentTarget as HTMLInputElement, i, 'sales_growth', yr.sales_growth * 100)}
                        />
                      </td>
                      <td>
                        <input
                          class="cell-input"
                          type="number"
                          step="0.5"
                          aria-label={`${calYear} net profit margin percent`}
                          value={Number((yr.net_profit_margin * 100).toFixed(1))}
                          onchange={(e) =>
                            handleYearCell(
                              e.currentTarget as HTMLInputElement,
                              i,
                              'net_profit_margin',
                              yr.net_profit_margin * 100
                            )}
                        />
                      </td>
                      <td>
                        <input
                          class="cell-input"
                          type="number"
                          step="0.5"
                          aria-label={`${calYear} SBC-adjusted FCF margin percent`}
                          value={Number((yr.fcf_margin * 100).toFixed(1))}
                          onchange={(e) =>
                            handleYearCell(e.currentTarget as HTMLInputElement, i, 'fcf_margin', yr.fcf_margin * 100)}
                        />
                      </td>
                      <td class={p && p.net_income < 0 ? 'neg-cell' : ''}>
                        {p ? formatTableNum(p.net_income) : '...'}
                      </td>
                      <td class={p && p.fcf < 0 ? 'neg-cell' : ''}>
                        {p ? formatTableNum(p.fcf) : '...'}
                      </td>
                      <td class={p && p.pv_fcf < 0 ? 'neg-cell' : ''}>
                        {p ? formatTableNum(p.pv_fcf) : '...'}
                      </td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            {:else}
              <table class="num-table">
                <thead>
                  <tr>
                    <th>Quarter</th>
                    <th>Sales</th>
                    <th>Net Inc</th>
                    <th>Adj. FCF</th>
                    <th>PV(FCF)</th>
                  </tr>
                </thead>
                <tbody>
                  {#each valuation.quarterly_projections as q (`${snap.ticker}-q-${q.index}`)}
                    <tr>
                      <td>{snap.base_year + q.year} Q{q.quarter}</td>
                      <td>{formatTableNum(q.sales)}</td>
                      <td class={q.net_income < 0 ? 'neg-cell' : ''}>{formatTableNum(q.net_income)}</td>
                      <td class={q.fcf < 0 ? 'neg-cell' : ''}>{formatTableNum(q.fcf)}</td>
                      <td class={q.pv_fcf < 0 ? 'neg-cell' : ''}>{formatTableNum(q.pv_fcf)}</td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            {/if}
          </div>
        </div>
      </section>

      <section class="drivers-section">
        {#if !store.showDrivers}
          <button class="drivers-toggle" onclick={() => (store.showDrivers = true)}>
            + Qualitative Tailwinds &amp; Headwinds (Sales, NPM, Exit Multiple)
          </button>
        {:else}
          <div class="section-bar">
            <h3>Qualitative Drivers (Tailwinds &amp; Headwinds)</h3>
            <button class="btn-sm" onclick={() => (store.showDrivers = false)}>Collapse</button>
          </div>
          {#key `${snap.ticker}:${store.workspace.analysis.updated_at}`}
            <div class="drivers-grid">
              <DriverCard
                title="Sales Growth"
                metric={`Avg ${growthPct.toFixed(1)}%/yr`}
                notes={draft.sales_growth_notes}
                onchange={(n) => store.setDriverNotes('sales_growth_notes', n)}
              />
              <DriverCard
                title="Net Profit Margin"
                metric={`Avg ${npmPct.toFixed(1)}%`}
                notes={draft.npm_notes}
                onchange={(n) => store.setDriverNotes('npm_notes', n)}
              />
              <DriverCard
                title="Exit Multiple"
                metric={`${exitYear} ${formatMultiple(draft.assumptions.exit_multiple)}`}
                notes={draft.exit_multiple_notes}
                onchange={(n) => store.setDriverNotes('exit_multiple_notes', n)}
              />
            </div>
          {/key}
        {/if}
      </section>

      <section class="card">
        <div class="card-head">
          <div>
            <h3>
              Historical SEC {histCadence === 'quarterly' ? 'Quarterly (10-Q / 10-K)' : 'Annual (10-K)'} Financials ({sym}M)
            </h3>
            {#if cadence === 'quarterly' && histCadence === 'annual'}
              <span class="sub">Quarterly 10-Q history unavailable; showing annual 10-K</span>
            {:else}
              <span class="sub">Adj. FCF = Operating CF &minus; CapEx &minus; SBC</span>
            {/if}
          </div>
          <span class="sub">CIK {snap.cik}</span>
        </div>
        <div class="table-wrap">
          {#if histCadence === 'quarterly'}
            <table class="num-table">
              <thead>
                <tr>
                  <th>Quarter</th>
                  <th>Period End</th>
                  <th>Sales</th>
                  <th>Net Inc</th>
                  <th>NPM</th>
                  <th>OCF</th>
                  <th>CapEx</th>
                  <th>SBC</th>
                  <th>FCF</th>
                  <th>Adj. FCF</th>
                  <th>Adj. FCF %</th>
                </tr>
              </thead>
              <tbody>
                {#each snap.quarterly_history as q (q.period_end)}
                  <tr>
                    <td>{q.label}</td>
                    <td>{q.period_end}</td>
                    <td>{formatTableNum(q.sales_m)}</td>
                    <td class={q.net_income_m < 0 ? 'neg-cell' : ''}>{formatTableNum(q.net_income_m)}</td>
                    <td class={q.net_profit_margin < 0 ? 'neg-cell' : ''}>{formatPct(q.net_profit_margin)}</td>
                    <td>{formatTableNum(q.operating_cash_flow_m)}</td>
                    <td>{formatTableNum(q.capex_m)}</td>
                    <td>{formatTableNum(q.sbc_m)}</td>
                    <td class={(q.fcf_m ?? 0) < 0 ? 'neg-cell' : ''}>{formatTableNum(q.fcf_m)}</td>
                    <td class={(q.adj_fcf_m ?? 0) < 0 ? 'neg-cell' : ''}>{formatTableNum(q.adj_fcf_m)}</td>
                    <td class={(q.adj_fcf_margin ?? 0) < 0 ? 'neg-cell' : ''}>{formatPct(q.adj_fcf_margin)}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          {:else}
            <table class="num-table">
              <thead>
                <tr>
                  <th>FY</th>
                  <th>Period End</th>
                  <th>Sales</th>
                  <th>Net Inc</th>
                  <th>NPM</th>
                  <th>OCF</th>
                  <th>CapEx</th>
                  <th>SBC</th>
                  <th>FCF</th>
                  <th>Adj. FCF</th>
                  <th>Adj. FCF %</th>
                </tr>
              </thead>
              <tbody>
                {#each snap.annual_history as yr (yr.period_end)}
                  <tr>
                    <td>{yr.fiscal_year}</td>
                    <td>{yr.period_end}</td>
                    <td>{formatTableNum(yr.sales_m)}</td>
                    <td class={yr.net_income_m < 0 ? 'neg-cell' : ''}>{formatTableNum(yr.net_income_m)}</td>
                    <td class={yr.net_profit_margin < 0 ? 'neg-cell' : ''}>{formatPct(yr.net_profit_margin)}</td>
                    <td>{formatTableNum(yr.operating_cash_flow_m)}</td>
                    <td>{formatTableNum(yr.capex_m)}</td>
                    <td>{formatTableNum(yr.sbc_m)}</td>
                    <td class={(yr.fcf_m ?? 0) < 0 ? 'neg-cell' : ''}>{formatTableNum(yr.fcf_m)}</td>
                    <td class={(yr.adj_fcf_m ?? 0) < 0 ? 'neg-cell' : ''}>{formatTableNum(yr.adj_fcf_m)}</td>
                    <td class={(yr.adj_fcf_margin ?? 0) < 0 ? 'neg-cell' : ''}>{formatPct(yr.adj_fcf_margin)}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          {/if}
        </div>
      </section>
    </main>
  {:else}
    <main class="empty-state">
      <h2>Fetch a US Stock to Start</h2>
      <p>
        Enter a ticker above (such as <code>INTC</code>, <code>AAPL</code>, or <code>MSFT</code>) to pull quarterly
        SEC EDGAR filings, SBC-adjusted FCF, live pricing, debt, and Enterprise Value. Every adjustment auto-saves.
      </p>
    </main>
  {/if}
</div>
