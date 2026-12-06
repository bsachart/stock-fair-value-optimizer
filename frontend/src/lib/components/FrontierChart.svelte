<script lang="ts">
  import { formatPct } from '../format';
  import type { PortfolioAssetInput } from '../types/PortfolioAssetInput';
  import type { PortfolioOptimizeResponse } from '../types/PortfolioOptimizeResponse';

  interface Props {
    assets: PortfolioAssetInput[];
    result: PortfolioOptimizeResponse;
    riskFreeRate: number;
  }

  let { assets, result, riskFreeRate }: Props = $props();

  const W = 720;
  const H = 340;
  const LEFT = 62;
  const RIGHT = 696;
  const TOP = 24;
  const BOTTOM = 294;

  const lendPts = $derived(result.cml_curve.filter((p) => p.leverage <= 1.0001));
  const borrowPts = $derived(result.cml_curve.filter((p) => p.leverage >= 0.9999));

  const xMax = $derived.by(() => {
    const vals = [
      0.25,
      ...assets.map((a) => a.volatility),
      ...result.frontier.map((p) => p.volatility),
      ...result.cml_curve.map((p) => p.volatility),
    ];
    return Math.max(...vals) * 1.05;
  });

  const yBounds = $derived.by(() => {
    const vals = [
      0,
      riskFreeRate,
      ...assets.map((a) => a.expected_return),
      ...result.frontier.map((p) => p.expected_return),
      ...result.cml_curve.flatMap((p) => [p.arithmetic_return, p.kelly_growth]),
    ];
    const rawMin = Math.min(...vals, -0.02);
    const rawMax = Math.max(...vals, 0.12);
    const pad = Math.max(0.02, (rawMax - rawMin) * 0.12);
    return { min: rawMin - pad, max: rawMax + pad };
  });

  const sx = (vol: number) => LEFT + (Math.max(0, vol) / Math.max(1e-6, xMax)) * (RIGHT - LEFT);
  const sy = (ret: number) =>
    TOP + ((yBounds.max - ret) / Math.max(1e-6, yBounds.max - yBounds.min)) * (BOTTOM - TOP);

  function toPath(pts: Array<{ x: number; y: number }>): string {
    return pts.map((p, i) => `${i === 0 ? 'M' : 'L'}${p.x.toFixed(1)},${p.y.toFixed(1)}`).join(' ');
  }

  const frontierPath = $derived(
    toPath(result.frontier.map((p) => ({ x: sx(p.volatility), y: sy(p.expected_return) })))
  );
  const lendPath = $derived(
    toPath(lendPts.map((p) => ({ x: sx(p.volatility), y: sy(p.arithmetic_return) })))
  );
  const borrowPath = $derived(
    toPath(borrowPts.map((p) => ({ x: sx(p.volatility), y: sy(p.arithmetic_return) })))
  );
  const kellyPath = $derived(
    toPath(result.cml_curve.map((p) => ({ x: sx(p.volatility), y: sy(p.kelly_growth) })))
  );

  const xTicks = $derived(Array.from({ length: 6 }, (_, i) => (xMax * i) / 5));
  const yTicks = $derived(
    Array.from({ length: 5 }, (_, i) => yBounds.min + ((yBounds.max - yBounds.min) * i) / 4)
  );
</script>

