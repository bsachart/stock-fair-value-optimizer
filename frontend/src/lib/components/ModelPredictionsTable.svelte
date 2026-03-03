<script lang="ts">
  import type { ComparisonResult } from '$lib/types';
  import {
    Card,
    CardContent,
    CardHeader,
    CardTitle,
    CardDescription,
  } from '$lib/components/ui/card';
  import * as Table from '$lib/components/ui/table';
  import * as Dialog from '$lib/components/ui/dialog';
  import { Badge } from '$lib/components/ui/badge';
  import { LoaderCircle, List, ArrowUpDown } from 'lucide-svelte';
  import { cn } from '$lib/utils';

  let {
    comparisons = [],
    model = '',
    loading = false,
  }: {
    comparisons: ComparisonResult[];
    model: string;
    loading: boolean;
  } = $props();

  function formatPct(val: number | null): string {
    if (val === null) return '—';
    const pct = val * 100;
    const sign = pct > 0 ? '+' : '';
    return `${sign}${pct.toFixed(2)}%`;
  }

  function errorSeverity(error: number | null): string {
    if (error === null) return '';
    const absPct = Math.abs(error) * 100;
    if (absPct < 1) return 'text-emerald-600 dark:text-emerald-400';
    if (absPct < 3) return 'text-amber-600 dark:text-amber-400';
    return 'text-rose-600 dark:text-rose-400';
  }

  const modelShort = $derived(model.split('/').pop() ?? model);
  let selectedReasoningCell = $state<ComparisonResult | null>(null);

  type SortKey = 'ticker' | 'filing_date' | 'predicted' | 'actual' | 'error';
  let sortKey = $state<SortKey>('filing_date');
  let sortDir = $state<'asc' | 'desc'>('desc');

  function toggleSort(key: SortKey) {
    if (sortKey === key) {
      sortDir = sortDir === 'asc' ? 'desc' : 'asc';
    } else {
      sortKey = key;
      sortDir = 'desc';
    }
  }

  const sortedComparisons = $derived(
    [...comparisons].sort((a, b) => {
      let valA: any;
      let valB: any;

      switch (sortKey) {
        case 'ticker':
          valA = a.ticker;
          valB = b.ticker;
          break;
        case 'filing_date':
          valA = new Date(a.filing_date).getTime();
          valB = new Date(b.filing_date).getTime();
          break;
        case 'predicted':
          valA = a.predicted_t1d_return ?? -Infinity;
          valB = b.predicted_t1d_return ?? -Infinity;
          break;
        case 'actual':
          valA = a.actual_t1d_return ?? -Infinity;
          valB = b.actual_t1d_return ?? -Infinity;
          break;
        case 'error':
          valA = Math.abs(a.error_t1d ?? -Infinity);
          valB = Math.abs(b.error_t1d ?? -Infinity);
          break;
      }

      if (valA < valB) return sortDir === 'asc' ? -1 : 1;
      if (valA > valB) return sortDir === 'asc' ? 1 : -1;
      return 0;
    }),
  );
</script>

<Card class="border-l-4 border-l-blue-500">
  <CardHeader>
    <CardTitle class="flex items-center gap-2 text-lg">
      <List class="h-5 w-5 text-blue-500" />
      Model Predictions — {modelShort}
    </CardTitle>
    <CardDescription>All predictions for the selected model.</CardDescription>
  </CardHeader>
  <CardContent>
    {#if loading}
      <div class="flex justify-center py-8">
        <LoaderCircle class="h-8 w-8 animate-spin text-muted-foreground" />
      </div>
    {:else if comparisons.length === 0}
      <p class="text-sm text-muted-foreground py-4">
        No predictions available for this model.
      </p>
    {:else}
      <Table.Root>
        <Table.Header>
          <Table.Row>
            {#each [{ key: 'ticker', label: 'Ticker', align: '' }, { key: 'filing_date', label: 'Date', align: '' }, { key: 'predicted', label: 'Predicted', align: 'text-right' }, { key: 'actual', label: 'Actual', align: 'text-right' }, { key: 'error', label: 'Error', align: 'text-right' }] as col}
              <Table.Head class={col.align}>
                <button
                  class="inline-flex items-center gap-1.5 cursor-pointer select-none hover:text-foreground transition-colors outline-none"
                  onclick={() => toggleSort(col.key as SortKey)}
                >
                  {col.label}
                  <ArrowUpDown
                    class="h-3.5 w-3.5 {sortKey === col.key
                      ? 'text-foreground'
                      : 'text-muted-foreground/50'}"
                  />
                </button>
              </Table.Head>
            {/each}
          </Table.Row>
        </Table.Header>
        <Table.Body>
          {#each sortedComparisons as c}
            <Table.Row>
              <Table.Cell>
                <Badge variant="outline" class="font-mono">{c.ticker}</Badge>
              </Table.Cell>
              <Table.Cell class="font-mono text-xs">{c.filing_date}</Table.Cell>
              <Table.Cell class="text-right font-mono text-sm">
                <button
                  class="cursor-pointer hover:underline underline-offset-4 decoration-dashed outline-none {errorSeverity(
                    c.error_t1d,
                  )
                    ? ''
                    : 'text-foreground'}"
                  onclick={() => {
                    selectedReasoningCell = c;
                  }}
                  title="Click to view reasoning"
                >
                  {formatPct(c.predicted_t1d_return)}
                </button>
              </Table.Cell>
              <Table.Cell class="text-right font-mono text-sm">
                {formatPct(c.actual_t1d_return)}
              </Table.Cell>
              <Table.Cell class="text-right font-mono text-sm font-bold">
                <span class={errorSeverity(c.error_t1d)}>
                  {formatPct(c.error_t1d)}
                </span>
              </Table.Cell>
            </Table.Row>
          {/each}
        </Table.Body>
      </Table.Root>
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
              errorSeverity(selectedReasoningCell?.error_t1d ?? null),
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
