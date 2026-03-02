<script lang="ts">
  import type { PredictionResult, FilingRecord } from '$lib/types';
  import {
    Card,
    CardContent,
    CardHeader,
    CardTitle,
  } from '$lib/components/ui/card';
  import { Badge } from '$lib/components/ui/badge';
  import { Button } from '$lib/components/ui/button';
  import { cn } from '$lib/utils';
  import { ChevronDown, ChevronUp } from 'lucide-svelte';

  let {
    prediction,
    filing,
  }: {
    prediction: PredictionResult;
    filing: FilingRecord | null;
  } = $props();

  let expanded = $state(false);

  function formatPct(val: number | null | undefined): string {
    if (val === null || val === undefined) return '—';
    const pct = val * 100;
    const sign = pct > 0 ? '+' : '';
    return `${sign}${pct.toFixed(2)}%`;
  }

  function deltaColor(error: number | null): string {
    if (error === null) return '';
    const absPct = Math.abs(error) * 100;
    if (absPct < 1)
      return 'text-emerald-600 dark:text-emerald-400 bg-emerald-50 dark:bg-emerald-500/10';
    if (absPct < 3)
      return 'text-amber-600 dark:text-amber-400 bg-amber-50 dark:bg-amber-500/10';
    return 'text-rose-600 dark:text-rose-400 bg-rose-50 dark:bg-rose-500/10';
  }

  const actual_t1d = $derived(filing?.actual_t1d_return ?? null);
  const actual_t7d = $derived(filing?.actual_t7d_return ?? null);
  const error_t1d = $derived(
    actual_t1d !== null
      ? Math.abs(prediction.predicted_t1d_return - actual_t1d)
      : null,
  );
  const error_t7d = $derived(
    actual_t7d !== null
      ? Math.abs(prediction.predicted_t7d_return - actual_t7d)
      : null,
  );
  const modelShort = $derived(
    prediction.model.split('/').pop() ?? prediction.model,
  );
</script>

<Card
  class="overflow-hidden transition-all duration-200 hover:shadow-md border-l-4 {error_t1d !==
    null && error_t1d * 100 < 1
    ? 'border-l-emerald-500'
    : error_t1d !== null && error_t1d * 100 < 3
      ? 'border-l-amber-500'
      : error_t1d !== null
        ? 'border-l-rose-500'
        : 'border-l-muted'}"
>
  <CardHeader class="pb-3 pt-4 px-5">
    <div class="flex items-center justify-between">
      <div class="flex items-center gap-3">
        <Badge variant="outline" class="font-mono text-xs">
          {prediction.ticker}
        </Badge>
        <span
          class="text-sm text-muted-foreground truncate max-w-[200px]"
          title={prediction.model}
        >
          {modelShort}
        </span>
      </div>
      <div class="flex items-center gap-2">
        {#if prediction.cached}
          <Badge variant="outline" class="text-xs">Cached</Badge>
        {:else}
          <Badge variant="default" class="text-xs">New</Badge>
        {/if}
      </div>
    </div>
  </CardHeader>

  <CardContent class="px-5 pb-4 pt-0">
    <div class="grid grid-cols-3 gap-4">
      <!-- T+1 Day -->
      <div class="space-y-2">
        <div
          class="text-xs font-medium text-muted-foreground uppercase tracking-wider"
        >
          T+1 Day
        </div>
        <div class="grid grid-cols-2 gap-x-3 gap-y-1">
          <div>
            <div class="text-[10px] text-muted-foreground">Predicted</div>
            <div class="text-sm font-bold font-mono">
              {formatPct(prediction.predicted_t1d_return)}
            </div>
          </div>
          <div>
            <div class="text-[10px] text-muted-foreground">Actual</div>
            <div class="text-sm font-bold font-mono">
              {formatPct(actual_t1d)}
            </div>
          </div>
        </div>
        {#if error_t1d !== null}
          <div
            class={cn(
              'inline-flex items-center rounded-md px-2 py-0.5 text-xs font-bold font-mono',
              deltaColor(error_t1d),
            )}
          >
            Δ {formatPct(error_t1d)}
          </div>
        {:else}
          <span class="text-xs text-muted-foreground italic">Pending</span>
        {/if}
      </div>

      <!-- T+7 Day -->
      <div class="space-y-2">
        <div
          class="text-xs font-medium text-muted-foreground uppercase tracking-wider"
        >
          T+7 Day
        </div>
        <div class="grid grid-cols-2 gap-x-3 gap-y-1">
          <div>
            <div class="text-[10px] text-muted-foreground">Predicted</div>
            <div class="text-sm font-bold font-mono">
              {formatPct(prediction.predicted_t7d_return)}
            </div>
          </div>
          <div>
            <div class="text-[10px] text-muted-foreground">Actual</div>
            <div class="text-sm font-bold font-mono">
              {formatPct(actual_t7d)}
            </div>
          </div>
        </div>
        {#if error_t7d !== null}
          <div
            class={cn(
              'inline-flex items-center rounded-md px-2 py-0.5 text-xs font-bold font-mono',
              deltaColor(error_t7d),
            )}
          >
            Δ {formatPct(error_t7d)}
          </div>
        {:else}
          <span class="text-xs text-muted-foreground italic">Pending</span>
        {/if}
      </div>

      <!-- Actions -->
      <div class="flex items-end justify-end">
        <Button
          variant="ghost"
          size="sm"
          onclick={() => (expanded = !expanded)}
          class="text-xs"
        >
          {#if expanded}
            <ChevronUp class="mr-1 h-3 w-3" /> Hide Details
          {:else}
            <ChevronDown class="mr-1 h-3 w-3" /> View Details
          {/if}
        </Button>
      </div>
    </div>

    <!-- Expandable Reasoning -->
    {#if expanded}
      <div class="mt-4 pt-3 border-t">
        <div class="text-xs font-medium text-muted-foreground mb-1">
          LLM Reasoning
        </div>
        <p
          class="text-sm text-foreground/80 leading-relaxed whitespace-pre-wrap"
        >
          {prediction.reasoning || 'No reasoning provided.'}
        </p>
      </div>
    {/if}
  </CardContent>
</Card>