<div class="card">
  <div class="card-head">
    <div>
      <h3>Capital Market Line, Efficient Frontier &amp; Kelly Growth</h3>
      <span class="sub">
        R<sub>f</sub> = {formatPct(riskFreeRate)} &middot; R<sub>b</sub> = {formatPct(result.borrowing_rate)}
      </span>
    </div>
    <div class="legend">
      <span><i class="line ef"></i>Efficient Frontier</span>
      <span><i class="line lend"></i>Lending CML</span>
      <span><i class="line borrow"></i>Borrowing CML</span>
      <span><i class="line kelly"></i>Kelly Growth</span>
      <span><i class="dot tan"></i>Tangency</span>
      <span><i class="dot tgt"></i>Target</span>
      <span><i class="dot peak"></i>Kelly Peak</span>
    </div>
  </div>

  <svg viewBox={`0 0 ${W} ${H}`} class="cml-svg" role="img" aria-label="Efficient frontier, capital market line, and Kelly growth curve">
    {#each yTicks as yv}
      {@const y = sy(yv)}
      <line x1={LEFT} y1={y} x2={RIGHT} y2={y} class="grid" />
      <text x={LEFT - 8} y={y + 4} text-anchor="end" class="ax">{formatPct(yv, 0)}</text>
    {/each}
    {#each xTicks as xv}
      {@const x = sx(xv)}
      <line x1={x} y1={TOP} x2={x} y2={BOTTOM} class="grid" />
      <text x={x} y={BOTTOM + 16} text-anchor="middle" class="ax">{formatPct(xv, 0)}</text>
    {/each}

    {#if yBounds.min < 0 && yBounds.max > 0}
      <line x1={LEFT} y1={sy(0)} x2={RIGHT} y2={sy(0)} class="zero-ax" />
    {/if}
    <line x1={LEFT} y1={TOP} x2={LEFT} y2={BOTTOM} class="axis" />
    <line x1={LEFT} y1={BOTTOM} x2={RIGHT} y2={BOTTOM} class="axis" />

    <text x={(LEFT + RIGHT) / 2} y={H - 6} text-anchor="middle" class="ax-title">
      Risk (Annualized Volatility σ)
    </text>

    {#if frontierPath}
      <path d={frontierPath} class="curve-ef" />
    {/if}
    {#if lendPath}
      <path d={lendPath} class="curve-lend" />
    {/if}
    {#if borrowPath}
      <path d={borrowPath} class="curve-borrow" />
    {/if}
    {#if kellyPath}
      <path d={kellyPath} class="curve-kelly" />
    {/if}

    {#each assets as a (a.ticker)}
      {@const ax = sx(a.volatility)}
      {@const ay = sy(a.expected_return)}
      <g>
        <circle cx={ax} cy={ay} r="4.5" class="pt-asset">
          <title>{a.ticker}: μ = {formatPct(a.expected_return)}, σ = {formatPct(a.volatility)}</title>
        </circle>
        <text x={ax + 7} y={ay + 3} class="pt-lbl">{a.ticker}</text>
      </g>
    {/each}

    {#if result.kelly_peak}
      {@const kp = result.kelly_peak}
      <line
        x1={sx(kp.volatility)}
        y1={sy(kp.kelly_growth)}
        x2={sx(kp.volatility)}
        y2={sy(kp.arithmetic_return)}
        class="drop-line"
      />
      <circle cx={sx(kp.volatility)} cy={sy(kp.kelly_growth)} r="6.5" class="pt-peak">
        <title>
          Kelly Peak ({kp.leverage.toFixed(2)}x): g = {formatPct(kp.kelly_growth)}, σ = {formatPct(kp.volatility)}
        </title>
      </circle>
    {/if}

    <circle cx={sx(0)} cy={sy(riskFreeRate)} r="5" class="pt-rf">
      <title>Risk-Free Cash: R_f = {formatPct(riskFreeRate)}</title>
    </circle>
    <text x={sx(0) + 8} y={sy(riskFreeRate) - 6} class="pt-lbl">Cash ({formatPct(riskFreeRate)})</text>

    {#if result.all_cash_reason}
      <text x={(LEFT + RIGHT) / 2} y={TOP + 22} text-anchor="middle" class="cash-note">
        All selected stocks are below R_f &mdash; optimal portfolio is 100% Cash (no CML)
      </text>
    {/if}

    {#if !result.all_cash_reason}
      <circle cx={sx(result.tangency.volatility)} cy={sy(result.tangency.expected_return)} r="7" class="pt-tan">
        <title>
          Tangency Portfolio: μ = {formatPct(result.tangency.expected_return)}, σ = {formatPct(result.tangency.volatility)}, Sharpe = {result.tangency.sharpe_ratio.toFixed(2)}
        </title>
      </circle>
      <circle cx={sx(result.target.volatility)} cy={sy(result.target.expected_return)} r="6" class="pt-tgt">
        <title>
          Target Portfolio ({formatPct(result.risky_weight, 0)} equity): μ = {formatPct(result.target.expected_return)}, σ = {formatPct(result.target.volatility)}
        </title>
      </circle>
    {/if}
  </svg>
</div>

<style>
  .cml-svg { width: 100%; height: auto; display: block; }
  .grid { stroke: var(--border); stroke-dasharray: 2 3; }
  .axis { stroke: #334155; stroke-width: 1; }
  .zero-ax { stroke: #475569; stroke-width: 1.2; }
  .ax { fill: var(--muted); font-size: 10px; font-variant-numeric: tabular-nums; }
  .ax-title { fill: var(--muted); font-size: 10.5px; }
  .curve-ef { fill: none; stroke: #94a3b8; stroke-width: 3.5; stroke-opacity: 0.45; }
  .curve-lend { fill: none; stroke: #38bdf8; stroke-width: 2.4; }
  .curve-borrow { fill: none; stroke: #fb7185; stroke-width: 2.2; stroke-dasharray: 5 3; }
  .curve-kelly { fill: none; stroke: #34d399; stroke-width: 2.2; }
  .drop-line { stroke: #94a3b8; stroke-width: 1.2; stroke-dasharray: 2 3; opacity: 0.7; }
  .pt-asset { fill: #64748b; stroke: var(--surface); stroke-width: 1.5; }
  .pt-rf { fill: #e2e8f0; stroke: #0f172a; stroke-width: 1.5; }
  .pt-lbl { fill: var(--muted); font-size: 10px; font-weight: 600; }
  .cash-note { fill: #fde047; font-size: 11px; font-weight: 500; }
  .pt-tan { fill: #facc15; stroke: #0f172a; stroke-width: 2; }
  .pt-tgt { fill: #38bdf8; stroke: #0f172a; stroke-width: 2; }
  .pt-peak { fill: #34d399; stroke: #0f172a; stroke-width: 2; }
  .legend { display: flex; gap: 0.8rem; font-size: 0.74rem; color: var(--muted); flex-wrap: wrap; align-items: center; }
  .line { display: inline-block; width: 12px; height: 2.5px; margin-right: 4px; vertical-align: middle; border-radius: 2px; }
  .line.ef { background: #94a3b8; opacity: 0.6; }
  .line.lend { background: #38bdf8; }
  .line.borrow { background: #fb7185; }
  .line.kelly { background: #34d399; }
  .dot { display: inline-block; width: 8px; height: 8px; border-radius: 999px; margin-right: 4px; vertical-align: middle; }
  .dot.tan { background: #facc15; }
  .dot.tgt { background: #38bdf8; }
  .dot.peak { background: #34d399; }
</style>
