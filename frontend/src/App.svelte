<script lang="ts">
  import { onMount } from "svelte";
  import { isStaticMode } from "./lib/api";
  import CapitalStructureCard from "./lib/components/CapitalStructureCard.svelte";
  import DriverCard from "./lib/components/DriverCard.svelte";
  import FinancialModel from "./lib/components/FinancialModel.svelte";
  import PortfolioPage from "./lib/components/PortfolioPage.svelte";
  import ProjectionChart from "./lib/components/ProjectionChart.svelte";
  import SensitivityTable from "./lib/components/SensitivityTable.svelte";
  import {
    currencySymbol,
    formatMoneyM,
    formatMultiple,
    formatPct,
    formatTableNum,
  } from "./lib/format";
  import {
    avgOf,
    createWorkspaceStore,
    isUniformField,
  } from "./lib/workspace.svelte";

  const store = createWorkspaceStore();

  let activePage = $state<"valuation" | "portfolio">("valuation");
  let tickerInput = $state("");
  let histView = $state<"quarterly" | "annual">("quarterly");
  let heroEl = $state<HTMLElement | null>(null);
  let importInputEl = $state<HTMLInputElement | null>(null);
  let showStickyPv = $state(false);

  onMount(() => {
    store.refreshList(true);
    return () => store.destroy();
  });

  // Show slim sticky Present Value bar once scrolled past the Hero band.
  $effect(() => {
    const el = heroEl;
    if (!el || typeof IntersectionObserver === "undefined") {
      showStickyPv = false;
      return;
    }
    const obs = new IntersectionObserver(
      ([entry]) => {
        showStickyPv = !entry.isIntersecting;
      },
      { threshold: 0.05 },
    );
    obs.observe(el);
    return () => obs.disconnect();
  });

  function isSafeHttpUrl(url: string): boolean {
    return /^https?:\/\//i.test(url);
  }

  async function handleFetch(e: SubmitEvent) {
    e.preventDefault();
    if (await store.fetchTicker(tickerInput)) {
      tickerInput = "";
    }
  }

  async function handleImportFile(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (file) await store.importBackup(file);
    input.value = "";
  }
</script>

