<script lang="ts">
  import {
    currencySymbol,
    formatMoneyM,
    formatMultiple,
    formatPct,
    formatTableNum,
  } from '../format';
  import type { AnalysisInput } from '../types/AnalysisInput';
  import type { CompanySnapshot } from '../types/CompanySnapshot';
  import type { Valuation } from '../types/Valuation';
  import type { YearProjection } from '../types/YearProjection';
  import { avgOf, isUniformField, type RateField, type WorkspaceStore } from '../workspace.svelte';

  interface Props {
    snapshot: CompanySnapshot;
    draft: AnalysisInput;
    valuation: Valuation;
    store: WorkspaceStore;
  }

  let { snapshot, draft, valuation, store }: Props = $props();

  const HORIZON_PRESETS = [3, 5, 7, 10] as const;

  const cur = $derived(snapshot.currency);
  const sym = $derived(currencySymbol(cur));
  const baseYear = $derived(snapshot.base_year);
  const exitYear = $derived(baseYear + draft.assumptions.years.length);
  const discountPct = $derived(draft.assumptions.discount_rate * 100);

  const pvSum = $derived(valuation.pv_fcf_total + valuation.pv_terminal_value);
  const showPvShare = $derived(
    valuation.pv_fcf_total >= 0 && valuation.pv_terminal_value >= 0 && pvSum > 0
  );
  const pvFcfPct = $derived(showPvShare ? (valuation.pv_fcf_total / pvSum) * 100 : 0);
  const pvTvPct = $derived(100 - pvFcfPct);

  interface ModelRowSpec {
    field: RateField;
    outputLabel: string;
    rateLabel: string;
    ttmOutput: number | null;
    ttmRate: number | null;
    ttmRateTitle?: string;
    pickOutput: (p: YearProjection) => number;
    allowNegOutput: boolean;
  }

  const MODEL_ROWS = $derived<ModelRowSpec[]>([
    {
      field: 'sales_growth',
      outputLabel: 'Sales',
      rateLabel: 'Growth %',
      ttmOutput: snapshot.current_sales_m,
      ttmRate: snapshot.historical_sales_cagr,
      ttmRateTitle: 'Historical sales CAGR',
      pickOutput: (p) => p.sales,
      allowNegOutput: false,
    },
    {
      field: 'net_profit_margin',
      outputLabel: 'Net Income',
      rateLabel: 'Net Profit Margin %',
      ttmOutput: snapshot.latest_net_income_m,
      ttmRate: snapshot.latest_npm,
      pickOutput: (p) => p.net_income,
      allowNegOutput: true,
    },
    {
      field: 'fcf_margin',
      outputLabel: 'Free Cash Flow',
      rateLabel: 'FCF Margin %',
      ttmOutput: snapshot.latest_fcf_m,
      ttmRate: snapshot.latest_fcf_margin,
      pickOutput: (p) => p.fcf,
      allowNegOutput: true,
    },
  ]);

  const anyCustomYear = $derived(
    MODEL_ROWS.some((r) => !isUniformField(draft.assumptions, (y) => y[r.field]))
  );

  function commitInput(el: HTMLInputElement, fallback: number, apply: (val: number) => boolean) {
    const raw = el.value.trim();
    const parsed = raw === '' ? NaN : Number(raw);
    if (!Number.isFinite(parsed) || !apply(parsed)) {
      el.value = String(Number(fallback.toFixed(1)));
    }
  }
</script>

