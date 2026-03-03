<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '$lib/api';
  import type {
    ModelInfo,
    PromptRecord,
    FilingRecord,
    PredictionResult,
    ComparisonRunResult,
  } from '$lib/types';
  import { Button } from '$lib/components/ui/button';
  import {
    Card,
    CardContent,
    CardHeader,
    CardTitle,
    CardDescription,
  } from '$lib/components/ui/card';
  import { Checkbox } from '$lib/components/ui/checkbox';
  import { Label } from '$lib/components/ui/label';
  import * as Select from '$lib/components/ui/select';
  import * as Tooltip from '$lib/components/ui/tooltip';
  import { Skeleton } from '$lib/components/ui/skeleton';
  import { LoaderCircle, Play } from 'lucide-svelte';
  import { toast } from 'svelte-sonner';
  import ResultsTable from './ResultsTable.svelte';
  import ComparisonCard from './ComparisonCard.svelte';
  import ModelSelector from './ModelSelector.svelte';
  import FilingSelector from './FilingSelector.svelte';

  let models = $state<ModelInfo[]>([]);
  let prompts = $state<PromptRecord[]>([]);
  let filings = $state<FilingRecord[]>([]);

  let selectedModelIds = $state<string[]>([]);
  let selectedFilingKeys = $state<string[]>([]); // ticker:accession_no
  let selectedPromptId = $state<string>('');
  let selectedPromptIdB = $state<string>('');

  let mode = $state<'single' | 'compare'>('single');

  let initialLoading = $state(true);
  let running = $state(false);
  let results = $state<PredictionResult[]>([]);
  let compareResults = $state<ComparisonRunResult | null>(null);

  const canRun = $derived(
    selectedModelIds.length > 0 &&
      selectedFilingKeys.length > 0 &&
      (mode === 'single' || (selectedPromptId && selectedPromptIdB)),
  );
  const runDisabledReason = $derived(
    selectedModelIds.length === 0
      ? 'Select at least one model'
      : selectedFilingKeys.length === 0
        ? 'Select at least one filing'
        : mode === 'compare' && (!selectedPromptId || !selectedPromptIdB)
          ? 'Select two prompts to compare'
          : '',
  );

  async function loadInitialData() {
    initialLoading = true;
    try {
      const [m, p, f] = await Promise.all([
        api.listModels(),
        api.listPrompts(),
        api.listFilings(),
      ]);
      models = m.models;
      prompts = p.prompts;
      filings = f.filings;

      if (prompts.length > 0) {
        selectedPromptId = prompts[0].id;
        if (prompts.length > 1) {
          selectedPromptIdB = prompts[1].id;
        } else {
          selectedPromptIdB = prompts[0].id;
        }
      }
    } catch (e) {
      toast.error('Failed to load setup data');
    } finally {
      initialLoading = false;
    }
  }

  let totalJobs = $state(0);
  let completedJobs = $state(0);

  async function handleRun() {
    if (selectedModelIds.length === 0 || selectedFilingKeys.length === 0) {
      toast.error('Select at least one model and one filing');
      return;
    }

    running = true;

    if (mode === 'single') {
      results = [];
      const jobs: { ticker: string; accession_no: string; model: string }[] =
        [];
      for (const filingKey of selectedFilingKeys) {
        const [ticker, accession_no] = filingKey.split(':');
        for (const model of selectedModelIds) {
          jobs.push({ ticker, accession_no, model });
        }
      }

      totalJobs = jobs.length;
      completedJobs = 0;
      let errorCount = 0;
      let lastErrorStr = '';

      const CONCURRENCY = 4;
      let i = 0;

      async function worker() {
        while (i < jobs.length) {
          const job = jobs[i++];
          try {
            const resp = await api.runPredictions({
              filings: [{ ticker: job.ticker, accession_no: job.accession_no }],
              models: [job.model],
              prompt_id: selectedPromptId,
            });

            if (resp.predictions.length > 0) {
              results = [...results, ...resp.predictions];
            }
            if (resp.errors.length > 0) {
              errorCount += resp.errors.length;
              lastErrorStr = resp.errors[0].error;
            }
          } catch (e: any) {
            errorCount += 1;
            lastErrorStr = e.message || 'Unknown network error';
          } finally {
            completedJobs += 1;
          }
        }
      }

      const workers = [];
      for (let w = 0; w < Math.min(CONCURRENCY, jobs.length); w++) {
        workers.push(worker());
      }

      await Promise.all(workers);

      if (errorCount > 0) {
        toast.error(`${errorCount} errors occurred during prediction`, {
          description: lastErrorStr,
        });
      } else {
        toast.success(`Successfully ran ${results.length} predictions`);
      }
    } else {
      // compare mode
      compareResults = null;
      if (!selectedPromptId || !selectedPromptIdB) {
        toast.error('Select two prompts to compare');
        running = false;
        return;
      }

      try {
        const filingsList = selectedFilingKeys.map((k) => {
          const [ticker, acc] = k.split(':');
          return { ticker, accession_no: acc };
        });

        compareResults = await api.comparePrompts({
          prompt_a_id: selectedPromptId,
          prompt_b_id: selectedPromptIdB,
          filings: filingsList,
          models: selectedModelIds,
        });

        toast.success(
          `Comparison completed across ${compareResults.dataset_size} pairs`,
        );
      } catch (e: any) {
        toast.error(e.message || 'Comparison failed');
      }
    }

    running = false;
  }

  onMount(() => {
    loadInitialData();
  });

  const selectedPrompt = $derived(
    prompts.find((p) => p.id === selectedPromptId),
  );
