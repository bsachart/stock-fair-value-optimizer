<script lang="ts">
  import { onMount } from "svelte";
  import CapitalStructureCard from "./lib/components/CapitalStructureCard.svelte";
  import DriverCard from "./lib/components/DriverCard.svelte";
  import ProjectionChart from "./lib/components/ProjectionChart.svelte";
  import SensitivityTable from "./lib/components/SensitivityTable.svelte";
  import {
    currencySymbol,
    formatMoneyM,
    formatMultiple,
    formatPct,
    formatPrice,
    formatTableNum,
  } from "./lib/format";
  import {
    avgOf,
    createWorkspaceStore,
    hasAnyDriverNotes,
    isUniformField,
  } from "./lib/workspace.svelte";

  type DetailTab = "projections" | "history" | "sensitivity" | "balance" | "notes";

  const store = createWorkspaceStore();
  const HORIZON_PRESETS = [3, 5, 7, 10] as const;

  let tickerInput = $state("");
  let activeTab = $state<DetailTab>("projections");
  let histView = $state<"quarterly" | "annual">("quarterly");
  let heroEl = $state<HTMLElement | null>(null);
  let detailEl = $state<HTMLElement | null>(null);
  let showStickyPv = $state(false);

  onMount(() => {
    store.refreshList(true);
    return () => store.destroy();
  });

  // Show slim sticky Present Value bar once the user scrolls past the Hero band.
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

  function parseFinite(raw: string): number | null {
    if (raw.trim() === "") return null;
    const n = Number(raw);
    return Number.isFinite(n) ? n : null;
  }

  function isSafeHttpUrl(url: string): boolean {
    return /^https?:\/\//i.test(url);
  }

  async function handleFetch(e: SubmitEvent) {
    e.preventDefault();
    if (await store.fetchTicker(tickerInput)) {
      tickerInput = "";
    }
  }

  function verdictLabel(upside: number): { text: string; cls: string } {
    if (upside >= 0.15) return { text: "Undervalued", cls: "badge-up" };
    if (upside <= -0.15) return { text: "Overvalued", cls: "badge-down" };
    return { text: "Near Fair Value", cls: "badge-flat" };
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

  function handleUniformInput(
    el: HTMLInputElement,
    field: "sales_growth" | "net_profit_margin" | "fcf_margin",
    currentPct: number,
  ) {
    const parsed = parseFinite(el.value);
    if (parsed === null || (field === "sales_growth" && parsed <= -100)) {
      el.value = Number(currentPct.toFixed(1)).toString();
      return;
    }
    store.setAllYears(field, parsed);
  }

  function handleExitPeInput(el: HTMLInputElement, current: number) {
    const parsed = parseFinite(el.value);
    if (parsed === null || parsed < 0) {
      el.value = Number(current.toFixed(1)).toString();
      return;
    }
    store.setExitMultiple(parsed);
  }

  function handleDiscountInput(el: HTMLInputElement, currentPct: number) {
    const parsed = parseFinite(el.value);
    if (parsed === null || parsed <= -100) {
      el.value = Number(currentPct.toFixed(1)).toString();
      return;
    }
    store.setDiscountRate(parsed);
  }

  function handleYearCell(
    el: HTMLInputElement,
    index: number,
    field: "sales_growth" | "net_profit_margin" | "fcf_margin",
    currentPct: number,
  ) {
    const parsed = parseFinite(el.value);
    if (parsed === null || (field === "sales_growth" && parsed <= -100)) {
      el.value = String(Number(currentPct.toFixed(1)));
      return;
    }
    store.setSingleYear(index, field, parsed);
  }

  function jumpToProjections() {
    activeTab = "projections";
    detailEl?.scrollIntoView({ behavior: "smooth", block: "start" });
  }

  function flattenAllYears(growthPct: number, npmPct: number, fcfPct: number) {
    store.setAllYears("sales_growth", Number(growthPct.toFixed(2)));
    store.setAllYears("net_profit_margin", Number(npmPct.toFixed(2)));
    store.setAllYears("fcf_margin", Number(fcfPct.toFixed(2)));
  }
</script>

{#if showStickyPv && store.workspace && store.valuation}
  {@const snap = store.workspace.snapshot}
  {@const val = store.valuation}
  {@const cur = snap.currency}
  {@const verdict = verdictLabel(val.upside_pct)}
  <div class="sticky-pv" role="region" aria-label="Present value summary">
    <div class="sticky-pv-inner">
      <div class="sticky-id">
        <strong>{snap.ticker}</strong>
        <span class="sticky-name">{snap.company_name}</span>
      </div>
      <div class="sticky-nums">
        <span class="sticky-label">Present Value</span>
        <strong class="sticky-val">{formatPrice(val.fair_value_per_share, cur)}</strong>
        <span class={val.upside_pct >= 0 ? "pos" : "neg"}>
          {formatPct(val.upside_pct, 1, true)} vs {formatPrice(snap.current_price, cur)}
        </span>
        <span class="sticky-mos">MoS {formatPct(val.margin_of_safety_pct)}</span>
        <span class={`verdict-badge ${verdict.cls}`}>{verdict.text}</span>
      </div>
    </div>
  </div>
{/if}

<div class="shell">
  <header class="appbar">
    <div class="brand">
      <h1>Fair Value</h1>
    </div>

    {#if store.tickers.length > 0}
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
  </header>

  {#if store.errorMsg}
    <div class="banner error">
      <span>{store.errorMsg}</span>
      {#if store.saveState === "error"}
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
    {@const discountPct = draft.assumptions.discount_rate * 100}
    {@const valAvgGrowth =
      valuation.projections.length > 0
        ? valuation.projections.reduce((s, p) => s + p.sales_growth, 0) /
          valuation.projections.length
        : 0}
    {@const growthIsUniform = isUniformField(
      draft.assumptions,
      (y) => y.sales_growth,
    )}
    {@const npmIsUniform = isUniformField(
      draft.assumptions,
      (y) => y.net_profit_margin,
    )}
    {@const fcfIsUniform = isUniformField(
      draft.assumptions,
      (y) => y.fcf_margin,
    )}
    {@const anyCustomYear = !growthIsUniform || !npmIsUniform || !fcfIsUniform}
    {@const verdict = verdictLabel(valuation.upside_pct)}
    {@const gaugeMax =
      Math.max(
        snap.current_price,
        Math.max(0, valuation.fair_value_per_share),
        1,
      ) * 1.15}
    {@const baseYear =
      typeof snap.base_year === "number" &&
      Number.isFinite(snap.base_year) &&
      snap.base_year > 1900
        ? snap.base_year
        : (snap.quarterly_history.at(-1)?.fiscal_year ??
          snap.annual_history.at(-1)?.fiscal_year ??
          new Date().getFullYear())}
    {@const histCadence =
      histView === "quarterly" && snap.quarterly_history.length > 0
        ? "quarterly"
        : snap.annual_history.length > 0
          ? "annual"
          : "quarterly"}
    {@const exitYear = baseYear + draft.assumptions.years.length}
    {@const hasNotes = hasAnyDriverNotes(draft)}

    <main
      class={`content ${store.loadingTicker ? "is-loading" : ""}`}
      aria-busy={store.loadingTicker !== null}
    >
      <section class="card hero-band" bind:this={heroEl}>
        <div class="hero-id">
          <div class="title-line">
            <h2>{snap.ticker}</h2>
            <span class="co-name">{snap.company_name}</span>
            <span class="baseline-meta">
              &middot; {snap.baseline_period} {baseYear}
            </span>
          </div>
          <div class="meta-row">
            <span>
              Price <strong>{formatPrice(snap.current_price, cur)}</strong>
            </span>
            <span>
              Sales ({snap.baseline_period})
              <strong>{formatMoneyM(snap.current_sales_m, cur)}</strong>
            </span>
            <span>P/E <strong>{formatMultiple(snap.current_pe)}</strong></span>
          </div>
          {#if snap.latest_filing || snap.latest_10k}
            <div class="filings-row">
              {#if snap.latest_filing && isSafeHttpUrl(snap.latest_filing.url)}
                <a
                  href={snap.latest_filing.url}
                  target="_blank"
                  rel="noopener noreferrer"
                >
                  {snap.latest_filing.form} ({snap.latest_filing.filing_date}) &nearr;
                </a>
              {/if}
              {#if snap.latest_10k && snap.latest_10k.url !== snap.latest_filing?.url && isSafeHttpUrl(snap.latest_10k.url)}
                <a
                  href={snap.latest_10k.url}
                  target="_blank"
                  rel="noopener noreferrer"
                >
                  10-K ({snap.latest_10k.filing_date}) &nearr;
                </a>
              {/if}
            </div>
          {/if}
        </div>

        <div class="hero-pv">
          <div class="verdict-top">
            <span class="kpi-label">Present Value / Share</span>
            <span class={`verdict-badge ${verdict.cls}`}>{verdict.text}</span>
          </div>
          <div class="hero-nums">
            <span class="hero-fv">
              {formatPrice(valuation.fair_value_per_share, cur)}
            </span>
            <span
              class={valuation.upside_pct >= 0
                ? "pos hero-diff"
                : "neg hero-diff"}
            >
              {formatPct(valuation.upside_pct, 1, true)} vs {formatPrice(
                snap.current_price,
                cur,
              )}
            </span>
            <span class="hero-mos">
              MoS <strong>{formatPct(valuation.margin_of_safety_pct)}</strong>
            </span>
          </div>
          <div class="gauge">
            <div
              class="gauge-fill"
              style="width: {Math.max(
                0,
                Math.min(
                  100,
                  (Math.max(0, valuation.fair_value_per_share) / gaugeMax) *
                    100,
                ),
              )}%"
            ></div>
            <div
              class="gauge-marker"
              style="left: {Math.max(
                0,
                Math.min(100, (snap.current_price / gaugeMax) * 100),
              )}%"
              title={`Market Price: ${formatPrice(snap.current_price, cur)}`}
            ></div>
          </div>
        </div>
      </section>

      <section class="workspace-grid">
        <div class="card estimates-card">
          <div class="card-head compact-head">
            <h3>Your Estimates</h3>
            <div class="est-actions">
              {#if draft.prefilled_assumptions}
                <button class="btn-link" onclick={store.resetToPrefill}>
                  Reset
                </button>
              {/if}
              {#if store.saveState === "error"}
                <button class="save-err" onclick={store.retrySave}>
                  Retry save
                </button>
              {:else}
                <span class={`save-text ${store.saveState}`}>
                  {store.saveState === "saving" ? "Saving..." : "Saved"}
                </span>
              {/if}
            </div>
          </div>

          <div class="group-bar">
            <span class="group-label">Operating Rates</span>
            <div class="group-actions">
              {#if anyCustomYear}
                <button
                  class="btn-link"
                  onclick={() => flattenAllYears(growthPct, npmPct, fcfPct)}
                >
                  Flatten
                </button>
              {/if}
              <button class="btn-link accent-link" onclick={jumpToProjections}>
                Edit by year &darr;
              </button>
            </div>
          </div>

          <div class="slider-group">
            <div class="slider-head">
              <span>
                Sales Growth
                {#if !growthIsUniform}
                  <em class="custom-tag" title="Custom per-year values">by year</em>
                {/if}
              </span>
              <label class="num-unit">
                <input
                  type="number"
                  class="inline-num"
                  step="0.5"
                  aria-label="Annual sales growth percentage"
                  value={Number(growthPct.toFixed(1))}
                  onchange={(e) =>
                    handleUniformInput(
                      e.currentTarget as HTMLInputElement,
                      "sales_growth",
                      growthPct,
                    )}
                />
                <span>%</span>
              </label>
            </div>
            <input
              type="range"
              aria-label="Annual sales growth slider"
              min={store.sliderBounds.growthMin}
              max={store.sliderBounds.growthMax}
              step="0.5"
              value={growthPct}
              oninput={(e) =>
                store.setAllYears(
                  "sales_growth",
                  Number((e.currentTarget as HTMLInputElement).value),
                )}
            />
            <div class="hint">
              Historical CAGR: {formatPct(snap.historical_sales_cagr)}
            </div>
          </div>

          <div class="slider-group">
            <div class="slider-head">
              <span>
                Net Profit Margin
                {#if !npmIsUniform}
                  <em class="custom-tag" title="Custom per-year values">by year</em>
                {/if}
              </span>
              <label class="num-unit">
                <input
                  type="number"
                  class="inline-num"
                  step="0.5"
                  aria-label="Net profit margin percentage"
                  value={Number(npmPct.toFixed(1))}
                  onchange={(e) =>
                    handleUniformInput(
                      e.currentTarget as HTMLInputElement,
                      "net_profit_margin",
                      npmPct,
                    )}
                />
                <span>%</span>
              </label>
            </div>
            <input
              type="range"
              aria-label="Net profit margin slider"
              min={store.sliderBounds.npmMin}
              max={store.sliderBounds.npmMax}
              step="0.5"
              value={npmPct}
              oninput={(e) =>
                store.setAllYears(
                  "net_profit_margin",
                  Number((e.currentTarget as HTMLInputElement).value),
                )}
            />
            <div class="hint">
              Latest {snap.baseline_period} NPM: {formatPct(snap.latest_npm)}
            </div>
          </div>

          <div class="slider-group">
            <div class="slider-head">
              <span>
                FCF Margin
                {#if !fcfIsUniform}
                  <em class="custom-tag" title="Custom per-year values">by year</em>
                {/if}
              </span>
              <label class="num-unit">
                <input
                  type="number"
                  class="inline-num"
                  step="0.5"
                  aria-label="Free cash flow margin percentage"
                  value={Number(fcfPct.toFixed(1))}
                  onchange={(e) =>
                    handleUniformInput(
                      e.currentTarget as HTMLInputElement,
                      "fcf_margin",
                      fcfPct,
                    )}
                />
                <span>%</span>
              </label>
            </div>
            <input
              type="range"
              aria-label="Free cash flow margin slider"
              min={store.sliderBounds.fcfMin}
              max={store.sliderBounds.fcfMax}
              step="0.5"
              value={fcfPct}
              oninput={(e) =>
                store.setAllYears(
                  "fcf_margin",
                  Number((e.currentTarget as HTMLInputElement).value),
                )}
            />
            <div class="hint">
              Latest {snap.baseline_period} FCF%: {formatPct(snap.latest_fcf_margin)}
            </div>
          </div>

          <hr class="hairline" />

          <div class="group-bar">
            <span class="group-label">Valuation Terms</span>
            <span class="sub">{baseYear + 1}&ndash;{exitYear}</span>
          </div>

          <div class="horizon-row">
            <span class="horizon-label">Horizon</span>
            <div class="horizon-controls">
              <div class="preset-row" role="group" aria-label="Horizon presets">
                {#each HORIZON_PRESETS as yr}
                  <button
                    class={`preset-btn ${draft.assumptions.years.length === yr ? "active" : ""}`}
                    onclick={() => store.setHorizon(yr)}
                  >
                    {yr}Y
                  </button>
                {/each}
              </div>
              <label class="num-unit compact-unit">
                <input
                  type="number"
                  class="inline-num horizon-num"
                  min="1"
                  max="15"
                  aria-label="Custom forecast horizon in years"
                  value={draft.assumptions.years.length}
                  onchange={(e) =>
                    handleHorizonInput(
                      e.currentTarget as HTMLInputElement,
                      draft.assumptions.years.length,
                    )}
                />
                <span>yr</span>
              </label>
            </div>
          </div>

          <div class="slider-group">
            <div class="slider-head">
              <span>{exitYear} Exit P/E</span>
              <label class="num-unit">
                <input
                  type="number"
                  class="inline-num"
                  step="0.5"
                  min="0"
                  aria-label="Exit P/E multiple"
                  value={Number(draft.assumptions.exit_multiple.toFixed(1))}
                  onchange={(e) =>
                    handleExitPeInput(
                      e.currentTarget as HTMLInputElement,
                      draft.assumptions.exit_multiple,
                    )}
                />
                <span>x</span>
              </label>
            </div>
            <input
              type="range"
              aria-label="Exit P/E multiple slider"
              min={store.sliderBounds.peMin}
              max={store.sliderBounds.peMax}
              step="0.5"
              value={draft.assumptions.exit_multiple}
              oninput={(e) =>
                store.setExitMultiple(
                  Number((e.currentTarget as HTMLInputElement).value),
                )}
            />
            <div class="hint">
              Trailing P/E: {formatMultiple(snap.current_pe)} &middot; TV:
              {formatMoneyM(valuation.terminal_value, cur)}
            </div>
          </div>

          <div class="slider-group">
            <div class="slider-head">
              <span>Discount Rate</span>
              <label class="num-unit">
                <input
                  type="number"
                  class="inline-num"
                  step="0.5"
                  aria-label="Annual discount rate percentage"
                  value={Number(discountPct.toFixed(1))}
                  onchange={(e) =>
                    handleDiscountInput(
                      e.currentTarget as HTMLInputElement,
                      discountPct,
                    )}
                />
                <span>%</span>
              </label>
            </div>
            <input
              type="range"
              aria-label="Discount rate slider"
              min={store.sliderBounds.discountMin}
              max={store.sliderBounds.discountMax}
              step="0.5"
              value={discountPct}
              oninput={(e) =>
                store.setDiscountRate(
                  Number((e.currentTarget as HTMLInputElement).value),
                )}
            />
            <div class="hint">Required annual return (default 10.0%)</div>
          </div>
        </div>

        <ProjectionChart snapshot={snap} {valuation} {baseYear} />
      </section>

      <section class="card detail-deck" bind:this={detailEl}>
        <div class="tab-bar" role="tablist" aria-label="Valuation details">
          <button
            role="tab"
            aria-selected={activeTab === "projections"}
            class={`tab-btn ${activeTab === "projections" ? "active" : ""}`}
            onclick={() => (activeTab = "projections")}
          >
            Projections
          </button>
          <button
            role="tab"
            aria-selected={activeTab === "history"}
            class={`tab-btn ${activeTab === "history" ? "active" : ""}`}
            onclick={() => (activeTab = "history")}
          >
            Historical SEC
          </button>
          <button
            role="tab"
            aria-selected={activeTab === "sensitivity"}
            class={`tab-btn ${activeTab === "sensitivity" ? "active" : ""}`}
            onclick={() => (activeTab = "sensitivity")}
          >
            Sensitivity
          </button>
          <button
            role="tab"
            aria-selected={activeTab === "balance"}
            class={`tab-btn ${activeTab === "balance" ? "active" : ""}`}
            onclick={() => (activeTab = "balance")}
          >
            Balance Sheet &amp; EV
          </button>
          <button
            role="tab"
            aria-selected={activeTab === "notes"}
            class={`tab-btn ${activeTab === "notes" ? "active" : ""}`}
            onclick={() => (activeTab = "notes")}
          >
            Notes{#if hasNotes}<span class="tab-dot" aria-label="Has notes"></span>{/if}
          </button>
        </div>

        <div class="tab-panel" role="tabpanel">
          {#if activeTab === "projections"}
            <div class="card-head">
              <div>
                <h3>Annual Projections ({sym}M)</h3>
                <span class="sub">
                  Edit any year's Growth %, NPM %, or FCF % directly below
                </span>
              </div>
              {#if anyCustomYear}
                <button
                  class="btn-sm"
                  onclick={() => flattenAllYears(growthPct, npmPct, fcfPct)}
                >
                  Make Uniform
                </button>
              {/if}
            </div>

            <div class="table-wrap-full">
              <table class="num-table">
                <thead>
                  <tr>
                    <th>Year</th>
                    <th>Sales</th>
                    <th>Growth %</th>
                    <th>NPM %</th>
                    <th>FCF %</th>
                    <th>Net Inc</th>
                    <th>FCF</th>
                    <th>PV(FCF)</th>
                  </tr>
                </thead>
                <tbody>
                  {#each draft.assumptions.years as yr, i (`${snap.ticker}-y-${i}`)}
                    {@const p = valuation.projections[i]}
                    {@const calYear = baseYear + i + 1}
                    <tr>
                      <td class="yr-label">{calYear}</td>
                      <td>{p ? formatTableNum(p.sales) : "..."}</td>
                      <td>
                        <input
                          class="cell-input"
                          type="number"
                          step="0.5"
                          aria-label={`${calYear} sales growth percent`}
                          value={Number((yr.sales_growth * 100).toFixed(1))}
                          onchange={(e) =>
                            handleYearCell(
                              e.currentTarget as HTMLInputElement,
                              i,
                              "sales_growth",
                              yr.sales_growth * 100,
                            )}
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
                              "net_profit_margin",
                              yr.net_profit_margin * 100,
                            )}
                        />
                      </td>
                      <td>
                        <input
                          class="cell-input"
                          type="number"
                          step="0.5"
                          aria-label={`${calYear} free cash flow margin percent`}
                          value={Number((yr.fcf_margin * 100).toFixed(1))}
                          onchange={(e) =>
                            handleYearCell(
                              e.currentTarget as HTMLInputElement,
                              i,
                              "fcf_margin",
                              yr.fcf_margin * 100,
                            )}
                        />
                      </td>
                      <td class={p && p.net_income < 0 ? "neg-cell" : ""}>
                        {p ? formatTableNum(p.net_income) : "..."}
                      </td>
                      <td class={p && p.fcf < 0 ? "neg-cell" : ""}>
                        {p ? formatTableNum(p.fcf) : "..."}
                      </td>
                      <td class={p && p.pv_fcf < 0 ? "neg-cell" : ""}>
                        {p ? formatTableNum(p.pv_fcf) : "..."}
                      </td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            </div>

            <div class="proj-summary">
              <div class="summary-item">
                <span>Total PV(FCF)</span>
                <strong>{formatMoneyM(valuation.pv_fcf_total, cur)}</strong>
              </div>
              <div class="summary-item">
                <span>{exitYear} Terminal Value ({formatMultiple(draft.assumptions.exit_multiple)})</span>
                <strong>{formatMoneyM(valuation.terminal_value, cur)}</strong>
              </div>
              <div class="summary-item">
                <span>PV(Terminal Value)</span>
                <strong>{formatMoneyM(valuation.pv_terminal_value, cur)}</strong>
              </div>
              <div class="summary-item summary-total">
                <span>Present Equity Value</span>
                <strong>{formatMoneyM(valuation.fair_equity_value, cur)}</strong>
              </div>
            </div>
          {:else if activeTab === "history"}
            <div class="card-head">
              <div>
                <h3>
                  Historical SEC {histCadence === "quarterly"
                    ? "Quarterly (10-Q / 10-K)"
                    : "Annual (10-K)"} Financials ({sym}M)
                </h3>
                <span class="sub">
                  Most recent first &middot; up to 5 years &middot; CIK {snap.cik}
                </span>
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
              {#if histCadence === "quarterly"}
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
                      <th>FCF</th>
                      <th>FCF %</th>
                    </tr>
                  </thead>
                  <tbody>
                    {#each [...snap.quarterly_history].slice(-20).reverse() as q (q.period_end)}
                      <tr>
                        <td class="yr-label">{q.label}</td>
                        <td>{q.period_end}</td>
                        <td>{formatTableNum(q.sales_m)}</td>
                        <td class={q.net_income_m < 0 ? "neg-cell" : ""}>
                          {formatTableNum(q.net_income_m)}
                        </td>
                        <td class={q.net_profit_margin < 0 ? "neg-cell" : ""}>
                          {formatPct(q.net_profit_margin)}
                        </td>
                        <td>{formatTableNum(q.operating_cash_flow_m)}</td>
                        <td>{formatTableNum(q.capex_m)}</td>
                        <td class={(q.fcf_m ?? 0) < 0 ? "neg-cell" : ""}>
                          {formatTableNum(q.fcf_m)}
                        </td>
                        <td class={(q.fcf_margin ?? 0) < 0 ? "neg-cell" : ""}>
                          {formatPct(q.fcf_margin)}
                        </td>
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
                      <th>FCF</th>
                      <th>FCF %</th>
                    </tr>
                  </thead>
                  <tbody>
                    {#each [...snap.annual_history].slice(-5).reverse() as yr (yr.period_end)}
                      <tr>
                        <td class="yr-label">{yr.fiscal_year}</td>
                        <td>{yr.period_end}</td>
                        <td>{formatTableNum(yr.sales_m)}</td>
                        <td class={yr.net_income_m < 0 ? "neg-cell" : ""}>
                          {formatTableNum(yr.net_income_m)}
                        </td>
                        <td class={yr.net_profit_margin < 0 ? "neg-cell" : ""}>
                          {formatPct(yr.net_profit_margin)}
                        </td>
                        <td>{formatTableNum(yr.operating_cash_flow_m)}</td>
                        <td>{formatTableNum(yr.capex_m)}</td>
                        <td class={(yr.fcf_m ?? 0) < 0 ? "neg-cell" : ""}>
                          {formatTableNum(yr.fcf_m)}
                        </td>
                        <td class={(yr.fcf_margin ?? 0) < 0 ? "neg-cell" : ""}>
                          {formatPct(yr.fcf_margin)}
                        </td>
                      </tr>
                    {/each}
                  </tbody>
                </table>
              {/if}
            </div>
          {:else if activeTab === "sensitivity"}
            <SensitivityTable
              grid={sensitivity}
              currentPrice={snap.current_price}
              currency={cur}
              activeRowValue={valAvgGrowth}
              activeColValue={valuation.exit_multiple}
              isUniformRow={growthIsUniform}
              embedded={true}
            />
          {:else if activeTab === "balance"}
            <CapitalStructureCard snapshot={snap} {valuation} embedded={true} />
          {:else}
            <div class="card-head">
              <div>
                <h3>Qualitative Drivers (Tailwinds &amp; Headwinds)</h3>
                <span class="sub">Notes auto-save with your valuation</span>
              </div>
            </div>
            {#key `${snap.ticker}:${store.workspace.analysis.updated_at}`}
              <div class="drivers-grid">
                <DriverCard
                  title="Sales Growth"
                  metric={`Avg ${growthPct.toFixed(1)}%/yr`}
                  notes={draft.sales_growth_notes}
                  onchange={(n) => store.setDriverNotes("sales_growth_notes", n)}
                />
                <DriverCard
                  title="Net Profit Margin"
                  metric={`Avg ${npmPct.toFixed(1)}%`}
                  notes={draft.npm_notes}
                  onchange={(n) => store.setDriverNotes("npm_notes", n)}
                />
                <DriverCard
                  title="Exit Multiple"
                  metric={`${exitYear} ${formatMultiple(draft.assumptions.exit_multiple)}`}
                  notes={draft.exit_multiple_notes}
                  onchange={(n) =>
                    store.setDriverNotes("exit_multiple_notes", n)}
                />
              </div>
            {/key}
          {/if}
        </div>
      </section>
    </main>
  {:else}
    <main class="empty-state">
      <h2>Fetch a US Stock to Start</h2>
      <p>
        Enter a ticker above (such as <code>INTC</code>, <code>AAPL</code>, or
        <code>RDDT</code>) to pull SEC EDGAR filings and live pricing, then
        estimate Present Value on your own assumptions.
      </p>
    </main>
  {/if}
</div>