<section class="card model-card">
  <div class="model-top">
    <div class="model-title">
      <h3>Financial Model ({sym}M)</h3>
      <span class="sub">
        Set uniform rates in <strong>All Years</strong> or edit any year column directly
      </span>
    </div>
    <div class="est-actions">
      {#if anyCustomYear}
        <button class="btn-link" onclick={store.flattenAllYears}>Make Uniform</button>
      {/if}
      {#if draft.prefilled_assumptions}
        <button class="btn-link" onclick={store.resetToPrefill}>Reset</button>
      {/if}
      {#if store.saveState === 'error'}
        <button class="save-err" onclick={store.retrySave}>Retry save</button>
      {:else}
        <span class={`save-text ${store.saveState}`}>
          {store.saveState === 'saving' ? 'Saving...' : 'Saved'}
        </span>
      {/if}
    </div>
  </div>

  <div class="terms-bar">
    <div class="term-item">
      <div class="term-head">
        <span class="term-label">Horizon</span>
        <span class="sub">{baseYear + 1}&ndash;{exitYear}</span>
      </div>
      <div class="horizon-controls">
        <div class="preset-row" role="group" aria-label="Horizon presets">
          {#each HORIZON_PRESETS as yr}
            <button
              class={`preset-btn ${draft.assumptions.years.length === yr ? 'active' : ''}`}
              onclick={() => store.setHorizon(yr)}
            >
              {yr}Y
            </button>
          {/each}
        </div>
        <label class="num-unit">
          <input
            type="number"
            class="inline-num horizon-num"
            min="1"
            max="15"
            aria-label="Custom forecast horizon in years"
            value={draft.assumptions.years.length}
            onchange={(e) => {
              const el = e.currentTarget as HTMLInputElement;
              commitInput(el, draft.assumptions.years.length, (v) => {
                const ok = store.setHorizon(v);
                if (ok) el.value = String(draft.assumptions.years.length);
                return ok;
              });
            }}
          />
          <span>yr</span>
        </label>
      </div>
    </div>

    <div class="term-item">
      <div class="term-head">
        <span class="term-label">{exitYear} Exit P/E</span>
        <label class="num-unit">
          <input
            type="number"
            class="inline-num"
            step="0.5"
            min="0"
            aria-label="Exit P/E multiple"
            value={Number(draft.assumptions.exit_multiple.toFixed(1))}
            onchange={(e) =>
              commitInput(e.currentTarget as HTMLInputElement, draft.assumptions.exit_multiple, (v) =>
                store.setExitMultiple(v, true)
              )}
          />
          <span>x</span>
        </label>
      </div>
      <input
        type="range"
        aria-label="Exit P/E multiple slider"
        min={store.sliderBounds.exit_multiple[0]}
        max={store.sliderBounds.exit_multiple[1]}
        step="0.5"
        value={draft.assumptions.exit_multiple}
        oninput={(e) => store.setExitMultiple(Number((e.currentTarget as HTMLInputElement).value))}
      />
    </div>

    <div class="term-item">
      <div class="term-head">
        <span class="term-label">Discount Rate</span>
        <label class="num-unit">
          <input
            type="number"
            class="inline-num"
            step="0.5"
            aria-label="Annual discount rate percentage"
            value={Number(discountPct.toFixed(1))}
            onchange={(e) =>
              commitInput(e.currentTarget as HTMLInputElement, discountPct, (v) =>
                store.setDiscountRate(v, true)
              )}
          />
          <span>%</span>
        </label>
      </div>
      <input
        type="range"
        aria-label="Discount rate slider"
        min={store.sliderBounds.discount_rate[0]}
        max={store.sliderBounds.discount_rate[1]}
        step="0.5"
        value={discountPct}
        oninput={(e) => store.setDiscountRate(Number((e.currentTarget as HTMLInputElement).value))}
      />
    </div>
  </div>

  <div class="table-wrap-full">
    <table class="num-table model-table">
      <thead>
        <tr>
          <th class="col-metric">Line Item</th>
          <th class="col-all">All Years</th>
          <th class="col-ttm">{snapshot.baseline_period}</th>
          {#each draft.assumptions.years as _, i (`${snapshot.ticker}-hdr-${i}`)}
            <th class="col-yr">{baseYear + i + 1}</th>
          {/each}
        </tr>
      </thead>
      <tbody>
        {#each MODEL_ROWS as row (row.field)}
          {@const uniform = isUniformField(draft.assumptions, (y) => y[row.field])}
          {@const avgPct = avgOf(draft.assumptions, (y) => y[row.field]) * 100}
          {@const [minB, maxB] = store.sliderBounds[row.field]}
          <tr class="output-row">
            <td class="metric-main">{row.outputLabel}</td>
            <td class="all-cell muted-cell">&mdash;</td>
            <td class={`ttm-cell ${row.allowNegOutput && (row.ttmOutput ?? 0) < 0 ? 'neg-cell' : ''}`}>
              {formatTableNum(row.ttmOutput)}
            </td>
            {#each valuation.projections as p (`${snapshot.ticker}-${row.field}-out-${p.year}`)}
              {@const outVal = row.pickOutput(p)}
              <td class={row.allowNegOutput && outVal < 0 ? 'neg-cell' : ''}>
                {formatTableNum(outVal)}
              </td>
            {/each}
          </tr>
          <tr class="input-row">
            <td class="metric-sub">
              {row.rateLabel}
              {#if !uniform}
                <em class="custom-tag">custom</em>
              {/if}
            </td>
            <td class="all-cell">
              <div class="all-control">
                <label class="num-unit">
                  <input
                    type="number"
                    class="cell-input all-input"
                    step="0.5"
                    aria-label={`Uniform ${row.rateLabel}`}
                    value={Number(avgPct.toFixed(1))}
                    onchange={(e) =>
                      commitInput(e.currentTarget as HTMLInputElement, avgPct, (v) =>
                        store.setAllYears(row.field, v, true)
                      )}
                  />
                  <span>%</span>
                </label>
                <input
                  type="range"
                  class="mini-range"
                  aria-label={`Uniform ${row.rateLabel} slider`}
                  min={minB}
                  max={maxB}
                  step="0.5"
                  value={avgPct}
                  oninput={(e) =>
                    store.setAllYears(row.field, Number((e.currentTarget as HTMLInputElement).value))}
                />
              </div>
            </td>
            <td
              class={`ttm-cell muted-cell ${row.allowNegOutput && (row.ttmRate ?? 0) < 0 ? 'neg-cell' : ''}`}
              title={row.ttmRateTitle}
            >
              {formatPct(row.ttmRate)}
            </td>
            {#each draft.assumptions.years as yr, i (`${snapshot.ticker}-${row.field}-in-${i}`)}
              {@const calYear = baseYear + i + 1}
              {@const pctVal = yr[row.field] * 100}
              <td>
                <input
                  class="cell-input"
                  type="number"
                  step="0.5"
                  aria-label={`${calYear} ${row.rateLabel}`}
                  value={Number(pctVal.toFixed(1))}
                  onchange={(e) =>
                    commitInput(e.currentTarget as HTMLInputElement, pctVal, (v) =>
                      store.setSingleYear(i, row.field, v)
                    )}
                />
              </td>
            {/each}
          </tr>
        {/each}

        <tr class="pv-row">
          <td class="metric-main">Present Value of FCF</td>
          <td class="all-cell muted-cell">{formatMoneyM(valuation.pv_fcf_total, cur)}</td>
          <td class="ttm-cell muted-cell">&mdash;</td>
          {#each valuation.projections as p (`${snapshot.ticker}-pv-${p.year}`)}
            <td class={p.pv_fcf < 0 ? 'neg-cell' : ''}>{formatTableNum(p.pv_fcf)}</td>
          {/each}
        </tr>
      </tbody>
    </table>
  </div>

  <div class="proj-summary">
    <div class="summary-item">
      <span>Total PV of FCF{#if showPvShare} ({pvFcfPct.toFixed(0)}%){/if}</span>
      <strong>{formatMoneyM(valuation.pv_fcf_total, cur)}</strong>
    </div>
    <div class="summary-item">
      <span>{exitYear} Terminal Value ({formatMultiple(draft.assumptions.exit_multiple)})</span>
      <strong>{formatMoneyM(valuation.terminal_value, cur)}</strong>
    </div>
    <div class="summary-item">
      <span>PV of Terminal Value{#if showPvShare} ({pvTvPct.toFixed(0)}%){/if}</span>
      <strong>{formatMoneyM(valuation.pv_terminal_value, cur)}</strong>
    </div>
    <div class="summary-item summary-total">
      <span>Present Equity Value</span>
      <strong>{formatMoneyM(valuation.fair_equity_value, cur)}</strong>
    </div>
  </div>
</section>
