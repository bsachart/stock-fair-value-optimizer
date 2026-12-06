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

  const W = 780;
  const H = 380;
  const LEFT = 68;
  const RIGHT = 748;
  const TOP = 32;
  const BOTTOM = 326;

  function niceStep(range: number, targetTicks: number): number {
    const raw = range / Math.max(1, targetTicks);
    const candidates = [0.01, 0.02, 0.025, 0.05, 0.1, 0.15, 0.2, 0.25, 0.5];
    return candidates.find((c) => c >= raw) ?? 0.5;
  }

  const lendPts = $derived(result.cml_curve.filter((p) => p.leverage <= 1.0001));
  const borrowPts = $derived(result.cml_curve.filter((p) => p.leverage >= 0.9999));

  const xAxis = $derived.by(() => {
    const rawMax = Math.max(
      0.25,
      ...assets.map((a) => a.volatility),
      ...result.frontier.map((p) => p.volatility),
      ...result.cml_curve.map((p) => p.volatility)
    );
    const step = niceStep(rawMax, 5);
    const max = Math.ceil((rawMax * 1.04) / step) * step;
    const ticks: number[] = [];
    for (let v = 0; v <= max + 1e-9; v += step) ticks.push(Number(v.toFixed(4)));
    return { max, ticks };
  });

  const yAxis = $derived.by(() => {
    const vals = [
      0,
      riskFreeRate,
      ...assets.map((a) => a.expected_return),
      ...result.frontier.map((p) => p.expected_return),
      ...result.cml_curve.flatMap((p) => [p.arithmetic_return, p.kelly_growth]),
    ];
    const rawMin = Math.min(...vals, -0.02);
    const rawMax = Math.max(...vals, 0.12);
    const step = niceStep(rawMax - rawMin, 5);
    const min = Math.floor(rawMin / step) * step;
    const max = Math.ceil((rawMax + step * 0.25) / step) * step;
    const ticks: number[] = [];
    for (let v = min; v <= max + 1e-9; v += step) ticks.push(Number(v.toFixed(4)));
    return { min, max, ticks };
  });

  const sx = (vol: number) => LEFT + (Math.max(0, vol) / Math.max(1e-6, xAxis.max)) * (RIGHT - LEFT);
  const sy = (ret: number) =>
    TOP + ((yAxis.max - ret) / Math.max(1e-6, yAxis.max - yAxis.min)) * (BOTTOM - TOP);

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

  // De-overlap individual stock labels vertically when two stocks share similar vol & return.
  const labeledAssets = $derived.by(() => {
    const sorted = assets
      .map((a) => ({ a, x: sx(a.volatility), y: sy(a.expected_return) }))
      .sort((p, q) => p.y - q.y);
    const placed: Array<{ a: PortfolioAssetInput; x: number; y: number; ly: number }> = [];
    for (const item of sorted) {
      let ly = item.y + 3.5;
      for (const prev of placed) {
        if (Math.abs(item.x - prev.x) < 48 && Math.abs(ly - prev.ly) < 13) {
          ly = prev.ly + 13;
        }
      }
      placed.push({ ...item, ly });
    }
    return placed;
  });

  const tanPos = $derived({
    x: sx(result.tangency.volatility),
    y: sy(result.tangency.expected_return),
  });
  const tgtPos = $derived({
    x: sx(result.target.volatility),
    y: sy(result.target.expected_return),
  });
  const peakPos = $derived(
    result.kelly_peak
      ? {
          x: sx(result.kelly_peak.volatility),
          y: sy(result.kelly_peak.kelly_growth),
          cmlY: sy(result.kelly_peak.arithmetic_return),
        }
      : null
  );
  const showDistinctTarget = $derived(
    !result.all_cash_reason && Math.hypot(tanPos.x - tgtPos.x, tanPos.y - tgtPos.y) > 10
  );
</script>

