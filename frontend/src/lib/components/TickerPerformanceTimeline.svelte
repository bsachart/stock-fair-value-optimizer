<script lang="ts">
  import type { ComparisonResult } from '$lib/types';
  import {
    Card,
    CardContent,
    CardHeader,
    CardTitle,
  } from '$lib/components/ui/card';
  import * as Dialog from '$lib/components/ui/dialog';
  import { Badge } from '$lib/components/ui/badge';
  import { cn } from '$lib/utils';

  let {
    comparisons = [],
    ticker = '',
  }: {
    comparisons: ComparisonResult[];
    ticker: string;
  } = $props();

  /**
   * Groups comparison data by filing date and plots predicted vs actual
   * for each model on a simple inline chart built with SVG.
   *
   * This avoids a heavy charting dependency while still providing a clear
   * visual timeline per the spec requirement (FR-009).
   */

  function formatPct(val: number | null): string {
    if (val === null) return '—';
    const pct = val * 100;
    const sign = pct > 0 ? '+' : '';
    return `${sign}${pct.toFixed(2)}%`;
  }

  function deltaColor(error: number | null): string {
    if (error === null) return 'text-muted-foreground';
    const absPct = Math.abs(error) * 100;
    if (absPct < 1) return 'text-emerald-600 dark:text-emerald-400';
    if (absPct < 3) return 'text-amber-600 dark:text-amber-400';
    return 'text-rose-600 dark:text-rose-400';
  }

  let selectedReasoningCell = $state<ComparisonResult | null>(null);

  /** Unique models present in the data */
  const models = $derived(
    Array.from(new Set(comparisons.map((c) => c.model))).sort(),
  );

  /** Unique filing dates (sorted ascending for timeline) */
  const filingDates = $derived(
    Array.from(new Set(comparisons.map((c) => c.filing_date))).sort(),
  );

  /** Color palette for models */
  const modelColors = [
    'bg-blue-500',
    'bg-violet-500',
    'bg-amber-500',
    'bg-emerald-500',
    'bg-rose-500',
    'bg-cyan-500',
    'bg-pink-500',
    'bg-lime-500',
  ];

  const dotColors = [
    'fill-blue-500',
    'fill-violet-500',
    'fill-amber-500',
    'fill-emerald-500',
    'fill-rose-500',
    'fill-cyan-500',
    'fill-pink-500',
    'fill-lime-500',
  ];

  const lineColors = [
    'stroke-blue-500',
    'stroke-violet-500',
    'stroke-amber-500',
    'stroke-emerald-500',
    'stroke-rose-500',
    'stroke-cyan-500',
    'stroke-pink-500',
    'stroke-lime-500',
  ];

  /** All return values (actual + predicted) for computing Y-axis scale */
  const allValues = $derived(
    comparisons
      .flatMap((c) => [c.predicted_t1d_return, c.actual_t1d_return])
      .filter((v): v is number => v !== null),
  );

  const yMin = $derived(allValues.length > 0 ? Math.min(...allValues) : -0.05);
  const yMax = $derived(allValues.length > 0 ? Math.max(...allValues) : 0.05);
  const yRange = $derived(Math.max(yMax - yMin, 0.01)); // prevent zero range

  const chartWidth = 600;
  const chartHeight = 200;
  const padding = { top: 20, right: 20, bottom: 30, left: 50 };
  const plotWidth = chartWidth - padding.left - padding.right;
  const plotHeight = chartHeight - padding.top - padding.bottom;

  function xPos(dateIndex: number): number {
    if (filingDates.length <= 1) return padding.left + plotWidth / 2;
    return padding.left + (dateIndex / (filingDates.length - 1)) * plotWidth;
  }

  function yPos(value: number): number {
    return padding.top + plotHeight - ((value - yMin) / yRange) * plotHeight;
  }

  /** Build path data for a model's predicted line */
  function modelPath(model: string): string {
    const points = filingDates
      .map((date, i) => {
        const c = comparisons.find(
          (x) => x.model === model && x.filing_date === date,
        );
        if (!c) return null;
        return `${xPos(i)},${yPos(c.predicted_t1d_return)}`;
      })
      .filter(Boolean);
    if (points.length === 0) return '';
    return `M ${points.join(' L ')}`;
  }

  /** Build path for actual returns (ground truth line) */
  const actualPath = $derived(() => {
    const points = filingDates
      .map((date, i) => {
        const c = comparisons.find(
          (x) => x.filing_date === date && x.actual_t1d_return !== null,
        );
        if (!c || c.actual_t1d_return === null) return null;
        return `${xPos(i)},${yPos(c.actual_t1d_return)}`;
      })
      .filter(Boolean);
    if (points.length === 0) return '';
    return `M ${points.join(' L ')}`;
  });
