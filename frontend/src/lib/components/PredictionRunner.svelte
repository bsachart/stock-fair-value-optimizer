<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '$lib/api';
  import type {
    ModelInfo,
    PromptRecord,
    FilingRecord,
    PredictionResult,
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
  import { Loader2, Play } from 'lucide-svelte';
  import { toast } from 'svelte-sonner';
  import ResultsTable from './ResultsTable.svelte';
  import ModelSelector from './ModelSelector.svelte';
  import FilingSelector from './FilingSelector.svelte';

  let models = $state<ModelInfo[]>([]);
  let prompts = $state<PromptRecord[]>([]);
  let filings = $state<FilingRecord[]>([]);

  let selectedModelIds = $state<string[]>([]);
  let selectedFilingKeys = $state<string[]>([]); // ticker:accession_no
  let selectedPromptId = $state<string>('');

  let running = $state(false);
  let results = $state<PredictionResult[]>([]);

  async function loadInitialData() {
    try {
      const [m, p, f] = await Promise.all([
        api.listModels(),
        api.listPrompts(),
        api.listFilings(),
      ]);
      models = m.models;
      prompts = p.prompts;
      filings = f.filings;

      if (prompts.length > 0) selectedPromptId = prompts[0].id;
    } catch (e) {
      toast.error('Failed to load setup data');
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
    results = [];

    const jobs: { ticker: string; accession_no: string; model: string }[] = [];
    for (const filingKey of selectedFilingKeys) {
      const [ticker, accession_no] = filingKey.split(':');
      for (const model of selectedModelIds) {
        jobs.push({ ticker, accession_no, model });
      }
    }

    totalJobs = jobs.length;
    completedJobs = 0;
    let errorCount = 0;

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
          }
        } catch (e) {
          errorCount += 1;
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
      toast.error(`${errorCount} errors occurred during prediction`);
    } else {
      toast.success(`Successfully ran ${results.length} predictions`);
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

<div class="container px-4 py-6 md:py-10 space-y-10">
  <div class="flex flex-col gap-2">
    <h1 class="text-3xl md:text-5xl font-extrabold tracking-tight">
      Earnings Predictions
    </h1>
    <p class="text-lg text-muted-foreground max-w-2xl">
      Select models and filings to generate LLM-based earnings impact
      predictions.
    </p>
  </div>

  <div class="grid grid-cols-1 md:grid-cols-3 gap-8">
    <div class="md:col-span-1 space-y-6">
      <Card>
        <CardHeader>
          <CardTitle>Configuration</CardTitle>
          <CardDescription>Select models, filings, and prompt.</CardDescription>
        </CardHeader>
        <CardContent class="space-y-6">
          <ModelSelector {models} bind:selectedIds={selectedModelIds} />

          <div class="space-y-2">
            <Label>Prompt</Label>
            <Select.Root type="single" bind:value={selectedPromptId}>
              <Select.Trigger class="w-full">
                {selectedPrompt
                  ? `Prompt v${selectedPrompt.id.slice(0, 4)}`
                  : 'Select prompt'}
              </Select.Trigger>
              <Select.Content>
                {#each prompts as prompt}
                  <Select.Item value={prompt.id}>
                    Prompt v{prompt.id.slice(0, 4)} ({new Date(
                      prompt.created_at,
                    ).toLocaleDateString()})
                  </Select.Item>
                {/each}
              </Select.Content>
            </Select.Root>
          </div>

          <FilingSelector {filings} bind:selectedKeys={selectedFilingKeys} />

          <Button class="w-full" onclick={handleRun} disabled={running}>
            {#if running}
              <Loader2 class="mr-2 h-4 w-4 animate-spin" />
              Running...
            {:else}
              <Play class="mr-2 h-4 w-4" />
              Run Predictions
            {/if}
          </Button>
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
          {#if results.length > 0 || running}
            <div class="flex flex-col h-full">
              {#if running}
                <div class="px-4 py-3 mb-4 bg-muted/30 border rounded-lg">
                  <div class="flex justify-between items-center mb-2 text-sm">
                    <span class="font-medium flex items-center gap-2">
                      <Loader2 class="h-4 w-4 animate-spin text-primary" />
                      Processing Predictions
                    </span>
                    <span class="font-mono text-xs text-muted-foreground">
                      {Math.round((completedJobs / (totalJobs || 1)) * 100)}% ({completedJobs}/{totalJobs})
                    </span>
                  </div>
                  <div
                    class="w-full bg-secondary h-2 rounded-full overflow-hidden"
                  >
                    <div
                      class="bg-primary h-full transition-all duration-300 ease-out"
                      style="width: {(completedJobs / (totalJobs || 1)) * 100}%"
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
        </CardContent>
      </Card>
    </div>
  </div>
</div>
