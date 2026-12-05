<script lang="ts">
  import { formatMoneyM, formatMultiple, formatPct } from '../format';
  import type { SensitivityGrid } from '../types/SensitivityGrid';

  interface Props {
    grid: SensitivityGrid;
    marketCapM: number;
    currency?: string;
    activeGrowth?: number;
    activeMultiple?: number;
    isUniformGrowth?: boolean;
  }

  let {
    grid,
    marketCapM,
    currency = 'USD',
    activeGrowth,
    activeMultiple,
    isUniformGrowth = true,
  }: Props = $props();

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

<div class="card">
  <div class="card-head">
    <div>
      <h3>Sensitivity: Present Equity Value</h3>
      <span class="sub">
        Sales Growth (rows) vs. Exit P/E (columns){#if !isUniformGrowth} &middot; uniform growth override{/if}
      </span>
    </div>
  </div>
  <div class="table-wrap-full">
    <table class="num-table">
      <thead>
        <tr>
          <th>Growth \ P/E</th>
          {#each grid.multiple_values as mult}
            <th>{formatMultiple(mult)}</th>
          {/each}
        </tr>
      </thead>
      <tbody>
        {#each grid.growth_values as growth, r}
          <tr>
            <td class="row-label">{formatPct(growth, 1)}</td>
            {#each grid.fair_equity_values[r] as equityM, c}
              {@const isActive =
                isUniformGrowth &&
                isMatch(growth, activeGrowth) &&
                isMatch(grid.multiple_values[c], activeMultiple)}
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
