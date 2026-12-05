<script lang="ts">
  import { formatMoneyM, formatPct, formatPrice } from '../format';
  import type { CompanySnapshot } from '../types/CompanySnapshot';
  import type { Valuation } from '../types/Valuation';

  interface Props {
    snapshot: CompanySnapshot;
    valuation: Valuation;
    baseYear: number;
  }

  let { snapshot, valuation, baseYear }: Props = $props();

  interface BarPoint {
    label: string;
    sales: number;
    fcf: number | null;
    projected: boolean;
  }

  const TOP = 20;
  const BOTTOM = 185;
  const LEFT = 66;
  const RIGHT = 628;

  const cur = $derived(snapshot.currency);

  const points = $derived.by<BarPoint[]>(() => {
    const hist = snapshot.annual_history.slice(-5).map((h) => ({
      label: String(h.fiscal_year),
      sales: h.sales_m,
      fcf: h.fcf_m,
      projected: false,
    }));
    const lastHistYear = snapshot.annual_history.at(-1)?.fiscal_year ?? 0;
    if (snapshot.baseline_period === 'TTM' && lastHistYear < baseYear) {
      hist.push({
        label: 'TTM',
        sales: snapshot.current_sales_m,
        fcf: snapshot.latest_fcf_m,
        projected: false,
      });
    }
    const proj = valuation.projections.map((p) => ({
      label: String(baseYear + p.year),
      sales: p.sales,
      fcf: p.fcf,
      projected: true,
    }));
    return [...hist, ...proj];
  });

  const maxPos = $derived(
    Math.max(1, ...points.flatMap((p) => [p.sales, p.fcf !== null ? Math.max(0, p.fcf) : 0]))
  );
  const minNeg = $derived(Math.min(0, ...points.map((p) => (p.fcf !== null ? p.fcf : 0))));
  const span = $derived(Math.max(1, maxPos - minNeg));
  const zeroY = $derived(TOP + (maxPos / span) * (BOTTOM - TOP));
  const scaleY = (v: number) => TOP + ((maxPos - v) / span) * (BOTTOM - TOP);

  const ticks = $derived.by(() => {
    const out = [maxPos, maxPos * 0.5, 0];
    if (minNeg < 0 && Math.abs(scaleY(minNeg) - zeroY) >= 14) {
      out.push(minNeg);
    }
    return out;
  });

  const pvFcf = $derived(valuation.pv_fcf_total);
  const pvTv = $derived(valuation.pv_terminal_value);
  const canShowSplit = $derived(pvFcf >= 0 && pvTv >= 0 && pvFcf + pvTv > 0);
  const fcfSharePct = $derived(canShowSplit ? (pvFcf / (pvFcf + pvTv)) * 100 : 0);
  const tvSharePct = $derived(100 - fcfSharePct);
  const sharesLabel = $derived(
    snapshot.diluted_shares_m >= 1000
      ? `${(snapshot.diluted_shares_m / 1000).toFixed(2)}B`
      : `${snapshot.diluted_shares_m.toFixed(0)}M`
  );

  const showLabel = (i: number, total: number) => {
    if (total <= 14) return true;
    if (i === total - 1) return true;
    if (i === total - 2 && total % 2 === 0) return false;
    return i % 2 === 0;
  };
</script>

