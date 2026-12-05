<script lang="ts">
  import { formatMoneyM, formatMultiple, formatPct } from '../format';
  import type { SensitivityAxis } from '../types/SensitivityAxis';
  import type { SensitivityGrid } from '../types/SensitivityGrid';

  interface Props {
    grid: SensitivityGrid;
    dilutedSharesM: number;
    marketCapM: number;
    currency?: string;
    activeRowValue?: number;
    activeColValue?: number;
    isUniformRow?: boolean;
    embedded?: boolean;
  }

  let {
    grid,
    dilutedSharesM,
    marketCapM,
    currency = 'USD',
    activeRowValue,
    activeColValue,
    isUniformRow = true,
    embedded = false,
  }: Props = $props();

  const AXIS_META: Record<SensitivityAxis, { label: string; short: string; fmt: (v: number) => string }> = {
    sales_growth: { label: 'Sales Growth', short: 'Growth', fmt: (v) => formatPct(v, 1) },
    net_profit_margin: { label: 'Net Profit Margin', short: 'NPM', fmt: (v) => formatPct(v, 1) },
    fcf_margin: { label: 'FCF Margin', short: 'FCF%', fmt: (v) => formatPct(v, 1) },
    exit_multiple: { label: 'Exit P/E', short: 'P/E', fmt: (v) => formatMultiple(v) },
    discount_rate: { label: 'Discount Rate', short: 'Rate', fmt: (v) => formatPct(v, 1) },
  };

  const rowMeta = $derived(AXIS_META[grid.row_axis]);
  const colMeta = $derived(AXIS_META[grid.col_axis]);

  function isMatch(val: number, active: number | undefined): boolean {
    return active !== undefined && Math.abs(val - active) <= 1e-4;
  }

  function cellTone(equityValueM: number): string {
    if (marketCapM <= 0 || !Number.isFinite(equityValueM)) return 'cell-flat';
    const diff = (equityValueM - marketCapM) / marketCapM;
    if (diff >= 0.2) return 'cell-strong-up';
    if (diff >= 0.05) return 'cell-up';
    if (diff <= -0.2) return 'cell-strong-down';
    if (diff <= -0.05) return 'cell-down';
    return 'cell-flat';
  }

  function upsideLabel(equityValueM: number): string {
    if (marketCapM <= 0 || !Number.isFinite(equityValueM)) return 'N/A';
    return formatPct((equityValueM - marketCapM) / marketCapM, 0, true);
  }
</script>

<div class={embedded ? '' : 'card'}>
  <div class="card-head">
    <div>
      <h3>Sensitivity: Present Equity Value</h3>
      <span class="sub">
        {rowMeta.label} (rows) vs. {colMeta.label} (columns){#if !isUniformRow} &middot; uniform growth override{/if}
      </span>
    </div>
  </div>
  <div class="table-wrap-full">
    <table class="num-table">
      <thead>
        <tr>
          <th>{rowMeta.short} \ {colMeta.short}</th>
          {#each grid.col_values as col}
            <th>{colMeta.fmt(col)}</th>
          {/each}
        </tr>
      </thead>
      <tbody>
        {#each grid.row_values as rowVal, r}
          <tr>
            <td class="row-label">{rowMeta.fmt(rowVal)}</td>
            {#each grid.fair_values[r] as val, c}
              {@const equityM = val * dilutedSharesM}
              {@const isActive =
                isUniformRow && isMatch(rowVal, activeRowValue) && isMatch(grid.col_values[c], activeColValue)}
              <td class={`cell ${cellTone(equityM)} ${isActive ? 'center' : ''}`}>
                <div class="fv">{formatMoneyM(equityM, currency)}</div>
                <div class="pct">{upsideLabel(equityM)}</div>
              </td>
            {/each}
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
</div>

<style>
  .sub { font-size: 0.78rem; color: var(--muted); }
  .row-label { font-weight: 600; color: var(--muted); }
  .cell { text-align: right; border-radius: 4px; padding: 0.45rem 0.55rem; }
  .cell.center { outline: 2px solid #e2e8f0; outline-offset: -2px; }
  .fv { font-weight: 600; font-size: 0.88rem; }
  .pct { font-size: 0.72rem; opacity: 0.85; }
  .cell-strong-up { background: rgba(16, 185, 129, 0.25); color: #6ee7b7; }
  .cell-up { background: rgba(16, 185, 129, 0.12); color: #a7f3d0; }
  .cell-flat { background: rgba(148, 163, 184, 0.1); color: var(--text); }
  .cell-down { background: rgba(244, 63, 94, 0.14); color: #fda4af; }
  .cell-strong-down { background: rgba(244, 63, 94, 0.28); color: #fecdd3; }
</style>
