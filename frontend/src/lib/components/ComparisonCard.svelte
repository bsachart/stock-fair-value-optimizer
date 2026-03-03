<script lang="ts">
  import type {
    PredictionResult,
    FilingRecord,
    ComparisonRunResult,
    PromptRecord,
    ComparisonPair,
  } from '$lib/types';
  import {
    Card,
    CardContent,
    CardHeader,
    CardTitle,
    CardDescription,
  } from '$lib/components/ui/card';
  import { Badge } from '$lib/components/ui/badge';
  import { Button } from '$lib/components/ui/button';
  import { cn } from '$lib/utils';
  import { ChevronDown, ChevronUp, Trophy } from 'lucide-svelte';

  let {
    prediction,
    filing,
    result,
    prompts = [],
  }: {
    prediction?: PredictionResult;
    filing?: FilingRecord | null;
    result?: ComparisonRunResult;
    prompts?: PromptRecord[];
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
    if (absPct < 1.5)
      return 'text-emerald-600 dark:text-emerald-400 bg-emerald-50 dark:bg-emerald-500/10';
    if (absPct < 3.5)
      return 'text-amber-600 dark:text-amber-400 bg-amber-50 dark:bg-amber-500/10';
    return 'text-rose-600 dark:text-rose-400 bg-rose-50 dark:bg-rose-500/10';
  }

  // --- SINGLE MODE STATE ---
  const actual_t1d = $derived(filing?.actual_t1d_return ?? null);
  const actual_t7d = $derived(filing?.actual_t7d_return ?? null);
  const error_t1d = $derived(
    prediction && actual_t1d !== null
      ? Math.abs(prediction.predicted_t1d_return - actual_t1d)
      : null,
  );
  const error_t7d = $derived(
    prediction && actual_t7d !== null
      ? Math.abs(prediction.predicted_t7d_return - actual_t7d)
      : null,
  );
  const modelShort = $derived(
    prediction ? (prediction.model.split('/').pop() ?? prediction.model) : '',
  );

  // --- COMPARE MODE STATE ---
  const promptA = $derived(prompts.find((p) => p.id === result?.prompt_a_id));
  const promptB = $derived(prompts.find((p) => p.id === result?.prompt_b_id));

  function getBorderColorClass(err: number | null) {
    if (err === null) return 'border-l-muted';
    const e = err * 100;
    if (e < 1.5) return 'border-l-emerald-500';
    if (e < 3.5) return 'border-l-amber-500';
    return 'border-l-rose-500';
  }
</script>

{#if result && promptA && promptB}
  <!-- COMPARE MODE UI -->
  <Card class="mb-6 overflow-hidden transition-all duration-200 shadow-md">
    <CardHeader class="bg-muted/30 pb-4 border-b">
      <div class="flex items-center justify-between">
        <div>
          <CardTitle class="text-xl">Comparison Results</CardTitle>
          <CardDescription
            >Overall performance over {result.dataset_size} pairs</CardDescription
          >
        </div>
        <div class="flex gap-4">
          <div
            class="p-3 bg-background rounded border text-center min-w-[120px]"
          >
            <div
              class="text-xs text-muted-foreground uppercase tracking-wider font-semibold mb-1"
            >
              R² Score (Prompt A)
            </div>
            <div
              class="font-mono text-xl font-bold {result.prompt_a_r2_t1d !==
                null && result.prompt_a_r2_t1d > 0.5
                ? 'text-emerald-500'
                : 'text-amber-500'}"
            >
              {result.prompt_a_r2_t1d !== null
                ? result.prompt_a_r2_t1d.toFixed(3)
                : 'N/A'}
            </div>
          </div>
          <div
            class="p-3 bg-background rounded border text-center min-w-[120px]"
          >
            <div
              class="text-xs text-muted-foreground uppercase tracking-wider font-semibold mb-1"
            >
              R² Score (Prompt B)
            </div>
            <div
              class="font-mono text-xl font-bold {result.prompt_b_r2_t1d !==
                null && result.prompt_b_r2_t1d > 0.5
                ? 'text-emerald-500'
                : 'text-amber-500'}"
            >
              {result.prompt_b_r2_t1d !== null
                ? result.prompt_b_r2_t1d.toFixed(3)
                : 'N/A'}
            </div>
          </div>
        </div>
      </div>
    </CardHeader>
    <CardContent class="p-0">
      <div class="overflow-x-auto">
        <table class="w-full text-sm text-left">
          <thead class="text-xs text-muted-foreground uppercase bg-muted/20">
            <tr>
              <th class="px-6 py-3 font-medium">Filing</th>
              <th class="px-6 py-3 font-medium">Model</th>
              <th class="px-6 py-3 font-medium text-right">Actual</th>
              <th class="px-6 py-3 font-medium text-right bg-primary/5"
                >{promptA.name || 'Prompt A'} Δ</th
              >
              <th class="px-6 py-3 font-medium text-right"
                >{promptB.name || 'Prompt B'} Δ</th
              >
            </tr>
          </thead>
          <tbody class="divide-y">
            {#each result.comparisons as pair}
              <tr class="hover:bg-muted/10 transition-colors">
                <td class="px-6 py-4 whitespace-nowrap font-mono"
                  >{pair.ticker}</td
                >
                <td
                  class="px-6 py-4 whitespace-nowrap text-muted-foreground max-w-[150px] truncate"
                  title={pair.model}
                  >{pair.model.split('/').pop() || pair.model}</td
                >
                <td
                  class="px-6 py-4 whitespace-nowrap text-right font-mono font-bold tracking-tight"
                >
                  {formatPct(pair.actual_t1d_return)}
                </td>
                <td class="px-6 py-4 whitespace-nowrap text-right bg-primary/5">
                  <div class="flex items-center justify-end gap-2">
                    {#if pair.winning_prompt_id === promptA.id}
                      <Trophy class="h-3.5 w-3.5 text-amber-500" />
                    {/if}
                    <span
                      class={cn(
                        'inline-flex px-1.5 py-0.5 rounded font-mono',
                        deltaColor(pair.prompt_a_error),
                      )}
                    >
                      {formatPct(pair.prompt_a_error)}
                    </span>
                  </div>
                  <div class="text-[10px] text-muted-foreground uppercase mt-1">
                    Pred: {formatPct(pair.prompt_a_pred_t1d)}
                  </div>
                </td>
                <td class="px-6 py-4 whitespace-nowrap text-right">
                  <div class="flex items-center justify-end gap-2">
                    {#if pair.winning_prompt_id === promptB.id}
                      <Trophy class="h-3.5 w-3.5 text-amber-500" />
                    {/if}
                    <span
                      class={cn(
                        'inline-flex px-1.5 py-0.5 rounded font-mono',
                        deltaColor(pair.prompt_b_error),
                      )}
                    >
                      {formatPct(pair.prompt_b_error)}
                    </span>
                  </div>
                  <div class="text-[10px] text-muted-foreground uppercase mt-1">
                    Pred: {formatPct(pair.prompt_b_pred_t1d)}
                  </div>
                </td>
              </tr>
            {:else}
              <tr>
                <td
                  colspan="5"
                  class="px-6 py-8 text-center text-muted-foreground"
                >
                  No comparison pairs found. Run predictions with both prompts
                  on the selected filings first.
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    </CardContent>
  </Card>
{:else if prediction}
  <!-- SINGLE MODE UI -->
  <Card
    class="overflow-hidden transition-all duration-200 hover:shadow-md border-l-4 {getBorderColorClass(
      error_t1d,
    )}"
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
{/if}
