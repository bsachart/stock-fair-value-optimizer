<script lang="ts">
  import type { AnnualFinancials } from '../types/AnnualFinancials';
  import type { YearProjection } from '../types/YearProjection';

  interface Props {
    history: AnnualFinancials[];
    projections: YearProjection[];
    pvFcfTotal: number;
    pvTerminalValue: number;
  }

  let { history, projections, pvFcfTotal, pvTerminalValue }: Props = $props();

  interface BarPoint {
    label: string;
    sales: number;
    fcf: number;
    projected: boolean;
  }

  const points = $derived<BarPoint[]>([
    ...history.map((h) => ({
      label: `FY${String(h.fiscal_year).slice(-2)}`,
      sales: h.sales_m,
      fcf: h.fcf_m ?? 0,
      projected: false,
    })),
    ...projections.map((p) => ({
      label: `Y+${p.year}`,
      sales: p.sales,
      fcf: p.fcf,
      projected: true,
    })),
  ]);

  const maxVal = $derived(
    Math.max(1, ...points.flatMap((p) => [p.sales, Math.abs(p.fcf)]))
  );

  const pvTotal = $derived(Math.max(1e-9, pvFcfTotal + pvTerminalValue));
  const fcfSharePct = $derived(Math.max(0, Math.min(100, (pvFcfTotal / pvTotal) * 100)));
  const tvSharePct = $derived(100 - fcfSharePct);

  function fmtBillions(millions: number): string {
    if (Math.abs(millions) >= 1000) return `$${(millions / 1000).toFixed(1)}B`;
    return `$${millions.toFixed(0)}M`;
  }
</script>

<div class="card">
  <div class="card-head">
    <h3>Sales &amp; Free Cash Flow Trajectory</h3>
    <div class="legend">
      <span><i class="dot hist"></i>Historical Sales</span>
      <span><i class="dot proj"></i>Projected Sales</span>
      <span><i class="dot fcf"></i>FCF</span>
    </div>
  </div>

  <svg viewBox="0 0 640 220" class="chart" role="img" aria-label="Historical and projected sales and free cash flow">
    {#each [0.25, 0.5, 0.75, 1.0] as tick}
      {@const y = 185 - tick * 155}
      <line x1="56" y1={y} x2="628" y2={y} class="grid-line" />
      <text x="50" y={y + 4} text-anchor="end" class="axis-label">{fmtBillions(maxVal * tick)}</text>
    {/each}

    {#each points as pt, i}
      {@const slot = (628 - 64) / Math.max(1, points.length)}
      {@const x = 64 + i * slot}
      {@const barW = Math.min(24, slot * 0.36)}
      {@const salesH = Math.max(0, (pt.sales / maxVal) * 155)}
      {@const fcfH = Math.max(0, (Math.max(0, pt.fcf) / maxVal) * 155)}
      <g>
        <rect
          x={x + slot * 0.12}
          y={185 - salesH}
          width={barW}
          height={salesH}
          rx="3"
          class={pt.projected ? 'bar-proj' : 'bar-hist'}
        >
          <title>{pt.label} Sales: {fmtBillions(pt.sales)}</title>
        </rect>
        <rect
          x={x + slot * 0.12 + barW + 3}
          y={185 - fcfH}
          width={barW}
          height={fcfH}
          rx="3"
          class="bar-fcf"
        >
          <title>{pt.label} FCF: {fmtBillions(pt.fcf)}</title>
        </rect>
        <text x={x + slot * 0.12 + barW + 1} y="204" text-anchor="middle" class="axis-label">
          {pt.label}
        </text>
      </g>
    {/each}
  </svg>

  <div class="pv-split">
    <div class="pv-labels">
      <span>PV of Annual FCF: <strong>{fmtBillions(pvFcfTotal)}</strong> ({fcfSharePct.toFixed(0)}%)</span>
      <span>PV of Terminal Value: <strong>{fmtBillions(pvTerminalValue)}</strong> ({tvSharePct.toFixed(0)}%)</span>
    </div>
    <div class="pv-bar">
      <div class="pv-fcf" style="width: {fcfSharePct}%"></div>
      <div class="pv-tv" style="width: {tvSharePct}%"></div>
    </div>
  </div>
</div>

<style>
  .chart {
    width: 100%;
    height: auto;
    display: block;
  }
  .grid-line {
    stroke: var(--border);
    stroke-dasharray: 2 3;
  }
  .axis-label {
    fill: var(--muted);
    font-size: 10px;
    font-variant-numeric: tabular-nums;
  }
  .bar-hist {
    fill: #475569;
  }
  .bar-proj {
    fill: #38bdf8;
  }
  .bar-fcf {
    fill: #34d399;
  }
  .legend {
    display: flex;
    gap: 0.9rem;
    font-size: 0.78rem;
    color: var(--muted);
  }
  .dot {
    display: inline-block;
    width: 9px;
    height: 9px;
    border-radius: 2px;
    margin-right: 4px;
  }
  .dot.hist { background: #475569; }
  .dot.proj { background: #38bdf8; }
  .dot.fcf { background: #34d399; }
  .pv-split {
    margin-top: 0.75rem;
    padding-top: 0.75rem;
    border-top: 1px solid var(--border);
  }
  .pv-labels {
    display: flex;
    justify-content: space-between;
    font-size: 0.8rem;
    color: var(--muted);
    margin-bottom: 0.4rem;
    gap: 0.5rem;
    flex-wrap: wrap;
  }
  .pv-labels strong {
    color: var(--text);
  }
  .pv-bar {
    display: flex;
    height: 8px;
    border-radius: 999px;
    overflow: hidden;
    background: var(--surface-2);
  }
  .pv-fcf { background: #34d399; }
  .pv-tv { background: #38bdf8; }
</style>