<div class="card chart-card">
  <div class="card-head">
    <h3>Annual Sales &amp; Free Cash Flow</h3>
    <div class="legend">
      <span><i class="dot hist"></i>Historical</span>
      <span><i class="dot proj"></i>Projected</span>
      <span><i class="dot fcf"></i>FCF</span>
      {#if minNeg < 0}
        <span><i class="dot neg"></i>Neg. FCF</span>
      {/if}
    </div>
  </div>

  <div class="svg-wrap">
    <svg viewBox="0 0 640 220" class="chart" role="img" aria-label="Historical and projected annual sales and free cash flow">
    {#each ticks as tick}
      {@const y = scaleY(tick)}
      <line x1={LEFT - 4} y1={y} x2={RIGHT} y2={y} class={tick === 0 ? 'zero-line' : 'grid-line'} />
      <text x={LEFT - 8} y={y + 4} text-anchor="end" class="axis-label">
        {formatMoneyM(tick, cur)}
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
      <g>
        <rect
          x={startX}
          y={salesTop}
          width={barW}
          height={salesH}
          rx="2"
          class={pt.projected ? 'bar-proj' : 'bar-hist'}
        >
          <title>{pt.label} Sales: {formatMoneyM(pt.sales, cur)}</title>
        </rect>
        {#if pt.fcf !== null}
          {@const fcfValY = scaleY(pt.fcf)}
          {@const fcfTop = Math.min(zeroY, fcfValY)}
          {@const fcfH = Math.abs(fcfValY - zeroY)}
          <rect
            x={startX + barW + gap}
            y={fcfTop}
            width={barW}
            height={fcfH}
            rx="2"
            class={pt.fcf < 0 ? 'bar-neg' : 'bar-fcf'}
          >
            <title>{pt.label} FCF: {formatMoneyM(pt.fcf, cur)}</title>
          </rect>
        {/if}
        {#if showLabel(i, points.length)}
          <text x={startX + pairW / 2} y="206" text-anchor="middle" class="axis-label">
            {pt.label}
          </text>
        {/if}
      </g>
    {/each}
    </svg>
  </div>

  <div class="pv-split">
    <div class="pv-labels">
      <span>
        PV of FCF: <strong>{formatMoneyM(pvFcf, cur)}</strong>
        {#if canShowSplit}({fcfSharePct.toFixed(0)}%){/if}
      </span>
      <span>
        PV of Terminal Value: <strong>{formatMoneyM(pvTv, cur)}</strong>
        {#if canShowSplit}({tvSharePct.toFixed(0)}%){/if}
      </span>
    </div>
    {#if canShowSplit}
      <div class="pv-bar">
        <div class="pv-fcf" style="width: {fcfSharePct}%"></div>
        <div class="pv-tv" style="width: {tvSharePct}%"></div>
      </div>
    {/if}
    <div class="pv-bridge">
      <span>
        Fair Equity: <strong>{formatMoneyM(valuation.fair_equity_value, cur)}</strong>
        &divide; {sharesLabel} sh = <strong>{formatPrice(valuation.fair_value_per_share, cur)}/sh</strong>
      </span>
      <span>
        Avg. FCF Yield: <strong>{formatPct(valuation.avg_fcf_yield_on_price)}</strong>
      </span>
    </div>
  </div>
</div>

<style>
  .chart-card { display: flex; flex-direction: column; height: 100%; }
  .svg-wrap { flex: 1; display: flex; align-items: center; }
  .chart { width: 100%; height: auto; display: block; }
  .grid-line { stroke: var(--border); stroke-dasharray: 2 3; }
  .zero-line { stroke: #475569; stroke-width: 1.2; }
  .axis-label { fill: var(--muted); font-size: 10px; font-variant-numeric: tabular-nums; }
  .bar-hist { fill: #475569; }
  .bar-proj { fill: #38bdf8; }
  .bar-fcf { fill: #34d399; }
  .bar-neg { fill: #fb7185; }
  .legend { display: flex; gap: 0.85rem; font-size: 0.76rem; color: var(--muted); flex-wrap: wrap; }
  .dot { display: inline-block; width: 8px; height: 8px; border-radius: 2px; margin-right: 4px; }
  .dot.hist { background: #475569; }
  .dot.proj { background: #38bdf8; }
  .dot.fcf { background: #34d399; }
  .dot.neg { background: #fb7185; }
  .pv-split { margin-top: 0.85rem; padding-top: 0.85rem; border-top: 1px solid var(--border); }
  .pv-labels { display: flex; justify-content: space-between; font-size: 0.82rem; color: var(--muted); margin-bottom: 0.45rem; gap: 0.5rem; flex-wrap: wrap; font-variant-numeric: tabular-nums; }
  .pv-labels strong { color: var(--text); }
  .pv-bar { display: flex; height: 7px; border-radius: 999px; overflow: hidden; background: var(--surface-2); }
  .pv-fcf { background: #34d399; }
  .pv-tv { background: #38bdf8; }
  .pv-bridge {
    margin-top: 0.6rem;
    display: flex;
    justify-content: space-between;
    gap: 0.75rem;
    flex-wrap: wrap;
    font-size: 0.8rem;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  .pv-bridge strong { color: var(--text); }
</style>
