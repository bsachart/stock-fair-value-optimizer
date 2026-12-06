<script lang="ts">
  import { formatPct } from '../format';
  import type { CmlPoint } from '../types/CmlPoint';
  import type { PortfolioAssetInput } from '../types/PortfolioAssetInput';
  import type { PortfolioOptimizeResponse } from '../types/PortfolioOptimizeResponse';

  interface Props {
    assets: PortfolioAssetInput[];
    result: PortfolioOptimizeResponse;
    riskFreeRate: number;
    onSelectTargetVol?: (volPct: number) => void;
    onOpenTicker?: (ticker: string) => void;
  }

  let { assets, result, riskFreeRate, onSelectTargetVol, onOpenTicker }: Props = $props();

  const W = 780;
  const H = 380;
  const LEFT = 68;
  const RIGHT = 748;
  const TOP = 32;
  const BOTTOM = 326;

  let svgEl: SVGSVGElement | undefined = $state();
  let showEf = $state(true);
  let showLend = $state(true);
  let showBorrow = $state(true);
  let showKelly = $state(true);

  type HoverState =
    | { kind: 'asset'; asset: PortfolioAssetInput; x: number; y: number }
    | { kind: 'tangency'; x: number; y: number }
    | { kind: 'target'; x: number; y: number }
    | { kind: 'kelly'; point: CmlPoint; x: number; y: number }
    | { kind: 'cash'; x: number; y: number }
    | { kind: 'scrub'; point: CmlPoint; x: number; cmlY: number; kellyY: number; y: number };

  let hover = $state<HoverState | null>(null);

  function niceStep(range: number, targetTicks: number): number {
    const raw = range / Math.max(1, targetTicks);
    const candidates = [0.01, 0.02, 0.025, 0.05, 0.1, 0.15, 0.2, 0.25, 0.5];
    return candidates.find((c) => c >= raw) ?? 0.5;
  }

  const lendPts = $derived(result.cml_curve.filter((p) => p.leverage <= 1.0001));
  const borrowPts = $derived(result.cml_curve.filter((p) => p.leverage >= 0.9999));

  const allocByTicker = $derived.by(() => {
    const map = new Map<string, { tangency: number; target: number }>();
    for (const a of result.allocations) {
      map.set(a.ticker, { tangency: a.tangency_weight, target: a.target_weight });
    }
    return map;
  });

  const topTangencyWeights = $derived(
    [...result.allocations]
      .filter((a) => a.tangency_weight >= 0.005)
      .sort((a, b) => b.tangency_weight - a.tangency_weight)
      .slice(0, 4)
  );

  const topTargetWeights = $derived(
    [...result.allocations]
      .filter((a) => a.target_weight >= 0.005)
      .sort((a, b) => b.target_weight - a.target_weight)
      .slice(0, 4)
  );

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

  const cashPos = $derived({ x: sx(0), y: sy(riskFreeRate) });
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

  /** Linearly interpolate between adjacent Rust-computed CML samples for smooth scrubbing. */
  function sampleCmlAtVol(vol: number): CmlPoint | null {
    const curve = result.cml_curve;
    if (curve.length === 0) return null;
    if (vol <= curve[0].volatility) return curve[0];
    const last = curve[curve.length - 1];
    if (vol >= last.volatility) return last;
    for (let i = 1; i < curve.length; i++) {
      const a = curve[i - 1];
      const b = curve[i];
      if (vol <= b.volatility) {
        const span = b.volatility - a.volatility;
        const t = span > 1e-9 ? (vol - a.volatility) / span : 0;
        return {
          volatility: vol,
          leverage: a.leverage + t * (b.leverage - a.leverage),
          arithmetic_return: a.arithmetic_return + t * (b.arithmetic_return - a.arithmetic_return),
          kelly_growth: a.kelly_growth + t * (b.kelly_growth - a.kelly_growth),
        };
      }
    }
    return last;
  }

  function toTargetVolPct(vol: number): number {
    return Math.min(60, Math.max(0, Math.round(vol * 100)));
  }

  function resolveHover(clientX: number, clientY: number): HoverState | null {
    if (!svgEl) return null;
    const rect = svgEl.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return null;
    const vx = ((clientX - rect.left) / rect.width) * W;
    const vy = ((clientY - rect.top) / rect.height) * H;
    if (vx < LEFT - 14 || vx > RIGHT + 14 || vy < TOP - 14 || vy > BOTTOM + 14) return null;

    // 1. Snap to nearest key marker within 15 SVG units.
    type Candidate = { dist: number; state: HoverState };
    const candidates: Candidate[] = [];
    const push = (x: number, y: number, state: HoverState) => {
      const dist = Math.hypot(vx - x, vy - y);
      if (dist <= 15) candidates.push({ dist, state });
    };

    for (const item of labeledAssets) {
      push(item.x, item.y, { kind: 'asset', asset: item.a, x: item.x, y: item.y });
    }
    push(cashPos.x, cashPos.y, { kind: 'cash', x: cashPos.x, y: cashPos.y });
    if (!result.all_cash_reason) {
      push(tanPos.x, tanPos.y, { kind: 'tangency', x: tanPos.x, y: tanPos.y });
      if (showDistinctTarget) {
        push(tgtPos.x, tgtPos.y, { kind: 'target', x: tgtPos.x, y: tgtPos.y });
      }
      if (showKelly && peakPos && result.kelly_peak) {
        push(peakPos.x, peakPos.y, {
          kind: 'kelly',
          point: result.kelly_peak,
          x: peakPos.x,
          y: peakPos.y,
        });
      }
    }

    if (candidates.length > 0) {
      candidates.sort((a, b) => a.dist - b.dist);
      return candidates[0].state;
    }

    // 2. Otherwise scrub smoothly along the CML & Kelly Growth curves.
    if (result.all_cash_reason || result.cml_curve.length < 2) return null;
    const clampedX = Math.min(RIGHT, Math.max(LEFT, vx));
    const vol = ((clampedX - LEFT) / (RIGHT - LEFT)) * xAxis.max;
    const pt = sampleCmlAtVol(vol);
    if (!pt) return null;
    const x = sx(pt.volatility);
    const cmlY = sy(pt.arithmetic_return);
    const kellyY = sy(pt.kelly_growth);
    return { kind: 'scrub', point: pt, x, cmlY, kellyY, y: (cmlY + kellyY) / 2 };
  }

  function handlePointerMove(e: PointerEvent) {
    hover = resolveHover(e.clientX, e.clientY);
  }

  function handleClick(e: MouseEvent) {
    const hit = resolveHover(e.clientX, e.clientY);
    if (!hit) return;
    if (hit.kind === 'asset') {
      onOpenTicker?.(hit.asset.ticker);
      return;
    }
    if (!onSelectTargetVol || result.all_cash_reason) return;
    if (hit.kind === 'cash') {
      onSelectTargetVol(0);
    } else if (hit.kind === 'tangency') {
      onSelectTargetVol(toTargetVolPct(result.tangency.volatility));
    } else if (hit.kind === 'kelly' || hit.kind === 'scrub') {
      onSelectTargetVol(toTargetVolPct(hit.point.volatility));
    }
  }

  const tooltipPos = $derived.by(() => {
    if (!hover) return null;
    const flipLeft = hover.x > (LEFT + RIGHT) * 0.56;
    const leftPct = (hover.x / W) * 100;
    const topPct = Math.min(82, Math.max(14, (hover.y / H) * 100));
    return { leftPct, topPct, flipLeft };
  });

  const isClickable = $derived(
    hover !== null &&
      ((hover.kind === 'asset' && Boolean(onOpenTicker)) ||
        (hover.kind !== 'asset' &&
          hover.kind !== 'target' &&
          !result.all_cash_reason &&
          Boolean(onSelectTargetVol)))
  );
