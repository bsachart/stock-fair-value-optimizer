<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '$lib/api';
  import type { FilingRecord } from '$lib/types';
  import FilingsTable from '$lib/components/FilingsTable.svelte';
  import PageHeader from '$lib/components/PageHeader.svelte';
  import { Input } from '$lib/components/ui/input';
  import { Button } from '$lib/components/ui/button';
  import {
    Card,
    CardContent,
    CardHeader,
    CardTitle,
    CardDescription,
  } from '$lib/components/ui/card';
  import { Skeleton } from '$lib/components/ui/skeleton';
  import { Loader2, RefreshCw } from 'lucide-svelte';
  import * as Dialog from '$lib/components/ui/dialog';
  import PressReleasePanel from '$lib/components/PressReleasePanel.svelte';
  import { toast } from 'svelte-sonner';

  let filings = $state<FilingRecord[]>([]);
  let loading = $state(true);
  let tickerInput = $state('');
  let lookbackDays = $state(365);
  let fetching = $state(false);

  let selectedFiling = $state<FilingRecord | null>(null);
  let isDialogOpen = $state(false);

  let searchQuery = $state('');

  const filteredFilings = $derived(
    searchQuery
      ? filings.filter((f) =>
          f.ticker.toLowerCase().includes(searchQuery.toLowerCase()),
        )
      : filings,
  );

  async function loadFilings() {
    loading = true;
    try {
      const resp = await api.listFilings();
      filings = resp.filings;
    } catch (e) {
      console.error(e);
      toast.error('Failed to load filings');
    } finally {
      loading = false;
    }
  }

  async function handleFetch() {
    if (!tickerInput) return;
    fetching = true;
    try {
      const tickers = tickerInput.split(',').map((s) => s.trim().toUpperCase());
      const resp = await api.fetchFilings({
        tickers,
        lookback_days: lookbackDays,
      });
      if (resp.errors.length > 0) {
        resp.errors.forEach((err) =>
          toast.error(`Error for ${err.ticker}: ${err.error}`),
        );
      }
      toast.success(`Fetched filings for ${tickers.join(', ')}`);
      await loadFilings();
    } catch (e: any) {
      toast.error(e.message || 'Fetch failed');
    } finally {
      fetching = false;
    }
  }

  function handleRowClick(filing: FilingRecord) {
    selectedFiling = filing;
    isDialogOpen = true;
  }

  onMount(() => {
    loadFilings();
  });
</script>

<PageHeader
  title="Earnings Filings"
  description="Fetch and browse SEC 8-K (Item 2.02) filings with calculated returns."
/>

<div class="space-y-6">
  <Card>
    <CardHeader>
      <CardTitle>Fetch New Filings</CardTitle>
      <CardDescription
        >Enter stock tickers separated by commas to fetch recent earnings
        reports.</CardDescription
      >
    </CardHeader>
    <CardContent>
      <div class="flex flex-col sm:flex-row items-end gap-4">
        <div class="grid w-full max-w-sm items-center gap-1.5">
          <label for="tickers" class="text-sm font-medium">Tickers</label>
          <Input
            id="tickers"
            placeholder="AAPL, MSFT, GOOGL"
            bind:value={tickerInput}
          />
        </div>
        <div class="grid w-full sm:w-32 items-center gap-1.5">
          <label for="lookback" class="text-sm font-medium"
            >Lookback (Days)</label
          >
          <Input id="lookback" type="number" bind:value={lookbackDays} />
        </div>
        <Button onclick={handleFetch} disabled={fetching}>
          {#if fetching}
            <Loader2 class="mr-2 h-4 w-4 animate-spin" />
            Fetching...
          {:else}
            <RefreshCw class="mr-2 h-4 w-4" />
            Fetch Filings
          {/if}
        </Button>
      </div>
    </CardContent>
  </Card>

  <Card>
    <CardHeader>
      <CardTitle>Stored Filings</CardTitle>
      <div class="pt-4">
        <Input
          placeholder="Search by Ticker..."
          bind:value={searchQuery}
          class="max-w-sm"
        />
      </div>
    </CardHeader>
    <CardContent>
      {#if loading}
        <div class="space-y-3">
          <Skeleton class="h-10 w-full" />
          <Skeleton class="h-10 w-full" />
          <Skeleton class="h-10 w-full" />
          <Skeleton class="h-10 w-3/4" />
        </div>
      {:else}
        <FilingsTable filings={filteredFilings} onRowClick={handleRowClick} />
      {/if}
    </CardContent>
  </Card>
</div>

<Dialog.Root bind:open={isDialogOpen}>
  <Dialog.Content class="sm:max-w-[900px] h-[85vh] flex flex-col">
    {#if selectedFiling}
      <PressReleasePanel
        text={selectedFiling.press_release_text}
        ticker={selectedFiling.ticker}
        accessionNo={selectedFiling.accession_no}
      />
    {/if}
  </Dialog.Content>
</Dialog.Root>
