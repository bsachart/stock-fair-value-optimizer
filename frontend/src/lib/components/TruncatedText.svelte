<script lang="ts">
  import * as Popover from '$lib/components/ui/popover';
  import { Button } from '$lib/components/ui/button';

  let {
    text = '',
    maxLength = 200,
    class: className = '',
  }: {
    text: string;
    maxLength?: number;
    class?: string;
  } = $props();

  const isTruncated = $derived(text.length > maxLength);
  const displayText = $derived(
    isTruncated ? text.slice(0, maxLength) + '…' : text,
  );
</script>

<div class={className}>
  <pre
    class="text-xs font-mono text-muted-foreground whitespace-pre-wrap leading-relaxed">{displayText}</pre>
  {#if isTruncated}
    <Popover.Root>
      <Popover.Trigger>
        {#snippet child({ props })}
          <button
            {...props}
            class="text-xs text-primary hover:underline mt-1 cursor-pointer"
          >
            Show full text ({text.length} chars)
          </button>
        {/snippet}
      </Popover.Trigger>
      <Popover.Content class="w-[500px] max-h-[400px] overflow-auto">
        <pre
          class="text-xs font-mono text-foreground whitespace-pre-wrap leading-relaxed">{text}</pre>
      </Popover.Content>
    </Popover.Root>
  {/if}
</div>
