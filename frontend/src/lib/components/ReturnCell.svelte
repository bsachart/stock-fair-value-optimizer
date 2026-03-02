<script lang="ts">
  import { cn } from '$lib/utils';
  import { Badge } from '$lib/components/ui/badge';

  let { value, class: className } = $props<{
    value: number | null;
    class?: string;
  }>();

  function formatPct(val: number | null) {
    if (val === null) return '-';
    return (val * 100).toFixed(2) + '%';
  }

  const isPositive = $derived(value !== null && value > 0);
  const isNegative = $derived(value !== null && value < 0);
</script>

<div class={cn('flex items-center justify-end font-mono text-sm', className)}>
  {#if value !== null}
    <Badge
      variant="outline"
      class={cn(
        'border-transparent font-bold',
        isPositive &&
          'bg-emerald-50 text-emerald-700 dark:bg-emerald-500/10 dark:text-emerald-400',
        isNegative &&
          'bg-rose-50 text-rose-700 dark:bg-rose-500/10 dark:text-rose-400',
        !isPositive && !isNegative && 'bg-muted text-muted-foreground',
      )}
    >
      {isPositive ? '+' : ''}{formatPct(value)}
    </Badge>
  {:else}
    <span class="text-muted-foreground">-</span>
  {/if}
</div>
