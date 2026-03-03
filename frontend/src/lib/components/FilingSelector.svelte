<script lang="ts">
  import { Checkbox } from '$lib/components/ui/checkbox';
  import { Label } from '$lib/components/ui/label';
  import type { FilingRecord } from '$lib/types';

  let {
    filings,
    selectedKeys = $bindable(),
  }: {
    filings: FilingRecord[];
    selectedKeys: string[];
  } = $props();

  function toggleFiling(key: string, checked: boolean) {
    if (checked) {
      selectedKeys = [...selectedKeys, key];
    } else {
      selectedKeys = selectedKeys.filter((k) => k !== key);
    }
  }

  let searchQuery = $state('');

  const filteredFilings = $derived(
    searchQuery
      ? filings.filter((f) =>
          f.ticker.toLowerCase().includes(searchQuery.toLowerCase()),
        )
      : filings,
  );
</script>

<div class="space-y-2">
  <div class="flex items-center justify-between">
    <Label>Filings ({selectedKeys.length} selected)</Label>
  </div>
  <input
    type="text"
    placeholder="Search Tick..."
    bind:value={searchQuery}
    class="w-full text-xs px-2 py-1 bg-transparent border rounded-md focus:outline-none focus:ring-1 focus:ring-primary mb-1"
  />
  <div
    class="grid grid-cols-1 gap-2 max-h-64 overflow-y-auto border rounded-md p-2 bg-muted/20"
  >
    {#each filteredFilings as filing}
      {@const key = `${filing.ticker}:${filing.accession_no}`}
      <div class="flex items-center space-x-2">
        <Checkbox
          id={key}
          checked={selectedKeys.includes(key)}
          onCheckedChange={(checked: boolean | 'indeterminate') =>
            toggleFiling(key, !!checked)}
        />
        <Label for={key} class="text-xs cursor-pointer flex-1">
          <span class="font-bold">{filing.ticker}</span>
          <span class="text-muted-foreground ml-1">{filing.filing_date}</span>
        </Label>
      </div>
    {:else}
      <p class="text-xs text-muted-foreground p-2 text-center">
        No filings found
      </p>
    {/each}
  </div>
</div>
