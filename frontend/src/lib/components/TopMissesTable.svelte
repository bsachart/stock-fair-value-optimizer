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
  import { Badge } from '$lib/components/ui/badge';
  import { Loader2, AlertTriangle } from 'lucide-svelte';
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
</script>

<Card class="border-l-4 border-l-rose-500">
  <CardHeader>
    <CardTitle class="flex items-center gap-2 text-lg">
      <AlertTriangle class="h-5 w-5 text-rose-500" />
      Top Misses — {modelShort}
    </CardTitle>
    <CardDescription>
      Predictions with the highest absolute error (T+1 Day).
    </CardDescription>
  </CardHeader>
  <CardContent>
    {#if loading}
      <div class="flex justify-center py-8">
        <Loader2 class="h-8 w-8 animate-spin text-muted-foreground" />
      </div>
    {:else if comparisons.length === 0}
      <p class="text-sm text-muted-foreground py-4">
        No miss data available for this model.
      </p>
    {:else}
      <Table.Root>
        <Table.Header>
          <Table.Row>
            <Table.Head>Ticker</Table.Head>
            <Table.Head>Date</Table.Head>
            <Table.Head class="text-right">Predicted</Table.Head>
            <Table.Head class="text-right">Actual</Table.Head>
            <Table.Head class="text-right">Error</Table.Head>
          </Table.Row>
        </Table.Header>
        <Table.Body>
          {#each comparisons as c}
            <Table.Row>
              <Table.Cell>
                <Badge variant="outline" class="font-mono">{c.ticker}</Badge>
              </Table.Cell>
              <Table.Cell class="font-mono text-xs">{c.filing_date}</Table.Cell>
              <Table.Cell class="text-right font-mono text-sm">
                {formatPct(c.predicted_t1d_return)}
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
            {#if c.reasoning}
              <Table.Row class="bg-muted/30">
                <Table.Cell
                  colspan={5}
                  class="text-xs italic text-muted-foreground py-2 px-4"
                >
                  <span class="font-bold not-italic mr-1">Reasoning:</span>
                  {c.reasoning}
                </Table.Cell>
              </Table.Row>
            {/if}
          {/each}
        </Table.Body>
      </Table.Root>
    {/if}
  </CardContent>
</Card>