{#if activePage === "valuation" && showStickyPv && store.workspace && store.valuation}
  {@const snap = store.workspace.snapshot}
  {@const val = store.valuation}
  {@const cur = snap.currency}
  <div class="sticky-pv" role="region" aria-label="Present value summary">
    <div class="sticky-pv-inner">
      <div class="sticky-id">
        <strong>{snap.ticker}</strong>
        <span class="sticky-name">{snap.company_name}</span>
      </div>
      <div class="sticky-nums">
        <span class="sticky-label">Present Equity Value</span>
        <strong class="sticky-val">{formatMoneyM(val.fair_equity_value, cur)}</strong>
        <span class={val.upside_pct >= 0 ? "pos" : "neg"}>
          {formatPct(val.upside_pct, 1, true)} vs {formatMoneyM(snap.market_cap_m, cur)} mkt cap
        </span>
      </div>
    </div>
  </div>
{/if}

<div class="shell">
  <header class="appbar">
    <div class="brand">
      <h1>Fair Value</h1>
      <div class="segmented" role="tablist" aria-label="Workspace mode">
        <button
          role="tab"
          aria-selected={activePage === "valuation"}
          class={activePage === "valuation" ? "seg-active" : ""}
          onclick={() => (activePage = "valuation")}
        >
          Valuation
        </button>
        <button
          role="tab"
          aria-selected={activePage === "portfolio"}
          class={activePage === "portfolio" ? "seg-active" : ""}
          onclick={() => (activePage = "portfolio")}
        >
          Portfolio <span class="nav-wip">WIP</span>
        </button>
      </div>
    </div>

    {#if activePage === "valuation" && store.tickers.length > 0}
      <nav class="ticker-strip" aria-label="Saved tickers">
        {#each store.tickers as item (item.ticker)}
          <div
            class={`ticker-chip ${store.workspace?.snapshot.ticker === item.ticker ? "active" : ""}`}
          >
            <button
              class="chip-main"
              onclick={() => store.openTicker(item.ticker)}
            >
              <strong>{item.ticker}</strong>
              {#if item.upside_pct !== null}
                <span class={item.upside_pct >= 0 ? "pos" : "neg"}>
                  {formatPct(item.upside_pct, 0, true)}
                </span>
              {/if}
            </button>
            {#if !isStaticMode}
              <button
                class="chip-del"
                aria-label={`Remove ${item.ticker}`}
                title={`Remove ${item.ticker}`}
                onclick={() => store.deleteTicker(item.ticker)}
              >
                &times;
              </button>
            {/if}
          </div>
        {/each}
      </nav>
    {/if}

    <div class="appbar-right">
      {#if activePage === "valuation" && !isStaticMode}
        <form class="fetch-form" onsubmit={handleFetch}>
          <input
            type="text"
            bind:value={tickerInput}
            placeholder="Ticker (AAPL, INTC...)"
            maxlength="10"
            disabled={store.fetching}
            aria-label="Stock ticker to fetch"
          />
          <button
            type="submit"
            class="primary"
            disabled={store.fetching || !tickerInput.trim()}
          >
            {store.fetching ? "Fetching..." : "Fetch"}
          </button>
        </form>
      {/if}
      <div class="backup-btns">
        <button class="btn-sm" onclick={store.exportBackup} title="Export saved valuations as JSON">
          Export
        </button>
        <button class="btn-sm" onclick={() => importInputEl?.click()} title="Import valuations JSON">
          Import
        </button>
        <input
          bind:this={importInputEl}
          type="file"
          accept="application/json"
          class="sr-only"
          onchange={handleImportFile}
        />
      </div>
    </div>
  </header>

  {#if store.errorMsg}
    <div class="banner error">
      <span>{store.errorMsg}</span>
    </div>
  {/if}

  {#if activePage === "portfolio"}
    <PortfolioPage
      tickers={store.tickers}
      onOpenTicker={(ticker) => {
        activePage = "valuation";
        store.openTicker(ticker);
      }}
    />
  {:else if store.workspace && store.draft && store.valuation && store.sensitivity}
    {@const snap = store.workspace.snapshot}
    {@const draft = store.draft}
    {@const valuation = store.valuation}
    {@const sensitivity = store.sensitivity}
    {@const cur = snap.currency}
    {@const sym = currencySymbol(cur)}
    {@const growthAvg = avgOf(draft.assumptions, (y) => y.sales_growth)}
    {@const npmAvg = avgOf(draft.assumptions, (y) => y.net_profit_margin)}
    {@const growthIsUniform = isUniformField(draft.assumptions, (y) => y.sales_growth)}
    {@const exitYear = snap.base_year + draft.assumptions.years.length}
    {@const histCadence =
      histView === "quarterly" && snap.quarterly_history.length > 0
        ? "quarterly"
        : snap.annual_history.length > 0
          ? "annual"
          : "quarterly"}
    {@const histRows =
      histCadence === "quarterly"
        ? [...snap.quarterly_history].slice(-20).reverse().map((q) => ({ ...q, periodLabel: q.label }))
        : [...snap.annual_history].slice(-5).reverse().map((y) => ({ ...y, periodLabel: String(y.fiscal_year) }))}

    <main
      class={`content ${store.loadingTicker ? "is-loading" : ""}`}
      aria-busy={store.loadingTicker !== null}
    >
      <section class="card hero-band" bind:this={heroEl}>
        <div class="hero-id">
          <div class="title-line">
            <h2>{snap.ticker}</h2>
            <span class="co-name">{snap.company_name}</span>
            <span class="baseline-meta">&middot; {snap.baseline_period} {snap.base_year}</span>
          </div>
          <div class="meta-row">
            <span>Market Cap <strong>{formatMoneyM(snap.market_cap_m, cur)}</strong></span>
            <span>Sales ({snap.baseline_period}) <strong>{formatMoneyM(snap.current_sales_m, cur)}</strong></span>
            <span>P/E <strong>{formatMultiple(snap.current_pe)}</strong></span>
            <span>EV <strong>{formatMoneyM(snap.enterprise_value_m, cur)}</strong></span>
          </div>
          {#if snap.latest_filing || snap.latest_10k}
            <div class="filings-row">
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
          {/if}
        </div>

        <div class="hero-pv">
          <span class="kpi-label">Present Equity Value</span>
          <div class="hero-nums">
            <span class="hero-fv">{formatMoneyM(valuation.fair_equity_value, cur)}</span>
            <span class={valuation.upside_pct >= 0 ? "pos hero-diff" : "neg hero-diff"}>
              {formatPct(valuation.upside_pct, 1, true)} vs {formatMoneyM(snap.market_cap_m, cur)} market cap
            </span>
          </div>
          <div class="hero-breakdown">
            PV(FCF) <strong>{formatMoneyM(valuation.pv_fcf_total, cur)}</strong>
            + PV(Terminal) <strong>{formatMoneyM(valuation.pv_terminal_value, cur)}</strong>
          </div>
        </div>
      </section>

      <FinancialModel snapshot={snap} {draft} {valuation} {store} />

      <section class="drivers-section">
        {#if !store.showDrivers}
          <button class="drivers-toggle" onclick={() => (store.showDrivers = true)}>
            + Qualitative Notes (Tailwinds &amp; Headwinds for Sales, Margin &amp; Exit Multiple)
          </button>
        {:else}
          <div class="section-bar">
            <h3>Qualitative Notes (Tailwinds &amp; Headwinds)</h3>
            <button class="btn-sm" onclick={() => (store.showDrivers = false)}>Collapse</button>
          </div>
          {#key `${snap.ticker}:${store.hydrationSeq}`}
            <div class="drivers-grid">
              <DriverCard
                title="Sales Growth"
                metric={`Avg ${formatPct(growthAvg)}/yr`}
                notes={draft.sales_growth_notes}
                onchange={(n) => store.setDriverNotes("sales_growth_notes", n)}
              />
              <DriverCard
                title="Net Profit Margin"
                metric={`Avg ${formatPct(npmAvg)}`}
                notes={draft.npm_notes}
                onchange={(n) => store.setDriverNotes("npm_notes", n)}
              />
              <DriverCard
                title="Exit Multiple"
                metric={`${exitYear} ${formatMultiple(draft.assumptions.exit_multiple)}`}
                notes={draft.exit_multiple_notes}
                onchange={(n) => store.setDriverNotes("exit_multiple_notes", n)}
              />
            </div>
          {/key}
        {/if}
      </section>

      <section class="two-col">
        <ProjectionChart snapshot={snap} {valuation} />
        <SensitivityTable
          grid={sensitivity}
          marketCapM={snap.market_cap_m}
          currency={cur}
          activeGrowth={growthAvg}
          activeMultiple={valuation.exit_multiple}
          isUniformGrowth={growthIsUniform}
        />
      </section>

      <CapitalStructureCard snapshot={snap} {valuation} />

      <section class="card">
        <div class="card-head">
          <div>
            <h3>
              Historical SEC {histCadence === "quarterly"
                ? "Quarterly (10-Q / 10-K)"
                : "Annual (10-K)"} Financials ({sym}M)
            </h3>
            <span class="sub">Most recent first &middot; up to 5 years &middot; CIK {snap.cik}</span>
          </div>
          {#if snap.quarterly_history.length > 0 && snap.annual_history.length > 0}
            <div class="segmented" role="group" aria-label="Historical cadence">
              <button
                class={histCadence === "quarterly" ? "seg-active" : ""}
                onclick={() => (histView = "quarterly")}
              >
                Quarterly
              </button>
              <button
                class={histCadence === "annual" ? "seg-active" : ""}
                onclick={() => (histView = "annual")}
              >
                Annual
              </button>
            </div>
          {/if}
        </div>

        <div class="table-wrap-full">
          <table class="num-table">
            <thead>
              <tr>
                <th>{histCadence === "quarterly" ? "Quarter" : "FY"}</th>
                <th>Period End</th>
                <th>Sales</th>
                <th>Net Inc</th>
                <th>NPM</th>
                <th>OCF</th>
                <th>CapEx</th>
                <th>FCF</th>
                <th>FCF %</th>
              </tr>
            </thead>
            <tbody>
              {#each histRows as row (row.period_end)}
                <tr>
                  <td class="yr-label">{row.periodLabel}</td>
                  <td>{row.period_end}</td>
                  <td>{formatTableNum(row.sales_m)}</td>
                  <td class={row.net_income_m < 0 ? "neg-cell" : ""}>{formatTableNum(row.net_income_m)}</td>
                  <td class={row.net_profit_margin < 0 ? "neg-cell" : ""}>{formatPct(row.net_profit_margin)}</td>
                  <td>{formatTableNum(row.operating_cash_flow_m)}</td>
                  <td>{formatTableNum(row.capex_m)}</td>
                  <td class={(row.fcf_m ?? 0) < 0 ? "neg-cell" : ""}>{formatTableNum(row.fcf_m)}</td>
                  <td class={(row.fcf_margin ?? 0) < 0 ? "neg-cell" : ""}>{formatPct(row.fcf_margin)}</td>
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
        Enter a ticker above (such as <code>INTC</code>, <code>AAPL</code>, or
        <code>RDDT</code>) to pull SEC EDGAR filings and live pricing, then
        estimate Present Equity Value on your own assumptions.
      </p>
    </main>
  {/if}
</div>
