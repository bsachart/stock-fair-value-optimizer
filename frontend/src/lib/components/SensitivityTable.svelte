<script lang="ts">
  import type { SensitivityGrid } from '../types/SensitivityGrid';

  interface Props {
    grid: SensitivityGrid;
    currentPrice: number;
  }

  let { grid, currentPrice }: Props = $props();

  function cellTone(fairValue: number): string {
    const diff = (fairValue - currentPrice) / currentPrice;
    if (diff >= 0.2) return 'cell-strong-up';
    if (diff >= 0.05) return 'cell-up';
    if (diff <= -0.2) return 'cell-strong-down';
    if (diff <= -0.05) return 'cell-down';
    return 'cell-flat';
  }
</script>

<div class="card">
  <div class="card-head">
    <h3>Sensitivity: Fair Value / Share</h3>
    <span class="sub">Sales Growth (rows) vs. Exit P/E (columns)</span>
  </div>
  <div class="table-wrap">
    <table class="num-table">
      <thead>
        <tr>
          <th>Growth \ P/E</th>
          {#each grid.col_values as col}
            <th>{col.toFixed(1)}x</th>
          {/each}
        </tr>
      </thead>
      <tbody>
        {#each grid.row_values as rowVal, r}
          <tr>
            <td class="row-label">{(rowVal * 100).toFixed(1)}%</td>
            {#each grid.fair_values[r] as val, c}
              {@const upside = ((val - currentPrice) / currentPrice) * 100}
              {@const isCenter = r === Math.floor(grid.row_values.length / 2) && c === Math.floor(grid.col_values.length / 2)}
              <td class={`cell ${cellTone(val)} ${isCenter ? 'center' : ''}`}>
                <div class="fv">${val.toFixed(2)}</div>
                <div class="pct">{upside >= 0 ? '+' : ''}{upside.toFixed(0)}%</div>
              </td>
            {/each}
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
</div>

<style>
  .sub {
    font-size: 0.78rem;
    color: var(--muted);
  }
  .row-label {
    font-weight: 600;
    color: var(--muted);
  }
  .cell {
    text-align: right;
    border-radius: 4px;
    padding: 0.45rem 0.55rem;
  }
  .cell.center {
    outline: 2px solid #e2e8f0;
    outline-offset: -2px;
  }
  .fv {
    font-weight: 600;
    font-size: 0.88rem;
  }
  .pct {
    font-size: 0.72rem;
    opacity: 0.85;
  }
  .cell-strong-up { background: rgba(16, 185, 129, 0.25); color: #6ee7b7; }
  .cell-up { background: rgba(16, 185, 129, 0.12); color: #a7f3d0; }
  .cell-flat { background: rgba(148, 163, 184, 0.1); color: var(--text); }
  .cell-down { background: rgba(244, 63, 94, 0.14); color: #fda4af; }
  .cell-strong-down { background: rgba(244, 63, 94, 0.28); color: #fecdd3; }
</style>
