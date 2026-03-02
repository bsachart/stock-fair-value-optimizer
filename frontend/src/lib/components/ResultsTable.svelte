<script lang="ts">
  import type { PredictionResult, FilingRecord } from '$lib/types';
  import { ScrollArea } from '$lib/components/ui/scroll-area';
  import ComparisonCard from './ComparisonCard.svelte';

  let {
    results = [],
    filings = [],
  }: {
    results: PredictionResult[];
    filings: FilingRecord[];
  } = $props();

  /** Build a lookup map: "ticker:accession_no" -> FilingRecord */
  const filingsMap = $derived(
    new Map(filings.map((f) => [`${f.ticker}:${f.accession_no}`, f])),
  );
</script>

<ScrollArea class="h-[600px] pr-2">
  <div class="grid gap-3">
    {#each results as result}
      <ComparisonCard
        prediction={result}
        filing={filingsMap.get(`${result.ticker}:${result.accession_no}`) ??
          null}
      />
    {/each}
  </div>
</ScrollArea>
