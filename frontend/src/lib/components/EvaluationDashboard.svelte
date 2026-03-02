<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '$lib/api';
  import type { EvaluationMetric } from '$lib/types';
  import * as Table from '$lib/components/ui/table';
  import {
    Card,
    CardContent,
    CardHeader,
    CardTitle,
    CardDescription,
  } from '$lib/components/ui/card';
  import * as Select from '$lib/components/ui/select';
  import { Badge } from '$lib/components/ui/badge';
  import { Label } from '$lib/components/ui/label';
  import { Loader2, BarChart3 } from 'lucide-svelte';
  import { cn } from '$lib/utils';
  import ReturnCell from './ReturnCell.svelte';

  let metrics = $state<EvaluationMetric[]>([]);
  let filings = $state<string[]>([]);
  let selectedTicker = $state('ALL');
  let loading = $state(false);

  async function loadData() {
    loading = true;
    try {
      const tickerParam = selectedTicker === 'ALL' ? undefined : selectedTicker;
      const resp = await api.getEvaluation(tickerParam);
      metrics = resp.models;

      if (filings.length === 0) {
        const fResp = await api.listFilings();
        filings = Array.from(
          new Set(fResp.filings.map((f) => f.ticker)),
        ).sort();
      }
    } catch (e) {
      console.error(e);
    } finally {
      loading = false;
    }
  }

  function formatPct(val: number | null) {
    if (val === null) return '-';
    return (val * 100).toFixed(2) + '%';
  }

  onMount(() => {
    loadData();
  });

  $effect(() => {
    if (selectedTicker) loadData();
  });

  const bestModel = $derived(
    metrics.length > 0
      ? metrics.reduce(
          (prev, curr) =>
            (curr.directional_accuracy_t1d || 0) >
            (prev.directional_accuracy_t1d || 0)
              ? curr
              : prev,
          metrics[0],
        )
      : null,
  );

  const totalEvaluations = $derived(
    metrics.reduce((acc, m) => acc + m.filing_count, 0),
  );
</script>

<div class="container px-4 py-6 md:py-10 space-y-10">
  <div class="flex flex-col gap-2">
    <h1 class="text-3xl md:text-5xl font-extrabold tracking-tight">
      Earnings Evaluation
    </h1>
    <p class="text-lg text-muted-foreground max-w-2xl">
      Assess performance metrics across different models based on T+1 day and
      T+7 day returns.
    </p>
  </div>

  <div class="flex items-center justify-between">
    <div class="space-y-1">
      <h2 class="text-2xl font-bold tracking-tight">Model Benchmarks</h2>
      <p class="text-muted-foreground">
        Comparative performance metrics across all evaluated LLMs.
      </p>
    </div>
    <div class="flex items-center gap-4">
      <Label for="ticker-filter">Filter by Ticker</Label>
      <Select.Root type="single" bind:value={selectedTicker}>
        <Select.Trigger class="w-[180px]">
          {selectedTicker === 'ALL' ? 'All Tickers' : selectedTicker}
        </Select.Trigger>
        <Select.Content>
          <Select.Item value="ALL">All Tickers</Select.Item>
          {#each filings as ticker}
            <Select.Item value={ticker}>{ticker}</Select.Item>
          {/each}
        </Select.Content>
      </Select.Root>
    </div>
  </div>

  {#if loading}
    <div class="flex justify-center py-24">
      <Loader2 class="h-12 w-12 animate-spin text-muted-foreground" />
    </div>
  {:else if metrics.length === 0}
    <Card>
      <CardContent
        class="flex flex-col items-center justify-center h-64 text-muted-foreground"
      >
        <BarChart3 class="h-12 w-12 opacity-20 mb-4" />
        <p>No evaluation data available. Run some predictions first.</p>
      </CardContent>
    </Card>
  {:else}
    <div class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-4">
      {#if bestModel}
        <Card>
          <CardHeader class="pb-2">
            <CardTitle class="text-sm font-medium"
              >Top Model (T+1 Acc)</CardTitle
            >
          </CardHeader>
          <CardContent>
            <div class="text-2xl font-bold truncate" title={bestModel.model}>
              {bestModel.model.split('/').pop()}
            </div>
            <p class="text-xs text-muted-foreground mt-1">
              {formatPct(bestModel.directional_accuracy_t1d)} accuracy
            </p>
          </CardContent>
        </Card>
      {/if}

      <Card>
        <CardHeader class="pb-2">
          <CardTitle class="text-sm font-medium">Total Evaluations</CardTitle>
        </CardHeader>
        <CardContent>
          <div class="text-2xl font-bold">{totalEvaluations}</div>
          <p class="text-xs text-muted-foreground mt-1">
            Across {metrics.length} models
          </p>
        </CardContent>
      </Card>
    </div>

    <Card>
      <CardContent class="p-0">
        <Table.Root>
          <Table.Header>
            <Table.Row>
              <Table.Head>Model</Table.Head>
              <Table.Head class="text-center">Filings</Table.Head>
              <Table.Head class="text-right">MAE (T+1)</Table.Head>
              <Table.Head class="text-right">MAE (T+7)</Table.Head>
              <Table.Head class="text-right">Dir. Acc (T+1)</Table.Head>
              <Table.Head class="text-right">Dir. Acc (T+7)</Table.Head>
            </Table.Row>
          </Table.Header>
          <Table.Body>
            {#each metrics as m}
              <Table.Row>
                <Table.Cell
                  class="font-medium max-w-[200px] truncate"
                  title={m.model}
                >
                  {m.model}
                </Table.Cell>
                <Table.Cell class="text-center">{m.filing_count}</Table.Cell>
                <Table.Cell class="text-right">
                  <ReturnCell value={m.mae_t1d} />
                </Table.Cell>
                <Table.Cell class="text-right">
                  <ReturnCell value={m.mae_t7d} />
                </Table.Cell>
                <Table.Cell class="text-right">
                  <Badge
                    variant={(m.directional_accuracy_t1d || 0) > 0.5
                      ? 'default'
                      : 'outline'}
                  >
                    {formatPct(m.directional_accuracy_t1d)}
                  </Badge>
                </Table.Cell>
                <Table.Cell class="text-right">
                  <Badge
                    variant={(m.directional_accuracy_t7d || 0) > 0.5
                      ? 'default'
                      : 'outline'}
                  >
                    {formatPct(m.directional_accuracy_t7d)}
                  </Badge>
                </Table.Cell>
              </Table.Row>
            {/each}
          </Table.Body>
        </Table.Root>
      </CardContent>
    </Card>
  {/if}
</div>
