<script lang="ts">
  import { ScrollArea } from '$lib/components/ui/scroll-area';
  import { Button } from '$lib/components/ui/button';
  import { ExternalLink, Copy, Check } from 'lucide-svelte';
  import { toast } from 'svelte-sonner';

  let {
    text = '',
    ticker = '',
    accessionNo = '',
  }: { text: string; ticker: string; accessionNo: string } = $props();

  let copied = $state(false);

  async function copyToClipboard() {
    try {
      await navigator.clipboard.writeText(text);
      copied = true;
      toast.success('Copied to clipboard');
      setTimeout(() => (copied = false), 2000);
    } catch (err) {
      toast.error('Failed to copy');
    }
  }

  function openSEC() {
    const url = `https://www.sec.gov/Archives/edgar/data/0/${accessionNo.replace(/-/g, '')}/${accessionNo}.txt`;
    window.open(url, '_blank');
  }
</script>

<div class="flex flex-col h-full space-y-4">
  <div class="flex items-center justify-between border-b pb-4">
    <div>
      <h3 class="text-lg font-semibold">{ticker} Press Release</h3>
      <p class="text-xs text-muted-foreground font-mono">{accessionNo}</p>
    </div>
    <div class="flex items-center gap-2">
      <Button variant="outline" size="sm" onclick={copyToClipboard}>
        {#if copied}
          <Check class="h-4 w-4 mr-2" />
        {:else}
          <Copy class="h-4 w-4 mr-2" />
        {/if}
        Copy
      </Button>
      <Button variant="outline" size="sm" onclick={openSEC}>
        <ExternalLink class="h-4 w-4 mr-2" />
        SEC.gov
      </Button>
    </div>
  </div>

  <ScrollArea class="flex-1 rounded-md border bg-muted/30 p-4">
    {#if text}
      <pre
        class="whitespace-pre-wrap font-sans text-sm leading-relaxed">{text}</pre>
    {:else}
      <div
        class="flex items-center justify-center h-full text-muted-foreground"
      >
        No press release text available.
      </div>
    {/if}
  </ScrollArea>
</div>
