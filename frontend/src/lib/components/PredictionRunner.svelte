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

  async function handleRun() {
    if (selectedModelIds.length === 0 || selectedFilingKeys.length === 0) {
      toast.error('Select at least one model and one filing');
      return;
    }

    running = true;
    results = [];
    try {
      const filingList = selectedFilingKeys.map((k) => {
        const [ticker, accession_no] = k.split(':');
        return { ticker, accession_no };
      });

      const resp = await api.runPredictions({
        filings: filingList,
        models: selectedModelIds,
        prompt_id: selectedPromptId,
      });

      results = resp.predictions;
      if (resp.errors.length > 0) {
        toast.error(`${resp.errors.length} errors occurred during prediction`);
      } else {
        toast.success(`Successfully ran ${results.length} predictions`);
      }
    } catch (e: any) {
      toast.error(e.message || 'Execution failed');
    } finally {
      running = false;
    }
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
          <div class="space-y-2">
            <Label>Models</Label>
            <div
              class="grid grid-cols-1 gap-2 max-h-48 overflow-y-auto border rounded-md p-2 bg-muted/20"
            >
              {#each models as model}
                <div class="flex items-center space-x-2">
                  <Checkbox
                    id={model.id}
                    checked={selectedModelIds.includes(model.id)}
                    onCheckedChange={(checked) => {
                      if (checked) {
                        selectedModelIds = [...selectedModelIds, model.id];
                      } else {
                        selectedModelIds = selectedModelIds.filter(
                          (id) => id !== model.id,
                        );
                      }
                    }}
                  />
                  <Label
                    for={model.id}
                    class="text-xs truncate"
                    title={model.id}>{model.name}</Label
                  >
                </div>
              {/each}
            </div>
          </div>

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

          <div class="space-y-2">
            <Label>Filings ({selectedFilingKeys.length} selected)</Label>
            <div
              class="grid grid-cols-1 gap-2 max-h-64 overflow-y-auto border rounded-md p-2 bg-muted/20"
            >
              {#each filings as filing}
                {@const key = `${filing.ticker}:${filing.accession_no}`}
                <div class="flex items-center space-x-2">
                  <Checkbox
                    id={key}
                    checked={selectedFilingKeys.includes(key)}
                    onCheckedChange={(checked) => {
                      if (checked)
                        selectedFilingKeys = [...selectedFilingKeys, key];
                      else
                        selectedFilingKeys = selectedFilingKeys.filter(
                          (k) => k !== key,
                        );
                    }}
                  />
                  <Label for={key} class="text-xs cursor-pointer">
                    <span class="font-bold">{filing.ticker}</span>
                    <span class="text-muted-foreground ml-1"
                      >{filing.filing_date}</span
                    >
                  </Label>
                </div>
              {/each}
            </div>
          </div>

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
        <CardContent class="flex-1 overflow-hidden">
          {#if results.length > 0}
            <ResultsTable {results} />
          {:else if running}
            <div
              class="flex flex-col items-center justify-center h-64 space-y-4"
            >
              <Loader2 class="h-12 w-12 animate-spin text-primary" />
              <p class="text-muted-foreground">
                Generating predictions via OpenRouter...
              </p>
            </div>
          {:else}
            <div
              class="flex flex-col items-center justify-center h-64 text-muted-foreground space-y-2 border-2 border-dashed rounded-lg"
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