<div class="card">
  <div class="card-head">
    <div>
      <h3>Capital Market Line, Efficient Frontier &amp; Kelly Growth</h3>
      <span class="sub">
        R<sub>f</sub> = {formatPct(riskFreeRate)} &middot; Borrowing R<sub>b</sub> = {formatPct(result.borrowing_rate)}
      </span>
    </div>
    <div class="legend">
      <span><i class="line ef"></i>Efficient Frontier</span>
      <span><i class="line lend"></i>Lending CML</span>
      <span><i class="line borrow"></i>Borrowing CML</span>
      <span><i class="line kelly"></i>Kelly Growth (Geometric)</span>
    </div>
  </div>

  <svg
    viewBox={`0 0 ${W} ${H}`}
    class="cml-svg"
    role="img"
    aria-label="Efficient frontier, capital market line, and Kelly growth curve"
  >
    <rect x={LEFT} y={TOP} width={RIGHT - LEFT} height={BOTTOM - TOP} class="plot-bg" rx="4" />

    {#each yAxis.ticks as yv}
      {@const y = sy(yv)}
      <line x1={LEFT} y1={y} x2={RIGHT} y2={y} class={Math.abs(yv) < 1e-6 ? 'zero-ax' : 'grid'} />
      <text x={LEFT - 10} y={y + 4} text-anchor="end" class="ax">{formatPct(yv, 0)}</text>
    {/each}
    {#each xAxis.ticks as xv}
      {@const x = sx(xv)}
      <line x1={x} y1={TOP} x2={x} y2={BOTTOM} class="grid" />
      <text x={x} y={BOTTOM + 18} text-anchor="middle" class="ax">{formatPct(xv, 0)}</text>
    {/each}

    <line x1={LEFT} y1={TOP} x2={LEFT} y2={BOTTOM} class="axis" />
    <line x1={LEFT} y1={BOTTOM} x2={RIGHT} y2={BOTTOM} class="axis" />

    <text x={(LEFT + RIGHT) / 2} y={H - 8} text-anchor="middle" class="ax-title">
      Risk (Annualized Volatility &sigma;)
    </text>
    <text
      x="16"
      y={(TOP + BOTTOM) / 2}
      text-anchor="middle"
      transform={`rotate(-90 16 ${(TOP + BOTTOM) / 2})`}
      class="ax-title"
    >
      Expected Return / Growth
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

    <!-- Individual assets -->
    {#each labeledAssets as item (item.a.ticker)}
      <g>
        <circle cx={item.x} cy={item.y} r="4" class="pt-asset">
          <title>{item.a.ticker}: &mu; = {formatPct(item.a.expected_return)}, &sigma; = {formatPct(item.a.volatility)}</title>
        </circle>
        <text x={item.x + 8} y={item.ly} class="asset-lbl">{item.a.ticker}</text>
      </g>
    {/each}

    <!-- Cash (Rf) anchor -->
    <circle cx={sx(0)} cy={sy(riskFreeRate)} r="4.5" class="pt-rf">
      <title>Risk-Free Cash: R_f = {formatPct(riskFreeRate)}</title>
    </circle>
    <text x={sx(0) + 9} y={sy(riskFreeRate) + 15} class="rf-lbl">
      Cash {formatPct(riskFreeRate)}
    </text>

    {#if result.all_cash_reason}
      <text x={(LEFT + RIGHT) / 2} y={TOP + 26} text-anchor="middle" class="cash-note">
        All selected stocks are below R_f &mdash; optimal portfolio is 100% Cash
      </text>
    {:else}
      <!-- Target volatility drop guide -->
      {#if showDistinctTarget}
        <line x1={tgtPos.x} y1={tgtPos.y} x2={tgtPos.x} y2={BOTTOM} class="tgt-guide" />
      {/if}

      <!-- Kelly Peak drop line & marker -->
      {#if peakPos && result.kelly_peak}
        {@const kp = result.kelly_peak}
        <line x1={peakPos.x} y1={peakPos.y} x2={peakPos.x} y2={peakPos.cmlY} class="drop-line" />
        <polygon
          points={`${peakPos.x},${peakPos.y - 7} ${peakPos.x + 7},${peakPos.y} ${peakPos.x},${peakPos.y + 7} ${peakPos.x - 7},${peakPos.y}`}
          class="pt-peak"
        >
          <title>
            Kelly Peak ({kp.leverage.toFixed(2)}x): g = {formatPct(kp.kelly_growth)}, &sigma; = {formatPct(kp.volatility)}
          </title>
        </polygon>
        <text x={peakPos.x + 10} y={peakPos.y + 16} class="lbl-peak">
          Kelly Peak ({kp.leverage.toFixed(2)}x &middot; g {formatPct(kp.kelly_growth)})
        </text>
      {/if}

      <!-- Tangency Portfolio marker & callout -->
      <circle cx={tanPos.x} cy={tanPos.y} r="6.5" class="pt-tan">
        <title>
          Tangency Portfolio: &mu; = {formatPct(result.tangency.expected_return)}, &sigma; = {formatPct(result.tangency.volatility)}, Sharpe = {result.tangency.sharpe_ratio.toFixed(2)}
        </title>
      </circle>
      <text x={tanPos.x} y={tanPos.y - 12} text-anchor="middle" class="lbl-tan">
        Tangency ({formatPct(result.tangency.expected_return)} / {formatPct(result.tangency.volatility, 0)})
      </text>

      <!-- Target Portfolio marker & callout -->
      {#if showDistinctTarget}
        <circle cx={tgtPos.x} cy={tgtPos.y} r="6" class="pt-tgt">
          <title>
            Target Portfolio ({formatPct(result.risky_weight, 0)} equity): &mu; = {formatPct(result.target.expected_return)}, &sigma; = {formatPct(result.target.volatility)}
          </title>
        </circle>
        <text x={tgtPos.x - 8} y={tgtPos.y - 12} text-anchor="end" class="lbl-tgt">
          Target ({formatPct(result.target.expected_return)} @ {formatPct(result.target.volatility, 0)})
        </text>
      {/if}
    {/if}
  </svg>
</div>

<style>
  .cml-svg { width: 100%; height: auto; display: block; }
  .plot-bg { fill: rgba(8, 12, 20, 0.55); }
  .grid { stroke: rgba(148, 163, 184, 0.11); stroke-dasharray: 3 4; }
  .axis { stroke: rgba(148, 163, 184, 0.35); stroke-width: 1; }
  .zero-ax { stroke: rgba(148, 163, 184, 0.42); stroke-width: 1.25; }
  .ax { fill: #94a3b8; font-size: 11px; font-variant-numeric: tabular-nums; }
  .ax-title { fill: #94a3b8; font-size: 11px; font-weight: 500; }

  .curve-ef { fill: none; stroke: #cbd5e1; stroke-width: 3.5; stroke-opacity: 0.5; stroke-linecap: round; }
  .curve-lend { fill: none; stroke: #38bdf8; stroke-width: 2.8; stroke-linecap: round; }
  .curve-borrow { fill: none; stroke: #f43f5e; stroke-width: 2.3; stroke-dasharray: 6 4; stroke-linecap: round; }
  .curve-kelly { fill: none; stroke: #10b981; stroke-width: 2.5; stroke-linecap: round; }

  .drop-line { stroke: #94a3b8; stroke-width: 1.25; stroke-dasharray: 2 3; opacity: 0.75; }
  .tgt-guide { stroke: #38bdf8; stroke-width: 1.2; stroke-dasharray: 2 4; opacity: 0.45; }

  .pt-asset { fill: #94a3b8; stroke: #0f1623; stroke-width: 1.5; }
  .pt-rf { fill: #e2e8f0; stroke: #0f1623; stroke-width: 1.5; }
  .pt-tan { fill: #fbbf24; stroke: #0f1623; stroke-width: 2; }
  .pt-tgt { fill: #ffffff; stroke: #38bdf8; stroke-width: 2.6; }
  .pt-peak { fill: #34d399; stroke: #0f1623; stroke-width: 1.8; }

  .asset-lbl { fill: #cbd5e1; font-size: 10.5px; font-weight: 600; paint-order: stroke; stroke: #0b101b; stroke-width: 3px; }
  .rf-lbl { fill: #cbd5e1; font-size: 10.5px; font-weight: 500; paint-order: stroke; stroke: #0b101b; stroke-width: 3px; }
  .lbl-tan { fill: #fde68a; font-size: 11px; font-weight: 600; paint-order: stroke; stroke: #0b101b; stroke-width: 3.5px; }
  .lbl-tgt { fill: #e0f2fe; font-size: 11px; font-weight: 600; paint-order: stroke; stroke: #0b101b; stroke-width: 3.5px; }
  .lbl-peak { fill: #6ee7b7; font-size: 11px; font-weight: 600; paint-order: stroke; stroke: #0b101b; stroke-width: 3.5px; }
  .cash-note { fill: #fde047; font-size: 11.5px; font-weight: 500; }

  .legend { display: flex; gap: 0.9rem; font-size: 0.76rem; color: var(--muted); flex-wrap: wrap; align-items: center; }
  .line { display: inline-block; width: 14px; height: 3px; margin-right: 5px; vertical-align: middle; border-radius: 2px; }
  .line.ef { background: #cbd5e1; opacity: 0.55; }
  .line.lend { background: #38bdf8; }
  .line.borrow { background: repeating-linear-gradient(90deg, #f43f5e 0 5px, transparent 5px 8px); }
  .line.kelly { background: #10b981; }
</style>