</script>

<div class="card">
  <div class="card-head">
    <div>
      <h3>Capital Market Line, Efficient Frontier &amp; Kelly Growth</h3>
      <span class="sub">
        R<sub>f</sub> = {formatPct(riskFreeRate)} &middot; Borrowing R<sub>b</sub> = {formatPct(result.borrowing_rate)}
        {#if !result.all_cash_reason && onSelectTargetVol}
          &middot; Hover to inspect, click chart to set Target Vol
        {/if}
      </span>
    </div>
    <div class="legend" role="group" aria-label="Toggle chart curves">
      <button type="button" class="legend-btn" class:off={!showEf} aria-pressed={showEf} onclick={() => (showEf = !showEf)}>
        <i class="line ef"></i>Efficient Frontier
      </button>
      <button type="button" class="legend-btn" class:off={!showLend} aria-pressed={showLend} onclick={() => (showLend = !showLend)}>
        <i class="line lend"></i>Lending CML
      </button>
      <button type="button" class="legend-btn" class:off={!showBorrow} aria-pressed={showBorrow} onclick={() => (showBorrow = !showBorrow)}>
        <i class="line borrow"></i>Borrowing CML
      </button>
      <button type="button" class="legend-btn" class:off={!showKelly} aria-pressed={showKelly} onclick={() => (showKelly = !showKelly)}>
        <i class="line kelly"></i>Kelly Growth (Geometric)
      </button>
    </div>
  </div>

  <div class="chart-stage">
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <svg
      bind:this={svgEl}
      viewBox={`0 0 ${W} ${H}`}
      class="cml-svg"
      class:clickable={isClickable}
      role="img"
      aria-label="Interactive efficient frontier, capital market line, and Kelly growth curve"
      onpointermove={handlePointerMove}
      onpointerleave={() => (hover = null)}
      onclick={handleClick}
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

      {#if showEf && frontierPath}
        <path d={frontierPath} class="curve-ef" />
      {/if}
      {#if showLend && lendPath}
        <path d={lendPath} class="curve-lend" />
      {/if}
      {#if showBorrow && borrowPath}
        <path d={borrowPath} class="curve-borrow" />
      {/if}
      {#if showKelly && kellyPath}
        <path d={kellyPath} class="curve-kelly" />
      {/if}

      <!-- Live crosshair while scrubbing curves -->
      {#if hover?.kind === 'scrub'}
        {@const isBorrow = hover.point.leverage > 1.0001}
        <line x1={hover.x} y1={TOP} x2={hover.x} y2={BOTTOM} class="crosshair" />
        {#if (isBorrow && showBorrow) || (!isBorrow && showLend)}
          <circle cx={hover.x} cy={hover.cmlY} r="7" class={isBorrow ? 'halo-borrow' : 'halo-lend'} />
          <circle cx={hover.x} cy={hover.cmlY} r="4" class={isBorrow ? 'scrub-borrow' : 'scrub-lend'} />
        {/if}
        {#if showKelly}
          <circle cx={hover.x} cy={hover.kellyY} r="7" class="halo-kelly" />
          <circle cx={hover.x} cy={hover.kellyY} r="4" class="scrub-kelly" />
        {/if}
      {/if}

      <!-- Individual assets -->
      {#each labeledAssets as item (item.a.ticker)}
        {@const active = hover?.kind === 'asset' && hover.asset.ticker === item.a.ticker}
        <g>
          {#if active}
            <circle cx={item.x} cy={item.y} r="9" class="halo-asset" />
          {/if}
          <circle cx={item.x} cy={item.y} r={active ? 5.5 : 4} class="pt-asset" class:active />
          <text x={item.x + 8} y={item.ly} class="asset-lbl" class:active>{item.a.ticker}</text>
        </g>
      {/each}

      <!-- Cash (Rf) anchor -->
      {#if hover?.kind === 'cash'}
        <circle cx={cashPos.x} cy={cashPos.y} r="9" class="halo-asset" />
      {/if}
      <circle cx={cashPos.x} cy={cashPos.y} r={hover?.kind === 'cash' ? 6 : 4.5} class="pt-rf" />
      <text x={cashPos.x + 9} y={cashPos.y + 15} class="rf-lbl">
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
        {#if showKelly && peakPos && result.kelly_peak}
          {@const kp = result.kelly_peak}
          {@const active = hover?.kind === 'kelly'}
          <line x1={peakPos.x} y1={peakPos.y} x2={peakPos.x} y2={peakPos.cmlY} class="drop-line" />
          {#if active}
            <circle cx={peakPos.x} cy={peakPos.y} r="11" class="halo-kelly" />
          {/if}
          <polygon
            points={`${peakPos.x},${peakPos.y - (active ? 8.5 : 7)} ${peakPos.x + (active ? 8.5 : 7)},${peakPos.y} ${peakPos.x},${peakPos.y + (active ? 8.5 : 7)} ${peakPos.x - (active ? 8.5 : 7)},${peakPos.y}`}
            class="pt-peak"
          />
          <text x={peakPos.x + 10} y={peakPos.y + 16} class="lbl-peak">
            Kelly Peak ({kp.leverage.toFixed(2)}x &middot; g {formatPct(kp.kelly_growth)})
          </text>
        {/if}

        <!-- Tangency Portfolio marker & callout -->
        {#if hover?.kind === 'tangency'}
          <circle cx={tanPos.x} cy={tanPos.y} r="11.5" class="halo-tan" />
        {/if}
        <circle cx={tanPos.x} cy={tanPos.y} r={hover?.kind === 'tangency' ? 7.5 : 6.5} class="pt-tan" />
        <text x={tanPos.x} y={tanPos.y - 12} text-anchor="middle" class="lbl-tan">
          Tangency ({formatPct(result.tangency.expected_return)} / {formatPct(result.tangency.volatility, 0)})
        </text>

        <!-- Target Portfolio marker & callout -->
        {#if showDistinctTarget}
          {#if hover?.kind === 'target'}
            <circle cx={tgtPos.x} cy={tgtPos.y} r="11" class="halo-lend" />
          {/if}
          <circle cx={tgtPos.x} cy={tgtPos.y} r={hover?.kind === 'target' ? 7.2 : 6} class="pt-tgt" />
          <text x={tgtPos.x - 8} y={tgtPos.y - 12} text-anchor="end" class="lbl-tgt">
            Target ({formatPct(result.target.expected_return)} @ {formatPct(result.target.volatility, 0)})
          </text>
        {/if}
      {/if}
    </svg>

    {#if hover && tooltipPos}
      <div
        class="tooltip"
        class:flip-left={tooltipPos.flipLeft}
        style={`left: ${tooltipPos.leftPct.toFixed(2)}%; top: ${tooltipPos.topPct.toFixed(2)}%;`}
      >
        {#if hover.kind === 'asset'}
          {@const alloc = allocByTicker.get(hover.asset.ticker)}
          <div class="tt-head">
            <strong>{hover.asset.ticker}</strong>
            <span class="tt-tag">Stock</span>
          </div>
          <div class="tt-grid">
            <span>Expected &mu;</span><strong>{formatPct(hover.asset.expected_return, 1, true)}</strong>
            <span>Volatility &sigma;</span><strong>{formatPct(hover.asset.volatility, 1)}</strong>
            {#if alloc}
              <span>Tangency wt</span><strong>{formatPct(alloc.tangency, 1)}</strong>
              <span>Target wt</span><strong>{formatPct(alloc.target, 1)}</strong>
            {/if}
          </div>
          {#if onOpenTicker}
            <div class="tt-hint">Click to open {hover.asset.ticker} valuation</div>
          {/if}
        {:else if hover.kind === 'cash'}
          <div class="tt-head">
            <strong>Risk-Free Cash</strong>
            <span class="tt-tag">0% Vol</span>
          </div>
          <div class="tt-grid">
            <span>Return (R<sub>f</sub>)</span><strong>{formatPct(riskFreeRate, 2)}</strong>
            <span>Allocation</span><strong>100% cash</strong>
          </div>
          {#if onSelectTargetVol && !result.all_cash_reason}
            <div class="tt-hint">Click to set Target Vol = 0%</div>
          {/if}
        {:else if hover.kind === 'tangency'}
          <div class="tt-head">
            <strong class="c-tan">Tangency Portfolio</strong>
            <span class="tt-tag">Max Sharpe</span>
          </div>
          <div class="tt-grid">
            <span>Expected &mu;</span><strong>{formatPct(result.tangency.expected_return, 1)}</strong>
            <span>Volatility &sigma;</span><strong>{formatPct(result.tangency.volatility, 1)}</strong>
            <span>Sharpe</span><strong>{result.tangency.sharpe_ratio.toFixed(2)}</strong>
          </div>
          {#if topTangencyWeights.length > 0}
            <div class="tt-weights">
              {#each topTangencyWeights as w (w.ticker)}
                <span>{w.ticker} {formatPct(w.tangency_weight, 0)}</span>
              {/each}
            </div>
          {/if}
          {#if onSelectTargetVol}
            <div class="tt-hint">Click to set Target Vol = {toTargetVolPct(result.tangency.volatility)}% (100% equity)</div>
          {/if}
        {:else if hover.kind === 'target'}
          <div class="tt-head">
            <strong class="c-lend">Target Portfolio</strong>
            <span class="tt-tag">{formatPct(result.risky_weight, 0)} equity</span>
          </div>
          <div class="tt-grid">
            <span>Expected &mu;</span><strong>{formatPct(result.target.expected_return, 1)}</strong>
            <span>Volatility &sigma;</span><strong>{formatPct(result.target.volatility, 1)}</strong>
            <span>Sharpe</span><strong>{result.target.sharpe_ratio.toFixed(2)}</strong>
            <span>Cash</span><strong>{formatPct(result.cash_weight, 1)}</strong>
          </div>
          {#if topTargetWeights.length > 0}
            <div class="tt-weights">
              {#each topTargetWeights as w (w.ticker)}
                <span>{w.ticker} {formatPct(w.target_weight, 0)}</span>
              {/each}
            </div>
          {/if}
        {:else if hover.kind === 'kelly'}
          {@const kp = hover.point}
          <div class="tt-head">
            <strong class="c-kelly">Kelly Peak</strong>
            <span class="tt-tag">{kp.leverage.toFixed(2)}x</span>
          </div>
          <div class="tt-grid">
            <span>Kelly Growth g</span><strong class="c-kelly">{formatPct(kp.kelly_growth, 2)}</strong>
            <span>Arithmetic &mu;</span><strong>{formatPct(kp.arithmetic_return, 1)}</strong>
            <span>Volatility &sigma;</span><strong>{formatPct(kp.volatility, 1)}</strong>
          </div>
          {#if onSelectTargetVol}
            <div class="tt-hint">
              Click to set Target Vol = {toTargetVolPct(kp.volatility)}%{kp.leverage > 1.005 ? ' (capped at 100% equity)' : ''}
            </div>
          {/if}
        {:else if hover.kind === 'scrub'}
          {@const p = hover.point}
          {@const isBorrow = p.leverage > 1.0001}
          {@const clickedVol = toTargetVolPct(p.volatility)}
          <div class="tt-head">
            <strong class={isBorrow ? 'c-borrow' : 'c-lend'}>
              {isBorrow ? 'Borrowing CML' : 'Lending CML'}
            </strong>
            <span class="tt-tag">&sigma; {formatPct(p.volatility, 1)}</span>
          </div>
          <div class="tt-grid">
            <span>Mix</span>
            <strong>
              {#if isBorrow}
                {p.leverage.toFixed(2)}x ({formatPct(p.leverage - 1, 0)} margin)
              {:else}
                {formatPct(p.leverage, 0)} eq / {formatPct(1 - p.leverage, 0)} cash
              {/if}
            </strong>
            <span>Expected &mu;</span><strong>{formatPct(p.arithmetic_return, 2)}</strong>
            <span>Kelly Growth g</span><strong class="c-kelly">{formatPct(p.kelly_growth, 2)}</strong>
          </div>
          {#if onSelectTargetVol}
            <div class="tt-hint">
              Click to set Target Vol = {clickedVol}%{isBorrow ? ' (100% equity)' : ''}
            </div>
          {/if}
        {/if}
      </div>
    {/if}
  </div>
</div>

<style>
  .chart-stage { position: relative; }
  .cml-svg { width: 100%; height: auto; display: block; touch-action: none; user-select: none; }
  .cml-svg.clickable { cursor: pointer; }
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

  .crosshair { stroke: rgba(226, 232, 240, 0.38); stroke-width: 1; stroke-dasharray: 3 3; pointer-events: none; }
  .halo-lend { fill: rgba(56, 189, 248, 0.22); pointer-events: none; }
  .halo-borrow { fill: rgba(244, 63, 94, 0.22); pointer-events: none; }
  .halo-kelly { fill: rgba(16, 185, 129, 0.24); pointer-events: none; }
  .halo-tan { fill: rgba(251, 191, 36, 0.24); pointer-events: none; }
  .halo-asset { fill: rgba(226, 232, 240, 0.18); pointer-events: none; }
  .scrub-lend { fill: #38bdf8; stroke: #0b101b; stroke-width: 1.8; pointer-events: none; }
  .scrub-borrow { fill: #f43f5e; stroke: #0b101b; stroke-width: 1.8; pointer-events: none; }
  .scrub-kelly { fill: #34d399; stroke: #0b101b; stroke-width: 1.8; pointer-events: none; }

  .drop-line { stroke: #94a3b8; stroke-width: 1.25; stroke-dasharray: 2 3; opacity: 0.75; }
  .tgt-guide { stroke: #38bdf8; stroke-width: 1.2; stroke-dasharray: 2 4; opacity: 0.45; }

  .pt-asset { fill: #94a3b8; stroke: #0f1623; stroke-width: 1.5; transition: r 0.1s ease; }
  .pt-asset.active { fill: #e2e8f0; }
  .pt-rf { fill: #e2e8f0; stroke: #0f1623; stroke-width: 1.5; }
  .pt-tan { fill: #fbbf24; stroke: #0f1623; stroke-width: 2; }
  .pt-tgt { fill: #ffffff; stroke: #38bdf8; stroke-width: 2.6; }
  .pt-peak { fill: #34d399; stroke: #0f1623; stroke-width: 1.8; }

  .asset-lbl { fill: #cbd5e1; font-size: 10.5px; font-weight: 600; paint-order: stroke; stroke: #0b101b; stroke-width: 3px; }
  .asset-lbl.active { fill: #ffffff; }
  .rf-lbl { fill: #cbd5e1; font-size: 10.5px; font-weight: 500; paint-order: stroke; stroke: #0b101b; stroke-width: 3px; }
  .lbl-tan { fill: #fde68a; font-size: 11px; font-weight: 600; paint-order: stroke; stroke: #0b101b; stroke-width: 3.5px; }
  .lbl-tgt { fill: #e0f2fe; font-size: 11px; font-weight: 600; paint-order: stroke; stroke: #0b101b; stroke-width: 3.5px; }
  .lbl-peak { fill: #6ee7b7; font-size: 11px; font-weight: 600; paint-order: stroke; stroke: #0b101b; stroke-width: 3.5px; }
  .cash-note { fill: #fde047; font-size: 11.5px; font-weight: 500; }

  .legend { display: flex; gap: 0.35rem; font-size: 0.76rem; flex-wrap: wrap; align-items: center; }
  .legend-btn {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    padding: 0.22rem 0.5rem;
    border-radius: 6px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--muted);
    font-size: 0.76rem;
    cursor: pointer;
    transition: opacity 0.12s ease, background 0.12s ease, border-color 0.12s ease;
  }
  .legend-btn:hover { background: rgba(148, 163, 184, 0.1); color: var(--text); }
  .legend-btn.off { opacity: 0.38; text-decoration: line-through; }
  .line { display: inline-block; width: 14px; height: 3px; border-radius: 2px; }
  .line.ef { background: #cbd5e1; opacity: 0.55; }
  .line.lend { background: #38bdf8; }
  .line.borrow { background: repeating-linear-gradient(90deg, #f43f5e 0 5px, transparent 5px 8px); }
  .line.kelly { background: #10b981; }

  .tooltip {
    position: absolute;
    pointer-events: none;
    z-index: 10;
    min-width: 196px;
    max-width: 248px;
    padding: 0.55rem 0.7rem;
    border-radius: 8px;
    background: rgba(11, 16, 27, 0.94);
    border: 1px solid rgba(148, 163, 184, 0.28);
    box-shadow: 0 10px 26px rgba(0, 0, 0, 0.48);
    backdrop-filter: blur(6px);
    font-size: 0.76rem;
    color: var(--text);
    transform: translate(14px, -50%);
  }
  .tooltip.flip-left { transform: translate(calc(-100% - 14px), -50%); }
  .tt-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.5rem;
    margin-bottom: 0.35rem;
    padding-bottom: 0.3rem;
    border-bottom: 1px solid rgba(148, 163, 184, 0.16);
  }
  .tt-tag {
    font-size: 0.68rem;
    padding: 0.08rem 0.38rem;
    border-radius: 999px;
    background: rgba(148, 163, 184, 0.14);
    color: #cbd5e1;
    font-variant-numeric: tabular-nums;
  }
  .tt-grid {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 0.18rem 0.85rem;
    font-variant-numeric: tabular-nums;
  }
  .tt-grid span { color: var(--muted); }
  .tt-grid strong { text-align: right; font-weight: 600; }
  .tt-weights {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem 0.5rem;
    margin-top: 0.38rem;
    padding-top: 0.32rem;
    border-top: 1px solid rgba(148, 163, 184, 0.14);
    color: #cbd5e1;
    font-size: 0.71rem;
    font-variant-numeric: tabular-nums;
  }
  .tt-hint {
    margin-top: 0.38rem;
    padding-top: 0.3rem;
    border-top: 1px solid rgba(148, 163, 184, 0.14);
    color: #94a3b8;
    font-size: 0.69rem;
  }
  .c-tan { color: #fde68a; }
  .c-lend { color: #7dd3fc; }
  .c-borrow { color: #fda4af; }
  .c-kelly { color: #6ee7b7; }
</style>
