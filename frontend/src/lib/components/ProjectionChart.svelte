<script lang="ts">
  import { formatMoneyM } from '../format';
  import type { AnnualFinancials } from '../types/AnnualFinancials';
  import type { YearProjection } from '../types/YearProjection';

  interface Props {
    history: AnnualFinancials[];
    projections: YearProjection[];
    pvFcfTotal: number;
    pvTerminalValue: number;
    currency?: string;
  }

  let { history, projections, pvFcfTotal, pvTerminalValue, currency = 'USD' }: Props = $props();

  interface BarPoint {
    label: string;
    sales: number;
    fcf: number;
    projected: boolean;
  }

  const TOP = 20;
  const BOTTOM = 185;
  const LEFT = 62;
  const RIGHT = 628;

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

  const maxPos = $derived(Math.max(1, ...points.flatMap((p) => [p.sales, Math.max(0, p.fcf)])));
  const minNeg = $derived(Math.min(0, ...points.map((p) => p.fcf)));
  const span = $derived(Math.max(1, maxPos - minNeg));
  const zeroY = $derived(TOP + (maxPos / span) * (BOTTOM - TOP));
  const scaleY = (v: number) => TOP + ((maxPos - v) / span) * (BOTTOM - TOP);

  const ticks = $derived.by(() => {
    const out = [maxPos, maxPos * 0.5, 0];
    if (minNeg < 0) out.push(minNeg);
    return out;
  });

  const canShowSplit = $derived(
    pvFcfTotal >= 0 && pvTerminalValue >= 0 && pvFcfTotal + pvTerminalValue > 0
  );
  const fcfSharePct = $derived(
    canShowSplit ? (pvFcfTotal / (pvFcfTotal + pvTerminalValue)) * 100 : 0
  );
  const tvSharePct = $derived(100 - fcfSharePct);
</script>

<div class="card">
  <div class="card-head">
    <h3>Sales &amp; Free Cash Flow Trajectory</h3>
    <div class="legend">
      <span><i class="dot hist"></i>Historical Sales</span>
      <span><i class="dot proj"></i>Projected Sales</span>
      <span><i class="dot fcf"></i>FCF</span>
      {#if minNeg < 0}
        <span><i class="dot neg"></i>Negative FCF</span>
      {/if}
    </div>
  </div>

  <svg viewBox="0 0 640 220" class="chart" role="img" aria-label="Historical and projected sales and free cash flow">
    {#each ticks as tick}
      {@const y = scaleY(tick)}
      <line
        x1={LEFT - 4}
        y1={y}
        x2={RIGHT}
        y2={y}
        class={tick === 0 ? 'zero-line' : 'grid-line'}
      />
      <text x={LEFT - 8} y={y + 4} text-anchor="end" class="axis-label">
        {formatMoneyM(tick, currency)}
      </text>
    {/each}

    {#each points as pt, i}
      {@const slot = (RIGHT - LEFT) / Math.max(1, points.length)}
      {@const barW = Math.min(24, Math.max(4, slot * 0.34))}
      {@const gap = Math.min(3, slot * 0.08)}
      {@const pairW = barW * 2 + gap}
      {@const startX = LEFT + i * slot + (slot - pairW) / 2}
      {@const salesTop = scaleY(Math.max(0, pt.sales))}
      {@const salesH = Math.max(0, zeroY - salesTop)}
      {@const fcfValY = scaleY(pt.fcf)}
      {@const fcfTop = Math.min(zeroY, fcfValY)}
      {@const fcfH = Math.abs(fcfValY - zeroY)}
      <g>
        <rect
          x={startX}
          y={salesTop}
          width={barW}
          height={salesH}
          rx="2"
          class={pt.projected ? 'bar-proj' : 'bar-hist'}
        >
          <title>{pt.label} Sales: {formatMoneyM(pt.sales, currency)}</title>
        </rect>
        <rect
          x={startX + barW + gap}
          y={fcfTop}
          width={barW}
          height={fcfH}
          rx="2"
          class={pt.fcf < 0 ? 'bar-neg' : 'bar-fcf'}
        >
          <title>{pt.label} FCF: {formatMoneyM(pt.fcf, currency)}</title>
        </rect>
        {#if points.length <= 14 || i % 2 === 0 || i === points.length - 1}
          <text x={startX + pairW / 2} y="206" text-anchor="middle" class="axis-label">
            {pt.label}
          </text>
        {/if}
      </g>
    {/each}
  </svg>

  <div class="pv-split">
    <div class="pv-labels">
      <span>
        PV of Annual FCF: <strong>{formatMoneyM(pvFcfTotal, currency)}</strong>
        {#if canShowSplit}({fcfSharePct.toFixed(0)}%){/if}
      </span>
      <span>
        PV of Terminal Value: <strong>{formatMoneyM(pvTerminalValue, currency)}</strong>
        {#if canShowSplit}({tvSharePct.toFixed(0)}%){/if}
      </span>
    </div>
    {#if canShowSplit}
      <div class="pv-bar">
        <div class="pv-fcf" style="width: {fcfSharePct}%"></div>
        <div class="pv-tv" style="width: {tvSharePct}%"></div>
      </div>
    {/if}
  </div>
</div>

<style>
  .chart { width: 100%; height: auto; display: block; }
  .grid-line { stroke: var(--border); stroke-dasharray: 2 3; }
  .zero-line { stroke: #475569; stroke-width: 1.2; }
  .axis-label { fill: var(--muted); font-size: 10px; font-variant-numeric: tabular-nums; }
  .bar-hist { fill: #475569; }
  .bar-proj { fill: #38bdf8; }
  .bar-fcf { fill: #34d399; }
  .bar-neg { fill: #fb7185; }
  .legend { display: flex; gap: 0.85rem; font-size: 0.78rem; color: var(--muted); flex-wrap: wrap; }
  .dot { display: inline-block; width: 9px; height: 9px; border-radius: 2px; margin-right: 4px; }
  .dot.hist { background: #475569; }
  .dot.proj { background: #38bdf8; }
  .dot.fcf { background: #34d399; }
  .dot.neg { background: #fb7185; }
  .pv-split { margin-top: 0.75rem; padding-top: 0.75rem; border-top: 1px solid var(--border); }
  .pv-labels { display: flex; justify-content: space-between; font-size: 0.8rem; color: var(--muted); margin-bottom: 0.4rem; gap: 0.5rem; flex-wrap: wrap; }
  .pv-labels strong { color: var(--text); }
  .pv-bar { display: flex; height: 8px; border-radius: 999px; overflow: hidden; background: var(--surface-2); }
  .pv-fcf { background: #34d399; }
  .pv-tv { background: #38bdf8; }
</style>