</script>

<div class="space-y-8">
  <div class="grid grid-cols-1 md:grid-cols-3 gap-8">
    <div class="md:col-span-1 space-y-6">
      <Card>
        <CardHeader>
          <CardTitle>Configuration</CardTitle>
          <CardDescription>Select models, filings, and prompt.</CardDescription>
        </CardHeader>
        <CardContent class="space-y-6">
          {#if initialLoading}
            <div class="space-y-4">
              <Skeleton class="h-9 w-full rounded-md" />
              <Skeleton class="h-24 w-full rounded-md" />
              <Skeleton class="h-9 w-full rounded-md" />
              <Skeleton class="h-32 w-full rounded-md" />
              <Skeleton class="h-10 w-full rounded-md" />
            </div>
          {:else}
            <!-- Modes -->
            <div class="grid grid-cols-2 gap-2 bg-muted p-1 rounded-md mb-2">
              <button
                class="px-3 py-1.5 text-sm font-medium rounded-sm transition-all focus:outline-none {mode ===
                'single'
                  ? 'bg-background shadow-sm text-foreground'
                  : 'text-muted-foreground hover:text-foreground'}"
                onclick={() => (mode = 'single')}
              >
                Single Prompt
              </button>
              <button
                class="px-3 py-1.5 text-sm font-medium rounded-sm transition-all focus:outline-none {mode ===
                'compare'
                  ? 'bg-background shadow-sm text-foreground'
                  : 'text-muted-foreground hover:text-foreground'}"
                onclick={() => (mode = 'compare')}
              >
                Compare Prompts
              </button>
            </div>

            <ModelSelector {models} bind:selectedIds={selectedModelIds} />

            <div class="space-y-4 border rounded-md p-4 bg-muted/10">
              <div class="space-y-2">
                <Label>{mode === 'compare' ? 'Prompt A' : 'Prompt'}</Label>
                <Select.Root type="single" bind:value={selectedPromptId}>
                  <Select.Trigger class="w-full bg-background">
                    {prompts.find((p) => p.id === selectedPromptId)?.name ||
                      'Select prompt'}
                  </Select.Trigger>
                  <Select.Content>
                    {#each prompts as prompt}
                      <Select.Item value={prompt.id}>
                        {prompt.name}
                      </Select.Item>
                    {/each}
                  </Select.Content>
                </Select.Root>
              </div>

              {#if mode === 'compare'}
                <div class="space-y-2">
                  <Label>Prompt B</Label>
                  <Select.Root type="single" bind:value={selectedPromptIdB}>
                    <Select.Trigger
                      class="w-full bg-background border-primary/20"
                    >
                      {prompts.find((p) => p.id === selectedPromptIdB)?.name ||
                        'Select prompt B'}
                    </Select.Trigger>
                    <Select.Content>
                      {#each prompts as prompt}
                        <Select.Item value={prompt.id}>
                          {prompt.name}
                        </Select.Item>
                      {/each}
                    </Select.Content>
                  </Select.Root>
                </div>
              {/if}
            </div>

            <FilingSelector {filings} bind:selectedKeys={selectedFilingKeys} />

            {#if canRun}
              <Button class="w-full" onclick={handleRun} disabled={running}>
                {#if running}
                  <LoaderCircle class="mr-2 h-4 w-4 animate-spin" />
                  Running...
                {:else}
                  <Play class="mr-2 h-4 w-4" />
                  Run Predictions
                {/if}
              </Button>
            {:else}
              <Tooltip.Provider>
                <Tooltip.Root>
                  <Tooltip.Trigger class="w-full">
                    {#snippet child({ props })}
                      <div {...props} class="w-full">
                        <Button class="w-full pointer-events-none" disabled>
                          <Play class="mr-2 h-4 w-4" />
                          Run Predictions
                        </Button>
                      </div>
                    {/snippet}
                  </Tooltip.Trigger>
                  <Tooltip.Content>
                    <p>{runDisabledReason}</p>
                  </Tooltip.Content>
                </Tooltip.Root>
              </Tooltip.Provider>
            {/if}
          {/if}
        </CardContent>
      </Card>
    </div>

    <div class="md:col-span-2 space-y-6">
      <Card class="h-full flex flex-col">
        <CardHeader>
          <CardTitle>Results</CardTitle>
          <CardDescription
            >Real-time prediction results and reasoning.</CardDescription
          >
        </CardHeader>
        <CardContent class="flex-1 overflow-hidden p-0 sm:p-6">
          {#if mode === 'single'}
            {#if results.length > 0 || running}
              <div class="flex flex-col h-full">
                {#if running}
                  <div class="px-4 py-3 mb-4 bg-muted/30 border rounded-lg">
                    <div class="flex justify-between items-center mb-2 text-sm">
                      <span class="font-medium flex items-center gap-2">
                        <LoaderCircle
                          class="h-4 w-4 animate-spin text-primary"
                        />
                        Processing Predictions
                      </span>
                      <span class="font-mono text-xs text-muted-foreground">
                        {Math.round((completedJobs / (totalJobs || 1)) * 100)}%
                        ({completedJobs}/{totalJobs})
                      </span>
                    </div>
                    <div
                      class="w-full bg-secondary h-2 rounded-full overflow-hidden"
                    >
                      <div
                        class="bg-primary h-full transition-all duration-300 ease-out"
                        style="width: {(completedJobs / (totalJobs || 1)) *
                          100}%"
                      ></div>
                    </div>
                  </div>
                {/if}
                <ResultsTable {results} {filings} />
              </div>
            {:else}
              <div
                class="flex flex-col items-center justify-center h-64 text-muted-foreground space-y-2 border-2 border-dashed rounded-lg m-6 mt-0"
              >
                <Play class="h-12 w-12 opacity-20" />
                <p>Ready to run predictions.</p>
              </div>
            {/if}
          {:else}
            <!-- Compare Mode UI -->
            {#if compareResults || running}
              <div class="flex flex-col h-full min-h-[400px]">
                {#if running}
                  <div
                    class="flex items-center justify-center h-64 text-muted-foreground"
                  >
                    <LoaderCircle class="h-8 w-8 animate-spin text-primary" />
                    <span class="ml-4">Running comparison...</span>
                  </div>
                {:else if compareResults}
                  <div class="space-y-6">
                    <ComparisonCard result={compareResults} {prompts} />
                  </div>
                {/if}
              </div>
            {:else}
              <div
                class="flex flex-col items-center justify-center h-64 text-muted-foreground space-y-2 border-2 border-dashed rounded-lg m-6 mt-0"
              >
                <Play class="h-12 w-12 opacity-20" />
                <p>Select two prompts to compare.</p>
              </div>
            {/if}
          {/if}
        </CardContent>
      </Card>
    </div>
  </div>
</div>
