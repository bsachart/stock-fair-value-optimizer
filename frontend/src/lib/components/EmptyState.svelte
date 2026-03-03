<script lang="ts">
  import type { Component } from 'svelte';

  let {
    icon,
    title = 'No data yet',
    description = '',
  }: {
    icon?: Component<{ class?: string }>;
    title?: string;
    description?: string;
  } = $props();
</script>

<div
  class="flex flex-col items-center justify-center h-64 text-muted-foreground space-y-3 border-2 border-dashed rounded-lg"
>
  {#if icon}
    {@const Icon = icon}
    <Icon class="h-12 w-12 opacity-20" />
  {/if}
  <p class="font-medium">{title}</p>
  {#if description}
    <p class="text-sm text-muted-foreground/70">{description}</p>
  {/if}
</div>