</script>

<Card>
  <CardHeader class="pb-3">
    <div class="flex items-center justify-between">
      <CardTitle class="text-lg">
        {ticker} — Predictions vs. Actual (T+1 Day)
      </CardTitle>
      <div class="flex flex-wrap gap-2">
        {#each models as model, i}
          <div class="flex items-center gap-1.5">
            <span
              class="block h-2.5 w-2.5 rounded-full {modelColors[
                i % modelColors.length
              ]}"
            ></span>
            <span
              class="text-xs text-muted-foreground truncate max-w-[120px]"
              title={model}
            >
              {model.split('/').pop()}
            </span>
          </div>
        {/each}
        <div class="flex items-center gap-1.5">
          <span class="block h-2.5 w-2.5 rounded-full bg-foreground/70"></span>
          <span class="text-xs text-muted-foreground">Actual</span>
        </div>
      </div>
    </div>
  </CardHeader>
  <CardContent>
    {#if comparisons.length === 0}
      <div
        class="flex items-center justify-center h-48 text-muted-foreground text-sm"
      >
        No comparison data for this ticker.
      </div>
    {:else}
      <div class="w-full overflow-x-auto">
        <svg
          viewBox="0 0 {chartWidth} {chartHeight}"
          class="w-full h-auto min-w-[400px]"
          preserveAspectRatio="xMidYMid meet"
        >
          <!-- Zero line -->
          {#if yMin <= 0 && yMax >= 0}
            <line
              x1={padding.left}
              y1={yPos(0)}
              x2={padding.left + plotWidth}
              y2={yPos(0)}
              class="stroke-border"
              stroke-width="1"
              stroke-dasharray="4 2"
            />
          {/if}

          <!-- Y-axis labels -->
          {#each [yMin, (yMin + yMax) / 2, yMax] as tick}
            <text
              x={padding.left - 8}
              y={yPos(tick) + 3}
              class="fill-muted-foreground text-[10px]"
              text-anchor="end"
            >
              {(tick * 100).toFixed(1)}%
            </text>
          {/each}

          <!-- X-axis date labels -->
          {#each filingDates as date, i}
            <text
              x={xPos(i)}
              y={chartHeight - 5}
              class="fill-muted-foreground text-[9px]"
              text-anchor="middle"
            >
              {date.slice(5)}
            </text>
          {/each}

          <!-- Actual return line (ground truth) -->
          {#if actualPath()}
            <path
              d={actualPath()}
              fill="none"
              class="stroke-foreground/60"
              stroke-width="2.5"
              stroke-dasharray="6 3"
            />
          {/if}

          <!-- Model prediction lines -->
          {#each models as model, i}
            {@const path = modelPath(model)}
            {#if path}
              <path
                d={path}
                fill="none"
                class={lineColors[i % lineColors.length]}
                stroke-width="2"
              />
            {/if}
            <!-- Dots for each data point -->
            {#each filingDates as date, j}
              {@const c = comparisons.find(
                (x) => x.model === model && x.filing_date === date,
              )}
              {#if c}
                <circle
                  cx={xPos(j)}
                  cy={yPos(c.predicted_t1d_return)}
                  r="4"
                  class={dotColors[i % dotColors.length]}
                />
              {/if}
            {/each}
          {/each}

          <!-- Actual return dots -->
          {#each filingDates as date, i}
            {@const c = comparisons.find(
              (x) => x.filing_date === date && x.actual_t1d_return !== null,
            )}
            {#if c && c.actual_t1d_return !== null}
              <circle
                cx={xPos(i)}
                cy={yPos(c.actual_t1d_return)}
                r="4"
                class="fill-foreground/70"
              />
            {/if}
          {/each}
        </svg>
      </div>

      <!-- Data table below chart -->
      <div class="mt-4 overflow-x-auto">
        <table class="w-full text-xs">
          <thead>
            <tr class="border-b text-muted-foreground">
              <th class="text-left py-1.5 pr-3">Date</th>
              <th class="text-right py-1.5 px-2">Actual</th>
              {#each models as model}
                <th
                  class="text-right py-1.5 px-2 truncate max-w-[100px]"
                  title={model}
                >
                  {model.split('/').pop()}
                </th>
              {/each}
            </tr>
          </thead>
          <tbody>
            {#each filingDates as date}
              <tr class="border-b border-border/50">
                <td class="py-1.5 pr-3 font-mono">{date}</td>
                <td class="text-right py-1.5 px-2 font-mono font-bold">
                  {formatPct(
                    comparisons.find((c) => c.filing_date === date)
                      ?.actual_t1d_return ?? null,
                  )}
                </td>
                {#each models as model}
                  {@const c = comparisons.find(
                    (x) => x.model === model && x.filing_date === date,
                  )}
                  <td class="text-right py-1.5 px-2 font-mono">
                    {#if c}
                      <button
                        class={cn(
                          'cursor-pointer hover:underline underline-offset-4 decoration-dashed outline-none',
                          deltaColor(c.error_t1d),
                        )}
                        onclick={() => {
                          selectedReasoningCell = c;
                        }}
                        title="Click to view reasoning"
                      >
                        {formatPct(c.predicted_t1d_return)}
                      </button>
                    {:else}
                      —
                    {/if}
                  </td>
                {/each}
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
  </CardContent>
</Card>

<Dialog.Root
  open={selectedReasoningCell !== null}
  onOpenChange={(v) => {
    if (!v) selectedReasoningCell = null;
  }}
>
  <Dialog.Content class="sm:max-w-[500px]">
    <Dialog.Header>
      <Dialog.Title>Prediction Details</Dialog.Title>
      <Dialog.Description>
        {selectedReasoningCell?.model.split('/').pop()} on {selectedReasoningCell?.filing_date}
      </Dialog.Description>
    </Dialog.Header>
    <div class="py-4 space-y-4">
      <div
        class="grid grid-cols-2 gap-4 text-sm font-mono text-muted-foreground p-3 border rounded-md bg-muted/10"
      >
        <div>
          <span class="mr-2">Predicted T+1:</span>
          <span class="text-foreground"
            >{formatPct(
              selectedReasoningCell?.predicted_t1d_return ?? null,
            )}</span
          >
        </div>
        <div>
          <span class="mr-2">Actual T+1:</span>
          <span class="text-foreground"
            >{formatPct(selectedReasoningCell?.actual_t1d_return ?? null)}</span
          >
        </div>
        <div class="col-span-2">
          <span class="mr-2">Prediction Error:</span>
          <span
            class={cn(
              'font-bold tabular-nums',
              deltaColor(selectedReasoningCell?.error_t1d ?? null),
            )}
          >
            {formatPct(selectedReasoningCell?.error_t1d ?? null)}
          </span>
        </div>
      </div>
      <div class="space-y-2">
        <h4 class="text-sm font-semibold">Agent Reasoning</h4>
        <div
          class="text-sm text-foreground leading-relaxed whitespace-pre-wrap max-h-60 overflow-y-auto border rounded-md p-3 bg-muted/5"
        >
          {selectedReasoningCell?.reasoning ||
            'No reasoning provided for this prediction.'}
        </div>
      </div>
    </div>
  </Dialog.Content>
</Dialog.Root>
