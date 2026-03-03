<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '$lib/api';
  import type { EvaluationMetric, ComparisonResult } from '$lib/types';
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
  import {
    Loader2,
    BarChart3,
    TrendingUp,
    Trophy,
    Target,
    Activity,
    ArrowUpDown,
  } from 'lucide-svelte';
  import { Input } from '$lib/components/ui/input';
  import { cn } from '$lib/utils';
  import ReturnCell from './ReturnCell.svelte';
  import TickerPerformanceTimeline from './TickerPerformanceTimeline.svelte';
  import ModelPredictionsTable from './ModelPredictionsTable.svelte';

  let metrics = $state<EvaluationMetric[]>([]);
  let filings = $state<string[]>([]);
  let prompts = $state<{ id: string; name: string }[]>([]);
  let selectedTicker = $state('ALL');
  let selectedPromptId = $state('ALL');
  let loading = $state(false);

  /** Comparison details for timeline chart (loaded when ticker is selected) */
  let comparisons = $state<ComparisonResult[]>([]);

  /** All predictions (loaded on demand when user drills into a model) */
  let modelPredictions = $state<ComparisonResult[]>([]);
  let selectedModelForDetails = $state<string | null>(null);
  let loadingDetails = $state(false);

  type SortKey =
    | 'model'
    | 'filing_count'
    | 'mae_t1d'
    | 'mae_t7d'
    | 'directional_accuracy_t1d'
    | 'directional_accuracy_t7d';
  let sortKey = $state<SortKey>('mae_t1d');
  let sortDir = $state<'asc' | 'desc'>('asc');

  function toggleSort(key: SortKey) {
    if (sortKey === key) {
      sortDir = sortDir === 'asc' ? 'desc' : 'asc';
    } else {
      sortKey = key;
      sortDir = 'asc';
    }
  }

  let searchQuery = $state('');

  const sortedMetrics = $derived(
    [...metrics]
      .filter((m) => m.model.toLowerCase().includes(searchQuery.toLowerCase()))
      .sort((a, b) => {
        const aVal = a[sortKey];
        const bVal = b[sortKey];
        if (aVal === null || aVal === undefined) return 1;
        if (bVal === null || bVal === undefined) return -1;
        const cmp = aVal < bVal ? -1 : aVal > bVal ? 1 : 0;
        return sortDir === 'asc' ? cmp : -cmp;
      }),
  );

  async function loadData() {
    loading = true;
    try {
      const tickerParam = selectedTicker === 'ALL' ? undefined : selectedTicker;
      const promptParam =
        selectedPromptId === 'ALL' ? undefined : selectedPromptId;

      const resp = await api.getEvaluation(tickerParam, promptParam);
      metrics = resp.models;

      if (filings.length === 0) {
        const fResp = await api.listFilings();
        filings = Array.from(
          new Set(fResp.filings.map((f) => f.ticker)),
        ).sort();
      }

      if (prompts.length === 0) {
        const pResp = await api.listPrompts();
        prompts = pResp.prompts;
      }

      // Load comparison details when a specific ticker is selected
      if (selectedTicker !== 'ALL') {
        const detailsResp = await api.getEvaluationDetails(
          selectedTicker,
          undefined,
          promptParam,
        );
        comparisons = detailsResp.comparisons;
      } else {
        comparisons = [];
      }
    } catch (e) {
      console.error(e);
    } finally {
      loading = false;
    }
  }

  async function handleModelDrillDown(model: string) {
    if (selectedModelForDetails === model) {
      // Toggle off
      selectedModelForDetails = null;
      modelPredictions = [];
      return;
    }
    selectedModelForDetails = model;
    loadingDetails = true;
    try {
      const resp = await api.getEvaluationDetails(
        undefined,
        model,
        selectedPromptId === 'ALL' ? undefined : selectedPromptId,
      );
      modelPredictions = resp.comparisons;
    } catch (e) {
      console.error(e);
    } finally {
      loadingDetails = false;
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
    if (selectedTicker || selectedPromptId) loadData();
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

  const lowestMaeModel = $derived(
    metrics.length > 0
      ? metrics.reduce(
          (prev, curr) =>
            (curr.mae_t1d || Infinity) < (prev.mae_t1d || Infinity)
              ? curr
              : prev,
          metrics[0],
        )
      : null,
  );

  const totalEvaluations = $derived(
    metrics.reduce((acc, m) => acc + m.filing_count, 0),
  );

  const avgDirectionalAcc = $derived(
    metrics.length > 0
      ? metrics.reduce((acc, m) => acc + (m.directional_accuracy_t1d || 0), 0) /
          metrics.length
      : 0,
  );
</script>

<div class="space-y-8">
  <!-- Header with filter -->
  <div class="flex items-center justify-between">
    <div class="space-y-1">
      <h2 class="text-2xl font-bold tracking-tight">
        {selectedTicker === 'ALL'
          ? 'Global Leaderboard'
          : `${selectedTicker} Leaderboard`}
      </h2>
      <p class="text-muted-foreground">
        {selectedTicker === 'ALL'
          ? 'Comparative performance metrics across all evaluated LLMs.'
          : `Model performance filtered for ${selectedTicker} filings.`}
      </p>
    </div>
    <div class="flex flex-col sm:flex-row items-start sm:items-center gap-4">
      <div class="flex items-center gap-2">
        <Label for="prompt-filter">Prompt</Label>
        <Select.Root type="single" bind:value={selectedPromptId}>
          <Select.Trigger class="w-[180px]">
            {selectedPromptId === 'ALL'
              ? 'All Prompts'
              : prompts.find((p) => p.id === selectedPromptId)?.name ||
                selectedPromptId}
          </Select.Trigger>
          <Select.Content>
            <Select.Item value="ALL">All Prompts</Select.Item>
            {#each prompts as prompt}
              <Select.Item value={prompt.id}>{prompt.name}</Select.Item>
            {/each}
          </Select.Content>
        </Select.Root>
      </div>
      <div class="flex items-center gap-2">
        <Label for="ticker-filter">Ticker</Label>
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
    <!-- KPI Cards -->
    <div class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-4">
      {#if lowestMaeModel}
        <Card class="border-l-4 border-l-emerald-500">
          <CardHeader class="pb-2">
            <CardTitle class="text-sm font-medium flex items-center gap-2">
              <Trophy class="h-4 w-4 text-emerald-500" />
              Lowest MAE (T+1)
            </CardTitle>
          </CardHeader>
          <CardContent>
            <div
              class="text-2xl font-bold truncate"
              title={lowestMaeModel.model}
            >
              {lowestMaeModel.model.split('/').pop()}
            </div>
            <p class="text-xs text-muted-foreground mt-1">
              MAE: {formatPct(lowestMaeModel.mae_t1d)}
            </p>
          </CardContent>
        </Card>
      {/if}

      {#if bestModel}
        <Card class="border-l-4 border-l-blue-500">
          <CardHeader class="pb-2">
            <CardTitle class="text-sm font-medium flex items-center gap-2">
              <Target class="h-4 w-4 text-blue-500" />
              Best Direction (T+1)
            </CardTitle>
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
          <CardTitle class="text-sm font-medium flex items-center gap-2">
            <Activity class="h-4 w-4" />
            Total Evaluations
          </CardTitle>
        </CardHeader>
        <CardContent>
          <div class="text-2xl font-bold">{totalEvaluations}</div>
          <p class="text-xs text-muted-foreground mt-1">
            Across {metrics.length} models
          </p>
        </CardContent>
      </Card>

      <Card>
        <CardHeader class="pb-2">
          <CardTitle class="text-sm font-medium flex items-center gap-2">
            <TrendingUp class="h-4 w-4" />
            Avg. Direction Acc.
          </CardTitle>
        </CardHeader>
        <CardContent>
          <div class="text-2xl font-bold">{formatPct(avgDirectionalAcc)}</div>
          <p class="text-xs text-muted-foreground mt-1">
            T+1 day average across models
          </p>
        </CardContent>
      </Card>
    </div>

    <!-- Model Leaderboard Table -->
    <Card>
      <CardHeader>
        <div
          class="flex flex-col sm:flex-row justify-between items-start sm:items-center gap-4"
        >
          <div class="space-y-1">
            <CardTitle>Model Rankings</CardTitle>
            <CardDescription
              >Click a model's name to see all its predictions.</CardDescription
            >
          </div>
          <div class="w-full sm:w-auto">
            <Input
              type="text"
              placeholder="Search Models..."
              bind:value={searchQuery}
              class="max-w-[200px]"
            />
          </div>
        </div>
      </CardHeader>
      <CardContent class="p-0">
        <Table.Root>
          <Table.Header>
            <Table.Row>
              <Table.Head class="pl-6">Rank</Table.Head>
              {#each [{ key: 'model', label: 'Model', align: '' }, { key: 'filing_count', label: 'Filings', align: 'text-center' }, { key: 'mae_t1d', label: 'MAE (T+1)', align: 'text-right' }, { key: 'mae_t7d', label: 'MAE (T+7)', align: 'text-right' }, { key: 'directional_accuracy_t1d', label: 'Dir. Acc (T+1)', align: 'text-right' }, { key: 'directional_accuracy_t7d', label: 'Dir. Acc (T+7)', align: 'text-right' }] as col}
                <Table.Head class={col.align}>
                  <button
                    class="inline-flex items-center gap-1.5 cursor-pointer select-none hover:text-foreground transition-colors"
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
            {#each sortedMetrics as m, i}
              <Table.Row
                class={cn(
                  'transition-colors',
                  selectedModelForDetails === m.model && 'bg-accent',
                )}
              >
                <Table.Cell class="pl-6 font-mono text-muted-foreground">
                  #{i + 1}
                </Table.Cell>
                <Table.Cell
                  class="font-medium max-w-[200px] truncate"
                  title="Click to view all predictions"
                >
                  <button
                    class="cursor-pointer hover:underline underline-offset-4 decoration-dashed outline-none"
                    onclick={() => handleModelDrillDown(m.model)}
                  >
                    {m.model}
                  </button>
                </Table.Cell>
                <Table.Cell class="text-center">{m.filing_count}</Table.Cell>
                <Table.Cell class="text-right">
                  <ReturnCell value={m.mae_t1d} />
                </Table.Cell>
                <Table.Cell class="text-right">
                  <ReturnCell value={m.mae_t7d} />
                </Table.Cell>
                <Table.Cell class="text-right">
                  <div class="flex justify-end">
                    <Badge
                      variant={(m.directional_accuracy_t1d || 0) > 0.5
                        ? 'default'
                        : 'outline'}
                      class="min-w-[72px] justify-center tabular-nums"
                    >
                      {formatPct(m.directional_accuracy_t1d)}
                    </Badge>
                  </div>
                </Table.Cell>
                <Table.Cell class="text-right">
                  <div class="flex justify-end">
                    <Badge
                      variant={(m.directional_accuracy_t7d || 0) > 0.5
                        ? 'default'
                        : 'outline'}
                      class="min-w-[72px] justify-center tabular-nums"
                    >
                      {formatPct(m.directional_accuracy_t7d)}
                    </Badge>
                  </div>
                </Table.Cell>
              </Table.Row>
            {/each}
          </Table.Body>
        </Table.Root>
      </CardContent>
    </Card>

    <!-- Model Predictions Details -->
    {#if selectedModelForDetails}
      <ModelPredictionsTable
        comparisons={modelPredictions}
        model={selectedModelForDetails}
        loading={loadingDetails}
      />
    {/if}

    <!-- Ticker Performance Timeline (US3) — only when a specific ticker is selected -->
    {#if selectedTicker !== 'ALL' && comparisons.length > 0}
      <TickerPerformanceTimeline {comparisons} ticker={selectedTicker} />
    {/if}
  {/if}
</div>
